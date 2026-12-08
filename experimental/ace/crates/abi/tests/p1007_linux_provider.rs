//! PLAN-1007 T-C04: Linux/glibc `dlopen(RTLD_NOW | RTLD_LOCAL)` provider loading,
//! ELF64 inspection, provider-thread `AceEventHostCtx` + zero-copy `ForeignView`,
//! negative controls, and prebuilt runtime closure smoke test (for hosts without
//! `rustc` such as Aunix NixOS VM).
#![cfg(all(target_os = "linux", not(target_env = "musl")))]

use ace_abi::rust_provider::{
    build_f0, build_source, describe_rust_provider, inspect_rust_elf_cdylib,
    open_session_from_build, F0Session, RawLibrary,
};
use ace_av::foreign_source::{compile_foreign_program, execute_foreign_program, ForeignProgram};
use ace_av_core::av::{execute_console_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Scope(PathBuf);
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh_scope(tag: &str) -> Scope {
    let dir = std::env::temp_dir().join(format!(
        "p1007-linux-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp scope");
    Scope(dir)
}

const EVENT_VIEW_PROVIDER: &str = r#"//! auto-ffi provider p1007_linux_ev/1 target=x86_64-unknown-linux-gnu profile=f0-text.v1
//!
//! PLAN-1007 T-C04: real Linux glibc `.so` provider with OS worker thread,
//! `AceEventHostCtx`, and zero-copy `ForeignView` completion.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);

fn buffers() -> &'static Mutex<BTreeMap<u64, Vec<u8>>> {
    static MAP: OnceLock<Mutex<BTreeMap<u64, Vec<u8>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn alloc_buf(mut bytes: Vec<u8>) -> (u64, *const u8, u64) {
    let owner = NEXT_OWNER.fetch_add(1, Ordering::Relaxed);
    let len = bytes.len() as u64;
    let ptr = bytes.as_mut_ptr() as *const u8;
    buffers().lock().expect("lock").insert(owner, bytes);
    (owner, ptr, len)
}

unsafe extern "C" fn release_buf(owner: u64) {
    RELEASE_COUNT.fetch_add(1, Ordering::SeqCst);
    buffers().lock().expect("lock").remove(&owner);
}

// auto-ffi fn linux_fetch_view symbol=p1007.linux.fetch_view.v1 form=complete_event ret=view
pub fn linux_fetch_view(ctx: i64, port: u64, seed: i32) -> i32 {
    std::thread::spawn(move || {
        let mut data = vec![0u8; 65536];
        data[0] = (seed & 0xff) as u8;
        data[1234] = ((seed + 5) & 0xff) as u8;
        data[65535] = ((seed ^ 0x55) & 0xff) as u8;
        let (owner, ptr, len) = alloc_buf(data);
        let _ = ace_port_complete_view(ctx, port, ptr, len, owner, 1, release_buf);
    });
    0
}

// auto-ffi fn linux_release_count symbol=p1007.linux.release_count.v1 form=complete_event
pub fn linux_release_count(ctx: i64, port: u64, _tag: i32) -> i32 {
    let n = RELEASE_COUNT.load(Ordering::SeqCst) as i32;
    let _ = ace_port_complete_i32(ctx, port, n);
    0
}
"#;

fn run_event_view_with_session(session: &mut F0Session) -> String {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ace_core::source::platform_io::CAP_VIEW.to_string(),
        ace_core::source::platform_io::CAP_STDOUT.to_string(),
    ];
    let source = r#"
fn main() {
    let f = linux_fetch_view(41)
    let v = f.wait
    print(view_len(v))
    print(view_at(v, 0))
    print(view_at(v, 1234))
    print(view_at(v, 65535))
    view_close(v)
    print(linux_release_count(0).wait)
}
"#;
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        source,
        "p1007_linux_ev.at",
        &caps,
        &session.admitted,
    )
    .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_closures(
        &compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("lower");
    ace_av_core::mir_verify::verify_mir(&mir).expect("verify_mir");
    let flat = ace_av_core::abc::encode_abc(&mir)
        .expect("encode")
        .to_flat();
    let decoded = ace_av_core::abc::decode_abc(&flat).expect("decode");
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &mir.owner,
        session.session.table_shared(),
    )
    .expect("verify_abc_foreign");

    let grants: Vec<String> = loaded
        .module()
        .host_imports
        .iter()
        .map(|h| h.capability.clone())
        .chain(caps)
        .collect();
    let mut console = ace_av::console_host::ConsoleCapture::default();
    let cancel = Arc::new(CancelFlag::new(false));
    let (outcome, _) = execute_console_foreign(
        &loaded,
        &ExecLimits::default(),
        &cancel,
        &grants,
        &mut console,
        session.session.table(),
    )
    .expect("execute_console_foreign");
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "unexpected outcome: {outcome:?}"
    );
    assert_eq!(session.session.table_shared().run_bytes(), 0);
    String::from_utf8_lossy(&console.stdout).to_string()
}

