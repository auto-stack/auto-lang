//! PLAN-1195 T-02: Streaming TLS C-ABI provider for A2R.
//!
//! Reuses PLAN-1123's pinned `rustls = 0.23.46` (`ring`/`std`/`tls12`) and
//! `rustls-native-certs = 0.8.4`. Every connection verifies the certificate
//! chain against an explicit trust source (`system` or `file:<pem_path>`) and
//! validates the server hostname BEFORE any application bytes are sent.

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const ERR_SPEC: i32 = -1;
const ERR_RESOLVE: i32 = -2;
const ERR_CONNECT: i32 = -3;
const ERR_TRUST: i32 = -8;
const ERR_UNTRUSTED: i32 = -9;
const ERR_HOSTNAME: i32 = -10;
const ERR_TIMEOUT: i32 = -11;
const ERR_HANDSHAKE: i32 = -12;
const ERR_IO: i32 = -13;
const ERR_CANCELLED: i32 = -14;
const ERR_TRUNCATED: i32 = -15;
const ERR_ALREADY_CLOSED: i32 = -6;
const ERR_SLOTS_FULL: i32 = -16;

const MAX_SLOTS: usize = 64;

struct TlsSession {
    conn: rustls::ClientConnection,
    stream: TcpStream,
}

struct TlsHandle {
    cancelled: AtomicBool,
    session: Mutex<TlsSession>,
}

fn slots() -> &'static Mutex<Vec<Option<Arc<TlsHandle>>>> {
    static SLOTS: OnceLock<Mutex<Vec<Option<Arc<TlsHandle>>>>> = OnceLock::new();
    SLOTS.get_or_init(|| Mutex::new(vec![None; MAX_SLOTS]))
}

fn get_handle(id: i32) -> Option<Arc<TlsHandle>> {
    if id <= 0 || id as usize > MAX_SLOTS {
        return None;
    }
    let guard = slots().lock().ok()?;
    guard[(id - 1) as usize].clone()
}

fn trust_store(source: &str) -> Result<rustls::RootCertStore, i32> {
    let mut roots = rustls::RootCertStore::empty();
    if source == "system" {
        let loaded = rustls_native_certs::load_native_certs();
        for cert in loaded.certs {
            let _ = roots.add(cert);
        }
        if roots.is_empty() {
            return Err(ERR_TRUST);
        }
        return Ok(roots);
    }
    let Some(path) = source.strip_prefix("file:") else {
        return Err(ERR_SPEC);
    };
    if path.is_empty() {
        return Err(ERR_TRUST);
    }
    let bytes = std::fs::read(path).map_err(|_| ERR_TRUST)?;
    if bytes.is_empty() {
        return Err(ERR_TRUST);
    }
    let pems: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&bytes)
        .filter_map(Result::ok)
        .collect();
    if !pems.is_empty() {
        let (added, _) = roots.add_parsable_certificates(pems);
        if added == 0 {
            return Err(ERR_TRUST);
        }
    } else if roots.add(CertificateDer::from(bytes)).is_err() {
        return Err(ERR_TRUST);
    }
    if roots.is_empty() {
        return Err(ERR_TRUST);
    }
    Ok(roots)
}

fn classify_tls_error(err: &rustls::Error) -> i32 {
    match err {
        rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer) => ERR_UNTRUSTED,
        rustls::Error::InvalidCertificate(
            rustls::CertificateError::NotValidForName
            | rustls::CertificateError::NotValidForNameContext { .. },
        ) => ERR_HOSTNAME,
        _ => ERR_HANDSHAKE,
    }
}

fn classify_io_tls_error(err: &std::io::Error) -> i32 {
    if let Some(tls) = err.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()) {
        return classify_tls_error(tls);
    }
    if matches!(
        err.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    ) {
        return ERR_TIMEOUT;
    }
    ERR_HANDSHAKE
}

#[no_mangle]
pub extern "C" fn ace_tls_abi_version() -> u32 {
    1
}

