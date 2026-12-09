//! PLAN-1040: ACE Linux x64 native ELF startup and direct syscalls.

use ace_native::cache::CoffMeta;
use ace_native::config::{
    MN_ABI, MN_ABI_LINUX, MN_RUNTIME_TAG, MN_RUNTIME_TAG_LINUX, MN_TARGET, MN_TARGET_LINUX,
};
use ace_native::console::{console_authorize, console_compile, console_native_build_elf};
use ace_native::link_driver::{link_elf, ObjectInput};
use ace_native::linux_exec::{run_elf_console_lane, run_linux_argv};
use ace_native::mn_target::MnOsTarget;
use ace_native::platform_io_linux::audit_elf_dependencies;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

fn linux_grants() -> Vec<String> {
    vec![
        "console.stdout".into(),
        "console.stderr".into(),
        "platform.io.stdout".into(),
        "platform.io.stderr".into(),
        "platform.io.write".into(),
        "platform.mem".into(),
        "platform.probe".into(),
    ]
}

fn temp_workdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mn-elf1040-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    dir
}

/// ELF-01: one ordinary Auto source → real ELF → native Linux run.
/// Hand-set UTF-8 (incl. CJK/emoji) + NUL bytes on stdout/stderr and a
/// non-zero exit; the oracle is the actual captured bytes/exit, never a
/// script echo. Also audits the linked ELF dependency closure (no
/// PT_INTERP, no PT_DYNAMIC, no undefined symbols) — ELF-04's positive
/// leg rides the same product.
#[test]
fn elf01_linux_elf_real_run_bytes_and_exit() {
    let src = r#"
fn main() int {
    print("你好 wörld\n")
    print("a\0b\n")
    eprint("err!\n")
    return 42
}
"#;
    let mir = console_compile(src, "d_main").expect("compile");
    console_authorize(&mir, &["console.stdout".into(), "console.stderr".into()])
        .expect("authorize console-only");
    let dir = temp_workdir("elf01");
    let linked = console_native_build_elf(&mir, "d_main", &dir).expect("elf build");

    // Static dependency audit (ELF-04 positive leg).
    let elf_bytes = std::fs::read(&linked.exe_path).expect("read elf");
    let report = audit_elf_dependencies(&elf_bytes).expect("elf audit");
    assert!(
        report.elf64_x86_64_exec,
        "not an ELF64 x86-64 ET_EXEC image"
    );
    assert!(report.interpreter.is_none());
    assert!(!report.has_dynamic);
    assert!(report.undefined_symbols.is_empty());

    let run = run_elf_console_lane(&linked.exe_path).expect("Linux run");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        run.exit_code,
        Some(42),
        "exit: {:?} out {:?} err {:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, "你好 wörld\n\na\0b\n\n".as_bytes());
    assert_eq!(run.stderr, b"err!\n\n");
}

