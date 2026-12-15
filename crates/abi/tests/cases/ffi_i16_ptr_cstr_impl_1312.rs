//! PLAN-1312: `i16`/`u16` FFI, Struct `RawPtr`/`CStr` Fields, and Unmodified Rust `impl` Methods.
//!
//! - V-01 (`AV`/`AC`/`A2R`/`A2C` 4-Backend Parity + Capability Gate):
//!   `Packet1312 { int16_t seq; uint16_t port; const char* tag; void* user_ctx; }`,
//!   non-empty & `NULL` `const char*` -> `str`, `void*` -> `u64` round-trip, negative `i16`
//!   sign extension, `u16 > 32767`, `const int16_t*` slice (`List<int>`), `uint16_t*` mut slice
//!   (`List<u32>`), `Packet1312*` mut out-overwrite (`RecPtr Mut`), plus `UNSAFE_RAW_PTR_CAP`
//!   missing-capability rejection when calling a function taking/returning `Packet1312`.
//! - V-02 (`AV/Rust` + `AC` Win64 PE via `rust_auto_import` + `impl` Methods):
//!   Unmodified Rust crate with `impl Accum` (`new`, `try_new`, `add(&mut self, i16)->i16`,
//!   `read(&self)->i32`, `into_total(self)->i32`) and `#[repr(C)] struct Vec2 { pub x: i16, pub y: u16, pub label: *const c_char }`
//!   with `impl Vec2` (`make`, `sum_xy`, `shift`), verified on both `AV` and `AC` Win64 PE.
#![cfg(windows)]