#[no_mangle]
pub unsafe extern "C" fn ace_tls_connect(
    host_ptr: *const u8,
    host_len: usize,
    port: u16,
    trust_ptr: *const u8,
    trust_len: usize,
    timeout_ms: i32,
) -> i32 {
    if host_ptr.is_null() || trust_ptr.is_null() || port == 0 || timeout_ms <= 0 {
        return ERR_SPEC;
    }
    let Ok(host) = std::str::from_utf8(std::slice::from_raw_parts(host_ptr, host_len)) else {
        return ERR_SPEC;
    };
    let Ok(trust) = std::str::from_utf8(std::slice::from_raw_parts(trust_ptr, trust_len)) else {
        return ERR_SPEC;
    };
    if host.is_empty() {
        return ERR_SPEC;
    }
    let host_clean = host
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(host);

    let roots = match trust_store(trust) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let Ok(client_cfg) = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
    else {
        return ERR_HANDSHAKE;
    };
    let client_cfg = client_cfg
        .with_root_certificates(roots)
        .with_no_client_auth();
    let Ok(server_name) = ServerName::try_from(host_clean.to_string()) else {
        return ERR_SPEC;
    };
    let mut conn = match rustls::ClientConnection::new(Arc::new(client_cfg), server_name) {
        Ok(c) => c,
        Err(_) => return ERR_HANDSHAKE,
    };

    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
    let Ok(mut addrs) = (host_clean, port).to_socket_addrs() else {
        return ERR_RESOLVE;
    };
    let Some(first) = addrs.next() else {
        return ERR_RESOLVE;
    };
    let rem = deadline.saturating_duration_since(Instant::now());
    if rem.is_zero() {
        return ERR_TIMEOUT;
    }
    let stream = match TcpStream::connect_timeout(&first, rem) {
        Ok(s) => s,
        Err(e) => {
            return if matches!(
                e.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) {
                ERR_TIMEOUT
            } else {
                ERR_CONNECT
            };
        }
    };
    let _ = stream.set_nodelay(true);
    let mut stream = stream;
    while conn.is_handshaking() {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return ERR_TIMEOUT;
        }
        let _ = stream.set_read_timeout(Some(rem));
        let _ = stream.set_write_timeout(Some(rem));
        match conn.complete_io(&mut stream) {
            Ok(_) => {}
            Err(e) => return classify_io_tls_error(&e),
        }
    }
    let _ = stream.set_read_timeout(None);
    let _ = stream.set_write_timeout(None);
    if stream.set_nonblocking(true).is_err() {
        return ERR_CONNECT;
    }

    let handle = Arc::new(TlsHandle {
        cancelled: AtomicBool::new(false),
        session: Mutex::new(TlsSession { conn, stream }),
    });
    let Ok(mut guard) = slots().lock() else {
        return ERR_SLOTS_FULL;
    };
    for (i, slot) in guard.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(handle);
            return (i + 1) as i32;
        }
    }
    ERR_SLOTS_FULL
}

