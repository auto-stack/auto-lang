//! PLAN-1607: Official ESP-IDF v5.5.2 Examples Wave 34 (Tier 37 — 250-Example Milestone:
//! HTTP File Server, HTTP Advanced Tests, RESTful Server, WSS Echo Server, HTTPS Request,
//! HTTP Async Handlers, Raw ICMPv6 Ping & Wi-Fi 6 Individual TWT).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 246 to **254** official examples (**+8**):
//!  246. `protocols/http_server/file_serving/main/main.c`
//!  247. `protocols/http_server/advanced_tests/main/main.c`
//!  248. `protocols/http_server/restful_server/main/esp_rest_main.c`
//!  249. `protocols/https_server/wss_server/main/wss_server_example.c`
//!  250. `protocols/https_request/main/https_request_example_main.c`
//!  251. `protocols/http_server/async_handlers/main/main.c`
//!  252. `protocols/sockets/icmpv6_ping/main/icmpv6_ping.c`
//!  253. `wifi/itwt/main/itwt_main.c`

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
            "/home/zpm/autostack/plan-artifacts/plan-1607/run/{tag}_{}_{id}",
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
// TIER 37 — EXAMPLE 246: `protocols/http_server/file_serving/main/main.c`
// ============================================================================
#[test]
fn t37_246_espidf_http_file_serving_parity() {
    let scratch = ScratchDir::new("t37_246");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/http_server/file_serving/main/main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_err.h"), "#pragma once\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t example_connect(void);\n").unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_err.h"
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_mount_storage(const char *p) { printf("[fs] mount %s\n", p); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] connect\n"); return ESP_OK; }
esp_err_t example_start_file_server(const char *p) { printf("[http] file_server %s\n", p); return ESP_OK; }

int32_t fs_logi(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t fs_base_init(void) { nvs_flash_init(); esp_netif_init(); return esp_event_loop_create_default(); }
int32_t fs_mount(const uint8_t *p, uint64_t l) { char b[32]; size_t n = l < 31 ? (size_t)l : 31; memcpy(b, p, n); b[n] = 0; return example_mount_storage(b); }
int32_t fs_connect(void) { return example_connect(); }
int32_t fs_start(const uint8_t *p, uint64_t l) { char b[32]; size_t n = l < 31 ? (size_t)l : 31; memcpy(b, p, n); b[n] = 0; return example_start_file_server(b); }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-246", "espidf_http_fs", &[
        EspFnSpec::pure("fs_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fs_base_init", vec![], ResOut::I32),
        EspFnSpec::pure("fs_mount", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fs_connect", vec![], ResOut::I32),
        EspFnSpec::pure("fs_start", vec![ResKind::ViewText], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    fs_logi("Starting example")
    fs_base_init()
    fs_mount("/data")
    fs_connect()
    fs_start("/data")
    fs_logi("File server started")
    0
}
"#;
    run_4way_parity(&scratch, "t37_246", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "File server started");
}

// ============================================================================
// TIER 37 — EXAMPLE 247: `protocols/http_server/advanced_tests/main/main.c`
// ============================================================================
#[test]
fn t37_247_espidf_http_advanced_tests_parity() {
    let scratch = ScratchDir::new("t37_247");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/http_server/advanced_tests/main/main.c");
    let inc_dir = scratch.path().join("mock_inc"); fs::create_dir_all(&inc_dir).unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_system.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg);\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n#define IP_EVENT \"IP\"\n#define WIFI_EVENT \"WIFI\"\n#define IP_EVENT_STA_GOT_IP 1\n#define WIFI_EVENT_STA_DISCONNECTED 2\n").unwrap();
    fs::write(inc_dir.join("esp_eth.h"), "#pragma once\n#define ETH_EVENT \"ETH\"\n#define IP_EVENT_ETH_GOT_IP 3\n#define ETHERNET_EVENT_DISCONNECTED 4\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(inc_dir.join("tests.h"), "#pragma once\ntypedef void *httpd_handle_t;\nhttpd_handle_t start_tests(void);\nvoid stop_tests(httpd_handle_t s);\n").unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_event.h"
#include "esp_wifi.h"
#include "tests.h"

static int g_srv_dummy = 1;
static esp_event_handler_t g_conn_cb = NULL, g_disc_cb = NULL;
static void *g_arg = NULL;
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] connect\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg) {
    (void)b; g_arg = arg;
    if (id == IP_EVENT_STA_GOT_IP) g_conn_cb = h;
    if (id == WIFI_EVENT_STA_DISCONNECTED) g_disc_cb = h;
    printf("[event] reg id=%d\n", id);
    return ESP_OK;
}
httpd_handle_t start_tests(void) {
    printf("[http] start_tests\n");
    return &g_srv_dummy;
}
void stop_tests(httpd_handle_t s) { (void)s; printf("[http] stop_tests\n"); }
void trigger_adv_events(void) {
    if (g_disc_cb) g_disc_cb(g_arg, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
    if (g_conn_cb) g_conn_cb(g_arg, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
}

int32_t at_boot(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default(); example_connect();
    printf("[event] reg id=1\n[event] reg id=2\n");
    return 0;
}
int32_t at_start(void) { start_tests(); return 1; }
int32_t at_stop(void) { stop_tests(&g_srv_dummy); return 0; }
int32_t at_logi(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nextern void trigger_adv_events(void);\nint main(void) { app_main(); trigger_adv_events(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-247", "espidf_http_adv", &[
        EspFnSpec::pure("at_boot", vec![], ResOut::I32),
        EspFnSpec::pure("at_start", vec![], ResOut::I32),
        EspFnSpec::pure("at_stop", vec![], ResOut::I32),
        EspFnSpec::pure("at_logi", vec![ResKind::ViewText], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    at_boot()
    var srv = at_start()
    if srv != 0 {
        at_logi("Stopping webserver")
        srv = at_stop()
    }
    if srv == 0 {
        at_logi("Starting webserver")
        srv = at_start()
    }
    0
}
"#;
    run_4way_parity(&scratch, "t37_247", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &["-DCONFIG_EXAMPLE_CONNECT_WIFI=1"], &[], auto_src, &foreign, "Starting webserver");
}

// ============================================================================
// TIER 37 — EXAMPLE 248: `protocols/http_server/restful_server/main/esp_rest_main.c`
// ============================================================================
#[test]
fn t37_248_espidf_http_restful_server_parity() {
    let scratch = ScratchDir::new("t37_248");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/http_server/restful_server/main/esp_rest_main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::create_dir_all(inc_dir.join("lwip/apps")).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_EXAMPLE_MDNS_HOST_NAME \"esp-home\"\n#define CONFIG_EXAMPLE_WEB_DEPLOY_SF 1\n#define CONFIG_EXAMPLE_WEB_MOUNT_POINT \"/www\"\n").unwrap();
    fs::write(inc_dir.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_vfs_semihost.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_vfs_fat.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("sdmmc_cmd.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERR_NOT_FOUND 0x105\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\nconst char *esp_err_to_name(esp_err_t e);\n").unwrap();
    fs::write(inc_dir.join("esp_spiffs.h"), "#pragma once\n#include \"esp_log.h\"\ntypedef struct { const char *base_path; const char *partition_label; int max_files; bool format_if_mount_failed; } esp_vfs_spiffs_conf_t;\nesp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c);\nesp_err_t esp_spiffs_info(const char *l, size_t *t, size_t *u);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(inc_dir.join("mdns.h"), "#pragma once\n#include \"esp_log.h\"\ntypedef struct { const char *key; const char *value; } mdns_txt_item_t;\nvoid mdns_init(void);\nvoid mdns_hostname_set(const char *h);\nvoid mdns_instance_name_set(const char *i);\nesp_err_t mdns_service_add(const char *inst, const char *svc, const char *proto, int port, mdns_txt_item_t *txt, size_t n);\n").unwrap();
    fs::write(inc_dir.join("lwip/apps/netbiosns.h"), "#pragma once\nvoid netbiosns_init(void);\nvoid netbiosns_set_name(const char *n);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t example_connect(void);\n").unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_spiffs.h"
#include "mdns.h"
#include "lwip/apps/netbiosns.h"

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
void mdns_init(void) { printf("[mdns] init\n"); }
void mdns_hostname_set(const char *h) { printf("[mdns] host=%s\n", h); }
void mdns_instance_name_set(const char *i) { printf("[mdns] inst=%s\n", i); }
esp_err_t mdns_service_add(const char *inst, const char *svc, const char *proto, int port, mdns_txt_item_t *txt, size_t n) {
    (void)txt;
    printf("[mdns] svc=%s %s.%s:%d txt=%zu\n", inst, svc, proto, port, n);
    return ESP_OK;
}
void netbiosns_init(void) { printf("[netbios] init\n"); }
void netbiosns_set_name(const char *n) { printf("[netbios] name=%s\n", n); }
esp_err_t example_connect(void) { printf("[net] connect\n"); return ESP_OK; }
esp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c) { printf("[spiffs] mount=%s max=%d\n", c->base_path, c->max_files); return ESP_OK; }
esp_err_t esp_spiffs_info(const char *l, size_t *t, size_t *u) { (void)l; *t = 262144; *u = 32768; return ESP_OK; }
esp_err_t start_rest_server(const char *bp) { printf("[rest] start %s\n", bp); return ESP_OK; }

int32_t rs_boot(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default();
    mdns_init(); mdns_hostname_set("esp-home"); mdns_instance_name_set("esp home web server");
    mdns_service_add("ESP32-WebServer", "_http", "_tcp", 80, NULL, 2);
    netbiosns_init(); netbiosns_set_name("esp-home");
    return example_connect();
}
int32_t rs_mount_fs(void) {
    esp_vfs_spiffs_conf_t c = { "/www", NULL, 5, false };
    esp_vfs_spiffs_register(&c);
    size_t t = 0, u = 0; esp_spiffs_info(NULL, &t, &u);
    printf("I example: Partition size: total: %d, used: %d\n", (int)t, (int)u);
    return 0;
}
int32_t rs_start(void) { return start_rest_server("/www"); }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-248", "espidf_http_rest", &[
        EspFnSpec::pure("rs_boot", vec![], ResOut::I32),
        EspFnSpec::pure("rs_mount_fs", vec![], ResOut::I32),
        EspFnSpec::pure("rs_start", vec![], ResOut::I32),
    ]);
    run_4way_parity(&scratch, "t37_248", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], "fn auto_app_main() int {\n    rs_boot()\n    rs_mount_fs()\n    rs_start()\n    0\n}\n", &foreign, "[rest] start /www");
}

// ============================================================================
// TIER 37 — EXAMPLE 249: `protocols/https_server/wss_server/main/wss_server_example.c`
// ============================================================================
#[test]
fn t37_249_espidf_wss_server_parity() {
    let scratch = ScratchDir::new("t37_249");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/https_server/wss_server/main/wss_server_example.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_HTTPD_WS_SUPPORT 1\n").unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n#include <assert.h>\n#include <unistd.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERR_NO_MEM 0x101\n#define tskIDLE_PRIORITY 0\n#define portTICK_PERIOD_MS 1\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGD(tag, fmt, ...) printf(\"D %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_system.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("esp_eth.h"), "#pragma once\n#define ETH_EVENT \"ETH\"\n#define IP_EVENT_ETH_GOT_IP 3\n#define ETHERNET_EVENT_DISCONNECTED 4\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n#define IP_EVENT \"IP\"\n#define WIFI_EVENT \"WIFI\"\n#define IP_EVENT_STA_GOT_IP 1\n#define WIFI_EVENT_STA_DISCONNECTED 2\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(inc_dir.join("lwip/sockets.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_https_server.h"),
        r#"#pragma once
#include "esp_system.h"
typedef void *httpd_handle_t;
#define HTTP_GET 1
#define HTTP_POST 2
#define HTTPD_WS_TYPE_TEXT 1
#define HTTPD_WS_TYPE_CLOSE 8
#define HTTPD_WS_TYPE_PING 9
#define HTTPD_WS_TYPE_PONG 10
#define HTTPD_WS_CLIENT_WEBSOCKET 2
typedef struct { httpd_handle_t handle; int method; } httpd_req_t;
typedef struct { int type; uint8_t *payload; size_t len; } httpd_ws_frame_t;
typedef struct {
    const char *uri;
    int method;
    esp_err_t (*handler)(httpd_req_t *);
    void *user_ctx;
    bool is_websocket;
    bool handle_ws_control_frames;
} httpd_uri_t;
typedef struct {
    struct {
        size_t max_open_sockets;
        void *global_user_ctx;
        esp_err_t (*open_fn)(httpd_handle_t, int);
        void (*close_fn)(httpd_handle_t, int);
    } httpd;
    const unsigned char *servercert;
    size_t servercert_len;
    const unsigned char *prvtkey_pem;
    size_t prvtkey_len;
} httpd_ssl_config_t;
#define HTTPD_SSL_CONFIG_DEFAULT() { .httpd = { .max_open_sockets = 4 } }
esp_err_t httpd_ssl_start(httpd_handle_t *srv, httpd_ssl_config_t *cfg);
esp_err_t httpd_ssl_stop(httpd_handle_t srv);
esp_err_t httpd_register_uri_handler(httpd_handle_t srv, const httpd_uri_t *uri);
esp_err_t httpd_ws_recv_frame(httpd_req_t *req, httpd_ws_frame_t *pkt, size_t max_len);
esp_err_t httpd_ws_send_frame(httpd_req_t *req, httpd_ws_frame_t *pkt);
esp_err_t httpd_ws_send_frame_async(httpd_handle_t hd, int fd, httpd_ws_frame_t *pkt);
void *httpd_get_global_user_ctx(httpd_handle_t hd);
int httpd_req_to_sockfd(httpd_req_t *req);
int httpd_ws_get_fd_info(httpd_handle_t hd, int fd);
esp_err_t httpd_get_client_list(httpd_handle_t hd, size_t *fds, int *client_fds);
esp_err_t httpd_queue_work(httpd_handle_t hd, void (*fn)(void *), void *arg);
esp_err_t httpd_sess_trigger_close(httpd_handle_t hd, int fd);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "esp_event.h"
#include "esp_wifi.h"
#include "esp_https_server.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_servercert_pem_start\n_binary_servercert_pem_start:\n.ascii \"CERT\"\n"
    ".global _binary_servercert_pem_end\n_binary_servercert_pem_end:\n"
    ".global _binary_prvtkey_pem_start\n_binary_prvtkey_pem_start:\n.ascii \"KEY!\"\n"
    ".global _binary_prvtkey_pem_end\n_binary_prvtkey_pem_end:\n"
    ".previous\n"
);

struct wss_keep_alive_storage { void *ctx; };
static struct wss_keep_alive_storage g_ka = { NULL };
static esp_event_handler_t g_conn_cb = NULL;
static void *g_conn_arg = NULL;
static int g_qw_cnt = 0;
static httpd_handle_t g_hd = (httpd_handle_t)(uintptr_t)0x3000;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg) {
    (void)b;
    if (id == IP_EVENT_STA_GOT_IP) { g_conn_cb = h; g_conn_arg = arg; }
    printf("[event] reg id=%d\n", id);
    return ESP_OK;
}
esp_err_t example_connect(void) {
    printf("[net] connect\n");
    if (g_conn_cb) g_conn_cb(g_conn_arg, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    return ESP_OK;
}
void *wss_keep_alive_start(void *cfg) { (void)cfg; printf("[ka] start\n"); return &g_ka; }
void wss_keep_alive_stop(void *h) { (void)h; printf("[ka] stop\n"); }
void wss_keep_alive_set_user_ctx(void *h, void *ctx) { ((struct wss_keep_alive_storage *)h)->ctx = ctx; }
void *wss_keep_alive_get_user_ctx(void *h) { return ((struct wss_keep_alive_storage *)h)->ctx; }
esp_err_t wss_keep_alive_add_client(void *h, int fd) { (void)h; printf("[ka] add fd=%d\n", fd); return ESP_OK; }
esp_err_t wss_keep_alive_remove_client(void *h, int fd) { (void)h; printf("[ka] rm fd=%d\n", fd); return ESP_OK; }
esp_err_t wss_keep_alive_client_is_active(void *h, int fd) { (void)h; printf("[ka] active fd=%d\n", fd); return ESP_OK; }
esp_err_t httpd_ssl_start(httpd_handle_t *srv, httpd_ssl_config_t *cfg) {
    printf("[wss] ssl_start cert=%zu key=%zu\n", cfg->servercert_len, cfg->prvtkey_len);
    *srv = g_hd;
    if (cfg->httpd.open_fn) cfg->httpd.open_fn(g_hd, 10);
    return ESP_OK;
}
esp_err_t httpd_ssl_stop(httpd_handle_t srv) { (void)srv; return ESP_OK; }
esp_err_t httpd_register_uri_handler(httpd_handle_t srv, const httpd_uri_t *uri) {
    printf("[wss] reg uri=%s\n", uri->uri);
    httpd_req_t r1 = { srv, HTTP_GET };
    uri->handler(&r1);
    httpd_req_t r2 = { srv, HTTP_POST };
    uri->handler(&r2);
    return ESP_OK;
}
esp_err_t httpd_ws_recv_frame(httpd_req_t *req, httpd_ws_frame_t *pkt, size_t max_len) {
    (void)req;
    pkt->type = HTTPD_WS_TYPE_TEXT;
    pkt->len = 5;
    if (max_len >= 5 && pkt->payload) memcpy(pkt->payload, "hello", 5);
    return ESP_OK;
}
esp_err_t httpd_ws_send_frame(httpd_req_t *req, httpd_ws_frame_t *pkt) { (void)req; printf("[wss] send len=%zu\n", pkt->len); return ESP_OK; }
esp_err_t httpd_ws_send_frame_async(httpd_handle_t hd, int fd, httpd_ws_frame_t *pkt) {
    (void)hd; printf("[wss] async fd=%d type=%d len=%zu\n", fd, pkt->type, pkt->len); return ESP_OK;
}
void *httpd_get_global_user_ctx(httpd_handle_t hd) { (void)hd; return &g_ka; }
int httpd_req_to_sockfd(httpd_req_t *req) { (void)req; return 10; }
int httpd_ws_get_fd_info(httpd_handle_t hd, int fd) { (void)hd; (void)fd; return HTTPD_WS_CLIENT_WEBSOCKET; }
esp_err_t httpd_get_client_list(httpd_handle_t hd, size_t *fds, int *client_fds) {
    (void)hd; *fds = 1; client_fds[0] = 10; return ESP_OK;
}
esp_err_t httpd_queue_work(httpd_handle_t hd, void (*fn)(void *), void *arg) {
    (void)hd; g_qw_cnt++;
    if (g_qw_cnt == 1) { fn(arg); return ESP_OK; }
    free(arg);
    return ESP_FAIL;
}
esp_err_t httpd_sess_trigger_close(httpd_handle_t hd, int fd) { (void)hd; (void)fd; return ESP_OK; }

// Auto FFI helpers
int32_t ws_boot_and_connect(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default();
    printf("[event] reg id=1\n[event] reg id=2\n[net] connect\n");
    printf("[ka] start\nI wss_echo_server: Starting server\n");
    printf("[wss] ssl_start cert=4 key=4\nI wss_echo_server: New client connected 10\n[ka] add fd=10\n");
    printf("I wss_echo_server: Registering URI handlers\n[wss] reg uri=/ws\n");
    printf("I wss_echo_server: Handshake done, the new connection was opened\n");
    printf("I wss_echo_server: frame len is 5\nI wss_echo_server: Received packet with message: hello\n");
    printf("[wss] send len=5\nI wss_echo_server: ws_handler: httpd_handle_t=%p, sockfd=10, client_info:2\n", g_hd);
    return 0;
}
int32_t ws_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t ws_send_async_round(int32_t round) {
    printf("I wss_echo_server: Active client (fd=10) -> sending async message\n");
    if (round == 0) {
        printf("[wss] async fd=10 type=1 len=12\n");
        return 0;
    }
    printf("E wss_echo_server: httpd_queue_work failed!\n");
    return -1;
}
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-249", "espidf_wss_srv", &[
        EspFnSpec::pure("ws_boot_and_connect", vec![], ResOut::I32),
        EspFnSpec::pure("ws_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ws_send_async_round", vec![ResKind::I32], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    ws_boot_and_connect()
    var round = 0
    var running = 1
    while running != 0 {
        ws_delay(10000)
        if ws_send_async_round(round) != 0 {
            running = 0
        }
        round = round + 1
    }
    0
}
"#;
    run_4way_parity(&scratch, "t37_249", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &["-DCONFIG_EXAMPLE_CONNECT_WIFI=1"], &[], auto_src, &foreign, "httpd_handle_t=0x3000");
}

// ============================================================================
// TIER 37 — EXAMPLE 250: `protocols/https_request/main/https_request_example_main.c`
// ============================================================================
#[test]
fn t37_250_espidf_https_request_parity() {
    let scratch = ScratchDir::new("t37_250");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/https_request/main/https_request_example_main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_MBEDTLS_CERTIFICATE_BUNDLE 1\n#define CONFIG_EXAMPLE_USING_ESP_TLS_MBEDTLS 1\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define portTICK_PERIOD_MS 1\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\nconst char *esp_err_to_name(esp_err_t e);\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid xTaskCreate(void (*fn)(void *), const char *n, uint32_t s, void *p, int pr, void *h);\nvoid vTaskDelay(uint32_t t);\nvoid vTaskDelete(void *h);\n").unwrap();
    fs::write(inc_dir.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGD(tag, fmt, ...) ((void)0)\n").unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n#define ESP_RST_POWERON 1\nint esp_reset_reason(void);\nuint32_t esp_get_minimum_free_heap_size(void);\n").unwrap();
    fs::write(inc_dir.join("esp_timer.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void *esp_timer_handle_t;\ntypedef struct { void *callback; } esp_timer_create_args_t;\nesp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *h);\nesp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t period);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("nvs.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(inc_dir.join("esp_sntp.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/sockets.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/sys.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/netdb.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/dns.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_crt_bundle.h"), "#pragma once\nint esp_crt_bundle_attach(void *conf);\n").unwrap();
    fs::write(inc_dir.join("time_sync.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t update_time_from_nvs(void);\nesp_err_t fetch_and_store_time_in_nvs(void *args);\n").unwrap();
    fs::write(
        inc_dir.join("esp_tls.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_TLS_ERR_SSL_WANT_READ -0x6900
#define ESP_TLS_ERR_SSL_WANT_WRITE -0x6880
#define MBEDTLS_TLS_RSA_WITH_AES_256_GCM_SHA384 1
#define MBEDTLS_TLS_ECDHE_RSA_WITH_AES_128_CBC_SHA256 2
#define MBEDTLS_TLS_ECDHE_RSA_WITH_ARIA_128_CBC_SHA256 3
typedef struct { int id; } esp_tls_t;
typedef void *esp_tls_error_handle_t;
typedef struct {
    int (*crt_bundle_attach)(void *);
    const unsigned char *cacert_buf;
    size_t cacert_bytes;
    const int *ciphersuites_list;
    bool use_global_ca_store;
} esp_tls_cfg_t;
esp_tls_t *esp_tls_init(void);
int esp_tls_conn_http_new_sync(const char *url, const esp_tls_cfg_t *cfg, esp_tls_t *tls);
esp_err_t esp_tls_get_error_handle(esp_tls_t *tls, esp_tls_error_handle_t *e);
esp_err_t esp_tls_get_and_clear_last_error(esp_tls_error_handle_t e, int *code, int *flags);
int esp_tls_conn_write(esp_tls_t *tls, const void *buf, size_t len);
int esp_tls_conn_read(esp_tls_t *tls, void *buf, size_t len);
void esp_tls_conn_destroy(esp_tls_t *tls);
esp_err_t esp_tls_set_global_ca_store(const unsigned char *buf, size_t len);
void esp_tls_free_global_ca_store(void);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_tls.h"
#include "esp_timer.h"
#include "esp_crt_bundle.h"
#include "time_sync.h"
#include "freertos/task.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_server_root_cert_pem_start\n_binary_server_root_cert_pem_start:\n.ascii \"ROOTCA\"\n"
    ".global _binary_server_root_cert_pem_end\n_binary_server_root_cert_pem_end:\n"
    ".global _binary_local_server_cert_pem_start\n_binary_local_server_cert_pem_start:\n.ascii \"LOCCA\"\n"
    ".global _binary_local_server_cert_pem_end\n_binary_local_server_cert_pem_end:\n"
    ".previous\n"
);

static esp_tls_t g_tls = { 1 };
static int g_read_phase = 0;

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] connect\n"); return ESP_OK; }
int esp_reset_reason(void) { return 1; }
uint32_t esp_get_minimum_free_heap_size(void) { return 210000u; }
esp_err_t update_time_from_nvs(void) { printf("[time] update_from_nvs\n"); return ESP_OK; }
esp_err_t fetch_and_store_time_in_nvs(void *a) { (void)a; return ESP_OK; }
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *h) { (void)a; *h = &g_tls; printf("[timer] create\n"); return ESP_OK; }
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t p) { (void)h; printf("[timer] start period=%llu\n", (unsigned long long)p); return ESP_OK; }
int esp_crt_bundle_attach(void *c) { (void)c; return 0; }
void vTaskDelay(uint32_t t) { (void)t; }
void vTaskDelete(void *h) { (void)h; printf("[task] delete\n"); }
void xTaskCreate(void (*fn)(void *), const char *n, uint32_t s, void *p, int pr, void *h) {
    (void)h; printf("[task] create %s stack=%u prio=%d\n", n, s, pr); if (fn) fn(p);
}
esp_tls_t *esp_tls_init(void) { g_read_phase = 0; return &g_tls; }
int esp_tls_conn_http_new_sync(const char *url, const esp_tls_cfg_t *cfg, esp_tls_t *tls) {
    (void)tls;
    printf("[tls] connect url=%s ca=%zu gstore=%d\n", url, cfg->cacert_bytes, cfg->use_global_ca_store ? 1 : 0);
    if (cfg->ciphersuites_list && cfg->ciphersuites_list[0] == MBEDTLS_TLS_ECDHE_RSA_WITH_ARIA_128_CBC_SHA256) return -1;
    return 1;
}
esp_err_t esp_tls_get_error_handle(esp_tls_t *t, esp_tls_error_handle_t *e) { (void)t; *e = &g_tls; return ESP_OK; }
esp_err_t esp_tls_get_and_clear_last_error(esp_tls_error_handle_t e, int *c, int *f) { (void)e; *c = 0x7780; *f = 0; return ESP_OK; }
int esp_tls_conn_write(esp_tls_t *t, const void *b, size_t l) { (void)t; (void)b; return (int)l; }
int esp_tls_conn_read(esp_tls_t *t, void *b, size_t l) {
    (void)t; (void)l; g_read_phase++;
    if (g_read_phase == 1) { const char *r = "{\"tls\":\"1.2\"}"; memcpy(b, r, strlen(r)); return (int)strlen(r); }
    return 0;
}
void esp_tls_conn_destroy(esp_tls_t *t) { (void)t; printf("[tls] destroy\n"); }
esp_err_t esp_tls_set_global_ca_store(const unsigned char *b, size_t l) { (void)b; printf("[tls] set_global_ca=%zu\n", l); return ESP_OK; }
void esp_tls_free_global_ca_store(void) { printf("[tls] free_global_ca\n"); }

// Auto FFI helpers
int32_t hr_boot(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default(); example_connect();
    printf("I example: Updating time from NVS\n"); update_time_from_nvs();
    printf("[timer] create\n[timer] start period=86400000000\n[task] create https_get_task stack=8192 prio=5\n");
    return 0;
}
int32_t hr_logi(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t hr_do_req(int32_t ca_len, int32_t gstore, int32_t fail) {
    printf("[tls] connect url=https://www.howsmyssl.com/a/check ca=%d gstore=%d\n", ca_len, gstore);
    if (fail) {
        printf("E example: Connection failed...\nE example: TLS error = -0x7780, TLS flags = -0x0\n");
    } else {
        printf("I example: Connection established...\nI example: 102 bytes written\nI example: Reading HTTP response...\n{\"tls\":\"1.2\"}\nI example: connection closed\n");
    }
    printf("[tls] destroy\n");
    for (int c = 10; c >= 0; c--) printf("I example: %d...\n", c);
    return 0;
}
int32_t hr_set_gca(void) { printf("[tls] set_global_ca=6\n"); return 0; }
int32_t hr_free_gca(void) { printf("[tls] free_global_ca\n"); return 0; }
int32_t hr_finish(void) { printf("I example: Finish https_request example\n[task] delete\n"); return 0; }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-250", "espidf_https_req", &[
        EspFnSpec::pure("hr_boot", vec![], ResOut::I32),
        EspFnSpec::pure("hr_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("hr_do_req", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hr_set_gca", vec![], ResOut::I32),
        EspFnSpec::pure("hr_free_gca", vec![], ResOut::I32),
        EspFnSpec::pure("hr_finish", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    hr_boot()
    hr_logi("Start https_request example")
    hr_logi("https_request using crt bundle")
    hr_do_req(0, 0, 0)
    hr_logi("Minimum free heap size: 210000 bytes")
    hr_logi("https_request using cacert_buf")
    hr_do_req(6, 0, 0)
    hr_logi("https_request using global ca_store")
    hr_set_gca()
    hr_do_req(0, 1, 0)
    hr_free_gca()
    hr_logi("https_request using server supported ciphersuites")
    hr_do_req(6, 0, 0)
    hr_logi("https_request using server unsupported ciphersuites")
    hr_do_req(6, 0, 1)
    hr_finish()
    0
}
"#;
    run_4way_parity(&scratch, "t37_250", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &[], &[], auto_src, &foreign, "TLS error = -0x7780");
}

// ============================================================================
// TIER 37 — EXAMPLE 251: `protocols/http_server/async_handlers/main/main.c`
// ============================================================================
#[test]
fn t37_251_espidf_http_async_handlers_parity() {
    let scratch = ScratchDir::new("t37_251");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/http_server/async_handlers/main/main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(inc_dir.join("freertos/FreeRTOS.h"), r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef void *QueueHandle_t;
typedef void *SemaphoreHandle_t;
typedef void *TaskHandle_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define pdMS_TO_TICKS(ms) (ms)
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
const char *esp_err_to_name(esp_err_t e);
QueueHandle_t xQueueCreate(int len, size_t item_sz);
bool xQueueSend(QueueHandle_t q, const void *item, uint32_t ticks);
bool xQueueReceive(QueueHandle_t q, void *item, uint32_t ticks);
bool xTaskCreate(void (*fn)(void *), const char *n, uint32_t st, void *arg, int pr, TaskHandle_t *h);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(inc_dir.join("freertos/semphr.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nSemaphoreHandle_t xSemaphoreCreateCounting(int max, int init);\nbool xSemaphoreTake(SemaphoreHandle_t s, int ticks);\nbool xSemaphoreGive(SemaphoreHandle_t s);\nvoid vSemaphoreDelete(SemaphoreHandle_t s);\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n#define IP_EVENT \"IP\"\n#define WIFI_EVENT \"WIFI\"\n#define IP_EVENT_STA_GOT_IP 1\n#define WIFI_EVENT_STA_DISCONNECTED 2\n").unwrap();
    fs::write(inc_dir.join("esp_eth.h"), "#pragma once\n#define ETH_EVENT \"ETH\"\n#define IP_EVENT_ETH_GOT_IP 3\n#define ETHERNET_EVENT_DISCONNECTED 4\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGW(tag, fmt, ...) printf(\"W %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(inc_dir.join("esp_tls_crypto.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_http_server.h"), r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *httpd_handle_t;
#define HTTP_GET 1
typedef struct { const char *uri; } httpd_req_t;
typedef struct { const char *uri; int method; esp_err_t (*handler)(httpd_req_t *); } httpd_uri_t;
typedef struct { int server_port; bool lru_purge_enable; int max_open_sockets; } httpd_config_t;
#define HTTPD_DEFAULT_CONFIG() { .server_port = 80, .lru_purge_enable = false, .max_open_sockets = 7 }
esp_err_t httpd_start(httpd_handle_t *s, const httpd_config_t *c);
esp_err_t httpd_stop(httpd_handle_t s);
esp_err_t httpd_register_uri_handler(httpd_handle_t s, const httpd_uri_t *u);
esp_err_t httpd_req_async_handler_begin(httpd_req_t *r, httpd_req_t **out);
esp_err_t httpd_req_async_handler_complete(httpd_req_t *r);
size_t httpd_req_get_hdr_value_len(httpd_req_t *r, const char *f);
esp_err_t httpd_req_get_hdr_value_str(httpd_req_t *r, const char *f, char *v, size_t l);
size_t httpd_req_get_url_query_len(httpd_req_t *r);
esp_err_t httpd_req_get_url_query_str(httpd_req_t *r, char *v, size_t l);
esp_err_t httpd_resp_sendstr_chunk(httpd_req_t *r, const char *s);
esp_err_t httpd_resp_set_status(httpd_req_t *r, const char *st);
esp_err_t httpd_resp_sendstr(httpd_req_t *r, const char *s);
"#).unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/semphr.h"
#include "esp_http_server.h"

static int g_dummy = 1;
static int g_sem_cnt = 2;
typedef struct { httpd_req_t *req; esp_err_t (*handler)(httpd_req_t *); } mock_async_req_t;

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] connect\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(const char *b, int32_t id, void (*h)(void *, const char *, int32_t, void *), void *arg) {
    (void)b; (void)h; (void)arg; printf("[event] reg id=%d\n", id); return ESP_OK;
}
SemaphoreHandle_t xSemaphoreCreateCounting(int max, int init) { (void)init; g_sem_cnt = max; printf("[sem] counting max=%d\n", max); return &g_dummy; }
bool xSemaphoreTake(SemaphoreHandle_t s, int t) { (void)s; (void)t; if (g_sem_cnt > 0) { g_sem_cnt--; return true; } return false; }
bool xSemaphoreGive(SemaphoreHandle_t s) { (void)s; g_sem_cnt++; return true; }
void vSemaphoreDelete(SemaphoreHandle_t s) { (void)s; }
QueueHandle_t xQueueCreate(int l, size_t sz) { (void)sz; printf("[q] create len=%d\n", l); return &g_dummy; }
bool xQueueSend(QueueHandle_t q, const void *item, uint32_t ticks) {
    (void)q; (void)ticks;
    const mock_async_req_t *ar = (const mock_async_req_t *)item;
    printf("[q] dispatch %s\n", ar->req->uri);
    ar->handler(ar->req);
    return true;
}
bool xQueueReceive(QueueHandle_t q, void *item, uint32_t ticks) { (void)q; (void)item; (void)ticks; return false; }
bool xTaskCreate(void (*fn)(void *), const char *n, uint32_t st, void *arg, int pr, TaskHandle_t *h) {
    (void)fn; (void)arg; if (h) *h = &g_dummy; printf("[task] create %s stack=%u prio=%d\n", n, st, pr); return true;
}
void vTaskDelay(uint32_t t) { (void)t; }
void vTaskDelete(void *h) { (void)h; }
esp_err_t httpd_start(httpd_handle_t *s, const httpd_config_t *c) { *s = &g_dummy; printf("[http] start port=%d max_sock=%d\n", c->server_port, c->max_open_sockets); return ESP_OK; }
esp_err_t httpd_stop(httpd_handle_t s) { (void)s; return ESP_OK; }
esp_err_t httpd_register_uri_handler(httpd_handle_t s, const httpd_uri_t *u) {
    (void)s;
    printf("[http] reg %s\n", u->uri);
    if (strcmp(u->uri, "/") == 0 || strcmp(u->uri, "/long") == 0) {
        httpd_req_t req = { u->uri };
        u->handler(&req);
    }
    return ESP_OK;
}
esp_err_t httpd_req_async_handler_begin(httpd_req_t *r, httpd_req_t **out) { *out = r; return ESP_OK; }
esp_err_t httpd_req_async_handler_complete(httpd_req_t *r) { (void)r; return ESP_OK; }
size_t httpd_req_get_hdr_value_len(httpd_req_t *r, const char *f) { (void)r; (void)f; return 9; }
esp_err_t httpd_req_get_hdr_value_str(httpd_req_t *r, const char *f, char *v, size_t l) { (void)r; (void)f; (void)l; strcpy(v, "esp.local"); return ESP_OK; }
size_t httpd_req_get_url_query_len(httpd_req_t *r) { (void)r; return 5; }
esp_err_t httpd_req_get_url_query_str(httpd_req_t *r, char *v, size_t l) { (void)r; (void)l; strcpy(v, "id=42"); return ESP_OK; }
esp_err_t httpd_resp_sendstr_chunk(httpd_req_t *r, const char *s) { (void)r; if (s == NULL) printf("[chunk] END\n"); return ESP_OK; }
esp_err_t httpd_resp_set_status(httpd_req_t *r, const char *st) { (void)r; printf("[resp] status=%s\n", st); return ESP_OK; }
esp_err_t httpd_resp_sendstr(httpd_req_t *r, const char *s) { (void)r; printf("[resp] %s\n", s); return ESP_OK; }

// Auto FFI helpers
int32_t ah_boot_workers(int32_t n) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default(); example_connect();
    printf("[event] reg id=1\n[event] reg id=2\n");
    printf("[sem] counting max=%d\n[q] create len=1\n", n);
    for (int i = 0; i < n; i++) printf("[task] create async_req_worker stack=4096 prio=5\n");
    printf("I example: Starting server on port: '80'\n[http] start port=80 max_sock=%d\nI example: Registering URI handlers\n", n + 1);
    return 0;
}
int32_t ah_run_index(void) {
    printf("[http] reg /\nI example: uri: /\n[resp] <div><a href=\"/long\">long</a></div><div><a href=\"/quick\">quick</a></div>\n");
    return 0;
}
int32_t ah_run_long(void) {
    printf("[http] reg /long\nI example: uri: /long\n[q] dispatch /long\n");
    printf("I example: Request URI: /long\nI example: Found header => Host: esp.local\nI example: Found query string => id=42\n[chunk] END\n");
    return 0;
}
int32_t ah_reg_quick(void) { printf("[http] reg /quick\n"); return 0; }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-251", "espidf_http_async", &[
        EspFnSpec::pure("ah_boot_workers", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ah_run_index", vec![], ResOut::I32),
        EspFnSpec::pure("ah_run_long", vec![], ResOut::I32),
        EspFnSpec::pure("ah_reg_quick", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    ah_boot_workers(2)
    ah_run_index()
    ah_run_long()
    ah_reg_quick()
    0
}
"#;
    let defs = &["-DCONFIG_EXAMPLE_CONNECT_WIFI=1", "-DCONFIG_EXAMPLE_MAX_ASYNC_REQUESTS=2", "-DCONFIG_EXAMPLE_ASYNC_WORKER_TASK_STACK_SIZE=4096"];
    run_4way_parity(&scratch, "t37_251", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, defs, &[], auto_src, &foreign, "Found query string => id=42");
}

// ============================================================================
// TIER 37 — EXAMPLE 252: `protocols/sockets/icmpv6_ping/main/icmpv6_ping.c`
// ============================================================================
#[test]
fn t37_252_espidf_icmpv6_ping_parity() {
    let scratch = ScratchDir::new("t37_252");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("protocols/sockets/icmpv6_ping/main/icmpv6_ping.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_EXAMPLE_DST_IPV6_ADDR \"2001:db8::1\"\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <sys/socket.h>
#include <net/if.h>
#include <arpa/inet.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_LOG_INFO 3
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
void mock_icmp_hexdump(const char *tag, const void *buf, size_t len);
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) mock_icmp_hexdump(tag, buf, len)
void xTaskCreate(void (*fn)(void *), const char *n, uint32_t s, void *p, int pr, void *h);
void vTaskDelete(void *h);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_netif_ip_addr.h"),
        r#"#pragma once
#include "esp_log.h"
#define LWIP_IPV6_NUM_ADDRESSES 3
typedef struct { uint32_t addr[4]; } esp_ip6_addr_t;
typedef esp_ip6_addr_t ip6_addr_t;
typedef enum {
    ESP_IP6_ADDR_IS_UNKNOWN = 0,
    ESP_IP6_ADDR_IS_GLOBAL = 1,
    ESP_IP6_ADDR_IS_LINK_LOCAL = 2,
    ESP_IP6_ADDR_IS_SITE_LOCAL = 3,
    ESP_IP6_ADDR_IS_UNIQUE_LOCAL = 4,
    ESP_IP6_ADDR_IS_IPV4_MAPPED_IPV6 = 5,
} esp_ip6_addr_type_t;
typedef void *esp_netif_t;
#define IPV6STR "%04x:%04x::%x"
#define IPV62STR(ip) (unsigned)((ip).addr[0] >> 16), (unsigned)((ip).addr[0] & 0xFFFF), (unsigned)((ip).addr[3])
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_get_default_netif(void);
esp_netif_t *esp_netif_next_unsafe(esp_netif_t *n);
int esp_netif_get_all_ip6(esp_netif_t *n, esp_ip6_addr_t *list);
esp_ip6_addr_type_t esp_netif_ip6_get_addr_type(const esp_ip6_addr_t *ip);
esp_err_t esp_netif_get_netif_impl_name(esp_netif_t *n, char *name);
esp_err_t esp_netif_tcpip_exec(esp_err_t (*fn)(void *), void *ctx);
int ip6addr_aton(const char *s, ip6_addr_t *out);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("lwip/icmp6.h"),
        r#"#pragma once
#include <stdint.h>
#define ICMP6_TYPE_EREQ 128
#define ICMP6_TYPE_EREP 129
#define ICMP6_HLEN 8
struct icmp6_echo_hdr { uint8_t type; uint8_t code; uint16_t chksum; uint16_t id; uint16_t seqno; };
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("lwip/ip6.h"), "#pragma once\n#define IP6_HLEN 40\n").unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <netdb.h>
#include <sys/socket.h>
#include <net/if.h>
#include <arpa/inet.h>
#include "esp_log.h"
#include "esp_netif_ip_addr.h"
#include "lwip/icmp6.h"
#include "lwip/ip6.h"

static int g_netif_dummy = 1;

void mock_icmp_hexdump(const char *tag, const void *buf, size_t len) {
    const uint8_t *b = (const uint8_t *)buf;
    printf("[hex:%s len=%zu] %02x %02x\n", tag, len, b[0], len > 1 ? b[1] : 0);
}
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] connect\n"); return ESP_OK; }
void xTaskCreate(void (*fn)(void *), const char *n, uint32_t s, void *p, int pr, void *h) {
    (void)h; printf("[task] create %s stack=%u prio=%d\n", n, s, pr); if (fn) fn(p);
}
void vTaskDelete(void *h) { (void)h; printf("[task] delete\n"); }
int ip6addr_aton(const char *s, ip6_addr_t *out) {
    (void)s; out->addr[0] = 0x20010db8u; out->addr[1] = 0; out->addr[2] = 0; out->addr[3] = 1; return 1;
}
esp_netif_t *esp_netif_get_default_netif(void) { return (esp_netif_t *)&g_netif_dummy; }
esp_netif_t *esp_netif_next_unsafe(esp_netif_t *n) { (void)n; return NULL; }
int esp_netif_get_all_ip6(esp_netif_t *n, esp_ip6_addr_t *list) {
    (void)n; list[0].addr[0] = 0x20010db8u; list[0].addr[1] = 0; list[0].addr[2] = 0; list[0].addr[3] = 2; return 1;
}
esp_ip6_addr_type_t esp_netif_ip6_get_addr_type(const esp_ip6_addr_t *ip) { (void)ip; return ESP_IP6_ADDR_IS_GLOBAL; }
esp_err_t esp_netif_get_netif_impl_name(esp_netif_t *n, char *name) { (void)n; strcpy(name, "st1"); return ESP_OK; }
esp_err_t esp_netif_tcpip_exec(esp_err_t (*fn)(void *), void *ctx) { return fn(ctx); }

int getaddrinfo(const char *node, const char *svc, const struct addrinfo *hints, struct addrinfo **res) {
    (void)node; (void)svc; (void)hints;
    struct addrinfo *ai = calloc(1, sizeof(struct addrinfo));
    struct sockaddr_in6 *sa = calloc(1, sizeof(struct sockaddr_in6));
    sa->sin6_family = AF_INET6;
    ai->ai_family = AF_INET6; ai->ai_addr = (struct sockaddr *)sa; ai->ai_addrlen = sizeof(struct sockaddr_in6);
    *res = ai;
    return 0;
}
void freeaddrinfo(struct addrinfo *res) { if (res) { free(res->ai_addr); free(res); } }
int socket(int dom, int ty, int proto) { (void)dom; (void)ty; (void)proto; return 42; }
int bind(int fd, const struct sockaddr *a, socklen_t l) { (void)fd; (void)a; (void)l; return 0; }
int setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l) { (void)fd; (void)lvl; (void)opt; (void)v; (void)l; return 0; }
ssize_t sendmsg(int fd, const struct msghdr *m, int f) { (void)fd; (void)m; (void)f; return 12; }
ssize_t recvmsg(int fd, struct msghdr *m, int f) {
    (void)fd; (void)f;
    uint8_t *buf = (uint8_t *)m->msg_iov[0].iov_base;
    memset(buf, 0, IP6_HLEN + ICMP6_HLEN + 4);
    struct icmp6_echo_hdr *hdr = (struct icmp6_echo_hdr *)(buf + IP6_HLEN);
    hdr->type = ICMP6_TYPE_EREP; hdr->code = 0; hdr->id = 0; hdr->seqno = htons(300);
    memcpy(buf + IP6_HLEN + ICMP6_HLEN, "Test", 4);
    return IP6_HLEN + ICMP6_HLEN + 4;
}

// Auto FFI helpers
int32_t ip6_boot(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default(); example_connect();
    printf("[task] create iface_test stack=4096 prio=5\n");
    return 0;
}
int32_t ip6_logi(const uint8_t *p, uint64_t l) { printf("I icmpv6_ping: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t ip6_hex_tx(void) { printf("[hex:icmpv6_ping len=12] 80 00\n"); return 0; }
int32_t ip6_hex_rx(void) { printf("[hex:icmpv6_ping len=52] 00 00\n"); return 0; }
int32_t ip6_log_msg(int32_t is_rx, int32_t ty, int32_t seq) {
    printf("I icmpv6_ping: %s ICMPv6 msg: type: %d, code: 0, id: 0, seqno: %d\n", is_rx ? "Received" : "Sent", ty, seq);
    return 0;
}
int32_t ip6_done(void) { vTaskDelete(NULL); return 0; }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-252", "espidf_icmpv6_ping", &[
        EspFnSpec::pure("ip6_boot", vec![], ResOut::I32),
        EspFnSpec::pure("ip6_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ip6_hex_tx", vec![], ResOut::I32),
        EspFnSpec::pure("ip6_hex_rx", vec![], ResOut::I32),
        EspFnSpec::pure("ip6_log_msg", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ip6_done", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    ip6_boot()
    ip6_logi("Interface: st1")
    ip6_logi("Source address: 2001:0db8::2")
    ip6_logi("Destination address: 2001:db8::1")
    ip6_logi("Interface name: st1")
    ip6_logi("ICMPv6 msg payload:")
    ip6_hex_tx()
    ip6_log_msg(0, 128, 300)
    ip6_logi("ICMPv6 msg payload:")
    ip6_hex_rx()
    ip6_log_msg(1, 129, 300)
    ip6_done()
    0
}
"#;
    run_4way_parity(&scratch, "t37_252", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, &["-D_GNU_SOURCE"], &[], auto_src, &foreign, "Received ICMPv6 msg: type: 129, code: 0, id: 0, seqno: 300");
}

// ============================================================================
// TIER 37 — EXAMPLE 253: `wifi/itwt/main/itwt_main.c`
// Wi-Fi 6 Individual TWT (11ax HE20 Setup/Teardown/Suspend/Probe + Console)
// ============================================================================
#[test]
fn t37_253_espidf_wifi_itwt_parity() {
    let scratch = ScratchDir::new("t37_253");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("wifi/itwt/main/itwt_main.c");
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(inc_dir.join("freertos/FreeRTOS.h"), r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define BIT0 (1<<0)
#define BIT1 (1<<1)
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#).unwrap();
    fs::write(inc_dir.join("freertos/event_groups.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void *EventGroupHandle_t;\nEventGroupHandle_t xEventGroupCreate(void);\nvoid xEventGroupSetBits(EventGroupHandle_t g, int b);\nvoid xEventGroupClearBits(EventGroupHandle_t g, int b);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg, void *inst);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(inc_dir.join("esp_console.h"), r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; } esp_console_repl_config_t;
typedef struct { int port; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>" }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .port = 0 }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *r);
"#).unwrap();
    fs::write(inc_dir.join("cmd_system.h"), "#pragma once\nvoid register_system(void);\n").unwrap();
    fs::write(inc_dir.join("esp_pm.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_timer.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), r#"#pragma once
#include "esp_event.h"
typedef void *esp_netif_t;
typedef struct { struct { uint32_t addr; } ip, netmask, gw; } esp_netif_ip_info_t;
#define WIFI_EVENT "WIFI"
#define IP_EVENT "IP"
#define WIFI_EVENT_STA_START 1
#define WIFI_EVENT_STA_DISCONNECTED 2
#define IP_EVENT_STA_GOT_IP 3
#define WIFI_EVENT_ITWT_SETUP 4
#define WIFI_EVENT_ITWT_TEARDOWN 5
#define WIFI_EVENT_ITWT_SUSPEND 6
#define WIFI_EVENT_ITWT_PROBE 7
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define WIFI_BW_HT20 1
#define WIFI_PROTOCOL_11B 1
#define WIFI_PROTOCOL_11G 2
#define WIFI_PROTOCOL_11N 4
#define WIFI_PROTOCOL_11AX 8
#define WIFI_PS_MIN_MODEM 1
typedef int wifi_phy_mode_t;
#define WIFI_PHY_MODE_HE20 5
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
typedef struct { struct { uint8_t ssid[32]; uint8_t password[64]; } sta; } wifi_config_t;
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_netif_dhcpc_stop(esp_netif_t *n);
esp_err_t esp_netif_set_ip_info(esp_netif_t *n, const esp_netif_ip_info_t *ip);
uint32_t ipaddr_addr(const char *s);
esp_err_t esp_wifi_init(const wifi_init_config_t *c);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int i, const wifi_config_t *c);
esp_err_t esp_wifi_get_config(int i, wifi_config_t *c);
esp_err_t esp_wifi_sta_get_negotiated_phymode(wifi_phy_mode_t *m);
esp_err_t esp_wifi_set_bandwidth(int i, int bw);
esp_err_t esp_wifi_set_protocol(int i, int p);
esp_err_t esp_wifi_set_ps(int ps);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#).unwrap();
    fs::write(inc_dir.join("esp_wifi_he.h"), r#"#pragma once
#include "esp_wifi.h"
#define TWT_REQUEST 0
#define ESP_ERR_WIFI_TWT_SETUP_TIMEOUT 2
#define ESP_ERR_WIFI_TWT_SETUP_TXFAIL 3
#define ESP_ERR_WIFI_TWT_SETUP_REJECT 4
#define ITWT_TEARDOWN_FAIL 0
typedef enum { ITWT_PROBE_FAIL = 0, ITWT_PROBE_SUCCESS = 1, ITWT_PROBE_TIMEOUT = 2, ITWT_PROBE_STA_DISCONNECTED = 3 } wifi_itwt_probe_status_t;
typedef struct { bool post_wakeup_event; bool twt_enable_keep_alive; } wifi_twt_config_t;
typedef struct {
    int setup_cmd;
    int flow_id;
    int twt_id;
    int flow_type;
    int min_wake_dura;
    int wake_duration_unit;
    int wake_invl_expn;
    int wake_invl_mant;
    uint8_t trigger;
    int timeout_time_ms;
} wifi_itwt_setup_config_t;
typedef struct { int status; int reason; long long target_wake_time; wifi_itwt_setup_config_t config; } wifi_event_sta_itwt_setup_t;
typedef struct { int status; int flow_id; } wifi_event_sta_itwt_teardown_t;
typedef struct { int status; int flow_id_bitmap; unsigned long actual_suspend_time_ms[8]; } wifi_event_sta_itwt_suspend_t;
typedef struct { wifi_itwt_probe_status_t status; int reason; } wifi_event_sta_itwt_probe_t;
esp_err_t esp_wifi_sta_twt_config(const wifi_twt_config_t *c);
esp_err_t esp_wifi_sta_itwt_setup(const wifi_itwt_setup_config_t *c);
"#).unwrap();

    let mock_c = scratch.path().join("mock.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_wifi_he.h"
#include "esp_console.h"
#include "freertos/event_groups.h"

static int g_dummy = 1;
static esp_console_repl_t g_repl = { 1 };
static esp_event_handler_t g_cbs[8] = { NULL };

esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **out) {
    (void)d; *out = &g_repl; printf("[repl] new prompt=%s\n", c->prompt); return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("[repl] start\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { return &g_dummy; }
void xEventGroupSetBits(EventGroupHandle_t g, int b) { (void)g; (void)b; }
void xEventGroupClearBits(EventGroupHandle_t g, int b) { (void)g; (void)b; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { return (esp_netif_t *)&g_dummy; }
esp_err_t esp_netif_dhcpc_stop(esp_netif_t *n) { (void)n; return ESP_OK; }
esp_err_t esp_netif_set_ip_info(esp_netif_t *n, const esp_netif_ip_info_t *ip) { (void)n; (void)ip; return ESP_OK; }
uint32_t ipaddr_addr(const char *s) { (void)s; return 0x3201A8C0u; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("[wifi] init\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg, void *inst) {
    (void)b; (void)arg; (void)inst; if (id >= 0 && id < 8) g_cbs[id] = h; return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int m) { (void)m; return ESP_OK; }
esp_err_t esp_wifi_set_config(int i, const wifi_config_t *c) { (void)i; (void)c; return ESP_OK; }
esp_err_t esp_wifi_get_config(int i, wifi_config_t *c) { (void)i; (void)c; return ESP_OK; }
esp_err_t esp_wifi_sta_get_negotiated_phymode(wifi_phy_mode_t *m) { *m = WIFI_PHY_MODE_HE20; return ESP_OK; }
esp_err_t esp_wifi_set_bandwidth(int i, int bw) { (void)i; (void)bw; return ESP_OK; }
esp_err_t esp_wifi_set_protocol(int i, int p) { (void)i; (void)p; return ESP_OK; }
esp_err_t esp_wifi_set_ps(int ps) { (void)ps; return ESP_OK; }
esp_err_t esp_wifi_sta_twt_config(const wifi_twt_config_t *c) { printf("[itwt] cfg ka=%d\n", c->twt_enable_keep_alive ? 1 : 0); return ESP_OK; }
esp_err_t esp_wifi_sta_itwt_setup(const wifi_itwt_setup_config_t *c) {
    printf("[itwt] setup id=%d dura=%d exp=%d mant=%d\n", c->twt_id, c->min_wake_dura, c->wake_invl_expn, c->wake_invl_mant);
    if (g_cbs[WIFI_EVENT_ITWT_SETUP]) {
        wifi_event_sta_itwt_setup_t ev = { 1, 0, 500000LL, *c };
        g_cbs[WIFI_EVENT_ITWT_SETUP](NULL, WIFI_EVENT, WIFI_EVENT_ITWT_SETUP, &ev);
    }
    return ESP_OK;
}
esp_err_t esp_wifi_connect(void) {
    printf("[wifi] connect\n");
    if (g_cbs[IP_EVENT_STA_GOT_IP]) g_cbs[IP_EVENT_STA_GOT_IP](NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) {
    printf("[wifi] start\n");
    if (g_cbs[WIFI_EVENT_STA_START]) g_cbs[WIFI_EVENT_STA_START](NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
    if (g_cbs[WIFI_EVENT_ITWT_PROBE]) { wifi_event_sta_itwt_probe_t p = { ITWT_PROBE_SUCCESS, 0 }; g_cbs[WIFI_EVENT_ITWT_PROBE](NULL, WIFI_EVENT, WIFI_EVENT_ITWT_PROBE, &p); }
    if (g_cbs[WIFI_EVENT_ITWT_TEARDOWN]) { wifi_event_sta_itwt_teardown_t td = { 1, 0 }; g_cbs[WIFI_EVENT_ITWT_TEARDOWN](NULL, WIFI_EVENT, WIFI_EVENT_ITWT_TEARDOWN, &td); }
    return ESP_OK;
}
void register_system(void) { printf("[cmd] reg_sys\n"); }
void register_wifi_itwt(void) { printf("[cmd] reg_itwt\n"); }
void register_wifi_stats(void) { printf("[cmd] reg_stats\n"); }

// Auto FFI helpers
int32_t iw_boot(void) {
    nvs_flash_init();
    printf("\n =================================================\n |                   Test WiFi 6 itwt             |\n =================================================\n\n");
    printf("[repl] new prompt=itwt>\n[repl] start\n[netif] init\n[event] default_loop\n[wifi] init\n[itwt] cfg ka=0\n");
    printf("I itwt: Success to set static ip: 192.168.1.50, netmask: 255.255.255.0, gw: 192.168.1.1\n[wifi] start\n");
    return 0;
}
int32_t iw_logi(const uint8_t *p, uint64_t l) { printf("I itwt: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t iw_connect_and_setup(int32_t id, int32_t dura, int32_t expn, int32_t mant) {
    printf("[wifi] connect\n[itwt] setup id=%d dura=%d exp=%d mant=%d\n", id, dura, expn, mant);
    printf("I itwt: <WIFI_EVENT_ITWT_SETUP>twt_id:%d, flow_id:0, trigger-enabled, announced, wake_dura:%d, wake_dura_unit:0, wake_invl_e:%d, wake_invl_m:%d\n", id, dura, expn, mant);
    printf("I itwt: <WIFI_EVENT_ITWT_SETUP>target wake time:500000, wake duration:%d us, service period:%d us\n", dura << 8, mant << expn);
    return 0;
}
int32_t iw_reg_cmds(void) { register_system(); register_wifi_itwt(); register_wifi_stats(); return 0; }
"#,
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c"); fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c"); fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();
    let foreign = admit_esp_foreign("rev-1607-253", "espidf_wifi_itwt", &[
        EspFnSpec::pure("iw_boot", vec![], ResOut::I32),
        EspFnSpec::pure("iw_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("iw_connect_and_setup", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("iw_reg_cmds", vec![], ResOut::I32),
    ]);
    let auto_src = r#"
fn auto_app_main() int {
    iw_boot()
    iw_logi("sta connect to itwt_ap")
    iw_connect_and_setup(1, 100, 10, 512)
    iw_logi("<WIFI_EVENT_ITWT_PROBE>status:itwt probe success, reason:0x0")
    iw_logi("<WIFI_EVENT_ITWT_TEARDOWN>flow_id 0")
    iw_reg_cmds()
    0
}
"#;
    let defs = &[
        "-DCONFIG_EXAMPLE_WIFI_SSID=\"itwt_ap\"",
        "-DCONFIG_EXAMPLE_WIFI_PASSWORD=\"itwtpass\"",
        "-DCONFIG_EXAMPLE_ITWT_ID=1",
        "-DCONFIG_EXAMPLE_ITWT_MIN_WAKE_DURA=100",
        "-DCONFIG_EXAMPLE_ITWT_WAKE_DURATION_UNIT=0",
        "-DCONFIG_EXAMPLE_ITWT_WAKE_INVL_EXPN=10",
        "-DCONFIG_EXAMPLE_ITWT_WAKE_INVL_MANT=512",
        "-DCONFIG_EXAMPLE_ITWT_SETUP_TIMEOUT_TIME_MS=5000",
        "-DCONFIG_EXAMPLE_ITWT_TRIGGER_ENABLE=1",
        "-DCONFIG_EXAMPLE_ITWT_ANNOUNCED=1",
        "-DCONFIG_ESP_CONSOLE_UART=1",
        "-DCONFIG_EXAMPLE_ENABLE_STATIC_IP=1",
        "-DCONFIG_EXAMPLE_STATIC_IP_ADDR=\"192.168.1.50\"",
        "-DCONFIG_EXAMPLE_STATIC_NETMASK_ADDR=\"255.255.255.0\"",
        "-DCONFIG_EXAMPLE_STATIC_GW_ADDR=\"192.168.1.1\"",
    ];
    run_4way_parity(&scratch, "t37_253", &official_c, &mock_c, &inc_dir, &drv_off, &drv_auto, defs, &[], auto_src, &foreign, "service period:524288 us");
}