use ace_abi::rust_provider::{
    build_c_auto_dll, c_authority, open_c_provider_auto, open_rust_crate_auto,
    open_session_from_build, sdk_include_dirs, CAutoProvider, F0Session, RawLibrary,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::foreign_exec::{
    is_dynamic_admissible, resource_sig_hash, DynamicCallable, ForeignCallable, ForeignStub,
    ForeignStubTable,
};
use ace_foreign_contract::manual::{AdmittedForeign, SOURCE_CAP};
use ace_foreign_contract::resource::{RESOURCE_CAP, UNSAFE_RAW_PTR_CAP};
use auto_bindgen::c_auto_import::CAutoImportConfig;
use auto_bindgen::rust_auto_import::RustAutoImportConfig;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Scope(PathBuf);
impl std::ops::Deref for Scope {
    type Target = Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scope(tag: &str) -> Scope {
    let root = std::env::temp_dir().join(format!(
        "p1312-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

fn load_c_auto_table(
    auto: &CAutoProvider,
    admitted: &AdmittedForeign,
    dll: &Path,
) -> (RawLibrary, ForeignStubTable) {
    let lib = RawLibrary::load(dll).expect("load auto C DLL");
    let mut table = ForeignStubTable::new(1);
    for decl in admitted.source_declarations_ref() {
        let sym = decl.function.symbol.as_str();
        let ptr = lib
            .symbol(sym)
            .unwrap_or_else(|| panic!("missing auto C DLL export {sym}"));
        let res = decl.resource().expect("resource signature");
        assert!(
            is_dynamic_admissible(res),
            "auto C symbol {sym} not dynamic-admissible: {res:?}"
        );
        table
            .insert(ForeignStub {
                provider: auto.provider.manifest.provider.clone(),
                symbol: sym.to_string(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: resource_sig_hash(res),
                }),
                frame: false,
            })
            .expect("insert auto C stub");
    }
    (lib, table)
}

fn run_foreign_av(
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    table: &mut ForeignStubTable,
) -> ExecOutcome {
    let program = ace_av::foreign_source::compile_foreign_program(
        source, "main.at", "d_main", caps, admitted,
    )
    .expect("compile_foreign_program");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded =
        ace_av_core::abc_verify::verify_abc_foreign(decoded, &program.owner, table).expect("admits");
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits {
            wall: std::time::Duration::from_secs(10),
            ..Default::default()
        },
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .expect("execute_foreign")
    .0
}

fn run_avrs(source: &str, caps: &[String], session: &mut F0Session) -> ExecOutcome {
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        caps,
        &session.admitted,
    )
    .expect("avrs app compiles");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &program.owner,
        session.session.table(),
    )
    .expect("avrs admits");
    session
        .session
        .execute(
            &loaded,
            &ace_av_core::av::ExecLimits {
                wall: std::time::Duration::from_secs(10),
                ..Default::default()
            },
            &ace_av_core::av::CancelFlag::new(false),
        )
        .expect("avrs runs")
        .0
}

fn run_ac_pe(
    root: &Path,
    tag: &str,
    source: &str,
    caps: &[String],
    admitted: &AdmittedForeign,
    extra_objs: &[(&str, &Path)],
    extra_libs: &[&Path],
    stage_dlls: &[&Path],
    include_fail_stub: bool,
) -> i32 {
    let mut query = ace_source_query::SourceQuerySession::new(tag, tag);
    let (_prod, units) =
        ace_native::foreign_lower::compile_source_units(source, tag, caps, admitted, &mut query)
            .expect("compile_source_units AC");
    let mut objects = Vec::new();
    let mut entry = None;
    for unit in &units {
        let object = ace_native::emit::emit_foreign_unit_coff(unit, admitted)
            .expect("emit_foreign_unit_coff");
        if unit.funcs.first().is_some_and(|f| f.name == "d_main") {
            entry = Some(object.symbol.clone());
        }
        objects.push(object);
    }
    let entry_symbol = entry.expect("d_main entry unit");
    let wrapper = ace_native::emit::emit_wrapper_coff(&entry_symbol).expect("wrapper");
    let rt_prep =
        ace_native::collections_runtime::prepare(None).expect("collections_runtime::prepare");

    let mut inputs: Vec<ace_native::link_driver::ObjectInput> = objects
        .iter()
        .enumerate()
        .map(|(i, o)| ace_native::link_driver::ObjectInput {
            name: format!("caller-{i}"),
            bytes: o.bytes.clone(),
        })
        .collect();
    for (name, p) in extra_objs {
        inputs.push(ace_native::link_driver::ObjectInput {
            name: (*name).to_string(),
            bytes: std::fs::read(p).unwrap(),
        });
    }
    if include_fail_stub {
        let rt_dir = root.join(format!("rt_{tag}"));
        std::fs::create_dir_all(&rt_dir).unwrap();
        std::fs::write(
            rt_dir.join("runtime.c"),
            "__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\n\
             void ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
        )
        .unwrap();
        let rt_obj = rt_dir.join("runtime.obj");
        ace_abi::ctool::compile_c(&rt_dir.join("runtime.c"), &rt_dir, &rt_obj).unwrap();
        inputs.push(ace_native::link_driver::ObjectInput {
            name: "runtime".into(),
            bytes: std::fs::read(&rt_obj).unwrap(),
        });
    }
    let mut libs = vec![rt_prep.library];
    for p in extra_libs {
        libs.push((*p).to_path_buf());
    }
    let run_dir = root.join(format!("run_{tag}"));
    std::fs::create_dir_all(&run_dir).unwrap();
    for dll in stage_dlls {
        let fname = dll.file_name().expect("dll filename");
        std::fs::copy(dll, run_dir.join(fname)).expect("stage dll in run_dir");
    }
    let run = ace_native::link_driver::link_and_run(
        &inputs,
        &wrapper,
        "ac_start",
        &run_dir,
        &libs,
        "plan1312 ac execution",
    )
    .expect("link_and_run");
    run.exit_code.expect("AC PE exit code")
}

fn parse_a2x_stdout_value(stdout: &str) -> i32 {
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("value:") {
            return rest.trim().parse::<i32>().expect("integer value:");
        }
    }
    panic!("missing value: line in stdout: {stdout}");
}

fn find_cl_command() -> Command {
    if let Ok(p) = std::env::var("CC") {
        return Command::new(p);
    }
    let vswhere = r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe";
    if let Ok(out) = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-property", "installationPath"])
        .output()
    {
        if out.status.success() {
            let root = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let tools = Path::new(&root).join("VC").join("Tools").join("MSVC");
            if let Ok(entries) = std::fs::read_dir(&tools) {
                let mut vers: Vec<_> = entries.filter_map(|e| e.ok()).collect();
                vers.sort_by_key(|e| e.file_name());
                if let Some(latest) = vers.pop() {
                    let cl = latest
                        .path()
                        .join("bin")
                        .join("Hostx64")
                        .join("x64")
                        .join("cl.exe");
                    if cl.is_file() {
                        let inc_msvc = latest.path().join("include");
                        let lib_msvc = latest.path().join("lib").join("x64");
                        let mut cmd = Command::new(&cl);
                        let mut inc_dirs = vec![inc_msvc.to_string_lossy().into_owned()];
                        let mut lib_dirs = vec![lib_msvc.to_string_lossy().into_owned()];
                        let kits_inc = Path::new(r"C:\Program Files (x86)\Windows Kits\10\Include");
                        if let Ok(kentries) = std::fs::read_dir(kits_inc) {
                            let mut kvers: Vec<_> = kentries.filter_map(|e| e.ok()).collect();
                            kvers.sort_by_key(|e| e.file_name());
                            if let Some(kl) = kvers.pop() {
                                inc_dirs.push(kl.path().join("ucrt").to_string_lossy().into_owned());
                                inc_dirs.push(kl.path().join("um").to_string_lossy().into_owned());
                                inc_dirs.push(kl.path().join("shared").to_string_lossy().into_owned());
                            }
                        }
                        if let Ok(existing) = std::env::var("INCLUDE") {
                            inc_dirs.push(existing);
                        }
                        let kits_lib = Path::new(r"C:\Program Files (x86)\Windows Kits\10\Lib");
                        if let Ok(kentries) = std::fs::read_dir(kits_lib) {
                            let mut kvers: Vec<_> = kentries.filter_map(|e| e.ok()).collect();
                            kvers.sort_by_key(|e| e.file_name());
                            if let Some(kl) = kvers.pop() {
                                lib_dirs.push(kl.path().join("um").join("x64").to_string_lossy().into_owned());
                                lib_dirs.push(kl.path().join("ucrt").join("x64").to_string_lossy().into_owned());
                            }
                        }
                        if let Ok(existing) = std::env::var("LIB") {
                            lib_dirs.push(existing);
                        }
                        cmd.env("INCLUDE", inc_dirs.join(";"));
                        cmd.env("LIB", lib_dirs.join(";"));
                        return cmd;
                    }
                }
            }
        }
    }
    Command::new("cl.exe")
}

// =========================================================================
// V-01: C `i16`/`u16` + Struct `RawPtr`/`CStr` + 4-Backend Parity (`AV`/`AC`/`A2R`/`A2C`)
// =========================================================================

#[test]
fn v01_c_i16_u16_ptr_cstr_four_backend_parity() {
    let root = scope("v01");
    let h_path = root.join("p1312_c.h");
    let c_path = root.join("p1312_c.c");
    std::fs::write(
        &h_path,
        r#"#include <stdint.h>
typedef uint64_t size_t;

typedef struct {
    int16_t seq;
    uint16_t port;
    const char* label;
    void* user_ctx;
} Packet1312;

int32_t c1312_eval_packet(Packet1312 pkt);
Packet1312 c1312_make_packet(int16_t seq, uint16_t port, int32_t null_label);
void c1312_bump_packet(Packet1312* pkt, int16_t dseq, uint16_t dport);
int32_t c1312_sum_i16_slice(const int16_t* xs, size_t len);
int32_t c1312_bump_u16_slice(uint16_t* ys, size_t len, uint16_t delta);
"#,
    )
    .unwrap();
    std::fs::write(
        &c_path,
        r#"#include "p1312_c.h"

static const char* g_label_rx = "rx";
static const char* g_label_mut = "muttag";
static uint32_t g_ctx_magic = 777u;

int32_t c1312_eval_packet(Packet1312 pkt) {
    int32_t label_score = 0;
    if (pkt.label != 0) {
        size_t n = 0;
        while (pkt.label[n] != '\0') ++n;
        label_score = (int32_t)n;
        if (n > 0) label_score += (int32_t)(unsigned char)pkt.label[0];
    }
    int32_t ctx_v = pkt.user_ctx ? (int32_t)(*(const uint32_t*)pkt.user_ctx) : 0;
    return (int32_t)pkt.seq + (int32_t)pkt.port + label_score + ctx_v;
}

Packet1312 c1312_make_packet(int16_t seq, uint16_t port, int32_t null_label) {
    Packet1312 p;
    p.seq = seq;
    p.port = port;
    p.label = null_label ? 0 : g_label_rx;
    p.user_ctx = (void*)&g_ctx_magic;
    return p;
}

void c1312_bump_packet(Packet1312* pkt, int16_t dseq, uint16_t dport) {
    if (!pkt) return;
    pkt->seq = (int16_t)(pkt->seq + dseq);
    pkt->port = (uint16_t)(pkt->port + dport);
    pkt->label = g_label_mut;
}

int32_t c1312_sum_i16_slice(const int16_t* xs, size_t len) {
    int32_t sum = 0;
    for (size_t i = 0; i < len; ++i) {
        sum += (int32_t)xs[i];
    }
    return sum;
}

int32_t c1312_bump_u16_slice(uint16_t* ys, size_t len, uint16_t delta) {
    int32_t sum = 0;
    for (size_t i = 0; i < len; ++i) {
        ys[i] = (uint16_t)(ys[i] + delta);
        sum += (int32_t)ys[i];
    }
    return sum;
}
"#,
    )
    .unwrap();

    let cfg = CAutoImportConfig {
        allow_unsafe: true,
        ..CAutoImportConfig::new("p1312_c")
    };
    let sdk = sdk_include_dirs();
    let auto = open_c_provider_auto(&root, &h_path, &[c_path.clone()], &sdk, &cfg)
        .expect("open_c_provider_auto");
    for expected in [
        "c1312_eval_packet",
        "c1312_make_packet",
        "c1312_bump_packet",
        "c1312_sum_i16_slice",
        "c1312_bump_u16_slice",
    ] {
        assert!(
            auto.report.imported.iter().any(|s| s.source_name == expected),
            "missing C auto symbol `{expected}`: {:?}",
            auto.report
        );
    }

    let authority = c_authority(&auto.provider, 1);
    let admitted = auto
        .provider
        .manifest
        .clone()
        .admit(&authority)
        .expect("admit p1312_c");
    let dll = build_c_auto_dll(&auto, &root, &sdk_include_dirs()).expect("build C auto DLL");
    let mut c_objs: Vec<(String, &Path)> = vec![("provider".to_string(), auto.provider.object.as_path())];
    for (idx, extra) in auto.extra_objects.iter().enumerate() {
        c_objs.push((format!("extra-{idx}"), extra.as_path()));
    }
    let c_obj_refs: Vec<(&str, &Path)> = c_objs.iter().map(|(n, p)| (n.as_str(), *p)).collect();

    let shared_source = r#"use.c p1312_c
type Packet1312 { seq int; port u32; label str; user_ctx u64 }

fn main() int {
    let p_null = c1312_make_packet(-5, 40000.to(u32), 1)
    if p_null.label != "" || p_null.seq != -5 || p_null.port != 40000.to(u32) { return -1 }

    let p_ok = c1312_make_packet(-3, 50000.to(u32), 0)
    if p_ok.label != "rx" || p_ok.label.len() != 2 || p_ok.user_ctx == 0.to(u64) { return -2 }

    var p_mut = Packet1312(p_ok.seq, p_ok.port, "caller", p_ok.user_ctx)
    c1312_bump_packet(p_mut.mut, 10, 5.to(u32))
    if p_mut.seq != 7 || p_mut.port != 50005.to(u32) || p_mut.label != "muttag" { return -3 }

    // eval: -5 + 35000 + (2 + 'h'(104)) + 777 = 35878
    let ev = c1312_eval_packet(Packet1312(-5, 35000.to(u32), "hi", p_ok.user_ctx))
    if ev != 35878 { return -4 }

    var xs = List<int>.new()
    xs.push(-10)
    xs.push(25)
    xs.push(-3)
    let s1 = c1312_sum_i16_slice(xs)
    if s1 != 12 { return -5 }

    var ys = List<u32>.new()
    ys.push(30000.to(u32))
    ys.push(10000.to(u32))
    let s2 = c1312_bump_u16_slice(ys.mut, 5000.to(u32))
    if s2 != 50000 || ys.get(0) != 35000.to(u32) || ys.get(1) != 15000.to(u32) { return -6 }

    return 1312
}
"#;
    const EXPECTED: i32 = 1312;

    // Missing UNSAFE_RAW_PTR_CAP must reject functions taking/returning Packet1312 (recursive RawPtr).
    let no_ptr_caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];
    let rejected_src = r#"use.c p1312_c
type Packet1312 { seq int; port u32; label str; user_ctx u64 }
fn main() int {
    let p = c1312_make_packet(1, 2.to(u32), 1)
    return p.seq
}
"#;
    assert!(
        ace_av::foreign_source::compile_foreign_program(
            rejected_src,
            "main.at",
            "d_main",
            &no_ptr_caps,
            &admitted,
        )
        .is_err(),
        "Packet1312 contains RawPtr field and must require UNSAFE_RAW_PTR_CAP"
    );

    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
        UNSAFE_RAW_PTR_CAP.to_string(),
    ];

    // 1) AV
    let (_lib, mut table) = load_c_auto_table(&auto, &admitted, &dll);
    let av_out = run_foreign_av(shared_source, &caps, &admitted, &mut table);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(EXPECTED), .. }),
        "AV expected {EXPECTED}, got {av_out:?}"
    );

    // 2) AC Cranelift Win64 PE
    let ac_exit = run_ac_pe(
        &root,
        "p1312_c_ac",
        shared_source,
        &caps,
        &admitted,
        &c_obj_refs,
        &[],
        &[],
        true,
    );
    assert_eq!(ac_exit, EXPECTED, "AC PE expected {EXPECTED}, got {ac_exit}");

    // Compile HIR product -> SemanticView for A2R & A2C
    let mut query = ace_source_query::SourceQuerySession::new("p1312c", "p1312c");
    query.set_foreign(Some(admitted.clone()));
    let product = ace_source_query::compile_auto_foreign_product(
        shared_source,
        "main.at",
        &caps,
        "p1312c",
        "p1312c",
        &mut query,
    )
    .expect("compile_auto_foreign_product for A2R/A2C");
    let view = ace_a2x_core::SemanticView::from_checked(&product.compiled.checked)
        .expect("SemanticView for A2R/A2C");

    // 3) A2R (`ace-a2x-rust` -> `rustc --edition 2021`)
    let a2r_dir = root.join("a2r");
    std::fs::create_dir_all(&a2r_dir).unwrap();
    let rust_prog = ace_a2x_rust::lower_language_program(&view, "main").expect("lower A2R");
    let cfg = ace_a2x_rust::canonical_execution_config("p1312c", 0, None, false, false);
    let a2r_fs = ace_a2x_rust::assemble_language_file_set(
        &view,
        &rust_prog,
        &product.compiled.input_hash,
        "sha",
        &cfg,
        "main",
    );
    for (name, text) in &a2r_fs.files {
        std::fs::write(a2r_dir.join(name), text).unwrap();
    }
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let a2r_exe = a2r_dir.join("p1312_a2r.exe");
    let mut a2r_cmd = Command::new(&rustc);
    a2r_cmd.args(["--edition", "2021"]);
    for (_, obj) in &c_obj_refs {
        a2r_cmd.args(["-C", &format!("link-arg={}", obj.display())]);
    }
    a2r_cmd
        .arg("-o")
        .arg(&a2r_exe)
        .arg(a2r_dir.join("main.rs"))
        .current_dir(&a2r_dir);
    let a2r_compile = ace_core::link::run_contained_output(&mut a2r_cmd)
        .expect("spawn rustc for A2R");
    assert!(
        a2r_compile.status.success(),
        "A2R rustc failed: {}",
        String::from_utf8_lossy(&a2r_compile.stderr)
    );
    let a2r_run = Command::new(&a2r_exe)
        .current_dir(&a2r_dir)
        .output()
        .expect("run A2R exe");
    assert!(a2r_run.status.success(), "A2R exe failed");
    let a2r_val = parse_a2x_stdout_value(&String::from_utf8_lossy(&a2r_run.stdout));
    assert_eq!(a2r_val, EXPECTED, "A2R expected {EXPECTED}, got {a2r_val}");

    // 4) A2C (`ace-a2x-c` ForeignTargetProvider Family::Collections -> `cl.exe`)
    use ace_a2x_core::target::{Family, FilesetRequest, FragmentText, TargetProvider};
    let a2c_dir = root.join("a2c");
    std::fs::create_dir_all(&a2c_dir).unwrap();
    let fprovider = ace_a2x_c::foreign::ForeignTargetProvider::new(admitted.clone());
    let fns: Vec<_> = view.functions().iter().collect();
    let texts = fprovider
        .produce_fragments(&view, &fns, Family::Collections)
        .expect("A2C produce_fragments");
    let fps: Vec<String> = fns
        .iter()
        .map(|f| ace_a2x_core::prepare::semantic_fingerprint(&view, f).unwrap())
        .collect();
    let frags: Vec<FragmentText<'_>> = fns
        .iter()
        .zip(&texts)
        .zip(&fps)
        .map(|((f, text), sem_fp)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp,
            text,
        })
        .collect();
    let rt_src = fprovider
        .runtime_source(&view, Family::Collections)
        .expect("A2C runtime_source");
    let a2c_fs = fprovider
        .assemble_fileset(FilesetRequest {
            entry: "main",
            input_hash: &product.compiled.input_hash,
            family: Family::Collections,
            fragments: &frags,
            view: Some(&view),
            runtime: &rt_src,
            prelude_seed: None,
            origins: None,
            source_sha256: None,
        })
        .expect("A2C assemble_fileset");
    for (name, text) in &a2c_fs.files {
        std::fs::write(a2c_dir.join(name), text).unwrap();
    }
    let main_c = r#"#include <stdio.h>