#[no_mangle]
pub unsafe extern "C" fn ace_tls_write(
    id: i32,
    data_ptr: *const u8,
    data_len: usize,
    timeout_ms: i32,
) -> i32 {
    if data_len == 0 {
        return 0;
    }
    if data_ptr.is_null() {
        return ERR_SPEC;
    }
    let Some(handle) = get_handle(id) else {
        return ERR_RESOLVE;
    };
    if handle.cancelled.load(Ordering::Acquire) {
        return ERR_CANCELLED;
    }
    if timeout_ms <= 0 {
        return ERR_TIMEOUT;
    }
    let data = std::slice::from_raw_parts(data_ptr, data_len);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
    let Ok(mut sess) = handle.session.lock() else {
        return ERR_IO;
    };
    let sess = &mut *sess;
    let mut written = 0usize;
    loop {
        if handle.cancelled.load(Ordering::Acquire) {
            return ERR_CANCELLED;
        }
        if written < data.len() {
            match sess.conn.writer().write(&data[written..]) {
                Ok(n) => written += n,
                Err(_) => return ERR_IO,
            }
        }
        while sess.conn.wants_write() {
            if handle.cancelled.load(Ordering::Acquire) {
                return ERR_CANCELLED;
            }
            match sess.conn.write_tls(&mut sess.stream) {
                Ok(0) => return ERR_IO,
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    let now = Instant::now();
                    if now >= deadline {
                        return if written > 0 {
                            written as i32
                        } else {
                            ERR_TIMEOUT
                        };
                    }
                    let step = deadline.duration_since(now).min(Duration::from_millis(5));
                    std::thread::sleep(step);
                }
                Err(_) => return ERR_IO,
            }
        }
        if written == data.len() {
            return written as i32;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_tls_read(
    id: i32,
    out_ptr: *mut u8,
    out_cap: usize,
    timeout_ms: i32,
) -> i32 {
    if out_cap == 0 {
        return 0;
    }
    if out_ptr.is_null() {
        return ERR_SPEC;
    }
    let Some(handle) = get_handle(id) else {
        return ERR_RESOLVE;
    };
    if handle.cancelled.load(Ordering::Acquire) {
        return ERR_CANCELLED;
    }
    if timeout_ms <= 0 {
        return ERR_TIMEOUT;
    }
    let out = std::slice::from_raw_parts_mut(out_ptr, out_cap);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
    let Ok(mut sess) = handle.session.lock() else {
        return ERR_IO;
    };
    let sess = &mut *sess;
    loop {
        if handle.cancelled.load(Ordering::Acquire) {
            return ERR_CANCELLED;
        }
        match sess.conn.reader().read(out) {
            Ok(0) => return 0,
            Ok(n) => return n as i32,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return ERR_TRUNCATED,
            Err(_) => return ERR_IO,
        }
        // Flush any pending TLS control writes (e.g. key updates / alerts).
        while sess.conn.wants_write() {
            match sess.conn.write_tls(&mut sess.stream) {
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        match sess.conn.read_tls(&mut sess.stream) {
            Ok(0) => {
                // TCP EOF before close_notify: process any buffered TLS bytes first.
                if let Err(e) = sess.conn.process_new_packets() {
                    return classify_tls_error(&e);
                }
                match sess.conn.reader().read(out) {
                    Ok(0) => return 0,
                    Ok(n) => return n as i32,
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                        return ERR_TRUNCATED
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        return ERR_TRUNCATED
                    }
                    Err(_) => return ERR_IO,
                }
            }
            Ok(_) => {
                if let Err(e) = sess.conn.process_new_packets() {
                    return classify_tls_error(&e);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                let now = Instant::now();
                if now >= deadline {
                    return ERR_TIMEOUT;
                }
                let step = deadline.duration_since(now).min(Duration::from_millis(5));
                std::thread::sleep(step);
            }
            Err(_) => return ERR_IO,
        }
    }
}

#[no_mangle]
pub extern "C" fn ace_tls_cancel(id: i32) -> i32 {
    let Some(handle) = get_handle(id) else {
        return ERR_RESOLVE;
    };
    handle.cancelled.store(true, Ordering::Release);
    if let Ok(sess) = handle.session.lock() {
        let _ = sess.stream.shutdown(Shutdown::Both);
    }
    0
}

#[no_mangle]
pub extern "C" fn ace_tls_close(id: i32) -> i32 {
    if id <= 0 || id as usize > MAX_SLOTS {
        return ERR_RESOLVE;
    }
    let Ok(mut guard) = slots().lock() else {
        return ERR_IO;
    };
    if let Some(handle) = guard[(id - 1) as usize].take() {
        handle.cancelled.store(true, Ordering::Release);
        if let Ok(sess) = handle.session.lock() {
            let _ = sess.stream.shutdown(Shutdown::Both);
        }
        0
    } else {
        ERR_ALREADY_CLOSED
    }
}

// ---------------------------------------------------------------------------
// PLAN-1242: TLS Server, mTLS client verifier & ALPN negotiation
// ---------------------------------------------------------------------------

enum ServerSlot {
    Listener {
        listener: std::net::TcpListener,
        local_port: u16,
        cfg: Arc<rustls::ServerConfig>,
    },
    Conn(Mutex<ServerConn>),
}

struct ServerConn {
    conn: rustls::ServerConnection,
    stream: TcpStream,
}

fn srv_slots() -> &'static Mutex<Vec<Option<Arc<ServerSlot>>>> {
    static SRV_SLOTS: OnceLock<Mutex<Vec<Option<Arc<ServerSlot>>>>> = OnceLock::new();
    SRV_SLOTS.get_or_init(|| Mutex::new(vec![None; MAX_SLOTS]))
}

fn get_srv_slot(id: i32) -> Option<Arc<ServerSlot>> {
    if id <= 0 || id as usize > MAX_SLOTS {
        return None;
    }
    let guard = srv_slots().lock().ok()?;
    guard[(id - 1) as usize].clone()
}

fn alloc_srv_slot(slot: ServerSlot) -> i32 {
    let Ok(mut guard) = srv_slots().lock() else {
        return ERR_IO;
    };
    for (i, item) in guard.iter_mut().enumerate() {
        if item.is_none() {
            *item = Some(Arc::new(slot));
            return (i + 1) as i32;
        }
    }
    ERR_SLOTS_FULL
}

#[no_mangle]
pub unsafe extern "C" fn ace_tls_server_open(
    port: u16,
    spec_ptr: *const u8,
    spec_len: usize,
) -> i32 {
    if spec_ptr.is_null() {
        return ERR_SPEC;
    }
    let Ok(spec) = std::str::from_utf8(std::slice::from_raw_parts(spec_ptr, spec_len)) else {
        return ERR_SPEC;
    };
    let mut parts = spec.splitn(3, '|');
    let cert_key_path = parts.next().unwrap_or("");
    let client_ca_path = parts.next().unwrap_or("");
    let alpn_csv = parts.next().unwrap_or("");
    if cert_key_path.is_empty() {
        return ERR_SPEC;
    }
    let Ok(pem) = std::fs::read(cert_key_path) else {
        return ERR_TRUST;
    };
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&pem)
        .filter_map(Result::ok)
        .collect();
    if certs.is_empty() {
        return ERR_TRUST;
    }
    let Ok(key) = rustls::pki_types::PrivateKeyDer::from_pem_slice(&pem) else {
        return ERR_TRUST;
    };
    let mut cfg = if client_ca_path.is_empty() {
        let Ok(c) = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(certs, key)
        else {
            return ERR_HANDSHAKE;
        };
        c
    } else {
        let Ok(ca_bytes) = std::fs::read(client_ca_path) else {
            return ERR_TRUST;
        };
        let mut roots = rustls::RootCertStore::empty();
        let ca_pems: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&ca_bytes)
            .filter_map(Result::ok)
            .collect();
        let (added, _) = roots.add_parsable_certificates(ca_pems);
        if added == 0 {
            return ERR_TRUST;
        }
        let Ok(verifier) = rustls::server::WebPkiClientVerifier::builder(Arc::new(roots)).build()
        else {
            return ERR_TRUST;
        };
        let Ok(c) = rustls::ServerConfig::builder()
            .with_client_cert_verifier(verifier)
            .with_single_cert(certs, key)
        else {
            return ERR_HANDSHAKE;
        };
        c
    };
    if !alpn_csv.is_empty() {
        cfg.alpn_protocols = alpn_csv
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| s.as_bytes().to_vec())
            .collect();
    }
    let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) else {
        return ERR_CONNECT;
    };
    let Ok(local_addr) = listener.local_addr() else {
        return ERR_CONNECT;
    };
    if listener.set_nonblocking(true).is_err() {
        return ERR_IO;
    }
    alloc_srv_slot(ServerSlot::Listener {
        listener,
        local_port: local_addr.port(),
        cfg: Arc::new(cfg),
    })
}