#[test]
fn linux_f0_provider_build_inspect_dlopen_and_run_av() {
    let scope = fresh_scope("f0");
    let build = build_f0(&scope.0).expect("build F0 on Linux");
    assert!(
        build
            .cdylib
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.ends_with(".so")),
        "expected .so artifact, got {}",
        build.cdylib.display()
    );
    let bytes = std::fs::read(&build.cdylib).expect("read .so");
    let info = inspect_rust_elf_cdylib(&bytes).expect("inspect ELF64 cdylib");
    for f in &build.manifest.functions {
        assert!(
            info.exports.contains(&f.export),
            "missing ELF export `{}` in {:?}",
            f.export,
            info.exports
        );
    }
    assert!(
        info.needed.iter().any(|n| n.starts_with("libc.so")),
        "expected libc DT_NEEDED in {:?}",
        info.needed
    );

    let mut session = open_session_from_build(&build, 1).expect("dlopen + admit F0");
    let src = "use.rs f0_text\nfn main() int { return text_byte_len(\"A中😀\\0\") }\n";
    let caps = vec![
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let program = compile_foreign_program(src, "f0_linux.at", "d_main", &caps, &session.admitted)
        .expect("compile foreign program");
    let mut console = ace_av::console_host::ConsoleCapture::default();
    let (outcome, _) = execute_foreign_program(
        &ForeignProgram {
            owner: program.owner,
            abc: program.abc,
        },
        &caps,
        &CancelFlag::new(false),
        &mut console,
        session.session.table(),
    )
    .expect("execute_foreign_program");
    assert!(
        matches!(
            outcome,
            ExecOutcome::Success {
                value: ace_av_core::contract::Value::I32(9),
                ..
            }
        ),
        "{outcome:?}"
    );
}

#[test]
fn linux_provider_thread_event_and_foreign_view() {
    let scope = fresh_scope("ev");
    let build = build_source(&scope.0, EVENT_VIEW_PROVIDER).expect("build Linux event-view .so");
    let bytes = std::fs::read(&build.cdylib).expect("read .so");
    let info = inspect_rust_elf_cdylib(&bytes).expect("ELF64 inspect");
    assert!(info
        .exports
        .contains(&"p1007_linux_fetch_view_v1".to_string()));

    let mut session = open_session_from_build(&build, 1).expect("open Linux event-view session");
    let stdout = run_event_view_with_session(&mut session);
    assert_eq!(stdout, "65536\n41\n46\n124\n1\n");
}