#include <stdint.h>
#include "a2x_c_runtime.h"
extern a2x_result fn_main(void);
int main(void) {
    a2x_result r = fn_main();
    if (r.trap != A2X_TRAP_NONE) return 71;
    printf("value:%d\n", r.value);
    return 0;
}
"#;
    std::fs::write(a2c_dir.join("main.c"), main_c).unwrap();

    let a2c_exe = a2c_dir.join("p1312_a2c.exe");
    let mut cl_args: Vec<String> = vec![
        "/nologo".to_string(),
        format!("/I{}", a2c_dir.display()),
        format!("/Fe:{}", a2c_exe.display()),
        format!("/Fo:{}/", a2c_dir.display()),
        a2c_dir.join("main.c").to_string_lossy().into_owned(),
        a2c_dir.join("generated.c").to_string_lossy().into_owned(),
        a2c_dir.join("foreign_runtime.c").to_string_lossy().into_owned(),
    ];
    for (_, obj) in &c_obj_refs {
        cl_args.push(obj.to_string_lossy().into_owned());
    }
    let mut linker = find_cl_command();
    linker
        .args(&cl_args)
        .current_dir(&a2c_dir);
    let cl_out = ace_core::link::run_contained_output(&mut linker)
        .expect("compile/link A2C exe via cl.exe");
    assert!(
        cl_out.status.success(),
        "A2C cl compile/link failed: {}\n{}",
        String::from_utf8_lossy(&cl_out.stdout),
        String::from_utf8_lossy(&cl_out.stderr)
    );
    let a2c_run = Command::new(&a2c_exe)
        .current_dir(&a2c_dir)
        .output()
        .expect("run A2C exe");
    assert!(a2c_run.status.success(), "A2C exe failed");
    let a2c_val = parse_a2x_stdout_value(&String::from_utf8_lossy(&a2c_run.stdout));
    assert_eq!(a2c_val, EXPECTED, "A2C expected {EXPECTED}, got {a2c_val}");
}

