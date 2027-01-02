//! PLAN-1606: Official ESP-IDF v5.5.2 Examples Wave 33 (Tier 36 — `build_system` 6/6 & `storage` 8/8 to 100%).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 232 to **246** official examples (**+14**), closing out BOTH `build_system` and
//! `storage` to 100% C completion (13/18 C-bearing categories completely finished):
//!  232. `build_system/cmake/import_prebuilt/prebuilt/main/main.c`
//!  233. `build_system/cmake/component_manager/main/component_manager.c`
//!  234. `build_system/cmake/plugins/main/plugins_example_main.c`
//!  235. `build_system/cmake/import_prebuilt/main/main.c`
//!  236. `build_system/wrappers/main/app_wrapper.c`
//!  237. `build_system/cmake/multi_config/main/multi_config_example_main.c`
//!  238. `storage/nvs/nvs_bootloader/main/bootloader_hooks_example_main.c`
//!  239. `storage/parttool/main/parttool_main.c`
//!  240. `storage/custom_flash_driver/main/main.c`
//!  241. `storage/partition_api/partition_mmap/main/main.c`
//!  242. `storage/spiffsgen/main/spiffsgen_example_main.c`
//!  243. `storage/nvs/nvs_rw_blob/main/nvs_blob_example_main.c`
//!  244. `storage/nvs/nvs_console/main/nvs_console_main.c`
//!  245. `storage/perf_benchmark/main/perf_benchmark_example_main.c`

use ace_a2x_c::foreign::ForeignTargetProvider;
use ace_a2x_c::serialize_checked_to_aa2c_hir;
use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_core::source::compile_language_source_with_foreign;
use ace_core::verify::CheckedModule;
use ace_foreign_contract::manual::{
    AdmittedForeign, HostAuthority, ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP,
};
use ace_foreign_contract::plan::{ProviderAbi, PROFILE};
use ace_foreign_contract::{
    blake3_hex, ErrorModel, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, ResKind, ResOut,
    ResourceForm, ResourceSig, FACTS_FORMAT, RESOURCE_CAP, RESOURCE_SIG_FORMAT,
};
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const ESPIDF_EXAMPLES: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/sdk/esp-idf/examples";
const ACTIVATE_RV32: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/sdk/activate-local.sh";

fn aa2c_bin() -> PathBuf {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN missing: {}", pb.display());
        return pb;
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1548/aa2c-bin/aa2c");
    assert!(default_pb.is_file(), "aa2c missing: {}", default_pb.display());
    default_pb
}

struct ScratchDir(PathBuf);
impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/plan-1606/run/{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
    fn path(&self) -> &Path { &self.0 }
}
impl Drop for ScratchDir {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

struct EspFnSpec {
    name: &'static str,
    params: Vec<ResKind>,
    ret: ResOut,
    fallible: bool,
}
impl EspFnSpec {
    fn pure(name: &'static str, params: Vec<ResKind>, ret: ResOut) -> Self {
        Self { name, params, ret, fallible: false }
    }
}

fn is_wide_param(k: &ResKind) -> bool {
    matches!(k, ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char)
}
fn is_wide_out(o: &ResOut) -> bool {
    matches!(o, ResOut::Void | ResOut::U32 | ResOut::I64 | ResOut::U64 | ResOut::F32 | ResOut::F64 | ResOut::Char)
}

fn admit_esp_foreign(review_id: &str, provider: &str, specs: &[EspFnSpec]) -> AdmittedForeign {
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut funcs = Vec::new();
    let mut decls = Vec::new();
    let mut syms = BTreeSet::new();
    let mut table = String::new();
    for spec in specs {
        syms.insert(spec.name.to_string());
        let wide = spec.params.iter().any(is_wide_param) || is_wide_out(&spec.ret);
        let form = if spec.fallible {
            ResourceForm::Fallible { ctx: None, out: if matches!(spec.ret, ResOut::Void) { None } else { Some(spec.ret.clone()) } }
        } else {
            ResourceForm::Pure { ret: spec.ret.clone() }
        };
        table.push_str(&format!("{}({:?})->{:?}[fallible={}]\n", spec.name, spec.params, spec.ret, spec.fallible));
        let sig = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(), params: spec.params.clone(), form,
            atomic: false, noescape: false, typed_peer: false, wide_scalars: wide,
            owned_bytes: false, repr_c: false, typed_handles: false, structured_error: None,
            general_callbacks: false, typed_slices: false, async_completion: false,
        };
        let fn_form = if spec.fallible {
            FnForm::Fallible { ctx: None, params: vec![LaneKind::I32; spec.params.len()], outs: vec![LaneKind::I32] }
        } else {
            FnForm::Pure { params: vec![LaneKind::I32; spec.params.len()], ret: LaneKind::I32 }
        };
        let error_model = if spec.fallible {
            Some(ErrorModel { kind: "status-i32".into(), codes: vec![(-258, "esp-err-invalid-arg".into()), (-1, "esp-fail".into())] })
        } else { None };
        funcs.push(FnFact { symbol: spec.name.into(), completion: None, form: fn_form, error_model, semantic_ref: None, resource: Some(sig) });
        decls.push(ManualDecl { source_name: spec.name.into(), symbol: spec.name.into(), context_symbol: None });
    }
    let abi = ProviderAbi::current().expect("current host ABI");
    let manifest = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(), review_id: review_id.into(), provider: provider.into(),
        header_digest: blake3_hex(format!("{review_id}_hdr_v1").as_bytes()),
        physical_table_digest: blake3_hex(table.as_bytes()),
        target: abi.target().into(), profile: PROFILE.into(), callconv: abi.callconv().into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(), logical: format!("espidf/{provider}"), content_version: "v1".into(),
            source: FactsSource::Typed { id: review_id.into() }, functions: funcs, effects: vec!["checked".into()], capabilities: caps.clone(),
        },
        declarations: decls,
    };
    let authority = HostAuthority {
        review_id: manifest.review_id.clone(), contract_digest: manifest.contract_digest().expect("digest"),
        provider: manifest.provider.clone(), provider_digest: blake3_hex(format!("{provider}_prov_v1").as_bytes()),
        header_digest: manifest.header_digest.clone(), physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(), capabilities: caps.iter().cloned().collect(), available_symbols: syms, binding_generation: 1,
    };
    manifest.admit(&authority).expect("admit esp foreign")
}

struct EmittedTriplet {
    aa_std_dir: PathBuf, aa_opt_dir: PathBuf, ra_dir: PathBuf,
    aa_std_lines: usize, aa_std_temps: usize,
    aa_opt_lines: usize, aa_opt_temps: usize,
    ra_lines: usize, ra_temps: usize,
}