fn srv_flush_tls(sc: &mut ServerConn, deadline: Instant) -> Result<(), i32> {
    while sc.conn.wants_write() {
        match sc.conn.write_tls(&mut sc.stream) {
            Ok(0) => return Err(ERR_IO),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(ERR_TIMEOUT);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(_) => return Err(ERR_IO),
        }
    }
    Ok(())
}

#[no_mangle]
pub unsafe extern "C" fn ace_tls_server_io(
    h: i32,
    op: i32,
    buf_ptr: *mut u8,
    buf_len: usize,
    timeout_ms: i32,
) -> i32 {
    if op == 5 {
        if h <= 0 || h as usize > MAX_SLOTS {
            return ERR_RESOLVE;
        }
        let Ok(mut guard) = srv_slots().lock() else {
            return ERR_IO;
        };
        if let Some(slot) = guard[(h - 1) as usize].take() {
            if let ServerSlot::Conn(m) = &*slot {
                if let Ok(sc) = m.lock() {
                    let _ = sc.stream.shutdown(Shutdown::Both);
                }
            }
            return 0;
        }
        return ERR_ALREADY_CLOSED;
    }
    let Some(slot) = get_srv_slot(h) else {
        return ERR_RESOLVE;
    };
    let wait_ms = if timeout_ms <= 0 { 5000 } else { timeout_ms };
    let deadline = Instant::now() + Duration::from_millis(wait_ms as u64);
    match (&*slot, op) {
        (ServerSlot::Listener { local_port, .. }, 0) => *local_port as i32,
        (ServerSlot::Listener { listener, cfg, .. }, 1) => loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    if stream.set_nonblocking(true).is_err() {
                        return ERR_IO;
                    }
                    let Ok(conn) = rustls::ServerConnection::new(cfg.clone()) else {
                        return ERR_HANDSHAKE;
                    };
                    let mut sc = ServerConn { conn, stream };
                    while sc.conn.is_handshaking() {
                        if Instant::now() >= deadline {
                            return ERR_TIMEOUT;
                        }
                        if let Err(e) = srv_flush_tls(&mut sc, deadline) {
                            return e;
                        }
                        if sc.conn.wants_read() {
                            match sc.conn.read_tls(&mut sc.stream) {
                                Ok(0) => return ERR_TRUNCATED,
                                Ok(_) => {
                                    if let Err(e) = sc.conn.process_new_packets() {
                                        let _ = srv_flush_tls(&mut sc, deadline);
                                        return classify_tls_error(&e);
                                    }
                                }
                                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                    std::thread::sleep(Duration::from_millis(2));
                                }
                                Err(_) => return ERR_IO,
                            }
                        }
                    }
                    let _ = srv_flush_tls(&mut sc, deadline);
                    return alloc_srv_slot(ServerSlot::Conn(Mutex::new(sc)));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return ERR_TIMEOUT;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(_) => return ERR_IO,
            }
        },
        (ServerSlot::Conn(m), 2) => {
            if buf_ptr.is_null() {
                return ERR_SPEC;
            }
            let out = std::slice::from_raw_parts_mut(buf_ptr, buf_len);
            let Ok(mut sc) = m.lock() else {
                return ERR_IO;
            };
            let ServerConn { conn, stream } = &mut *sc;
            loop {
                match conn.reader().read(out) {
                    Ok(n) if n > 0 => return n as i32,
                    Ok(_) => return 0,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => return ERR_IO,
                }
                if Instant::now() >= deadline {
                    return ERR_TIMEOUT;
                }
                match conn.read_tls(stream) {
                    Ok(0) => {
                        if let Err(e) = conn.process_new_packets() {
                            return classify_tls_error(&e);
                        }
                        return match conn.reader().read(out) {
                            Ok(n) => n as i32,
                            Err(_) => 0,
                        };
                    }
                    Ok(_) => {
                        if let Err(e) = conn.process_new_packets() {
                            return classify_tls_error(&e);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => return ERR_IO,
                }
            }
        }
        (ServerSlot::Conn(m), 3) => {
            if buf_ptr.is_null() {
                return ERR_SPEC;
            }
            let data = std::slice::from_raw_parts(buf_ptr, buf_len);
            let Ok(mut sc) = m.lock() else {
                return ERR_IO;
            };
            if sc.conn.writer().write_all(data).is_err() {
                return ERR_IO;
            }
            if let Err(e) = srv_flush_tls(&mut sc, deadline) {
                return e;
            }
            data.len() as i32
        }
        (ServerSlot::Conn(m), 4) => {
            if buf_ptr.is_null() {
                return ERR_SPEC;
            }
            let Ok(sc) = m.lock() else {
                return ERR_IO;
            };
            let alpn = sc.conn.alpn_protocol().unwrap_or(&[]);
            let n = alpn.len().min(buf_len);
            std::ptr::copy_nonoverlapping(alpn.as_ptr(), buf_ptr, n);
            n as i32
        }
        _ => ERR_SPEC,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ace_tls_connect_ex(
    host_ptr: *const u8,
    host_len: usize,
    port: u16,
    trust_ptr: *const u8,
    trust_len: usize,
    client_pem_ptr: *const u8,
    client_pem_len: usize,
    alpn_ptr: *const u8,
    alpn_len: usize,
    timeout_ms: i32,
) -> i32 {
    if host_ptr.is_null() || trust_ptr.is_null() || port == 0 || timeout_ms <= 0 {
        return ERR_SPEC;
    }
    let Ok(host) = std::str::from_utf8(std::slice::from_raw_parts(host_ptr, host_len)) else {
        return ERR_SPEC;
    };
    let Ok(trust) = std::str::from_utf8(std::slice::from_raw_parts(trust_ptr, trust_len)) else {
        return ERR_SPEC;
    };
    let Ok(roots) = trust_store(trust) else {
        return ERR_TRUST;
    };
    let builder = rustls::ClientConfig::builder().with_root_certificates(roots);
    let mut cfg = if !client_pem_ptr.is_null() && client_pem_len > 0 {
        let Ok(cpem) = std::str::from_utf8(std::slice::from_raw_parts(client_pem_ptr, client_pem_len)) else {
            return ERR_SPEC;
        };
        let Ok(cbytes) = std::fs::read(cpem) else {
            return ERR_TRUST;
        };
        let ccerts: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&cbytes)
            .filter_map(Result::ok)
            .collect();
        let Ok(ckey) = rustls::pki_types::PrivateKeyDer::from_pem_slice(&cbytes) else {
            return ERR_TRUST;
        };
        let Ok(c) = builder.with_client_auth_cert(ccerts, ckey) else {
            return ERR_TRUST;
        };
        c
    } else {
        builder.with_no_client_auth()
    };
    if !alpn_ptr.is_null() && alpn_len > 0 {
        if let Ok(alpn_csv) = std::str::from_utf8(std::slice::from_raw_parts(alpn_ptr, alpn_len)) {
            cfg.alpn_protocols = alpn_csv
                .split(',')
                .filter(|s| !s.is_empty())
                .map(|s| s.as_bytes().to_vec())
                .collect();
        }
    }
    let Ok(server_name) = ServerName::try_from(host.to_string()) else {
        return ERR_SPEC;
    };
    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return ERR_RESOLVE;
    };
    let mut connected = None;
    for addr in addrs {
        if let Ok(s) = TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms as u64)) {
            connected = Some(s);
            break;
        }
    }
    let Some(mut stream) = connected else {
        return ERR_CONNECT;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms as u64)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms as u64)));
    let Ok(mut conn) = rustls::ClientConnection::new(Arc::new(cfg), server_name) else {
        return ERR_HANDSHAKE;
    };
    while conn.is_handshaking() {
        if let Err(e) = conn.complete_io(&mut stream) {
            return classify_io_tls_error(&e);
        }
    }
    let _ = stream.set_nonblocking(true);
    let Ok(mut guard) = slots().lock() else {
        return ERR_IO;
    };
    for (i, item) in guard.iter_mut().enumerate() {
        if item.is_none() {
            *item = Some(Arc::new(TlsHandle {
                cancelled: AtomicBool::new(false),
                session: Mutex::new(TlsSession { conn, stream }),
            }));
            return (i + 1) as i32;
        }
    }
    ERR_SLOTS_FULL
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn tls_server_alpn_and_mtls_roundtrip() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../abi/tests/fixtures/tls1123");
        let srv_pem = dir.join("leaf-ok.server.pem");
        let ca_pem = dir.join("ca-test.cert.pem");
        let untrust_pem = dir.join("ca-untrust.cert.pem");
        let spec = format!("{}||http/1.1,h2", srv_pem.to_string_lossy());
        unsafe {
            let lh = ace_tls_server_open(0, spec.as_ptr(), spec.len());
            assert!(lh > 0, "server_open={lh}");
            let port = ace_tls_server_io(lh, 0, std::ptr::null_mut(), 0, 1000) as u16;
            assert!(port > 0);

            let srv_handle = std::thread::spawn(move || {
                let ch = ace_tls_server_io(lh, 1, std::ptr::null_mut(), 0, 3000);
                assert!(ch > 0, "accept={ch}");
                let mut alpn = [0u8; 32];
                let alen = ace_tls_server_io(ch, 4, alpn.as_mut_ptr(), alpn.len(), 1000);
                assert_eq!(&alpn[..alen as usize], b"http/1.1");
                let mut rbuf = [0u8; 64];
                let rn = ace_tls_server_io(ch, 2, rbuf.as_mut_ptr(), rbuf.len(), 2000);
                assert_eq!(&rbuf[..rn as usize], b"PING_TLS");
                let wn = ace_tls_server_io(ch, 3, b"PONG_TLS".as_ptr() as *mut u8, 8, 2000);
                assert_eq!(wn, 8);
                assert_eq!(ace_tls_server_io(ch, 5, std::ptr::null_mut(), 0, 0), 0);
            });

            let trust = format!("file:{}", ca_pem.to_string_lossy());
            let alpn = "http/1.1";
            let cid = ace_tls_connect_ex(
                b"localhost".as_ptr(),
                9,
                port,
                trust.as_ptr(),
                trust.len(),
                std::ptr::null(),
                0,
                alpn.as_ptr(),
                alpn.len(),
                3000,
            );
            assert!(cid > 0, "tls client connect={cid}");
            assert_eq!(ace_tls_write(cid, b"PING_TLS".as_ptr(), 8, 2000), 8);
            let mut cbuf = [0u8; 64];
            let cn = ace_tls_read(cid, cbuf.as_mut_ptr(), cbuf.len(), 2000);
            assert_eq!(&cbuf[..cn as usize], b"PONG_TLS");
            assert_eq!(ace_tls_close(cid), 0);
            srv_handle.join().unwrap();
            assert_eq!(ace_tls_server_io(lh, 5, std::ptr::null_mut(), 0, 0), 0);

            // mTLS mode: WebPkiClientVerifier rejects client without valid clientAuth cert.
            let mtls_spec = format!(
                "{}|{}|http/1.1",
                srv_pem.to_string_lossy(),
                ca_pem.to_string_lossy()
            );
            let mlh = ace_tls_server_open(0, mtls_spec.as_ptr(), mtls_spec.len());
            assert!(mlh > 0, "mtls server_open={mlh}");
            let mport = ace_tls_server_io(mlh, 0, std::ptr::null_mut(), 0, 1000) as u16;
            let srv_reject = std::thread::spawn(move || {
                let ch = ace_tls_server_io(mlh, 1, std::ptr::null_mut(), 0, 2000);
                assert!(ch < 0, "expected handshake error without client cert, got {ch}");
            });
            let bad = ace_tls_connect_ex(
                b"localhost".as_ptr(),
                9,
                mport,
                trust.as_ptr(),
                trust.len(),
                std::ptr::null(),
                0,
                alpn.as_ptr(),
                alpn.len(),
                2000,
            );
            assert!(bad < 0, "expected client failure on mTLS reject, got {bad}");
            srv_reject.join().unwrap();

            let _ = untrust_pem;
            assert_eq!(ace_tls_server_io(mlh, 5, std::ptr::null_mut(), 0, 0), 0);
        }
    }
}