// =========================================================================
// V-02: Unmodified Rust `impl` Methods (`AV` & `AC` Win64 PE)
// =========================================================================

const RUST_IMPL_TOML: &str = r#"[package]
name = "impl_pkg_1312"
version = "0.1.0"
edition = "2021"
"#;

const RUST_IMPL_LIB_RS: &str = r#"use std::sync::atomic::{AtomicI32, Ordering};

static LIVE_ACCUMS: AtomicI32 = AtomicI32::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vec2 {
    pub x: i16,
    pub y: u16,
}

impl Vec2 {
    pub fn make(x: i16, y: u16) -> Self {
        Self { x, y }
    }
    pub fn norm(&self) -> i32 {
        (self.x as i32) + (self.y as i32)
    }
    pub fn shift(&mut self, dx: i16) {
        self.x += dx;
    }
}

pub struct Accum {
    total: i32,
}

impl Accum {
    pub fn new(init: i16) -> Self {
        LIVE_ACCUMS.fetch_add(1, Ordering::SeqCst);
        Self { total: init as i32 }
    }
    pub fn try_new(init: i16) -> Result<Self, i32> {
        if init < 0 {
            Err(-99)
        } else {
            LIVE_ACCUMS.fetch_add(1, Ordering::SeqCst);
            Ok(Self { total: init as i32 })
        }
    }
    pub fn add(&mut self, delta: i16) -> i16 {
        self.total += delta as i32;
        self.total as i16
    }
    pub fn read(&self) -> i32 {
        self.total
    }
    pub fn into_total(self) -> i32 {
        self.total
    }
}