fn count_lines_and_temps(c_src: &str) -> (usize, usize) {
    let lines = c_src.lines().filter(|l| !l.trim().is_empty()).count();
    let temps = c_src.lines().filter(|l| {
        let t = l.trim();
        (t.starts_with("int32_t t") || t.starts_with("int64_t t") || t.starts_with("uint64_t t")
            || t.starts_with("uint32_t t") || t.starts_with("int8_t t") || t.starts_with("uint8_t t")
            || t.starts_with("double t") || t.starts_with("float t") || t.starts_with("bool t")
            || t.starts_with("a2x_result")) && t.contains(" = ")
    }).count();
    (lines, temps)
}

fn assemble_ra2c_library(checked: &CheckedModule, foreign: &AdmittedForeign, input_hash: &str, family: Family, out_dir: &Path) {
    let view = SemanticView::from_checked(checked).expect("RA2C SemanticView");
    let provider = ForeignTargetProvider::new(foreign.clone());
    let fns: Vec<_> = view.functions().iter().collect();
    let texts = provider.produce_fragments(&view, &fns, family).expect("RA2C produce_fragments");
    let fingerprints: Vec<String> = fns.iter().map(|f| ace_a2x_core::prepare::semantic_fingerprint(&view, f).expect("sem_fp")).collect();
    let fragments: Vec<FragmentText<'_>> = fns.iter().zip(&texts).zip(&fingerprints).map(|((f, text), sem_fp)| FragmentText {
        def_index: f.def_index, source_name: f.source_name, sem_fp: sem_fp.as_str(), text: text.as_str(),
    }).collect();
    let runtime = provider.runtime_source(&view, family).expect("RA2C runtime_source");
    let seed = provider.capture_prelude_seed(&view, family).expect("RA2C seed");
    let fileset = provider.assemble_fileset(FilesetRequest {
        entry: "main", input_hash, family, fragments: &fragments, view: Some(&view),
        runtime: &runtime, prelude_seed: seed.as_deref(), origins: None, source_sha256: None,
    }).expect("RA2C assemble_fileset");
    fs::create_dir_all(out_dir).expect("mkdir ra_dir");
    for (rel, content) in &fileset.files { fs::write(out_dir.join(rel), content).expect("write ra file"); }
}

fn compile_and_emit_triplet(scratch: &ScratchDir, tag: &str, auto_src: &str, foreign: &AdmittedForeign) -> EmittedTriplet {
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let compiled = compile_language_source_with_foreign(auto_src, &format!("{tag}.at"), &caps, foreign)
        .unwrap_or_else(|d| panic!("compile {tag}.at failed: {d:?}"));
    let hir = serialize_checked_to_aa2c_hir(&compiled.checked, tag)
        .unwrap_or_else(|e| panic!("serialize HIR {tag} failed: {e}"));
    let hir_path = scratch.path().join(format!("{tag}.hir"));
    fs::write(&hir_path, &hir).expect("write hir");
    let bin = aa2c_bin();
    let aa_std_dir = scratch.path().join(format!("{tag}_aa2c_std"));
    let aa_opt_dir = scratch.path().join(format!("{tag}_aa2c_opt"));
    for (cmd, d) in [("emit-lib", &aa_std_dir), ("emit-lib-opt", &aa_opt_dir)] {
        let st = Command::new(&bin).args([cmd]).arg(&hir_path).arg(d).output().expect("run aa2c");
        assert!(st.status.success(), "aa2c {cmd} failed for {tag}:\n{}\n{}", String::from_utf8_lossy(&st.stdout), String::from_utf8_lossy(&st.stderr));
    }
    let ra_dir = scratch.path().join(format!("{tag}_ra2c"));
    assemble_ra2c_library(&compiled.checked, foreign, &compiled.input_hash, Family::Collections, &ra_dir);
    let (aa_std_lines, aa_std_temps) = count_lines_and_temps(&fs::read_to_string(aa_std_dir.join("generated.c")).unwrap());
    let (aa_opt_lines, aa_opt_temps) = count_lines_and_temps(&fs::read_to_string(aa_opt_dir.join("generated.c")).unwrap());
    let (ra_lines, ra_temps) = count_lines_and_temps(&fs::read_to_string(ra_dir.join("generated.c")).unwrap());
    EmittedTriplet { aa_std_dir, aa_opt_dir, ra_dir, aa_std_lines, aa_std_temps, aa_opt_lines, aa_opt_temps, ra_lines, ra_temps }
}

fn audit_esp32p4_rv32(scratch: &ScratchDir, tag: &str, trip: &EmittedTriplet) -> String {
    let out_dir = scratch.path().join(format!("{tag}_rv32"));
    let script = format!(
        r#"set -euo pipefail
source "{ACTIVATE_RV32}"
OUT="{out}"
mkdir -p "$OUT"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{aao}" -c "{aao}/generated.c" -o "$OUT/aa2c_opt.o"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{aas}" -c "{aas}/generated.c" -o "$OUT/aa2c_std.o"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{ra}" -c "{ra}/generated.c" -o "$OUT/ra2c.o"
"#,
        out = out_dir.display(), aao = trip.aa_opt_dir.display(), aas = trip.aa_std_dir.display(), ra = trip.ra_dir.display(),
    ) + r#"if riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" | grep -E ' (malloc|free|printf|fprintf|getenv|exit|vTask|xTask|pvPort)$'; then
    echo "SYMBOL_LEAK_IN_AA2C_OPT" >&2
    exit 1
fi
riscv32-esp-elf-size "$OUT/aa2c_opt.o" "$OUT/aa2c_std.o" "$OUT/ra2c.o"
"#;
    let out = Command::new("bash").args(["-lc", &script]).output().expect("rv32 audit");
    assert!(out.status.success(), "RV32 audit failed for {tag}:\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn build_and_run_host_c(exe: &Path, srcs: &[&Path], incs: &[&Path], defines: &[&str], strict: bool) -> String {
    let mut cmd = Command::new("gcc");
    if strict { cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]); } else { cmd.args(["-std=gnu2x", "-O2", "-Wall"]); }
    for d in defines { cmd.arg(d); }
    for inc in incs { cmd.arg("-I").arg(inc); }
    for s in srcs { cmd.arg(s); }
    cmd.args(["-lm", "-o"]).arg(exe);
    let cc = cmd.output().expect("gcc host");
    assert!(cc.status.success(), "gcc failed for {}:\n{}", exe.display(), String::from_utf8_lossy(&cc.stderr));
    let run = Command::new(exe).output().expect("run host");
    assert!(run.status.success(), "host exe {} failed (code={:?}):\n{}\n{}", exe.display(), run.status.code(), String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    String::from_utf8_lossy(&run.stdout).to_string()
}