/// The retired distribution check is replaced by fail-closed local argv admission.
#[test]
fn elf00_linux_argv_admission() {
    let dir = temp_workdir("elf00");
    let missing = dir.join("missing");
    let probe = dir.join("not-executable");
    std::fs::write(&probe, b"x").unwrap();
    for path in [
        Path::new("relative-elf"),
        missing.as_path(),
        probe.as_path(),
    ] {
        let failure = run_elf_console_lane(path).unwrap_err();
        assert!(
            matches!(failure, ace_native::MnError::Infra(_)),
            "{failure:?}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// ELF-02: the raw-syscall marshalling witness — the FOURTH argument and
/// friends. `openat(AT_FDCWD, path, flags, mode)` creates a file whose
/// ON-DISK MODE is the 4th argument (0640 decimal 416), the write probe
/// round-trips content through the created fd, and the negative controls
/// classify real kernel errnos (ENOENT=-2, EBADF=-9) — never generic
/// ERR_* codes. The host verifies the file's actual mode and bytes with
/// the distro's own `stat`/`cat`, not the guest's claim.
#[test]
fn elf02_syscall_fourth_arg_openat_mode_and_errno_classification() {
    let dir = temp_workdir("elf02");
    let file = dir.join("probe.txt");
    let linux_path = file.to_str().unwrap();
    let missing = dir.join("missing").join("x.txt");
    let missing_path = missing.to_str().unwrap();
    // O_WRONLY|O_CREAT|O_TRUNC = 577, mode 0640 = 416, O_RDONLY-missing-open = 1.
    let src = format!(
        r#"
fn main() int {{
    let fd = probe_openat(-100, "{linux_path}", 577, 416)
    if fd <= 2 {{ return -1 }}
    let w = probe_write_fd(fd, "hello")
    if w != 5 {{ return -2 }}
    let c = probe_close(fd)
    if c != 0 {{ return -3 }}
    let missing = probe_openat(-100, "{missing_path}", 1, 0)
    if missing != -2 {{ return -4 }}
    let badw = probe_write_fd(999, "x")
    if badw != -9 {{ return -5 }}
    let badc = probe_close(999)
    if badc != -9 {{ return -6 }}
    let bad_dir = probe_openat(3, "{linux_path}", 1, 0)
    if bad_dir != -7 {{ return -7 }}
    let bad_flags = probe_openat(-100, "{linux_path}", 0, 416)
    if bad_flags != -7 {{ return -8 }}
    let bad_mode = probe_openat(-100, "{linux_path}", 577, -1)
    if bad_mode != -7 {{ return -9 }}
    return 60
}}
"#
    );
    let mir = console_compile(&src, "d_main").expect("compile");
    console_authorize(&mir, &linux_grants()).expect("authorize");
    let run = ace_native::console::console_native_run_elf(&mir, "d_main", &dir).expect("elf run");
    assert_eq!(
        run.exit_code,
        Some(60),
        "exit {:?} out {:?} err {:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert_file(&file, b"hello");
    std::fs::remove_dir_all(dir).unwrap();
}

/// V-MEM AC leg: the anonymous private RW region source (mmap/munmap via
/// the raw 6-arg syscall) through the same owned-region contract as the
/// Windows lane — page size from the auxv slot, mapped-length rounding,
/// borrow/release rejections, real free-then-realloc, overflow and
/// budget rejections pre-OS.
#[test]
fn vmem_ac_linux_anonymous_region_lifecycle() {
    let src = r#"
fn main() int {
    let ps = mem_page_size()
    let ag = mem_alloc_granularity()
    if ps != 4096 { return -1 }
    if ag != ps { return -1 }

    let m = mem_alloc(5000)
    if m <= 0 { return -2 }
    if mem_logical_len(m) != 5000 { return -3 }
    let mapped = mem_mapped_len(m)
    if mapped != 8192 { return -4 }

    if mem_write_u8(m, 0, 65) != 0 { return -5 }
    if mem_write_u8(m, 4999, 90) != 0 { return -6 }
    if mem_read_u8(m, 0) != 65 { return -7 }
    if mem_read_u8(m, 4999) != 90 { return -8 }
    if mem_write_u8(m, 5000, 1) != -4 { return -9 }
    if mem_read_u8(m, 5000) != -4 { return -10 }

    if mem_alloc(0) != -4 { return -11 }
    if mem_alloc(-5) != -4 { return -12 }

    let out = io_stdout()
    if mem_free(out) != -3 { return -13 }
    if mem_read_u8(out, 0) != -3 { return -14 }

    if mem_borrow(m) != 1 { return -15 }
    if mem_free(m) != -5 { return -16 }
    if mem_unborrow(m) != 0 { return -17 }
    if mem_unborrow(m) != -4 { return -18 }

    if mem_free(m) != 0 { return -19 }
    if mem_free(m) != -6 { return -20 }
    if mem_read_u8(m, 0) != -6 { return -21 }

    let m2 = mem_alloc(4096)
    if m2 <= 0 { return -22 }
    if mem_free(m2) != 0 { return -23 }
    return 100
}
"#;
    let mir = console_compile(src, "d_main").expect("compile");
    console_authorize(&mir, &linux_grants()).expect("authorize");
    let dir = temp_workdir("vmem-ac");
    let run = ace_native::console::console_native_run_elf(&mir, "d_main", &dir).expect("run");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        run.exit_code,
        Some(100),
        "exit {:?} err {:?}",
        run.exit_code,
        String::from_utf8_lossy(&run.stderr)
    );
}

/// ELF-03: cross-target cache identity + restore admission. The same
/// source builds a Windows PE (which still runs on Windows — the
/// regression neighbor) and a Linux ELF; the A09-ELF cache round-trips
/// its units, a COFF payload offered to the ELF slot is rejected on
/// structure (and the ELF meta never addresses the COFF layer), and a
/// tampered axis (wrong fp) is a controlled admission rejection.
#[test]
fn elf03_cross_target_cache_identity_and_restore_admission() {
    let src = include_str!("elf03_twin.at");
    let mir = console_compile(src, "d_main").expect("compile");
    console_authorize(&mir, &linux_grants()).expect("authorize");

    // Linux twin exercises the same program natively.
    let dir_l = temp_workdir("elf03-linux");
    let elf = console_native_build_elf(&mir, "d_main", &dir_l).expect("elf build");
    let elf_bytes = std::fs::read(&elf.exe_path).unwrap();
    let run = run_elf_console_lane(&elf.exe_path).expect("run ELF twin");
    assert_eq!(run.exit_code, Some(7));
    assert_eq!(run.stdout, b"twin\n");
    assert!(run.stderr.is_empty());
    assert!(
        audit_elf_dependencies(&elf_bytes)
            .unwrap()
            .elf64_x86_64_exec
    );
    std::fs::remove_dir_all(&dir_l).unwrap();

    // ---- A09-ELF cache round-trip + cross-format rejection -----------
    let store_dir = temp_workdir("elf03-store");
    let store = ace_artifacts::store::ManagedStore::open(&store_dir).expect("open store");
    let units = ace_av::cache::split_units(&mir).unwrap();
    assert!(!units.is_empty());
    let unit = &units[0];
    let elf_object = ace_native::emit::emit_console_unit_elf(unit).expect("emit elf unit");
    // A stable per-unit axis string (the console lane has no A17 source
    // memo; identity here binds the object bytes' length as the probe fp).
    let fp = format!("elf03-probe-{}", elf_object.bytes.len());
    let elf_meta = CoffMeta::for_unit_elf(unit, fp.clone()).expect("elf meta");
    // The ELF meta is the LINUX identity, never the Windows constants.
    assert_eq!(elf_meta.target, MN_TARGET_LINUX);
    assert_eq!(elf_meta.abi, MN_ABI_LINUX);
    assert_ne!(elf_meta.target, MN_TARGET);
    assert_eq!(elf_meta.runtime, MN_RUNTIME_TAG_LINUX);
    assert_ne!(elf_meta.runtime, MN_RUNTIME_TAG);
    ace_native::cache::put_unit_elf(&store, Some("elf03"), &elf_meta, &elf_object.bytes)
        .expect("put elf unit");
    let restored = ace_native::cache::get_unit_elf(&store, &elf_meta)
        .expect("get elf unit")
        .expect("hit");
    assert_eq!(restored, elf_object.bytes);

    // The Windows meta (A09 COFF layer) misses cleanly for the same
    // unit+fp — different key space, never a cross-target hit.
    let coff_meta = CoffMeta::for_unit(unit, fp.clone()).expect("coff meta");
    assert_eq!(coff_meta.target, MN_TARGET);
    assert_eq!(coff_meta.abi, MN_ABI);
    assert!(ace_native::cache::get_unit_coff(&store, &coff_meta)
        .expect("coff lookup")
        .is_none());

    // A COFF payload stored under the ELF key (pollution control) is a
    // controlled structural admission rejection — never restored. The
    // store's own key-conflict guard refuses overwriting the genuine
    // artifact, so the polluted payload goes into a FRESH store.
    let coff_object = ace_native::emit::emit_console_unit_coff(unit).expect("emit coff unit");
    assert!(coff_object.bytes.starts_with(&[0x64, 0x86]));
    assert!(!coff_object.bytes.starts_with(b"\x7fELF"));
    let pollute_dir = temp_workdir("elf03-pollute");
    let pstore =
        ace_artifacts::store::ManagedStore::open(&pollute_dir).expect("open pollute store");
    let polluted = CoffMeta { ..elf_meta.clone() };
    ace_native::cache::put_unit_elf(
        &pstore,
        Some("elf03-pollute"),
        &polluted,
        &coff_object.bytes,
    )
    .expect("store polluted payload");
    let err = ace_native::cache::get_unit_elf(&pstore, &polluted).unwrap_err();
    assert!(
        matches!(err, ace_native::MnError::Admit("elf", _)),
        "{err:?}"
    );

    // A lookup under a DIFFERENT identity axis (tampered fp) is a clean
    // miss — the axis is part of the key, so it can never address the
    // stored artifact.
    let mut wrong = elf_meta.clone();
    wrong.fp = format!("{fp}x");
    assert!(ace_native::cache::get_unit_elf(&store, &wrong)
        .expect("axis lookup")
        .is_none());

    // A payload whose HEADER lies about an axis (poisoned runtime tag)
    // under the correct key is a controlled admission rejection.
    let axis_dir = temp_workdir("elf03-axis");
    let astore = ace_artifacts::store::ManagedStore::open(&axis_dir).expect("open axis store");
    let mut lying = elf_meta.clone();
    lying.runtime = MN_RUNTIME_TAG.to_string(); // the WINDOWS runtime tag
    let sha = ace_native::cache::content_hash(&elf_object.bytes);
    let lying_header = format!(
        "mn-elf 1
schema {}
producer {}
owner {}|{}
unit {}
symbol {}
fp {}
abi {}
target {}
flags {}
backend {}
runtime {}
mir-schema {}
mir-semantics {}
sha256 {}
len {}
pages 1

",
        ace_native::config::ELF_UNIT_SCHEMA,
        "plan818/mir-native",
        elf_meta.owner.schema,
        elf_meta.owner.module,
        elf_meta.unit,
        elf_meta.symbol,
        elf_meta.fp,
        elf_meta.abi,
        elf_meta.target,
        elf_meta.flags,
        elf_meta.backend,
        lying.runtime,
        elf_meta.mir_schema,
        elf_meta.mir_semantics,
        sha,
        elf_object.bytes.len(),
    );
    let mut poisoned = lying_header.into_bytes();
    poisoned.extend_from_slice(&elf_object.bytes);
    use ace_artifacts::codec::ChunkKind;
    use ace_artifacts::store::PutRequest;
    astore
        .put_artifact(PutRequest {
            layer: ace_native::config::ELF_UNIT_LAYER.id,
            key: ace_native::cache::elf_unit_key(&elf_meta),
            kind: ChunkKind::LayoutData,
            payload: poisoned,
            edges: vec![],
            project: Some("elf03-axis".into()),
        })
        .expect("store poisoned-header payload");
    let err = ace_native::cache::get_unit_elf(&astore, &elf_meta).unwrap_err();
    assert!(
        matches!(err, ace_native::MnError::Admit("runtime", _)),
        "{err:?}"
    );
    let _ = std::fs::remove_dir_all(&axis_dir);
    let _ = std::fs::remove_dir_all(&pollute_dir);
    let _ = std::fs::remove_dir_all(&store_dir);
}

/// ELF-04 negative control: an object referencing an unresolved external
/// symbol (a CRT `memcpy`) must FAIL the link — the dependency audit's
/// partner witness that undefined externals cannot slip through.
#[test]
fn elf04_undefined_external_symbol_link_red_control() {
    use cranelift_codegen::ir::{types, AbiParam, InstBuilder, Signature};
    use cranelift_codegen::isa::CallConv;
    use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
    use cranelift_module::{default_libcall_names, Linkage, Module as _};
    use cranelift_object::{ObjectBuilder, ObjectModule};

    let isa = ace_native::emit::make_isa_for(MnOsTarget::LinuxGnu).expect("linux isa");
    let builder = ObjectBuilder::new(isa, "elf04-red", default_libcall_names()).unwrap();
    let mut om = ObjectModule::new(builder);
    let memcpy_sig = Signature {
        call_conv: CallConv::SystemV,
        params: vec![AbiParam::new(types::I64); 3],
        returns: vec![AbiParam::new(types::I64)],
    };
    let mid = om
        .declare_function("memcpy", Linkage::Import, &memcpy_sig)
        .unwrap();
    let f_sig = Signature {
        call_conv: CallConv::SystemV,
        params: vec![],
        returns: vec![AbiParam::new(types::I32)],
    };
    let fid = om
        .declare_function("red_main", Linkage::Export, &f_sig)
        .unwrap();
    let mut ctx = om.make_context();
    ctx.func.signature = f_sig;
    {
        let mut fbc = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        let mref = om.declare_func_in_func(mid, fb.func);
        let a = fb.ins().iconst(types::I64, 1);
        let b = fb.ins().iconst(types::I64, 2);
        let c = fb.ins().iconst(types::I64, 3);
        let call = fb.ins().call(mref, &[a, b, c]);
        let r = fb.inst_results(call)[0];
        let v = fb.ins().ireduce(types::I32, r);
        fb.ins().return_(&[v]);
        fb.finalize();
    }
    om.define_function(fid, &mut ctx).unwrap();
    let red_object = om.finish().emit().unwrap();

    let support = ace_native::linux_support::emit_linux_support_object().unwrap();
    let shim = ace_native::console::emit_console_shim_elf().unwrap();
    let objects = vec![
        ObjectInput {
            name: "mn-linux-support".into(),
            bytes: support,
        },
        ObjectInput {
            name: "mn-console-shim-elf".into(),
            bytes: shim,
        },
        ObjectInput {
            name: "elf04-red".into(),
            bytes: red_object,
        },
    ];
    let dir = temp_workdir("elf04");
    let err = link_elf(
        &objects,
        &ace_native::console::emit_console_wrapper_elf("red_main", true).unwrap(),
        "_start",
        &dir,
        "elf04-red-control",
    )
    .unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);
    let text = err.message();
    assert!(
        text.contains("memcpy") || text.contains("undefined"),
        "link failure must name the undefined external: {text}"
    );
}

/// ELF-05 + V-MEM AV legs: the same Auto sources execute in the prepared
/// Linux AV runner, with real syscalls, console bytes, cancellation and caps.
#[test]
fn elf05_av_linux_same_sources_cancel_and_caps() {
    let runner = super::av_runner();

    // ---- (a) same-source console + platform run ------------------------
    let src = r#"
fn main() int {
    let out = io_stdout()
    let _w = io_write_some(out, "av-linux 你好\n")
    let m = mem_alloc(5000)
    if m <= 0 { return -1 }
    if mem_mapped_len(m) != 8192 { return -2 }
    if mem_write_u8(m, 0, 77) != 0 { return -3 }
    let v = mem_read_u8(m, 0)
    if mem_free(m) != 0 { return -4 }
    print("done\n")
    return 33 + v - 77
}
"#;
    let summary = run_av_on_linux(&runner, src, "d_main", &linux_grants(), 10_000);
    assert_eq!(summary["outcome"], "success", "{summary:?}");
    assert_eq!(summary["entry_value"], 33, "{summary:?}");
    assert_eq!(summary["platform_live_mapped_at_exit"], 0, "{summary:?}");
    assert_eq!(summary["platform_leaked_cleaned"], 0, "{summary:?}");
    let out = summary["__stdout__"].as_str().unwrap();
    assert_eq!(out, "av-linux 你好\ndone\n\n");

    // ---- (b) probe seam on the AV Linux backend (same raw contract) ---
    let dir = temp_workdir("elf05-probe");
    let file = dir.join("probe.txt");
    let linux_path = file.to_str().unwrap();
    let missing = dir.join("missing").join("y.txt");
    let missing_path = missing.to_str().unwrap();
    let src = format!(
        r#"
fn main() int {{
    let fd = probe_openat(-100, "{linux_path}", 577, 416)
    if fd <= 2 {{ return -1 }}
    if probe_write_fd(fd, "AV") != 2 {{ return -2 }}
    if probe_close(fd) != 0 {{ return -3 }}
    if probe_openat(-100, "{missing_path}", 1, 0) != -2 {{ return -4 }}
    if probe_openat(-100, "{missing_path}", 0, 416) != -7 {{ return -5 }}
    if probe_openat(-100, "{missing_path}", 577, -1) != -7 {{ return -6 }}
    return 5
}}
"#
    );
    let summary = run_av_on_linux(&runner, &src, "d_main", &linux_grants(), 10_000);
    assert_eq!(summary["outcome"], "success", "{summary:?}");
    assert_eq!(summary["entry_value"], 5, "{summary:?}");
    assert_file(&file, b"AV");
    std::fs::remove_dir_all(dir).unwrap();

    // ---- (c) cancellation: platform ops in a loop observe the flag ----
    let src = r#"
fn main() int {
    var i = 0
    for i < 100000000 {
        let m = mem_alloc(64)
        let _f = mem_free(m)
        i = i + 1
    }
    return i
}
"#;
    let summary = run_av_on_linux(&runner, src, "d_main", &linux_grants(), 400);
    assert!(
        summary["outcome"] == "cancelled" || summary["outcome"] == "resource",
        "long loop must be bounded: {summary:?}"
    );

    // ---- (d) output cap: the frozen 1 MiB console run budget ----------
    // 300 lines x ~3.5KB = ~1.05MB > 1MiB cumulative cap (fast: few
    // dispatches, big payloads, per-call far below 64KiB).
    let long_line = "0123456789abcdef".repeat(220); // 3520 bytes
    let src = format!(
        "fn main() int {{\n    var i = 0\n    for i < 300 {{\n        print(\"{long_line}\")\n        i = i + 1\n    }}\n    return 0\n}}\n"
    );
    let summary = run_av_on_linux(&runner, &src, "d_main", &["console.stdout".into()], 60_000);
    assert_ne!(
        summary["outcome"], "success",
        "1MiB+ output must be bounded: {summary:?}"
    );
    assert!(summary["console_run_bytes"].as_u64().unwrap() <= 1_048_576);
}

/// A real ELf exceeds its deadline. Both its parent and child identities
/// disappear, while a separate neighboring process remains alive.
#[test]
fn elf06_linux_deadline_targeted_cleanup() {
    // Syscall-bound long run: one raw close(999)=EBADF syscall per
    // iteration (probe ops have no slot budget), guaranteed to outlive
    // the 1.5s deadline.
    let src = "fn main() int {
    var i = 0
    for i < 100000000 {
        let _c = probe_close(999)
        i = i + 1
    }
    return i
}
";
    let mir = console_compile(src, "d_main").expect("compile");
    console_authorize(&mir, &linux_grants()).expect("authorize");
    let dir = temp_workdir("elf06");
    let linked = console_native_build_elf(&mir, "d_main", &dir).expect("build");
    let pid_file = dir.join("owned.pids");
    let mut neighbor = std::process::Command::new("/bin/sh")
        .args(["-c", "while :; do :; done"])
        .spawn()
        .expect("independent process");
    let started = std::time::Instant::now();
    let result = run_linux_argv(
        Path::new("/bin/sh"),
        &[
            std::ffi::OsStr::new("-c"),
            std::ffi::OsStr::new(
                r#""$1" & child=$!; printf '%s %s\n' "$$" "$child" > "$2"; wait "$child""#,
            ),
            std::ffi::OsStr::new("ace-linux-deadline"),
            linked.exe_path.as_os_str(),
            pid_file.as_os_str(),
        ],
        std::time::Duration::from_millis(1500),
        ace_core::link::CaptureCaps {
            stdout_max: 1024,
            stderr_max: 1024,
        },
    );
    let neighbor_alive = neighbor.try_wait().unwrap().is_none();
    if neighbor_alive {
        neighbor.kill().unwrap();
    }
    let _ = neighbor.wait();
    assert!(neighbor_alive, "deadline reached an independent process");
    let err = result.unwrap_err();
    assert!(
        matches!(&err, ace_native::MnError::Infra(message)
        if message.contains("exec deadline exceeded") && message.contains("cleanup completed=true")),
        "{err:?}"
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(20));

    let pids = std::fs::read_to_string(&pid_file).unwrap();
    let pids: Vec<u32> = pids
        .split_whitespace()
        .map(|pid| pid.parse().unwrap())
        .collect();
    assert_eq!(pids.len(), 2, "both parent and child were observed");
    for pid in pids {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
        match stat {
            Ok(stat) => {
                let state = stat.rsplit_once(") ").unwrap().1.as_bytes()[0];
                assert_eq!(state, b'Z', "owned process still running: {stat}");
            }
            Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::NotFound),
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn assert_file(path: &Path, expected: &[u8]) {
    let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640, "created mode must carry the fourth argument");
    assert_eq!(std::fs::read(path).unwrap(), expected);
}

/// Run one source through the native Linux AV runner and return the
/// summary JSON with the captured stdout embedded under `__stdout__`.
fn run_av_on_linux(
    runner: &Path,
    src: &str,
    entry: &str,
    grants: &[String],
    budget_ms: u64,
) -> serde_json::Value {
    let program = ace_av::console_host::compile(src, entry).expect("compile");
    let dir = temp_workdir("elf05");
    let wire_path = dir.join("wire.abc");
    let summary_path = dir.join("summary.json");
    std::fs::write(&wire_path, program.wire()).unwrap();
    std::fs::write(&summary_path, b"").unwrap();

    let argv: Vec<std::ffi::OsString> = vec![
        wire_path.into_os_string(),
        program.reference.owner.clone().into(),
        entry.into(),
        grants.join(",").into(),
        summary_path.clone().into_os_string(),
        budget_ms.to_string().into(),
    ];
    let run = run_linux_argv(
        runner,
        &argv,
        std::time::Duration::from_secs(60),
        ace_core::link::CaptureCaps {
            stdout_max: 4 << 20,
            stderr_max: 1 << 20,
        },
    )
    .expect("runner exec");
    let summary_text = std::fs::read_to_string(&summary_path).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    let mut value: serde_json::Value = serde_json::from_str(&summary_text).unwrap_or_else(|e| {
        panic!(
            "summary not JSON ({e}): {summary_text}; runner exit {:?}; stderr: {}",
            run.exit_code,
            String::from_utf8_lossy(&run.stderr)
        )
    });
    // The runner itself must succeed infra-wise (exit 0); guest failures
    // travel in the summary, never as the runner's exit code.
    assert_eq!(
        run.exit_code,
        Some(0),
        "runner infra failed: {}{}",
        summary_text,
        String::from_utf8_lossy(&run.stderr)
    );
    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "__stdout__".into(),
            String::from_utf8_lossy(&run.stdout).into(),
        );
        obj.insert(
            "__stderr__".into(),
            String::from_utf8_lossy(&run.stderr).into(),
        );
    }
    value
}
