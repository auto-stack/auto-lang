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