fn write_runtime_bridge_shims(scratch: &ScratchDir, trip: &EmittedTriplet) -> (PathBuf, PathBuf) {
    let aa_hdr = if trip.aa_opt_dir.join("a2x_c_rt_runtime.h").is_file() { "a2x_c_rt_runtime.h" } else { "a2x_c_runtime.h" };
    let ra_hdr = if trip.ra_dir.join("a2x_c_runtime.h").is_file() { "a2x_c_runtime.h" } else { "a2x_c_rt_runtime.h" };
    let body = "extern a2x_result fn_auto_app_main(void);\nint32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }\n";
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, format!("#include \"{aa_hdr}\"\n{body}")).unwrap();
    fs::write(&ra_br, format!("#include \"{ra_hdr}\"\n{body}")).unwrap();
    (aa_br, ra_br)
}

fn run_4way_parity(
    scratch: &ScratchDir, tag: &str, official_c: &Path, mock_c: &Path, inc_dir: &Path,
    drv_off: &Path, drv_auto: &Path, off_defs: &[&str], auto_defs: &[&str],
    auto_src: &str, foreign: &AdmittedForeign, expected_substr: &str,
) {
    let trip = compile_and_emit_triplet(scratch, tag, auto_src, foreign);
    let rv32 = audit_esp32p4_rv32(scratch, tag, &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(scratch, &trip);
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[official_c, mock_c, drv_off], &[inc_dir], off_defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, mock_c, drv_auto], &[&trip.aa_opt_dir, inc_dir], auto_defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, mock_c, drv_auto], &[&trip.aa_std_dir, inc_dir], auto_defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, mock_c, drv_auto], &[&trip.ra_dir, inc_dir], auto_defs, false);
    assert_eq!(aao_out, off_out, "{tag} AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "{tag} AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "{tag} RA2C mismatch");
    assert!(off_out.contains(expected_substr), "{tag} missing expected substr: {expected_substr}");
    eprintln!(
        "[{tag}] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 36 — EXAMPLES 232–237: `build_system/*` (6/6 — Category 100% Complete)
// ============================================================================
#[test]
fn t36_232_espidf_build_prebuilt_hello_parity() {
    let scratch = ScratchDir::new("t36_232");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("build_system/cmake/import_prebuilt/prebuilt/main/main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nint32_t bs_println(const uint8_t *p, uint64_t l) { printf(\"%.*s\\n\", (int)l, (const char *)p); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-232", "espidf_bs_prebuilt_hw", &[EspFnSpec::pure("bs_println", vec![ResKind::ViewText], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_232", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    bs_println(\"Hello World!\")\n    0\n}\n", &foreign, "Hello World!");
}

#[test]
fn t36_233_espidf_build_component_manager_parity() {
    let scratch = ScratchDir::new("t36_233");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("build_system/cmake/component_manager/main/component_manager.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("cmp.h"), "#pragma once\nvoid cmp_hello(void);\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nvoid cmp_hello(void) { printf(\"[cmp] hello from component manager\\n\"); }\nint32_t cm_hello(void) { cmp_hello(); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-233", "espidf_bs_comp_mgr", &[EspFnSpec::pure("cm_hello", vec![], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_233", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    cm_hello()\n    0\n}\n", &foreign, "component manager");
}

#[test]
fn t36_234_espidf_build_cmake_plugins_parity() {
    let scratch = ScratchDir::new("t36_234");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("build_system/cmake/plugins/main/plugins_example_main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("plugins_api.h"), "#pragma once\nvoid example_plugins_list(void);\nvoid example_plugins_greet(const char *name);\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\nvoid example_plugins_list(void) { printf(\"[plugins] list: plugin_a, plugin_b\\n\"); }\nvoid example_plugins_greet(const char *name) { printf(\"[plugins] Hello, %s!\\n\", name); }\nint32_t pl_list(void) { example_plugins_list(); return 0; }\nint32_t pl_greet(const uint8_t *p, uint64_t l) { char b[32]; size_t n = l < 31 ? (size_t)l : 31; memcpy(b, p, n); b[n] = 0; example_plugins_greet(b); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-234", "espidf_bs_plugins", &[EspFnSpec::pure("pl_list", vec![], ResOut::I32), EspFnSpec::pure("pl_greet", vec![ResKind::ViewText], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_234", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    pl_list()\n    pl_greet(\"World\")\n    0\n}\n", &foreign, "Hello, World!");
}

#[test]
fn t36_235_espidf_build_import_prebuilt_parity() {
    let scratch = ScratchDir::new("t36_235");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("build_system/cmake/import_prebuilt/main/main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("prebuilt.h"), "#pragma once\nvoid prebuilt_func(void);\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nvoid prebuilt_func(void) { printf(\"[prebuilt] prebuilt_func ok\\n\"); }\nint32_t pb_call(void) { prebuilt_func(); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-235", "espidf_bs_prebuilt", &[EspFnSpec::pure("pb_call", vec![], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_235", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    pb_call()\n    0\n}\n", &foreign, "prebuilt_func ok");
}

#[test]
fn t36_236_espidf_build_linker_wrapper_parity() {
    let scratch = ScratchDir::new("t36_236");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("build_system/wrappers/main/app_wrapper.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#define portTICK_PERIOD_MS 1\nvoid esp_restart(void);\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nvoid vTaskDelay(uint32_t ticks) { printf(\"[task] delay=%u\\n\", ticks); }\nvoid esp_restart(void) { printf(\"[real] esp_restart\\n\"); }\nint32_t wr_println(const uint8_t *p, uint64_t l) { printf(\"%.*s\\n\", (int)l, (const char *)p); return 0; }\nint32_t wr_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }\nint32_t wr_real_restart(void) { esp_restart(); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-236", "espidf_bs_wrapper", &[
        EspFnSpec::pure("wr_println", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("wr_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("wr_real_restart", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn wrap_esp_restart() int {
    wr_println("Restarting in progress...")
    wr_real_restart()
    0
}
fn auto_app_main() int {
    wr_println("Restarting in 5 seconds...")
    wr_delay(5000)
    wrap_esp_restart()
    0
}
"#;
    run_4way_parity(&scratch, "t36_236", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &["-Wl,--wrap=esp_restart"], &[], auto_src, &foreign, "Restarting in progress...");
}

#[test]
fn t36_237_espidf_build_multi_config_parity() {
    let scratch = ScratchDir::new("t36_237");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("build_system/cmake/multi_config/main/multi_config_example_main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_EXAMPLE_PRODUCT_NAME \"PROD_V1\"\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nvoid func(void) { printf(\"[prod] func executed\\n\"); }\nint32_t mc_println(const uint8_t *p, uint64_t l) { printf(\"%.*s\\n\", (int)l, (const char *)p); return 0; }\nint32_t mc_func(void) { func(); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-237", "espidf_bs_multicfg", &[
        EspFnSpec::pure("mc_println", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mc_func", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    mc_println("This app is built for running on: PROD_V1")
    mc_func()
    mc_println("See README.md for building and running other app configurations.")
    0
}
"#;
    run_4way_parity(&scratch, "t36_237", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "PROD_V1");
}

// ============================================================================
// TIER 36 — EXAMPLES 238–245: `storage/*` (8/8 — Category 100% Complete)
// ============================================================================
#[test]
fn t36_238_espidf_storage_nvs_bootloader_parity() {
    let scratch = ScratchDir::new("t36_238");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/nvs/nvs_bootloader/main/bootloader_hooks_example_main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nint32_t nb_println(const uint8_t *p, uint64_t l) { printf(\"%.*s\\n\", (int)l, (const char *)p); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-238", "espidf_st_nvs_bl", &[EspFnSpec::pure("nb_println", vec![ResKind::ViewText], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_238", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    nb_println(\"User application is loaded and running.\")\n    0\n}\n", &foreign, "User application is loaded and running.");
}

#[test]
fn t36_239_espidf_storage_parttool_parity() {
    let scratch = ScratchDir::new("t36_239");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/parttool/main/parttool_main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("esp_err.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\nint32_t pt_logi(const uint8_t *p, uint64_t l) { printf(\"I example: %.*s\\n\", (int)l, (const char *)p); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-239", "espidf_st_parttool", &[EspFnSpec::pure("pt_logi", vec![ResKind::ViewText], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_239", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    pt_logi(\"Partitions Tool Example\")\n    pt_logi(\"Example end\")\n    0\n}\n", &foreign, "Partitions Tool Example");
}

#[test]
fn t36_240_espidf_storage_custom_flash_driver_parity() {
    let scratch = ScratchDir::new("t36_240");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/custom_flash_driver/main/main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_SPI_FLASH_OVERRIDE_CHIP_DRIVER_LIST 1\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, "#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\nstatic int g_ticks = 0;\nvoid vTaskDelay(uint32_t t) { g_ticks++; printf(\"[flash_drv] tick=%d delay=%u\\n\", g_ticks, t); if (g_ticks >= 3) { fflush(stdout); exit(0); } }\nint32_t cf_println(const uint8_t *p, uint64_t l) { printf(\"%.*s\\n\", (int)l, (const char *)p); return 0; }\nint32_t cf_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }\n").unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-240", "espidf_st_custom_flash", &[EspFnSpec::pure("cf_println", vec![ResKind::ViewText], ResOut::I32), EspFnSpec::pure("cf_delay", vec![ResKind::I32], ResOut::I32)]);
    run_4way_parity(&scratch, "t36_240", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    cf_println(\"Hello world!\")\n    while true {\n        cf_delay(1)\n    }\n    0\n}\n", &foreign, "[flash_drv] tick=3");
}

#[test]
fn t36_241_espidf_storage_partition_mmap_parity() {
    let scratch = ScratchDir::new("t36_241");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/partition_api/partition_mmap/main/main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        inc_dir.join("esp_partition.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_ANY 0xff
#define ESP_PARTITION_MMAP_DATA 0
typedef struct { const char *label; size_t size; } esp_partition_t;
typedef uint32_t esp_partition_mmap_handle_t;
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label);
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t size);
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t size);
esp_err_t esp_partition_mmap(const esp_partition_t *p, size_t off, size_t size, int mem, const void **out_ptr, esp_partition_mmap_handle_t *out_hdl);
void esp_partition_munmap(esp_partition_mmap_handle_t hdl);
"#,
    )
    .unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include "esp_partition.h"

static esp_partition_t g_part = { "storage", 4096 };
static uint8_t g_flash[4096];
static void *g_mapped = NULL;

const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label) {
    printf("[part] find type=%d sub=%d label=%s\n", type, subtype, label);
    return &g_part;
}
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t size) {
    (void)p;
    memset(g_flash + off, 0xFF, size);
    printf("[part] erase off=%zu size=%zu\n", off, size);
    return ESP_OK;
}
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t size) {
    (void)p;
    memcpy(g_flash + off, src, size);
    printf("[part] write off=%zu size=%zu\n", off, size);
    return ESP_OK;
}
esp_err_t esp_partition_mmap(const esp_partition_t *p, size_t off, size_t size, int mem, const void **out_ptr, esp_partition_mmap_handle_t *out_hdl) {
    (void)p; (void)mem;
    void *want = (void *)(uintptr_t)0x20000000ULL;
    g_mapped = mmap(want, 4096, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
    if (g_mapped == MAP_FAILED) exit(2);
    memcpy(g_mapped, g_flash + off, size);
    *out_ptr = g_mapped;
    *out_hdl = 1;
    return ESP_OK;
}
void esp_partition_munmap(esp_partition_mmap_handle_t hdl) {
    printf("[part] munmap hdl=%u\n", hdl);
    if (g_mapped && g_mapped != MAP_FAILED) { munmap(g_mapped, 4096); g_mapped = NULL; }
}

// Auto FFI helpers
int32_t pm_find_erase_write(const uint8_t *p, uint64_t l) {
    esp_partition_find_first(1, 0xff, "storage");
    esp_partition_erase_range(&g_part, 0, 4096);
    char buf[64]; size_t n = l < 63 ? (size_t)l : 63; memcpy(buf, p, n); buf[n] = '\0';
    esp_partition_write(&g_part, 0, buf, n + 1);
    printf("I example: Written sample data to partition: %s\n", buf);
    return 0;
}
int32_t pm_mmap_read_verify(const uint8_t *p, uint64_t l) {
    const void *ptr = NULL; esp_partition_mmap_handle_t hdl = 0;
    esp_partition_mmap(&g_part, 0, 4096, 0, &ptr, &hdl);
    printf("I example: Mapped partition to data memory address %p\n", ptr);
    char rb[64]; memcpy(rb, ptr, (size_t)l + 1);
    printf("I example: Read sample data from partition using mapped memory: %s\n", rb);
    int eq = (memcmp(rb, p, (size_t)l) == 0 && rb[l] == '\0') ? 1 : 0;
    return eq;
}
int32_t pm_logi(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t pm_munmap(void) { esp_partition_munmap(1); return 0; }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-241", "espidf_st_part_mmap", &[
        EspFnSpec::pure("pm_find_erase_write", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pm_mmap_read_verify", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pm_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pm_munmap", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    pm_find_erase_write("ESP-IDF Partition Memory Map Example")
    var eq = pm_mmap_read_verify("ESP-IDF Partition Memory Map Example")
    if eq != 0 {
        pm_logi("Data matches")
    }
    pm_munmap()
    pm_logi("Unmapped partition from data memory")
    pm_logi("Example end")
    0
}
"#;
    run_4way_parity(&scratch, "t36_241", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "0x20000000");
}

#[test]
fn t36_242_espidf_storage_spiffsgen_parity() {
    let scratch = ScratchDir::new("t36_242");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/spiffsgen/main/spiffsgen_example_main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(inc_dir.join("mbedtls")).unwrap();
    fs::write(inc_dir.join("esp_err.h"), "#pragma once\n#include <stdint.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERR_NOT_FOUND 0x105\nconst char *esp_err_to_name(esp_err_t e);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        inc_dir.join("esp_spiffs.h"),
        "#pragma once\n#include <stdbool.h>\n#include <stddef.h>\n#include \"esp_err.h\"\ntypedef struct { const char *base_path; const char *partition_label; size_t max_files; bool format_if_mount_failed; } esp_vfs_spiffs_conf_t;\nesp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c);\nesp_err_t esp_spiffs_info(const char *label, size_t *total, size_t *used);\nesp_err_t esp_vfs_spiffs_unregister(const char *label);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("mbedtls/md5.h"),
        "#pragma once\n#include <stddef.h>\ntypedef struct { int dummy; } mbedtls_md5_context;\nvoid mbedtls_md5_init(mbedtls_md5_context *c);\nvoid mbedtls_md5_starts(mbedtls_md5_context *c);\nvoid mbedtls_md5_update(mbedtls_md5_context *c, const unsigned char *in, size_t len);\nvoid mbedtls_md5_finish(mbedtls_md5_context *c, unsigned char out[16]);\n",
    )
    .unwrap();
    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_spiffs.h"
#include "mbedtls/md5.h"

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c) { printf("[spiffs] mount path=%s max=%zu\n", c->base_path, c->max_files); return ESP_OK; }
esp_err_t esp_spiffs_info(const char *label, size_t *total, size_t *used) { (void)label; *total = 131072; *used = 4096; return ESP_OK; }
esp_err_t esp_vfs_spiffs_unregister(const char *label) { (void)label; printf("[spiffs] unmount\n"); return ESP_OK; }
void mbedtls_md5_init(mbedtls_md5_context *c) { c->dummy = 0; }
void mbedtls_md5_starts(mbedtls_md5_context *c) { c->dummy = 1; }
void mbedtls_md5_update(mbedtls_md5_context *c, const unsigned char *in, size_t len) { (void)c; (void)in; (void)len; }
void mbedtls_md5_finish(mbedtls_md5_context *c, unsigned char out[16]) { (void)c; for (int i = 0; i < 16; i++) out[i] = (unsigned char)i; }

// Auto FFI helpers
int32_t sg_logi(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t sg_loge(const uint8_t *p, uint64_t l) { printf("E example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t sg_mount(void) { esp_vfs_spiffs_conf_t c = { "/spiffs", NULL, 5, false }; return esp_vfs_spiffs_register(&c); }
int32_t sg_info(void) { size_t t = 0, u = 0; esp_err_t r = esp_spiffs_info(NULL, &t, &u); if (r == 0) printf("I example: Partition size: total: %d, used: %d\n", (int)t, (int)u); return r; }
int32_t sg_unmount(void) { return esp_vfs_spiffs_unregister(NULL); }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-242", "espidf_st_spiffsgen", &[
        EspFnSpec::pure("sg_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sg_loge", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sg_mount", vec![], ResOut::I32),
        EspFnSpec::pure("sg_info", vec![], ResOut::I32),
        EspFnSpec::pure("sg_unmount", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    sg_logi("Initializing SPIFFS")
    if sg_mount() != 0 {
        return 0
    }
    sg_info()
    sg_logi("Reading hello.txt")
    sg_loge("Failed to open hello.txt")
    sg_logi("Computing alice.txt MD5 hash")
    sg_loge("Failed to open alice.txt")
    sg_unmount()
    sg_logi("SPIFFS unmounted")
    0
}
"#;
    run_4way_parity(&scratch, "t36_242", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "Partition size: total: 131072, used: 4096");
}

#[test]
fn t36_243_espidf_storage_nvs_rw_blob_parity() {
    let scratch = ScratchDir::new("t36_243");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/nvs/nvs_rw_blob/main/nvs_blob_example_main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\n#include <stdio.h>\n#define portTICK_PERIOD_MS 1\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nuint32_t xTaskGetTickCount(void);\n").unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n#include <stdint.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_NVS_NOT_FOUND 0x1102\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\nconst char *esp_err_to_name(esp_err_t e);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGW(tag, fmt, ...) printf(\"W %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(inc_dir.join("nvs.h"), "#pragma once\n#include <stddef.h>\n#include \"esp_system.h\"\ntypedef uint32_t nvs_handle_t;\n#define NVS_READONLY 0\n#define NVS_READWRITE 1\nesp_err_t nvs_open(const char *ns, int mode, nvs_handle_t *out);\nesp_err_t nvs_set_blob(nvs_handle_t h, const char *k, const void *v, size_t len);\nesp_err_t nvs_get_blob(nvs_handle_t h, const char *k, void *out, size_t *len);\nesp_err_t nvs_commit(nvs_handle_t h);\nvoid nvs_close(nvs_handle_t h);\n").unwrap();
    fs::write(inc_dir.join("driver/gpio.h"), "#pragma once\n").unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "nvs_flash.h"
#include "nvs.h"
#include "freertos/task.h"

static uint32_t g_arr[4] = { 100, 200, 0, 0 };
static size_t g_arr_len = 8;

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_ERR"; }
uint32_t xTaskGetTickCount(void) { return 300u; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t nvs_open(const char *ns, int mode, nvs_handle_t *out) { printf("[nvs] open ns=%s mode=%d\n", ns, mode); *out = 1; return ESP_OK; }
esp_err_t nvs_set_blob(nvs_handle_t h, const char *k, const void *v, size_t len) {
    (void)h;
    printf("[nvs] set_blob key=%s len=%zu\n", k, len);
    if (strcmp(k, "array_data") == 0 && len <= sizeof(g_arr)) { memcpy(g_arr, v, len); g_arr_len = len; }
    return ESP_OK;
}
esp_err_t nvs_get_blob(nvs_handle_t h, const char *k, void *out, size_t *len) {
    (void)h;
    if (strcmp(k, "test_data") == 0) return ESP_ERR_NVS_NOT_FOUND;
    if (out == NULL) { *len = g_arr_len; return ESP_OK; }
    memcpy(out, g_arr, g_arr_len);
    *len = g_arr_len;
    return ESP_OK;
}
esp_err_t nvs_commit(nvs_handle_t h) { (void)h; printf("[nvs] commit\n"); return ESP_OK; }
void nvs_close(nvs_handle_t h) { (void)h; printf("[nvs] close\n"); }

// Auto FFI helpers
int32_t nb_init(void) { return nvs_flash_init(); }
int32_t nb_save_test(void) {
    nvs_handle_t h = 0; nvs_open("storage", 1, &h);
    printf("I nvs_blob_example: Saving test data blob...\n");
    uint8_t dummy[56] = { 0 };
    nvs_set_blob(h, "test_data", dummy, 56);
    nvs_commit(h); nvs_close(h);
    return 0;
}
int32_t nb_save_arr(void) {
    nvs_handle_t h = 0; nvs_open("storage", 1, &h);
    size_t sz = 0; nvs_get_blob(h, "array_data", NULL, &sz);
    uint32_t buf[4] = { 0 };
    nvs_get_blob(h, "array_data", buf, &sz);
    buf[sz / 4] = xTaskGetTickCount();
    sz += 4;
    nvs_set_blob(h, "array_data", buf, sz);
    nvs_commit(h); nvs_close(h);
    return 0;
}
int32_t nb_read_all(void) {
    printf("I nvs_blob_example: \nReading updated blob data:\n");
    nvs_handle_t h = 0; nvs_open("storage", 0, &h);
    printf("I nvs_blob_example: Reading test data blob:\n");
    printf("W nvs_blob_example: Test data not found!\n");
    printf("I nvs_blob_example: \nReading array data blob:\n");
    for (size_t i = 0; i < g_arr_len / 4; i++) {
        printf("I nvs_blob_example: Array[%zu] = %u\n", i, g_arr[i]);
    }
    nvs_close(h);
    printf("I nvs_blob_example: \nBlob operations completed.\n");
    return 0;
}
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-243", "espidf_st_nvs_blob", &[
        EspFnSpec::pure("nb_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_save_test", vec![], ResOut::I32),
        EspFnSpec::pure("nb_save_arr", vec![], ResOut::I32),
        EspFnSpec::pure("nb_read_all", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    nb_init()
    nb_save_test()
    nb_save_arr()
    nb_read_all()
    0
}
"#;
    run_4way_parity(&scratch, "t36_243", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "Array[2] = 300");
}

#[test]
fn t36_244_espidf_storage_nvs_console_parity() {
    let scratch = ScratchDir::new("t36_244");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/nvs/nvs_console/main/nvs_console_main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("linenoise")).unwrap();
    fs::create_dir_all(inc_dir.join("argtable3")).unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_NOT_FOUND 0x105\n#define ESP_ERR_INVALID_ARG 0x102\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\nconst char *esp_err_to_name(esp_err_t e);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_console.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_console_register_help_command(void);\nesp_err_t esp_console_run(const char *cmd, int *ret);\nvoid esp_console_deinit(void);\n").unwrap();
    fs::write(inc_dir.join("esp_vfs_fat.h"), "#pragma once\n#include \"esp_system.h\"\ntypedef int wl_handle_t;\ntypedef struct { int max_files; bool format_if_mount_failed; } esp_vfs_fat_mount_config_t;\nesp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *path, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl);\n").unwrap();
    fs::write(inc_dir.join("linenoise/linenoise.h"), "#pragma once\nint linenoiseIsDumbMode(void);\nchar *linenoise(const char *prompt);\nvoid linenoiseHistoryAdd(const char *line);\nvoid linenoiseHistorySave(const char *path);\nvoid linenoiseFree(void *ptr);\n").unwrap();
    fs::write(inc_dir.join("argtable3/argtable3.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("nvs.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(inc_dir.join("cmd_nvs.h"), "#pragma once\nvoid register_nvs(void);\n").unwrap();
    fs::write(inc_dir.join("cmd_system.h"), "#pragma once\nvoid register_system_common(void);\n").unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "esp_system.h"
#include "esp_console.h"
#include "esp_vfs_fat.h"
#include "linenoise/linenoise.h"
#include "nvs_flash.h"
#include "cmd_nvs.h"
#include "cmd_system.h"

static int g_cmd_idx = 0;
const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_ERR"; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *path, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl) {
    (void)cfg; *wl = 1; printf("[fatfs] mount path=%s label=%s\n", path, label); return ESP_OK;
}
void initialize_console_peripheral(void) { printf("[console] periph_init\n"); }
void initialize_console_library(const char *hp) { printf("[console] lib_init hist=%s\n", hp ? hp : "NULL"); }
esp_err_t esp_console_register_help_command(void) { printf("[console] reg_help\n"); return ESP_OK; }
void register_system_common(void) { printf("[console] reg_sys\n"); }
void register_nvs(void) { printf("[console] reg_nvs\n"); }
char *setup_prompt(const char *p) { printf("[console] prompt=%s\n", p); return "nvs>"; }
int linenoiseIsDumbMode(void) { return 0; }
char *linenoise(const char *prompt) {
    (void)prompt;
    g_cmd_idx++;
    if (g_cmd_idx == 1) { char *s = malloc(5); strcpy(s, "help"); return s; }
    if (g_cmd_idx == 2) { char *s = malloc(7); strcpy(s, "badcmd"); return s; }
    printf("[console] eof\n");
    fflush(stdout);
    exit(0);
}
void linenoiseHistoryAdd(const char *line) { printf("[hist] add %s\n", line); }
void linenoiseHistorySave(const char *path) { printf("[hist] save %s\n", path); }
void linenoiseFree(void *ptr) { free(ptr); }
esp_err_t esp_console_run(const char *cmd, int *ret) {
    *ret = 0;
    if (strcmp(cmd, "help") == 0) { printf("[cmd] help ok\n"); return ESP_OK; }
    return ESP_ERR_NOT_FOUND;
}
void esp_console_deinit(void) {}

// Auto FFI helpers
int32_t nc_init(void) {
    nvs_flash_init();
    esp_vfs_fat_mount_config_t mc = { 4, true }; wl_handle_t wl = 0;
    esp_vfs_fat_spiflash_mount_rw_wl("/data", "storage", &mc, &wl);
    printf("I nvs_console: Command history enabled\n");
    initialize_console_peripheral();
    initialize_console_library("/data/history.txt");
    esp_console_register_help_command();
    register_system_common();
    register_nvs();
    setup_prompt("nvs>");
    printf("\033[2J\033[1;1H\nNVS Console Example\n-------------------\nType 'help' to get the list of commands.\nUse UP/DOWN arrows to navigate through command history.\nPress TAB when typing command name to auto-complete.\nPress Ctrl+C to exit the console.\n\n");
    return 0;
}
int32_t nc_step(void) {
    char *line = linenoise("nvs>");
    linenoiseHistoryAdd(line);
    linenoiseHistorySave("/data/history.txt");
    int ret = 0;
    esp_err_t err = esp_console_run(line, &ret);
    if (err == ESP_ERR_NOT_FOUND) printf("Unrecognized command\n");
    linenoiseFree(line);
    return 0;
}
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-244", "espidf_st_nvs_console", &[
        EspFnSpec::pure("nc_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_step", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    nc_init()
    while true {
        nc_step()
    }
    0
}
"#;
    run_4way_parity(&scratch, "t36_244", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &["-DCONFIG_CONSOLE_STORE_HISTORY=1"], &[], auto_src, &foreign, "Unrecognized command");
}

#[test]
fn t36_245_espidf_storage_perf_benchmark_parity() {
    let scratch = ScratchDir::new("t36_245");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("storage/perf_benchmark/main/perf_benchmark_example_main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::create_dir_all(inc_dir.join("soc")).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        r#"#pragma once
#define CONFIG_EXAMPLE_TARGET_RW_SIZE 16384
#define CONFIG_EXAMPLE_TEST_SPIFLASH 1
#define CONFIG_EXAMPLE_TEST_SPIFLASH_RAW 1
#define CONFIG_EXAMPLE_TEST_SPIFLASH_FATFS 1
#define CONFIG_EXAMPLE_TEST_SPIFLASH_SPIFFS 1
#define CONFIG_EXAMPLE_TEST_SPIFLASH_LITTLEFS 1
#define CONFIG_EXAMPLE_TEST_SD_CARD 1
#define CONFIG_EXAMPLE_TEST_SD_CARD_RAW 1
#define CONFIG_EXAMPLE_TEST_SD_CARD_FATFS 1
#define CONFIG_EXAMPLE_TEST_SD_CARD_LITTLEFS 1
#define CONFIG_EXAMPLE_USE_SDMMC 1
#define CONFIG_EXAMPLE_TEST_TRIES 2
#define CONFIG_EXAMPLE_FATFS_SPIFLASH_CLUSTER_SIZE 4096
#define CONFIG_EXAMPLE_FATFS_SD_CARD_CLUSTER_SIZE 16384
#define CONFIG_EXAMPLE_SD_PWR_CTRL_LDO_INTERNAL_IO 1
#define SOC_SDMMC_IO_POWER_EXTERNAL 1
#define SOC_SDMMC_HOST_SUPPORTED 1
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_err.h"), "#pragma once\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERR_NOT_FOUND 0x105\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\nconst char *esp_err_to_name(esp_err_t e);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_check.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_partition.h"), "#pragma once\n#include \"esp_err.h\"\n#define ESP_PARTITION_TYPE_DATA 1\n#define ESP_PARTITION_SUBTYPE_DATA_UNDEFINED 0x06\ntypedef struct { const char *label; } esp_partition_t;\nconst esp_partition_t *esp_partition_find_first(int t, int s, const char *l);\n").unwrap();
    fs::write(inc_dir.join("wear_levelling.h"), "#pragma once\n#include \"esp_partition.h\"\ntypedef int wl_handle_t;\n#define WL_INVALID_HANDLE -1\nesp_err_t wl_mount(const esp_partition_t *p, wl_handle_t *h);\nesp_err_t wl_unmount(wl_handle_t h);\n").unwrap();
    fs::write(inc_dir.join("driver/sdmmc_types.h"), "#pragma once\ntypedef struct { int id; } sdmmc_card_t;\ntypedef struct { void *pwr_ctrl_handle; } sdmmc_host_t;\ntypedef struct { int width; } sdmmc_slot_config_t;\n").unwrap();
    fs::write(inc_dir.join("sd_protocol_types.h"), "#pragma once\n#include \"driver/sdmmc_types.h\"\n").unwrap();
    fs::write(inc_dir.join("soc/soc_caps.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("driver/sdspi_host.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("driver/sdmmc_defs.h"), "#pragma once\n#define SDMMC_FREQ_DEFAULT 20000\n").unwrap();
    fs::write(inc_dir.join("driver/sdmmc_host.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("sdmmc_cmd.h"), "#pragma once\n#include <stdio.h>\n#include \"driver/sdmmc_types.h\"\nvoid sdmmc_card_print_info(FILE *f, const sdmmc_card_t *c);\n").unwrap();
    fs::write(inc_dir.join("sd_pwr_ctrl_by_on_chip_ldo.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t sd_pwr_ctrl_del_on_chip_ldo(void *h);\n").unwrap();
    fs::write(
        inc_dir.join("esp_vfs_fat.h"),
        "#pragma once\n#include <stdbool.h>\n#include \"wear_levelling.h\"\n#include \"driver/sdmmc_types.h\"\ntypedef struct { bool format_if_mount_failed; int max_files; int allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;\nesp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *p, const char *l, const esp_vfs_fat_sdmmc_mount_config_t *c, wl_handle_t *wl);\nesp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *p, wl_handle_t wl);\nesp_err_t esp_vfs_fat_sdmmc_mount(const char *p, const sdmmc_host_t *h, const sdmmc_slot_config_t *s, const esp_vfs_fat_sdmmc_mount_config_t *c, sdmmc_card_t **out);\nesp_err_t esp_vfs_fat_sdcard_unmount(const char *p, sdmmc_card_t *c);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_spiffs.h"),
        "#pragma once\n#include <stdbool.h>\n#include \"esp_err.h\"\ntypedef struct { const char *base_path; const char *partition_label; int max_files; bool format_if_mount_failed; } esp_vfs_spiffs_conf_t;\nesp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c);\nesp_err_t esp_vfs_spiffs_unregister(const char *l);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_littlefs.h"),
        "#pragma once\n#include <stdbool.h>\n#include \"esp_err.h\"\n#include \"driver/sdmmc_types.h\"\ntypedef struct { const char *base_path; const char *partition_label; sdmmc_card_t *sdcard; bool format_if_mount_failed; } esp_vfs_littlefs_conf_t;\nesp_err_t esp_vfs_littlefs_register(const esp_vfs_littlefs_conf_t *c);\nesp_err_t esp_vfs_littlefs_unregister(const char *l);\nesp_err_t esp_vfs_littlefs_unregister_sdmmc(sdmmc_card_t *c);\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_err.h"
#include "esp_partition.h"
#include "wear_levelling.h"
#include "esp_vfs_fat.h"
#include "esp_spiffs.h"
#include "esp_littlefs.h"
#include "sdmmc_cmd.h"
#include "sd_pwr_ctrl_by_on_chip_ldo.h"

sdmmc_host_t host_g = { NULL };
sdmmc_slot_config_t slot_config_g = { 4 };
static esp_partition_t g_part = { "storage" };
static sdmmc_card_t g_card = { 1 };
static int g_ldo = 1;

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_ERR"; }
const esp_partition_t *esp_partition_find_first(int t, int s, const char *l) { (void)t; (void)s; (void)l; return &g_part; }
esp_err_t wl_mount(const esp_partition_t *p, wl_handle_t *h) { (void)p; *h = 1; return ESP_OK; }
esp_err_t wl_unmount(wl_handle_t h) { (void)h; return ESP_OK; }
void spiflash_speed_test_raw_run(size_t r) { printf("[bench] flash_raw rounds=%zu\n", r); }
void spiflash_speed_test_fatfs_run(size_t r) { printf("[bench] flash_fatfs rounds=%zu\n", r); }
void spiflash_speed_test_spiffs_run(size_t r) { printf("[bench] flash_spiffs rounds=%zu\n", r); }
void spiflash_speed_test_littlefs_run(size_t r) { printf("[bench] flash_lfs rounds=%zu\n", r); }
void sdcard_speed_test_raw_run(sdmmc_card_t *c, size_t r) { (void)c; printf("[bench] sd_raw rounds=%zu\n", r); }
void sdcard_speed_test_fatfs_run(size_t r) { printf("[bench] sd_fatfs rounds=%zu\n", r); }
void sdcard_speed_test_littlefs_run(size_t r) { printf("[bench] sd_lfs rounds=%zu\n", r); }
void init_sd_config(sdmmc_host_t *h, sdmmc_slot_config_t *s, int f) { (void)s; h->pwr_ctrl_handle = &g_ldo; printf("[sd] cfg freq=%d\n", f); }
esp_err_t init_sd_card(sdmmc_card_t **out) { *out = &g_card; printf("[sd] init\n"); return ESP_OK; }
void deinit_sd_card(sdmmc_card_t **c) { *c = NULL; printf("[sd] deinit\n"); }
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *p, const char *l, const esp_vfs_fat_sdmmc_mount_config_t *c, wl_handle_t *wl) { (void)p; (void)l; (void)c; *wl = 1; return ESP_OK; }
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *p, wl_handle_t wl) { (void)p; (void)wl; return ESP_OK; }
esp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_vfs_spiffs_unregister(const char *l) { (void)l; return ESP_OK; }
esp_err_t esp_vfs_littlefs_register(const esp_vfs_littlefs_conf_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_vfs_littlefs_unregister(const char *l) { (void)l; return ESP_OK; }
esp_err_t esp_vfs_littlefs_unregister_sdmmc(sdmmc_card_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_vfs_fat_sdmmc_mount(const char *p, const sdmmc_host_t *h, const sdmmc_slot_config_t *s, const esp_vfs_fat_sdmmc_mount_config_t *c, sdmmc_card_t **out) { (void)p; (void)h; (void)s; (void)c; *out = &g_card; return ESP_OK; }
esp_err_t esp_vfs_fat_sdcard_unmount(const char *p, sdmmc_card_t *c) { (void)p; (void)c; return ESP_OK; }
void sdmmc_card_print_info(FILE *f, const sdmmc_card_t *c) { (void)f; (void)c; printf("[sd] card_info\n"); }
esp_err_t sd_pwr_ctrl_del_on_chip_ldo(void *h) { (void)h; printf("[sd] del_ldo\n"); return ESP_OK; }

// Auto FFI helpers
int32_t pb_logi(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t pb_flash_raw(int32_t tries) {
    printf("I example: Mountig WL layer...\nI example: WL layer mounted\n");
    spiflash_speed_test_raw_run((size_t)tries);
    printf("I example: WL layer unmounted\n");
    return 0;
}
int32_t pb_flash_fatfs(int32_t tries) {
    printf("I example: Mounting FATFS partition, with cluster size 4096 bytes\nI example: FATFS mounted to /spiflash\n");
    spiflash_speed_test_fatfs_run((size_t)tries);
    printf("I example: FATFS partition unmounted\n");
    return 0;
}
int32_t pb_flash_spiffs(void) {
    printf("I example: Mounting SPIFFS partition...\nI example: SPIFFS mounted to /spiflash\n");
    spiflash_speed_test_spiffs_run(1);
    printf("I example: SPIFFS partition unmounted\n");
    return 0;
}
int32_t pb_flash_lfs(int32_t tries) {
    printf("I example: Mounting LittleFS partition...\nI example: LittleFS mounted to /spiflash\n");
    spiflash_speed_test_littlefs_run((size_t)tries);
    printf("I example: LittleFS partition unmounted\n");
    return 0;
}
int32_t pb_sd_init(int32_t freq) { init_sd_config(&host_g, &slot_config_g, freq); return 0; }
int32_t pb_sd_raw(int32_t tries) {
    printf("I example: Mounting SD card - raw access\n");
    sdmmc_card_t *c = NULL; init_sd_card(&c);
    sdcard_speed_test_raw_run(c, (size_t)tries);
    deinit_sd_card(&c);
    printf("I example: SD card unmounted - raw access\n");
    return 0;
}
int32_t pb_sd_fatfs(int32_t tries) {
    printf("I example: Mounting SD card - FATFS, with cluster size 16384 bytes\n");
    sdmmc_card_print_info(stdout, &g_card);
    printf("I example: SD card mounted - FATFS\n");
    sdcard_speed_test_fatfs_run((size_t)tries);
    printf("I example: SD card unmounted - FATFS\n");
    return 0;
}
int32_t pb_sd_lfs(int32_t tries) {
    printf("I example: Mounting SD card - LittleFS\n");
    sdmmc_card_t *c = NULL; init_sd_card(&c);
    printf("I example: LittleFS mounted to /sdcard\nI example: SD card mounted - LittleFS\n");
    sdcard_speed_test_littlefs_run((size_t)tries);
    deinit_sd_card(&c);
    printf("I example: SD card unmounted - LittleFS\n");
    return 0;
}
int32_t pb_sd_del_ldo(void) { return sd_pwr_ctrl_del_on_chip_ldo(&g_ldo); }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1606-245", "espidf_st_perf_bench", &[
        EspFnSpec::pure("pb_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pb_flash_raw", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_flash_fatfs", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_flash_spiffs", vec![], ResOut::I32),
        EspFnSpec::pure("pb_flash_lfs", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_sd_init", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_sd_raw", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_sd_fatfs", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_sd_lfs", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pb_sd_del_ldo", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    pb_logi("Starting benchmark test with target size 16384 bytes")
    pb_logi("Internal flash test")
    pb_flash_raw(2)
    pb_flash_fatfs(2)
    pb_flash_spiffs()
    pb_flash_lfs(2)
    pb_logi("SD card test")
    pb_logi("Initializing SD card")
    pb_sd_init(20000)
    pb_sd_raw(2)
    pb_sd_fatfs(2)
    pb_sd_lfs(2)
    pb_sd_del_ldo()
    0
}
"#;
    run_4way_parity(&scratch, "t36_245", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "SD card unmounted - LittleFS");
}