impl Drop for Accum {
    fn drop(&mut self) {
        LIVE_ACCUMS.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn accum_live() -> i32 {
    LIVE_ACCUMS.load(Ordering::SeqCst)
}

pub fn accum_reset() {
    LIVE_ACCUMS.store(0, Ordering::SeqCst);
}
"#;

#[test]
fn v02_rust_auto_import_impl_methods_av_and_ac() {
    let root = scope("v02");
    let crate_dir = root.join("impl_pkg");
    std::fs::create_dir_all(crate_dir.join("src")).unwrap();
    std::fs::write(crate_dir.join("Cargo.toml"), RUST_IMPL_TOML).unwrap();
    std::fs::write(crate_dir.join("src/lib.rs"), RUST_IMPL_LIB_RS).unwrap();

    let cfg = RustAutoImportConfig::new("impl_pkg_1312");
    let (build, report) =
        open_rust_crate_auto(&root, &crate_dir, &cfg).expect("open_rust_crate_auto");
    for expected in [
        "Vec2_make",
        "Vec2_norm",
        "Vec2_shift",
        "Accum_new",
        "Accum_try_new",
        "Accum_add",
        "Accum_read",
        "Accum_into_total",
        "accum_live",
        "accum_reset",
    ] {
        assert!(
            report.imported.iter().any(|s| s.source_name == expected),
            "missing imported Rust impl/fn `{expected}`: {report:?}"
        );
    }

    let app = r#"use.rs impl_pkg_1312
extern type Accum
type Vec2 { x int; y u32 }

fn run_scoped() int {
    let a = Accum_new(-4)
    let v1 = Accum_add(a, 14)
    let r1 = Accum_read(a)
    let ok = Accum_try_new(100)
    is ok {
        Ok(b) -> {
            let final_b = Accum_into_total(b)
            if final_b != 100 { return -10 }
        }
        Err(e) -> { return -11 }
    }
    let bad = Accum_try_new(-1)
    is bad {
        Ok(_) -> { return -12 }
        Err(code) -> {
            if code != -99 { return -13 }
        }
    }
    let final_a = Accum_into_total(a)
    if v1 != 10 || r1 != 10 || final_a != 10 { return -14 }
    return 100
}

fn main() int {
    accum_reset()
    let s = run_scoped()
    if s != 100 || accum_live() != 0 { return -1 }

    var v = Vec2_make(-10, 40000.to(u32))
    let n1 = Vec2_norm(v)
    Vec2_shift(v.mut, 25)
    let n2 = Vec2_norm(v)
    if n1 != 39990 || n2 != 40015 { return -2 }

    return 1312
}
"#;
    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];

    // 1) AV/Rust
    let mut session = open_session_from_build(&build, 1).expect("open_session_from_build");
    let av_out = run_avrs(app, &caps, &mut session);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(1312), .. }),
        "AV/Rust expected 1312, got {av_out:?}"
    );

    // 2) AC Cranelift Win64 PE linking the Rust cdylib import library
    let import_lib = build.cdylib.with_extension("dll.lib");
    assert!(
        import_lib.is_file(),
        "cdylib import library missing at {}",
        import_lib.display()
    );
    let ac_exit = run_ac_pe(
        &root,
        "p1312_rs_ac",
        app,
        &caps,
        &session.admitted,
        &[],
        &[&import_lib],
        &[&build.cdylib],
        false,
    );
    assert_eq!(ac_exit, 1312, "AC/Rust PE expected 1312, got {ac_exit}");
}
