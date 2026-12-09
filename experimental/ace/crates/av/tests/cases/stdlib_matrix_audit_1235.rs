//! PLAN-1235 T-04:
//! - V-01: Bare-metal zero-OS & PE size gate (`<= 512 KiB`) across 3 pure-Auto
//!   consumer profiles (`memstorage+collections+algo`, `digest+crypto`,
//!   `cancel+reactor+taskgroup`) + `audit_ordinary_pe_imports` zero extra DLLs.
//! - V-02: L4 Scene Assembly Profiles isolation (`bare-metal`, `cli-tool`,
//!   `net-service`, `ffi-host`) via `assemble_stdlib_aggregates_inputs` /
//!   `assemble_stdlib_sys_inputs`.
//! - V-03: Completeness gate verifying every registered module in `stdlib.rs`
//!   appears in both `ace-six-backend-matrix.md` and
//!   `ace-stdlib-api-reference.md`, plus `gen_ace_stdlib_api_docs.py --check`.

use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    stdlib_assembled_files, stdlib_dl_files, stdlib_http_files, stdlib_netpoll_files,
    stdlib_netx_files, stdlib_signal_files, stdlib_sqlite_files, stdlib_sys_files,
    stdlib_sysx_files, stdlib_thread_files, AssemblyBackend, PackageAssemblyContext,
    ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs,
};
use std::path::PathBuf;
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../..")
        .canonicalize()
        .expect("repo root")
}

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/stdlib_matrix_audit_1235/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn compile_and_measure_bare_metal_pe(
    tag: &str,
    src: &str,
    keep_ids: &[&str],
    expected_code: i32,
) -> usize {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    for m in &inputs {
        if m.package == "std" {
            assert!(
                !matches!(
                    m.id.as_str(),
                    "file" | "fs" | "path" | "env" | "process" | "time" | "io" | "storage" | "http"
                        | "httpwire" | "httpfile" | "httpclient" | "httpserver" | "tty" | "signal"
                        | "netpoll" | "sysplat_thread" | "sysplat_atomic" | "atomic" | "thread"
                        | "sysplat_win" | "sysplat_lnx" | "sysplat_mac" | "syscommon"
                ),
                "{tag} bare-metal pulled sys.{}",
                m.id
            );
        }
    }
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    let prod = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "compile {tag}: {} {} @{:?}",
            ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
        )
    });
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&prod.compiled.checked, "main", &store, tag, 1235)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let pe_len = pe_bytes.len();
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run bare-metal pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(out.status.code(), Some(expected_code), "{tag} exit code");
    assert!(
        pe_len <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE size {pe_len} exceeded {MAX_BARE_METAL_PE_BYTES} bytes"
    );
    eprintln!("[stdlib_matrix_audit_1235] {tag}: PE_BYTES={pe_len} (<= {MAX_BARE_METAL_PE_BYTES}) PASS");
    pe_len
}