#[test]
fn linux_provider_negative_controls() {
    let scope = fresh_scope("neg");

    // 1. Wrong-arch ELF64 (EM_AARCH64 = 183) rejected by inspector and by dlopen.
    let mut aarch64 = [0u8; 64];
    aarch64[0..4].copy_from_slice(b"\x7fELF");
    aarch64[4] = 2; // ELFCLASS64
    aarch64[5] = 1; // ELFDATA2LSB
    aarch64[6] = 1; // EV_CURRENT
    aarch64[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
    aarch64[18..20].copy_from_slice(&183u16.to_le_bytes()); // EM_AARCH64
    aarch64[20..24].copy_from_slice(&1u32.to_le_bytes());
    aarch64[52..54].copy_from_slice(&64u16.to_le_bytes());
    let aarch64_path = scope.0.join("libwrong_arch.so");
    std::fs::write(&aarch64_path, &aarch64).expect("write wrong arch");
    assert!(inspect_rust_elf_cdylib(&aarch64).is_err());
    let err = RawLibrary::load(&aarch64_path)
        .err()
        .expect("dlopen rejects aarch64 ELF");
    assert!(err.contains("dlopen failed"), "{err}");

    // 2. Corrupt non-ELF bytes rejected before/by dlopen.
    let corrupt_path = scope.0.join("libcorrupt.so");
    std::fs::write(&corrupt_path, b"not-an-elf-shared-object").expect("write corrupt");
    assert!(inspect_rust_elf_cdylib(b"not-an-elf-shared-object").is_err());
    let err = RawLibrary::load(&corrupt_path)
        .err()
        .expect("dlopen rejects corrupt");
    assert!(err.contains("dlopen failed"), "{err}");

    // 3. Bare relative library name (no directory separator) refused before dlopen.
    let err = RawLibrary::load(Path::new("libc.so.6"))
        .err()
        .expect("bare soname refused");
    assert!(err.contains("directory separator"), "{err}");

    // 4. Missing file refused cleanly.
    let err = RawLibrary::load(&scope.0.join("libmissing_p1007.so"))
        .err()
        .expect("missing file refused");
    assert!(err.contains("not found"), "{err}");

    // 5. Missing export symbol and generation-0 mismatch fail closed.
    let build = describe_rust_provider(
        EVENT_VIEW_PROVIDER,
        "neg".into(),
        scope.0.join("libmissing.so"),
        scope.0.join("libmissing.a"),
    )
    .expect("describe");
    let err = open_session_from_build(&build, 0)
        .err()
        .expect("generation 0 must fail");
    assert!(!err.is_empty());
    let libc_ok = RawLibrary::load(Path::new("/lib/x86_64-linux-gnu/libc.so.6"))
        .or_else(|_| RawLibrary::load(Path::new("/lib64/ld-linux-x86-64.so.2")));
    if let Ok(lib) = libc_ok {
        assert!(lib.symbol("no_such_symbol_p1007_t_c04").is_none());
    }
}

#[test]
fn linux_prebuilt_closure_runtime_smoke() {
    let scope = fresh_scope("prebuilt");
    let so_path = if let Some(prebuilt) = std::env::var_os("P1007_PREBUILT_SO") {
        PathBuf::from(prebuilt)
    } else {
        let built = build_source(&scope.0, EVENT_VIEW_PROVIDER).expect("build prebuilt .so");
        if let Some(dest) = std::env::var_os("P1007_WRITE_PREBUILT_SO") {
            let dest = PathBuf::from(dest);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).expect("create prebuilt dest dir");
            }
            std::fs::copy(&built.cdylib, &dest).expect("copy prebuilt .so");
        }
        built.cdylib
    };

    let bytes = std::fs::read(&so_path).expect("read prebuilt .so");
    let info = inspect_rust_elf_cdylib(&bytes).expect("inspect prebuilt ELF64 .so");
    assert!(info
        .exports
        .contains(&"p1007_linux_fetch_view_v1".to_string()));
    assert!(info
        .exports
        .contains(&"p1007_linux_release_count_v1".to_string()));

    let build = describe_rust_provider(
        EVENT_VIEW_PROVIDER,
        "prebuilt-closure".to_string(),
        so_path.clone(),
        so_path,
    )
    .expect("describe prebuilt");
    let mut session = open_session_from_build(&build, 1).expect("open prebuilt Linux session");
    let stdout = run_event_view_with_session(&mut session);
    assert_eq!(stdout, "65536\n41\n46\n124\n1\n");
}