#[test]
fn stdlib_matrix_audit_1235_v01_bare_metal_zero_os_and_size_gate() {
    let t0 = Instant::now();
    let s1 = compile_and_measure_bare_metal_pe(
        "bm_collections_algo",
        r#"
use std.collections.ring_new
use std.collections.ring_push_back
use std.collections.ring_len
use std.algo.sort_i32_stable
fn main() int {
    let rb = ring_new(8, false, 8)
    let _p1 = ring_push_back(rb, 30)
    let _p2 = ring_push_back(rb, 10)
    let xs = List<int>.new()
    xs.push(30); xs.push(10)
    let _s = sort_i32_stable(xs)
    if (ring_len(rb) == 2 && xs.get(0) == 10 && xs.get(1) == 30) { return 1235 }
    return 1
}
"#,
        &["memstorage", "collections", "algo"],
        1235,
    );
    let s2 = compile_and_measure_bare_metal_pe(
        "bm_digest_crypto",
        r#"
use std.digest.crc32_hex
use std.crypto.ct_eq_bytes
fn main() int {
    let h = crc32_hex("123456789")
    let a = List<int>.new()
    a.push(1); a.push(2)
    let b = List<int>.new()
    b.push(1); b.push(2)
    if (h == "cbf43926" && ct_eq_bytes(a, b)) { return 1235 }
    return 1
}
"#,
        &["bytes", "digest", "crypto"],
        1235,
    );
    let s3 = compile_and_measure_bare_metal_pe(
        "bm_reactor_taskgroup",
        r#"
use std.cancel.DEADLINE_NONE
use std.cancel.scope_tree_new
use std.cancel.scope_root
use std.reactor.reactor_new
use std.reactor.reactor_active_sources
use std.taskgroup.tg_new
use std.taskgroup.tg_is_settled
fn main() int {
    let r = reactor_new()
    let t = scope_tree_new()
    let root = scope_root(t, DEADLINE_NONE(), DEADLINE_NONE())
    let tg = tg_new(t, root, true)
    if (reactor_active_sources(r) == 0 && tg_is_settled(tg)) { return 1235 }
    return 1
}
"#,
        &["cancel", "reactor", "taskgroup"],
        1235,
    );
    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "[stdlib_matrix_audit_1235] V-01 PASS sizes=[{s1}, {s2}, {s3}] elapsed={elapsed:.3}s"
    );
    assert!(elapsed <= 10.0, "V-01 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn stdlib_matrix_audit_1235_v02_scene_assembly_profiles_gate() {
    let t0 = Instant::now();
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);

    // 1. bare-metal: zero sys.*
    let bm = assemble_stdlib_aggregates_inputs(
        &[(
            "main.at".to_string(),
            "use std.algo.sort_i32_stable\nfn main() int { return 0 }\n".to_string(),
        )],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    assert!(
        bm.iter().all(|m| m.package != "std" || m.id != "sysplat_win"),
        "bare-metal must not pull sysplat_win"
    );

    // 2. cli-tool: sys.fs/process + std.cli/log, zero http/signal/netpoll
    let cli = assemble_stdlib_sys_inputs(
        &[(
            "main.at".to_string(),
            "use std.cli.cli_new\nuse std.fs.exists\nfn main() int { return 0 }\n".to_string(),
        )],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    for opt in [
        "http",
        "httpwire",
        "httpclient",
        "signal",
        "netpoll",
        "sysplat_thread",
        "sysplat_atomic",
        "atomic",
        "thread",
    ] {
        assert!(
            cli.iter().all(|m| m.id != opt),
            "cli-tool must not pull opt-in {opt}"
        );
    }

    // 3. ffi-host: std.ffi_frame, zero http/netpoll
    let ffi = assemble_stdlib_aggregates_inputs(
        &[(
            "main.at".to_string(),
            "use std.ffi_frame.ffi_err_ok\nfn main() int { return ffi_err_ok() }\n".to_string(),
        )],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    assert!(ffi.iter().any(|m| m.id == "ffi_frame"));
    assert!(ffi.iter().all(|m| m.id != "httpclient" && m.id != "netpoll"));

    // 4. net-service: std.httpclient + std.netpoll pulls httpclient & netpoll, not signal
    let net = assemble_stdlib_sys_inputs(
        &[(
            "main.at".to_string(),
            "use std.httpclient.http_get\nuse std.netpoll.POLL_READ\nfn main() int { return POLL_READ() }\n".to_string(),
        )],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    assert!(net.iter().any(|m| m.id == "httpclient"));
    assert!(net.iter().any(|m| m.id == "netpoll"));
    assert!(net.iter().all(|m| m.id != "signal"));
    assert!(net.iter().all(|m| m.id != "udp" && m.id != "ipc" && m.id != "dns"));
    assert!(net.iter().all(|m| m.id != "fsx" && m.id != "info" && m.id != "dl"));

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!("[stdlib_matrix_audit_1235] V-02 L4 profiles PASS elapsed={elapsed:.3}s");
    assert!(elapsed <= 10.0, "V-02 exceeded 10s: {elapsed:.3}s");
}

#[test]
fn stdlib_matrix_audit_1235_v03_matrix_and_api_reference_completeness_gate() {
    let t0 = Instant::now();
    let root = repo_root();
    let matrix_path = root.join("docs/specs/stdlib/design/ace-six-backend-matrix.md");
    let api_ref_path = root.join("docs/specs/stdlib/reference/ace-stdlib-api-reference.md");
    let matrix = std::fs::read_to_string(&matrix_path).expect("read ace-six-backend-matrix.md");
    let api_ref =
        std::fs::read_to_string(&api_ref_path).expect("read ace-stdlib-api-reference.md");

    let mut all_ids: Vec<String> = Vec::new();
    for (name, _) in stdlib_assembled_files()
        .into_iter()
        .chain(stdlib_sys_files())
        .chain(stdlib_http_files())
        .chain(stdlib_signal_files())
        .chain(stdlib_netpoll_files())
        .chain(stdlib_thread_files())
        .chain(stdlib_netx_files())
        .chain(stdlib_sysx_files())
        .chain(stdlib_dl_files())
        .chain(stdlib_sqlite_files())
    {
        all_ids.push(name.trim_end_matches(".at").to_string());
    }
    for id in &all_ids {
        assert!(
            matrix.contains(&format!("`{id}`")) || matrix.contains(&format!("`std.{id}`")),
            "ace-six-backend-matrix.md missing module `{id}`"
        );
        assert!(
            api_ref.contains(&format!("`std.{id}`")),
            "ace-stdlib-api-reference.md missing module `std.{id}`"
        );
    }

    // PLAN-1247 T-05 + PLAN-1256 T-05: Section 1 must include A2PY, A2C, A2TS columns
    // and every stdlib_assembled_files() module must have "supported" for all three.
    assert!(
        matrix.contains("| 模块 | 层级 | AV/native | AV/C | AV/Rust | AC/Win32 | AC/Linux | A2R | A2PY | A2C | A2TS | 说明 |"),
        "ace-six-backend-matrix.md Section 1 missing A2PY/A2C/A2TS column header"
    );
    for (name, _) in stdlib_assembled_files() {
        let id = name.trim_end_matches(".at");
        let needle = format!("| `std.{id}` |");
        let line = matrix
            .lines()
            .find(|l| l.starts_with(&needle))
            .unwrap_or_else(|| panic!("missing Section 1 row for `std.{id}`"));
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        // Leading/trailing '|' produce empty outer elements:
        // ["", 模块, 层级, AV/native, AV/C, AV/Rust, AC/Win32, AC/Linux, A2R, A2PY, A2C, A2TS, 说明, ""]
        assert!(
            cols.len() >= 14 && cols[9] == "supported" && cols[10] == "supported" && cols[11] == "supported",
            "Section 1 row for `std.{id}` missing A2PY/A2C/A2TS=supported: {line}"
        );
    }

    // PLAN-1255 T-05: Section 2 L1 matrix must include A2PY column and every non-Linux-only
    // L1 module must have A2PY == "supported".
    assert!(
        matrix.contains("| 模块 | 装配集合 | AV/native | AV/C | AV/Rust | AC/Win32 | AC/Linux | A2R | A2PY | 能力门 |"),
        "ace-six-backend-matrix.md Section 2 missing A2PY column header"
    );
    for (name, _) in stdlib_sys_files()
        .into_iter()
        .chain(stdlib_http_files())
        .chain(stdlib_signal_files())
        .chain(stdlib_netpoll_files())
        .chain(stdlib_thread_files())
        .chain(stdlib_netx_files())
        .chain(stdlib_sysx_files())
        .chain(stdlib_dl_files())
        .chain(stdlib_sqlite_files())
    {
        let id = name.trim_end_matches(".at");
        let needle = format!("| `std.{id}` |");
        let line = matrix
            .lines()
            .find(|l| l.starts_with(&needle))
            .unwrap_or_else(|| panic!("missing Section 2 row for `std.{id}`"));
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        let expected = if matches!(
            id,
            "sysplat_lnx" | "sysplat_lnx_proc" | "sysplat_mac" | "sysplat_mac_proc"
        ) {
            "—"
        } else {
            "supported"
        };
        assert!(
            cols.len() >= 12 && cols[9] == expected,
            "Section 2 row for `std.{id}` expected A2PY={expected}: {line}"
        );
    }

    let script = root.join("scripts/gen_ace_stdlib_api_docs.py");
    let out = std::process::Command::new("python")
        .arg(&script)
        .arg("--check")
        .current_dir(&root)
        .output()
        .expect("run gen_ace_stdlib_api_docs.py --check");
    assert!(
        out.status.success(),
        "gen_ace_stdlib_api_docs.py --check failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "[stdlib_matrix_audit_1235] V-03 completeness PASS modules={} elapsed={elapsed:.3}s",
        all_ids.len()
    );
    assert!(elapsed <= 10.0, "V-03 exceeded 10s: {elapsed:.3}s");
}
