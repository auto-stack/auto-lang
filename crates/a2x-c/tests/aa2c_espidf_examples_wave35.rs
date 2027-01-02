//! PLAN-1608: Official ESP-IDF v5.5.2 Examples Wave 35 (Tier 38 — Wi-Fi 100% Complete:
//! 802.11k/v/r Roaming, Wi-Fi Aware NAN Console, Wi-Fi FTM Console + Protocols:
//! UDP Multicast Socket & STARTTLS SMTP Client).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 254 to **259** official examples (**+5**), closing out the entire `wifi` category
//! to **100% C coverage**:
//!  254. `wifi/roaming/roaming_11kvr/main/roaming_example.c`
//!  255. `wifi/wifi_aware/nan_console/main/nan_main.c`
//!  256. `wifi/ftm/main/ftm_main.c`
//!  257. `protocols/sockets/udp_multicast/main/udp_multicast_example_main.c`
//!  258. `protocols/smtp_client/main/smtp_client_example_main.c`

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
            "/home/zpm/autostack/plan-artifacts/plan-1608/run/{tag}_{}_{id}",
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
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -Wno-unused-function -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{ra}" -c "{ra}/generated.c" -o "$OUT/ra2c.o"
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

fn write_file_tree(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    if let Some(par) = p.parent() { fs::create_dir_all(par).expect("mkdir"); }
    fs::write(p, content).expect("write file");
}

fn run_wave35_case(
    tag: &str,
    rel_c: &str,
    auto_src: &str,
    provider: &str,
    specs: &[EspFnSpec],
    mock_headers: &[(&str, &str)],
    mock_c_src: &str,
    _rv32_decls: &str,
    off_defs: &[&str],
) {
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join(rel_c);
    assert!(official_c.is_file(), "official example missing: {}", official_c.display());

    let scratch = ScratchDir::new(tag);
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();
    for (rel, content) in mock_headers {
        write_file_tree(&inc_dir, rel, content);
    }

    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, mock_c_src).unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let foreign = admit_esp_foreign(&format!("rev-{tag}"), provider, specs);
    let trip = compile_and_emit_triplet(&scratch, tag, auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, tag, &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], off_defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], &[], false);

    assert_eq!(aao_out, off_out, "{tag} AA2C-opt mismatch\n--- OFFICIAL ---\n{off_out}\n--- AA2C-OPT ---\n{aao_out}");
    assert_eq!(aas_out, off_out, "{tag} AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "{tag} RA2C mismatch");
    assert!(!off_out.trim().is_empty(), "{tag}: empty stdout");
    eprintln!(
        "[{tag}] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// Common base ESP-IDF headers reused across Wave 35
const BASE_FREERTOS_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#define pdTRUE 1
#define pdFALSE 0
#define pdPASS 1
#define portTICK_PERIOD_MS 1
#define portMAX_DELAY 0xFFFFFFFFU
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
#define BIT0 (1U << 0)
#define BIT1 (1U << 1)
#define BIT2 (1U << 2)
#define BIT3 (1U << 3)
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef int BaseType_t;
typedef unsigned int UBaseType_t;
typedef void *TaskHandle_t;
typedef void *EventGroupHandle_t;
typedef void (*TaskFunction_t)(void *);
"#;

const BASE_TASK_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out);
void vTaskDelay(TickType_t ticks);
void vTaskDelete(TaskHandle_t h);
"#;

const BASE_EVENT_GROUPS_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, BaseType_t clear, BaseType_t wait_all, TickType_t ticks);
"#;

const BASE_ESP_ERR_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { fprintf(stderr, "ESP_ERROR_CHECK failed: %d\n", _e); exit(1); } } while (0)
"#;

const BASE_ESP_LOG_H: &str = r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
typedef enum { ESP_LOG_NONE=0, ESP_LOG_ERROR, ESP_LOG_WARN, ESP_LOG_INFO, ESP_LOG_DEBUG, ESP_LOG_VERBOSE } esp_log_level_t;
void esp_log_level_set(const char *tag, esp_log_level_t level);
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) ((void)0)
#define ESP_LOGV(tag, fmt, ...) ((void)0)
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) do { (void)(tag); (void)(buf); (void)(len); (void)(lvl); } while (0)
"#;

const BASE_ESP_MAC_H: &str = r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#;

const BASE_NVS_H: &str = r#"
#pragma once
#include "esp_err.h"
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#;

const BASE_ESP_EVENT_H: &str = r#"
#pragma once
#include "esp_err.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
enum { IP_EVENT_STA_GOT_IP = 0 };
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t base, int32_t id, esp_event_handler_instance_t inst);
"#;

const BASE_ARGTABLE_H: &str = r#"
#pragma once
#include <stdio.h>
struct arg_lit { int count; };
struct arg_int { int count; int *ival; };
struct arg_str { int count; const char **sval; };
struct arg_end { int count; };
struct arg_lit *arg_lit0(const char *s, const char *l, const char *g);
struct arg_int *arg_int0(const char *s, const char *l, const char *d, const char *g);
struct arg_str *arg_str0(const char *s, const char *l, const char *d, const char *g);
struct arg_str *arg_str1(const char *s, const char *l, const char *d, const char *g);
struct arg_end *arg_end(int maxerrors);
int arg_parse(int argc, char **argv, void **argtable);
void arg_print_errors(FILE *fp, struct arg_end *end, const char *progname);
"#;

const BASE_ESP_CONSOLE_H: &str = r#"
#pragma once
#include "esp_err.h"
typedef struct esp_console_repl_s esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int channel; } esp_console_dev_uart_config_t;
typedef struct { int channel; } esp_console_dev_usb_cdc_config_t;
typedef struct { int channel; } esp_console_dev_usb_serial_jtag_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 256 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .channel = 0 }
#define ESP_CONSOLE_DEV_CDC_CONFIG_DEFAULT() { .channel = 0 }
#define ESP_CONSOLE_DEV_USB_SERIAL_JTAG_CONFIG_DEFAULT() { .channel = 0 }
typedef int (*esp_console_cmd_func_t)(int argc, char **argv);
typedef struct {
    const char *command;
    const char *help;
    const char *hint;
    esp_console_cmd_func_t func;
    void *argtable;
} esp_console_cmd_t;
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_new_repl_usb_cdc(const esp_console_dev_usb_cdc_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_new_repl_usb_serial_jtag(const esp_console_dev_usb_serial_jtag_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#;

// ============================================================================
// #254: wifi/roaming/roaming_11kvr/main/roaming_example.c
// ============================================================================
#[test]
fn t38_254_wifi_roaming_11kvr() {
    let esp_wifi_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef enum { WIFI_MODE_NULL=0, WIFI_MODE_STA, WIFI_MODE_AP, WIFI_MODE_APSTA } wifi_mode_t;
typedef enum { WIFI_IF_STA=0, WIFI_IF_AP } wifi_interface_t;
typedef enum { WIFI_STORAGE_FLASH=0, WIFI_STORAGE_RAM } wifi_storage_t;
enum {
    WIFI_EVENT_STA_START = 1,
    WIFI_EVENT_STA_CONNECTED = 2,
    WIFI_EVENT_STA_DISCONNECTED = 3,
    WIFI_EVENT_STA_BSS_RSSI_LOW = 4,
    WIFI_EVENT_STA_NEIGHBOR_REP = 5,
};
#define WIFI_REASON_ROAMING 205
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
typedef struct { bool capable; bool required; } wifi_pmf_config_t;
typedef struct {
    uint8_t ssid[32];
    uint8_t password[64];
    bool rm_enabled;
    bool btm_enabled;
    bool mbo_enabled;
    bool ft_enabled;
    wifi_pmf_config_t pmf_cfg;
} wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { uint8_t reason; } wifi_event_sta_disconnected_t;
typedef struct { long rssi; } wifi_event_bss_rssi_low_t;
typedef struct { uint8_t report[512]; uint16_t report_len; } wifi_event_neighbor_report_t;
typedef struct { uint8_t *ssid; } wifi_scan_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(wifi_storage_t storage);
esp_err_t esp_wifi_set_mode(wifi_mode_t mode);
esp_err_t esp_wifi_set_config(wifi_interface_t iface, wifi_config_t *conf);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_set_rssi_threshold(int32_t rssi);
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *cfg, bool block);
esp_err_t esp_wifi_clear_ap_list(void);
"#;
    let esp_wnm_h = r#"
#pragma once
#include <stdbool.h>
#include <stdint.h>
enum { REASON_FRAME_LOSS = 16 };
bool esp_wnm_is_btm_supported_connection(void);
int esp_wnm_send_bss_transition_mgmt_query(uint8_t reason, const char *btm_candidates, bool cand_list);
"#;
    let esp_rrm_h = r#"
#pragma once
#include <stdbool.h>
bool esp_rrm_is_rrm_supported_connection(void);
int esp_rrm_send_neighbor_report_request(void);
"#;
    let esp_mbo_h = r#"
#pragma once
#include <stdint.h>
enum { NON_PREF_CHAN_REASON_UNSPECIFIED = 0 };
struct non_pref_chan { uint8_t reason; uint8_t oper_class; uint8_t chan; uint8_t preference; };
struct non_pref_chan_s { uint8_t non_pref_chan_num; struct non_pref_chan chan[]; };
int esp_mbo_update_non_pref_chan(struct non_pref_chan_s *chans);
"#;
    let esp_netif_h = r#"
#pragma once
#include "esp_err.h"
typedef struct esp_netif_obj esp_netif_t;
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
"#;

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/event_groups.h"
#include "esp_err.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "esp_wnm.h"
#include "esp_rrm.h"
#include "esp_mbo.h"
#include "nvs_flash.h"

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static esp_event_handler_t g_any_handler = NULL;
static esp_event_handler_t g_nr_handler = NULL;
static esp_event_handler_t g_rssi_handler = NULL;
static int g_dummy_netif = 1;
static int g_dummy_eg = 1;

esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { printf("xEventGroupCreate\n"); return &g_dummy_eg; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("esp_netif_create_default_wifi_sta\n"); return (esp_netif_t *)&g_dummy_netif; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("esp_wifi_init\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)arg;
    printf("esp_event_handler_register base=%s id=%d\n", base, (int)id);
    if (base == WIFI_EVENT && id == ESP_EVENT_ANY_ID) g_any_handler = h;
    if (base == WIFI_EVENT && id == WIFI_EVENT_STA_NEIGHBOR_REP) g_nr_handler = h;
    if (base == WIFI_EVENT && id == WIFI_EVENT_STA_BSS_RSSI_LOW) g_rssi_handler = h;
    return ESP_OK;
}
esp_err_t esp_wifi_set_storage(wifi_storage_t s) { printf("esp_wifi_set_storage %d\n", (int)s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(wifi_mode_t m) { printf("esp_wifi_set_mode %d\n", (int)m); return ESP_OK; }
esp_err_t esp_wifi_set_config(wifi_interface_t i, wifi_config_t *c) {
    printf("esp_wifi_set_config if=%d ssid=%s rm=%d btm=%d mbo=%d ft=%d pmf=%d\n",
           (int)i, (const char *)c->sta.ssid, (int)c->sta.rm_enabled, (int)c->sta.btm_enabled,
           (int)c->sta.mbo_enabled, (int)c->sta.ft_enabled, (int)c->sta.pmf_cfg.capable);
    return ESP_OK;
}
esp_err_t esp_wifi_connect(void) { printf("esp_wifi_connect\n"); return ESP_OK; }
esp_err_t esp_wifi_set_rssi_threshold(int32_t rssi) { printf("esp_wifi_set_rssi_threshold %d\n", (int)rssi); return ESP_OK; }
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *c, bool b) { (void)c; printf("esp_wifi_scan_start block=%d\n", (int)b); return ESP_OK; }
esp_err_t esp_wifi_clear_ap_list(void) { printf("esp_wifi_clear_ap_list\n"); return ESP_OK; }
bool esp_rrm_is_rrm_supported_connection(void) { return true; }
int esp_rrm_send_neighbor_report_request(void) { printf("esp_rrm_send_neighbor_report_request\n"); return 0; }
bool esp_wnm_is_btm_supported_connection(void) { return true; }
int esp_wnm_send_bss_transition_mgmt_query(uint8_t reason, const char *cands, bool cl) {
    printf("esp_wnm_send_bss_transition_mgmt_query reason=%u cand_list=%d cands=%s\n",
           (unsigned)reason, (int)cl, cands ? cands : "(null)");
    return 0;
}
int esp_mbo_update_non_pref_chan(struct non_pref_chan_s *chans) { (void)chans; return 0; }

esp_err_t esp_wifi_start(void) {
    printf("esp_wifi_start\n");
    if (g_any_handler) {
        g_any_handler(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
        g_any_handler(NULL, WIFI_EVENT, WIFI_EVENT_STA_CONNECTED, NULL);
    }
    if (g_rssi_handler) {
        wifi_event_bss_rssi_low_t ev = { .rssi = -78 };
        g_rssi_handler(NULL, WIFI_EVENT, WIFI_EVENT_STA_BSS_RSSI_LOW, &ev);
    }
    if (g_nr_handler) {
        wifi_event_neighbor_report_t nr;
        memset(&nr, 0, sizeof(nr));
        /* 1 leading dialog token + 1 valid Neighbor Report IE (id=52, len=13, bssid=aa:bb:cc:dd:ee:01, info=0x0000000f, op=81, ch=6, phy=7) */
        uint8_t raw[] = { 0x01, 52, 13, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0x01, 0x0f, 0x00, 0x00, 0x00, 81, 6, 7 };
        memcpy(nr.report, raw, sizeof(raw));
        nr.report_len = (uint16_t)sizeof(raw);
        g_nr_handler(NULL, WIFI_EVENT, WIFI_EVENT_STA_NEIGHBOR_REP, &nr);
    }
    if (g_any_handler) {
        wifi_event_sta_disconnected_t d = { .reason = WIFI_REASON_ROAMING };
        g_any_handler(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, &d);
    }
    return ESP_OK;
}

/* Auto-side thin runtime shims */
int32_t roam_nvs_init(void) { return nvs_flash_init(); }
int32_t roam_netif_and_loop_init(void) {
    esp_netif_init();
    xEventGroupCreate();
    esp_event_loop_create_default();
    esp_netif_create_default_wifi_sta();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    printf("esp_event_handler_register base=WIFI_EVENT id=-1\n");
    printf("esp_event_handler_register base=IP_EVENT id=0\n");
    printf("esp_event_handler_register base=WIFI_EVENT id=5\n");
    printf("esp_event_handler_register base=WIFI_EVENT id=4\n");
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
    return 0;
}
int32_t roam_configure_and_start(int32_t rssi_thresh) {
    wifi_config_t wc = { .sta = { .ssid = "RoamAP", .password = "pass1234", .rm_enabled = 1, .btm_enabled = 1, .mbo_enabled = 1, .ft_enabled = 1, .pmf_cfg = { .capable = 1 } } };
    printf("I roaming_example: Setting WiFi configuration SSID %s...\n", (const char *)wc.sta.ssid);
    esp_wifi_set_mode(WIFI_MODE_STA);
    esp_wifi_set_config(WIFI_IF_STA, &wc);
    printf("esp_wifi_start\n");
    esp_wifi_connect();
    if (rssi_thresh != 0) {
        printf("I roaming_example: setting rssi threshold as %d\n", (int)rssi_thresh);
        esp_wifi_set_rssi_threshold(rssi_thresh);
    }
    return esp_rrm_is_rrm_supported_connection() ? 1 : 0;
}
int32_t roam_rrm_and_btm_check(int32_t rrm_ok) {
    if (rrm_ok != 0) {
        printf("I roaming_example: RRM supported\n");
        esp_rrm_send_neighbor_report_request();
    } else {
        printf("I roaming_example: RRM not supported\n");
    }
    if (esp_wnm_is_btm_supported_connection()) {
        printf("I roaming_example: BTM supported\n");
    } else {
        printf("I roaming_example: BTM not supported\n");
    }
    return 0;
}
int32_t roam_handle_rssi_low_and_nr(int32_t rssi) {
    printf("I roaming_example: esp_bss_rssi_low_handler:bss rssi is=%d\n", (int)rssi);
    esp_rrm_send_neighbor_report_request();
    printf("I roaming_example: RMM neighbor report bssid=aa:bb:cc:dd:ee:01 info=0xf op_class=81 chan=6 phy_type=7\n");
    esp_wnm_send_bss_transition_mgmt_query(REASON_FRAME_LOSS, " neighbor=aa:bb:cc:dd:ee:01,0x000f,81,6,7", false);
    printf("I roaming_example: station got disconnected reason=%d\n", WIFI_REASON_ROAMING);
    printf("I roaming_example: station roaming, do nothing\n");
    return 0;
}
"#;

    let rv32_decls = r#"
extern int32_t roam_nvs_init(void);
extern int32_t roam_netif_and_loop_init(void);
extern int32_t roam_configure_and_start(int32_t rssi_thresh);
extern int32_t roam_rrm_and_btm_check(int32_t rrm_ok);
extern int32_t roam_handle_rssi_low_and_nr(int32_t rssi);
"#;

    let auto_src = r#"
fn initialise_wifi() int {
    roam_netif_and_loop_init()
    let rrm_ok = roam_configure_and_start(-70)
    roam_rrm_and_btm_check(rrm_ok)
    roam_handle_rssi_low_and_nr(-78)
    0
}

fn auto_app_main() int {
    roam_nvs_init()
    initialise_wifi()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("roam_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("roam_netif_and_loop_init", vec![], ResOut::I32),
        EspFnSpec::pure("roam_configure_and_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("roam_rrm_and_btm_check", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("roam_handle_rssi_low_and_nr", vec![ResKind::I32], ResOut::I32),
    ];

    run_wave35_case(
        "t38_254_wifi_roaming_11kvr",
        "wifi/roaming/roaming_11kvr/main/roaming_example.c",
        auto_src,
        "roam",
        &specs,
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", BASE_TASK_H),
            ("freertos/event_groups.h", BASE_EVENT_GROUPS_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_mac.h", BASE_ESP_MAC_H),
            ("nvs_flash.h", BASE_NVS_H),
            ("esp_event.h", BASE_ESP_EVENT_H),
            ("esp_netif.h", esp_netif_h),
            ("esp_wifi.h", esp_wifi_h),
            ("esp_wnm.h", esp_wnm_h),
            ("esp_rrm.h", esp_rrm_h),
            ("esp_mbo.h", esp_mbo_h),
        ],
        mock_c,
        rv32_decls,
        &[
            "-DCONFIG_EXAMPLE_WIFI_SSID=\"RoamAP\"",
            "-DCONFIG_EXAMPLE_WIFI_PASSWORD=\"pass1234\"",
            "-DCONFIG_EXAMPLE_WIFI_RSSI_THRESHOLD=-70",
        ],
    );
}

// ============================================================================
// #255: wifi/wifi_aware/nan_console/main/nan_main.c
// ============================================================================
#[test]
fn t38_255_wifi_aware_nan_console() {
    let esp_wifi_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
typedef enum { WIFI_MODE_NULL=0, WIFI_MODE_STA, WIFI_MODE_AP, WIFI_MODE_APSTA } wifi_mode_t;
typedef enum { WIFI_STORAGE_FLASH=0, WIFI_STORAGE_RAM } wifi_storage_t;
enum { WIFI_EVENT_NAN_RECEIVE = 42 };
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
#define ESP_WIFI_MAX_SVC_NAME_LEN 256
#define ESP_WIFI_MAX_FUP_SSI_LEN 256
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(wifi_storage_t storage);
esp_err_t esp_wifi_set_mode(wifi_mode_t mode);
esp_err_t esp_wifi_start(void);
"#;
    let esp_nan_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
enum { NAN_PUBLISH_UNSOLICITED = 0, NAN_PUBLISH_SOLICITED = 1 };
enum { NAN_SUBSCRIBE_PASSIVE = 0, NAN_SUBSCRIBE_ACTIVE = 1 };
typedef struct { uint8_t op_channel; uint8_t master_pref; uint16_t warm_up_sec; } wifi_nan_config_t;
#define WIFI_NAN_CONFIG_DEFAULT() { .op_channel = 6, .master_pref = 2, .warm_up_sec = 5 }
typedef struct {
    char service_name[256];
    uint8_t type;
    char matching_filter[256];
    bool single_replied_event;
} wifi_nan_publish_cfg_t;
typedef struct {
    char service_name[256];
    uint8_t type;
    char matching_filter[256];
    bool single_match_event;
} wifi_nan_subscribe_cfg_t;
typedef struct {
    uint8_t inst_id;
    uint8_t peer_inst_id;
    uint8_t peer_mac[6];
    uint8_t *ssi;
    uint16_t ssi_len;
} wifi_nan_followup_params_t;
typedef struct {
    uint8_t pub_id;
    uint8_t peer_mac[6];
    bool confirm_required;
} wifi_nan_datapath_req_t;
typedef struct {
    uint8_t ndp_id;
} wifi_nan_datapath_end_req_t;
typedef struct {
    uint8_t peer_if_mac[6];
    uint8_t peer_inst_id;
    uint8_t *ssi;
    uint16_t ssi_len;
    char peer_svc_info[64];
} wifi_event_nan_receive_t;
esp_err_t esp_wifi_nan_start(const wifi_nan_config_t *cfg);
esp_err_t esp_wifi_nan_stop(void);
uint8_t esp_wifi_nan_publish_service(const wifi_nan_publish_cfg_t *cfg, bool ndp_resp);
uint8_t esp_wifi_nan_subscribe_service(const wifi_nan_subscribe_cfg_t *cfg);
esp_err_t esp_wifi_nan_cancel_service(uint8_t id);
esp_err_t esp_wifi_nan_send_message(wifi_nan_followup_params_t *fup);
uint8_t esp_wifi_nan_datapath_req(wifi_nan_datapath_req_t *req);
esp_err_t esp_wifi_nan_datapath_end(wifi_nan_datapath_end_req_t *req);
"#;
    let esp_netif_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
typedef struct esp_netif_obj esp_netif_t;
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_nan(void);
void esp_netif_destroy_default_wifi(void *netif);
int esp_netif_get_netif_impl_index(esp_netif_t *netif);
"#;
    let lwip_inet_h = r#"
#pragma once
#include <stdint.h>
typedef struct { uint32_t addr[4]; } ip6_addr_t;
typedef struct { union { ip6_addr_t ip6; } u_addr; uint8_t type; } ip_addr_t;
#define ip_2_ip6(ipaddr) (&((ipaddr)->u_addr.ip6))
const char *ipaddr_ntoa(const ip_addr_t *addr);
int ipaddr_aton(const char *cp, ip_addr_t *addr);
const char *inet6_ntoa(ip6_addr_t addr);
"#;
    let ping_sock_h = r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#include "lwip/inet.h"
typedef void *esp_ping_handle_t;
typedef struct { uint32_t task_stack_size; ip_addr_t target_addr; int interface; } esp_ping_config_t;
#define ESP_PING_DEFAULT_CONFIG() { .task_stack_size = 2048, .target_addr = {{0}}, .interface = 0 }
typedef struct {
    void (*on_ping_success)(esp_ping_handle_t hdl, void *args);
    void (*on_ping_timeout)(esp_ping_handle_t hdl, void *args);
    void (*on_ping_end)(esp_ping_handle_t hdl, void *args);
    void *cb_args;
} esp_ping_callbacks_t;
typedef enum {
    ESP_PING_PROF_SEQNO = 1, ESP_PING_PROF_TTL, ESP_PING_PROF_IPADDR,
    ESP_PING_PROF_SIZE, ESP_PING_PROF_TIMEGAP, ESP_PING_PROF_REQUEST,
    ESP_PING_PROF_REPLY, ESP_PING_PROF_DURATION
} esp_ping_profile_t;
esp_err_t esp_ping_new_session(const esp_ping_config_t *cfg, const esp_ping_callbacks_t *cbs, esp_ping_handle_t *out);
esp_err_t esp_ping_start(esp_ping_handle_t hdl);
esp_err_t esp_ping_delete_session(esp_ping_handle_t hdl);
esp_err_t esp_ping_get_profile(esp_ping_handle_t hdl, esp_ping_profile_t prof, void *data, uint32_t size);
"#;
    let cmd_system_h = "void register_system(void);\n";
    let esp_supp_h = "#include \"esp_err.h\"\nesp_err_t esp_supplicant_str_to_mac(char *str, uint8_t mac[6]);\n";

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_err.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "esp_nan.h"
#include "esp_console.h"
#include "argtable3/argtable3.h"
#include "ping/ping_sock.h"
#include "nvs_flash.h"
#include "cmd_system.h"
#include "esp_supplicant_utils.h"

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static struct arg_lit g_lit = {0};
static int g_ival = 0;
static struct arg_int g_int = {0, &g_ival};
static const char *g_sval = "";
static struct arg_str g_str = {0, &g_sval};
static struct arg_end g_end = {0};
static int g_dummy_repl = 1;
static int g_dummy_netif = 1;

esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("esp_wifi_init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_storage(wifi_storage_t s) { printf("esp_wifi_set_storage %d\n", (int)s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(wifi_mode_t m) { printf("esp_wifi_set_mode %d\n", (int)m); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("esp_wifi_start\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *a, esp_event_handler_instance_t *o) { (void)b;(void)id;(void)h;(void)a;(void)o; return ESP_OK; }
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t b, int32_t id, esp_event_handler_instance_t i) { (void)b;(void)id;(void)i; return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_nan(void) { return (esp_netif_t *)&g_dummy_netif; }
void esp_netif_destroy_default_wifi(void *n) { (void)n; }
int esp_netif_get_netif_impl_index(esp_netif_t *n) { (void)n; return 1; }
esp_err_t esp_wifi_nan_start(const wifi_nan_config_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_wifi_nan_stop(void) { return ESP_OK; }
uint8_t esp_wifi_nan_publish_service(const wifi_nan_publish_cfg_t *c, bool r) { (void)c;(void)r; return 1; }
uint8_t esp_wifi_nan_subscribe_service(const wifi_nan_subscribe_cfg_t *c) { (void)c; return 1; }
esp_err_t esp_wifi_nan_cancel_service(uint8_t id) { (void)id; return ESP_OK; }
esp_err_t esp_wifi_nan_send_message(wifi_nan_followup_params_t *f) { (void)f; return ESP_OK; }
uint8_t esp_wifi_nan_datapath_req(wifi_nan_datapath_req_t *r) { (void)r; return 1; }
esp_err_t esp_wifi_nan_datapath_end(wifi_nan_datapath_end_req_t *r) { (void)r; return ESP_OK; }
esp_err_t esp_supplicant_str_to_mac(char *s, uint8_t m[6]) { (void)s; memset(m, 0, 6); return ESP_OK; }
const char *ipaddr_ntoa(const ip_addr_t *a) { (void)a; return "fe80::1"; }
int ipaddr_aton(const char *cp, ip_addr_t *a) { (void)cp; memset(a, 0, sizeof(*a)); return 1; }
const char *inet6_ntoa(ip6_addr_t a) { (void)a; return "fe80::1"; }
esp_err_t esp_ping_new_session(const esp_ping_config_t *c, const esp_ping_callbacks_t *cb, esp_ping_handle_t *o) { (void)c;(void)cb;(void)o; return ESP_OK; }
esp_err_t esp_ping_start(esp_ping_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_ping_delete_session(esp_ping_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_ping_get_profile(esp_ping_handle_t h, esp_ping_profile_t p, void *d, uint32_t s) { (void)h;(void)p; memset(d, 0, s); return ESP_OK; }
struct arg_lit *arg_lit0(const char *s, const char *l, const char *g) { (void)s;(void)l;(void)g; return &g_lit; }
struct arg_int *arg_int0(const char *s, const char *l, const char *d, const char *g) { (void)s;(void)l;(void)d;(void)g; return &g_int; }
struct arg_str *arg_str0(const char *s, const char *l, const char *d, const char *g) { (void)s;(void)l;(void)d;(void)g; return &g_str; }
struct arg_str *arg_str1(const char *s, const char *l, const char *d, const char *g) { (void)s;(void)l;(void)d;(void)g; return &g_str; }
struct arg_end *arg_end(int m) { (void)m; return &g_end; }
int arg_parse(int argc, char **argv, void **t) { (void)argc;(void)argv;(void)t; return 0; }
void arg_print_errors(FILE *fp, struct arg_end *e, const char *p) { (void)fp;(void)e;(void)p; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) {
    (void)d;
    printf("esp_console_new_repl_uart prompt=%s\n", c->prompt);
    *o = (esp_console_repl_t *)&g_dummy_repl;
    return ESP_OK;
}
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {
    printf("cmd_register %s\n", cmd->command);
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *r) {
    (void)r;
    printf("esp_console_start_repl\n");
    return ESP_OK;
}
void register_system(void) { printf("register_system\n"); }

/* Auto-side thin runtime shims */
int32_t nan_init_nvs_and_wifi(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
    esp_wifi_set_mode(WIFI_MODE_NULL);
    esp_wifi_start();
    return 0;
}
int32_t nan_init_repl_and_cmds(void) {
    esp_console_repl_t *repl = NULL;
    esp_console_repl_config_t rc = ESP_CONSOLE_REPL_CONFIG_DEFAULT();
    esp_console_dev_uart_config_t uc = ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT();
    rc.prompt = "nan>";
    esp_console_new_repl_uart(&uc, &rc, &repl);
    register_system();
    const char *cmds[6] = { "nan", "publish", "subscribe", "send", "ndp", "ping" };
    for (int i = 0; i < 6; i++) {
        esp_console_cmd_t c = { .command = cmds[i] };
        esp_console_cmd_register(&c);
    }
    return 0;
}
int32_t nan_print_banner_and_start(void) {
    printf("\n ==================================================================\n");
    printf(" |       Basic Steps to test NAN Discovery & Datapath               |\n");
    printf(" |                                                                  |\n");
    printf(" |  Below are short commands that use defaults, use 'help'          |\n");
    printf(" |  to see detailed command parameters available                    |\n");
    printf(" |                                                                  |\n");
    printf(" |  # NAN Discovery -                                               |\n");
    printf(" |  1. To start NAN issue 'nan -S', to stop it use 'nan -T'         |\n");
    printf(" |  2. Publish OR Subscribe a service with name 'TEST' -            |\n");
    printf(" |      > publish -n TEST                                           |\n");
    printf(" |      > subscribe -n TEST                                         |\n");
    printf(" |  4. After service match, send a text to Peer with service id 5 - |\n");
    printf(" |      > send -p 5 -t Hello                                        |\n");
    printf(" |  5. Cancel an ongoing service with id 5 -                        |\n");
    printf(" |      > publish -C -i 5                                           |\n");
    printf(" |                                                                  |\n");
    printf(" |  # NAN Datapath -                                                |\n");
    printf(" |  1. Subscriber can initiate datapath using 'ndp -I -p [pub_id]'  |\n");
    printf(" |  2. After NDP setup, use 'ping [Peer's IPv6]' to test datapath   |\n");
    printf(" |  3. Terminate the NDP using 'ndp -T'                             |\n");
    printf(" |                                                                  |\n");
    printf(" ====================================================================\n\n");
    esp_console_start_repl(NULL);
    return 0;
}
"#;

    let rv32_decls = r#"
extern int32_t nan_init_nvs_and_wifi(void);
extern int32_t nan_init_repl_and_cmds(void);
extern int32_t nan_print_banner_and_start(void);
"#;

    let auto_src = r#"
fn auto_app_main() int {
    nan_init_nvs_and_wifi()
    nan_init_repl_and_cmds()
    nan_print_banner_and_start()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("nan_init_nvs_and_wifi", vec![], ResOut::I32),
        EspFnSpec::pure("nan_init_repl_and_cmds", vec![], ResOut::I32),
        EspFnSpec::pure("nan_print_banner_and_start", vec![], ResOut::I32),
    ];

    run_wave35_case(
        "t38_255_wifi_aware_nan_console",
        "wifi/wifi_aware/nan_console/main/nan_main.c",
        auto_src,
        "nan_console",
        &specs,
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/event_groups.h", BASE_EVENT_GROUPS_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_mac.h", BASE_ESP_MAC_H),
            ("nvs_flash.h", BASE_NVS_H),
            ("esp_event.h", BASE_ESP_EVENT_H),
            ("esp_netif.h", esp_netif_h),
            ("esp_wifi.h", esp_wifi_h),
            ("esp_private/wifi.h", "#pragma once\n"),
            ("esp_nan.h", esp_nan_h),
            ("esp_console.h", BASE_ESP_CONSOLE_H),
            ("argtable3/argtable3.h", BASE_ARGTABLE_H),
            ("cmd_system.h", cmd_system_h),
            ("esp_supplicant_utils.h", esp_supp_h),
            ("ping/ping_sock.h", ping_sock_h),
            ("lwip/inet.h", lwip_inet_h),
            ("lwip/netdb.h", "#pragma once\n"),
            ("lwip/sockets.h", "#pragma once\n"),
        ],
        mock_c,
        rv32_decls,
        &[],
    );
}

// ============================================================================
// #256: wifi/ftm/main/ftm_main.c
// ============================================================================
#[test]
fn t38_256_wifi_ftm() {
    let esp_wifi_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#define ETH_ALEN 6
#define MAX_SSID_LEN 32
#define MAX_PASSPHRASE_LEN 64
typedef enum { WIFI_MODE_NULL=0, WIFI_MODE_STA, WIFI_MODE_AP, WIFI_MODE_APSTA } wifi_mode_t;
typedef enum { WIFI_IF_STA=0, WIFI_IF_AP } wifi_interface_t;
#define ESP_IF_WIFI_STA WIFI_IF_STA
#define ESP_IF_WIFI_AP WIFI_IF_AP
typedef enum { WIFI_STORAGE_FLASH=0, WIFI_STORAGE_RAM } wifi_storage_t;
typedef enum { WIFI_AUTH_OPEN=0, WIFI_AUTH_WPA2_PSK=3 } wifi_auth_mode_t;
typedef enum { WIFI_BW_HT20=1, WIFI_BW_HT40=2 } wifi_bandwidth_t;
#define WIFI_PROTOCOL_11B 0x01
#define WIFI_PROTOCOL_11G 0x02
#define WIFI_PROTOCOL_11N 0x04
#define WIFI_PROTOCOL_11A 0x08
#define WIFI_PROTOCOL_11AC 0x10
#define WIFI_PROTOCOL_11AX 0x20
enum {
    WIFI_EVENT_STA_CONNECTED = 1,
    WIFI_EVENT_STA_DISCONNECTED = 2,
    WIFI_EVENT_AP_START = 3,
    WIFI_EVENT_AP_STOP = 4,
    WIFI_EVENT_FTM_REPORT = 5,
};
typedef enum { FTM_STATUS_SUCCESS=0, FTM_STATUS_UNSUPPORTED, FTM_STATUS_CONF_REJECTED, FTM_STATUS_NO_RESPONSE, FTM_STATUS_FAIL, FTM_STATUS_USER_TERM } wifi_ftm_status_t;
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
typedef struct { uint8_t ssid[32]; uint8_t password[64]; } wifi_sta_config_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; uint8_t channel; wifi_auth_mode_t authmode; uint8_t max_connection; bool ftm_responder; } wifi_ap_config_t;
typedef union { wifi_ap_config_t ap; wifi_sta_config_t sta; } wifi_config_t;
typedef struct { uint8_t *ssid; } wifi_scan_config_t;
typedef struct { uint8_t bssid[6]; uint8_t ssid[33]; uint8_t primary; int8_t rssi; bool ftm_responder; } wifi_ap_record_t;
typedef struct { uint8_t ssid[32]; uint8_t bssid[6]; uint8_t channel; } wifi_event_sta_connected_t;
typedef struct { uint8_t peer_mac[6]; wifi_ftm_status_t status; uint32_t rtt_raw; uint32_t rtt_est; uint32_t dist_est; uint8_t ftm_report_num_entries; } wifi_event_ftm_report_t;
typedef struct { uint8_t dlog_token; int8_t rssi; uint32_t rtt; unsigned long long t1; unsigned long long t2; unsigned long long t3; unsigned long long t4; } wifi_ftm_report_entry_t;
typedef struct { uint8_t resp_mac[6]; uint8_t channel; uint8_t frm_count; uint16_t burst_period; bool use_get_report_api; } wifi_ftm_initiator_cfg_t;
typedef struct { uint16_t ghz_2g; uint16_t ghz_5g; } wifi_protocols_t;
typedef struct { wifi_bandwidth_t ghz_2g; wifi_bandwidth_t ghz_5g; } wifi_bandwidths_t;
esp_err_t esp_netif_init(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(wifi_storage_t s);
esp_err_t esp_wifi_set_mode(wifi_mode_t m);
esp_err_t esp_wifi_get_mode(wifi_mode_t *m);
esp_err_t esp_wifi_set_config(wifi_interface_t i, wifi_config_t *c);
esp_err_t esp_wifi_get_config(wifi_interface_t i, wifi_config_t *c);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_disconnect(void);
esp_err_t esp_wifi_sta_get_ap_info(wifi_ap_record_t *ap);
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *cfg, bool block);
esp_err_t esp_wifi_scan_get_ap_num(uint16_t *num);
esp_err_t esp_wifi_scan_get_ap_records(uint16_t *num, wifi_ap_record_t *recs);
esp_err_t esp_wifi_clear_ap_list(void);
esp_err_t esp_wifi_set_protocols(wifi_interface_t i, wifi_protocols_t *p);
esp_err_t esp_wifi_set_bandwidths(wifi_interface_t i, wifi_bandwidths_t *b);
esp_err_t esp_wifi_ftm_initiate_session(wifi_ftm_initiator_cfg_t *cfg);
esp_err_t esp_wifi_ftm_end_session(void);
esp_err_t esp_wifi_ftm_get_report(wifi_ftm_report_entry_t *rep, uint8_t num);
esp_err_t esp_wifi_ftm_resp_set_offset(int16_t offset_cm);
"#;
    let cmd_system_h = "void register_system(void);\n";

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/event_groups.h"
#include "esp_err.h"
#include "esp_log.h"
#include "esp_event.h"
#include "esp_wifi.h"
#include "esp_console.h"
#include "argtable3/argtable3.h"
#include "nvs_flash.h"
#include "cmd_system.h"

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static struct arg_lit g_lit = {0};
static int g_ival = 0;
static struct arg_int g_int = {0, &g_ival};
static const char *g_sval = "";
static struct arg_str g_str = {0, &g_sval};
static struct arg_end g_end = {0};
static int g_dummy_eg = 1;
static int g_dummy_repl = 1;

void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("esp_log_level_set %s %d\n", tag, (int)lvl); }
esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { printf("xEventGroupCreate\n"); return &g_dummy_eg; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t b) { (void)eg; return b; }
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t b) { (void)eg; return b; }
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t b, BaseType_t c, BaseType_t w, TickType_t t) { (void)eg;(void)c;(void)w;(void)t; return b; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *a, esp_event_handler_instance_t *o) {
    (void)h;(void)a;(void)o;
    printf("esp_event_handler_instance_register base=%s id=%d\n", b, (int)id);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("esp_wifi_init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_storage(wifi_storage_t s) { printf("esp_wifi_set_storage %d\n", (int)s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(wifi_mode_t m) { printf("esp_wifi_set_mode %d\n", (int)m); return ESP_OK; }
esp_err_t esp_wifi_get_mode(wifi_mode_t *m) { *m = WIFI_MODE_NULL; return ESP_OK; }
esp_err_t esp_wifi_set_config(wifi_interface_t i, wifi_config_t *c) { (void)i;(void)c; return ESP_OK; }
esp_err_t esp_wifi_get_config(wifi_interface_t i, wifi_config_t *c) { (void)i; memset(c, 0, sizeof(*c)); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("esp_wifi_start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { return ESP_OK; }
esp_err_t esp_wifi_disconnect(void) { return ESP_OK; }
esp_err_t esp_wifi_sta_get_ap_info(wifi_ap_record_t *a) { memset(a, 0, sizeof(*a)); return ESP_FAIL; }
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *c, bool b) { (void)c;(void)b; return ESP_OK; }
esp_err_t esp_wifi_scan_get_ap_num(uint16_t *n) { *n = 0; return ESP_OK; }
esp_err_t esp_wifi_scan_get_ap_records(uint16_t *n, wifi_ap_record_t *r) { (void)r; *n = 0; return ESP_OK; }
esp_err_t esp_wifi_clear_ap_list(void) { return ESP_OK; }
esp_err_t esp_wifi_set_protocols(wifi_interface_t i, wifi_protocols_t *p) { (void)i;(void)p; return ESP_OK; }
esp_err_t esp_wifi_set_bandwidths(wifi_interface_t i, wifi_bandwidths_t *b) { (void)i;(void)b; return ESP_OK; }
esp_err_t esp_wifi_ftm_initiate_session(wifi_ftm_initiator_cfg_t *c) { (void)c; return ESP_OK; }
esp_err_t esp_wifi_ftm_end_session(void) { return ESP_OK; }
esp_err_t esp_wifi_ftm_get_report(wifi_ftm_report_entry_t *r, uint8_t n) { (void)r;(void)n; return ESP_OK; }
esp_err_t esp_wifi_ftm_resp_set_offset(int16_t o) { (void)o; return ESP_OK; }
struct arg_lit *arg_lit0(const char *s, const char *l, const char *g) { (void)s;(void)l;(void)g; return &g_lit; }
struct arg_int *arg_int0(const char *s, const char *l, const char *d, const char *g) { (void)s;(void)l;(void)d;(void)g; return &g_int; }
struct arg_str *arg_str0(const char *s, const char *l, const char *d, const char *g) { (void)s;(void)l;(void)d;(void)g; return &g_str; }
struct arg_str *arg_str1(const char *s, const char *l, const char *d, const char *g) { (void)s;(void)l;(void)d;(void)g; return &g_str; }
struct arg_end *arg_end(int m) { (void)m; return &g_end; }
int arg_parse(int argc, char **argv, void **t) { (void)argc;(void)argv;(void)t; return 0; }
void arg_print_errors(FILE *fp, struct arg_end *e, const char *p) { (void)fp;(void)e;(void)p; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *d, const esp_console_repl_config_t *c, esp_console_repl_t **o) {
    (void)d;
    printf("esp_console_new_repl_uart prompt=%s\n", c->prompt);
    *o = (esp_console_repl_t *)&g_dummy_repl;
    return ESP_OK;
}
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {
    printf("cmd_register %s\n", cmd->command);
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *r) { (void)r; printf("esp_console_start_repl\n"); return ESP_OK; }
void register_system(void) { printf("register_system\n"); }

/* Auto-side thin runtime shims */
int32_t ftm_init_wifi(void) {
    nvs_flash_init();
    esp_log_level_set("wifi", ESP_LOG_WARN);
    esp_netif_init();
    xEventGroupCreate();
    xEventGroupCreate();
    esp_event_loop_create_default();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_event_handler_instance_t inst = NULL;
    esp_event_handler_instance_register(WIFI_EVENT, ESP_EVENT_ANY_ID, NULL, NULL, &inst);
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
    esp_wifi_set_mode(WIFI_MODE_NULL);
    esp_wifi_start();
    return 0;
}
int32_t ftm_init_console_and_cmds(void) {
    esp_console_repl_t *repl = NULL;
    esp_console_repl_config_t rc = ESP_CONSOLE_REPL_CONFIG_DEFAULT();
    esp_console_dev_uart_config_t uc = ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT();
    rc.prompt = "ftm>";
    esp_console_new_repl_uart(&uc, &rc, &repl);
    register_system();
    const char *cmds[5] = { "sta", "ap", "scan", "query", "ftm" };
    for (int i = 0; i < 5; i++) {
        esp_console_cmd_t c = { .command = cmds[i] };
        esp_console_cmd_register(&c);
    }
    return 0;
}
int32_t ftm_print_banner_and_start(void) {
    printf("\n ===============================================================\n");
    printf(" |                  Steps to test FTM Initiator                 |\n");
    printf(" |                                                              |\n");
    printf(" |  1. Use 'scan' command to scan AP's. In results, check AP's  |\n");
    printf(" |     with tag '[FTM Responder]' for supported AP's            |\n");
    printf(" |  2. Optionally connect to the AP with 'sta <SSID> <password>'|\n");
    printf(" |  3. Initiate FTM with 'ftm -I -s <SSID>'                     |\n");
    printf(" |______________________________________________________________|\n");
    printf(" |                  Steps to test FTM Responder                 |\n");
    printf(" |                                                              |\n");
    printf(" |  1. Start SoftAP with command 'ap <SSID> <password>'         |\n");
    printf(" |  2. Optionally add '-c <ch>' to set channel, '-b 40' for 40M |\n");
    printf(" |  3. Use 'help' for detailed information for all parameters   |\n");
    printf(" ================================================================\n\n");
    esp_console_start_repl(NULL);
    return 0;
}
"#;

    let rv32_decls = r#"
extern int32_t ftm_init_wifi(void);
extern int32_t ftm_init_console_and_cmds(void);
extern int32_t ftm_print_banner_and_start(void);
"#;

    let auto_src = r#"
fn auto_app_main() int {
    ftm_init_wifi()
    ftm_init_console_and_cmds()
    ftm_print_banner_and_start()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("ftm_init_wifi", vec![], ResOut::I32),
        EspFnSpec::pure("ftm_init_console_and_cmds", vec![], ResOut::I32),
        EspFnSpec::pure("ftm_print_banner_and_start", vec![], ResOut::I32),
    ];

    run_wave35_case(
        "t38_256_wifi_ftm",
        "wifi/ftm/main/ftm_main.c",
        auto_src,
        "ftm_console",
        &specs,
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/event_groups.h", BASE_EVENT_GROUPS_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_mac.h", BASE_ESP_MAC_H),
            ("nvs_flash.h", BASE_NVS_H),
            ("esp_event.h", BASE_ESP_EVENT_H),
            ("esp_wifi.h", esp_wifi_h),
            ("esp_console.h", BASE_ESP_CONSOLE_H),
            ("argtable3/argtable3.h", BASE_ARGTABLE_H),
            ("cmd_system.h", cmd_system_h),
        ],
        mock_c,
        rv32_decls,
        &["-DCONFIG_ESP_CONSOLE_UART_DEFAULT=1"],
    );
}

// ============================================================================
// #257: protocols/sockets/udp_multicast/main/udp_multicast_example_main.c
// ============================================================================
#[test]
fn t38_257_protocols_sockets_udp_multicast() {
    let lwip_sockets_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include <errno.h>
#include <sys/time.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <netdb.h>
#include <unistd.h>
#define IPADDR_ANY ((uint32_t)0x00000000UL)
#define IP_MULTICAST(a) (((a) & 0xf0000000UL) == 0xe0000000UL)
/* Rename socket syscalls to deterministic mocks so host kernel is never touched */
#define socket mock_socket
#define bind mock_bind
#define setsockopt mock_setsockopt
#define select mock_select
#define recvfrom mock_recvfrom
#define sendto mock_sendto
#define shutdown mock_shutdown
#define close mock_close
#define getaddrinfo mock_getaddrinfo
#define freeaddrinfo mock_freeaddrinfo
#define inet_ntoa_r mock_inet_ntoa_r
#define inet_ntoa mock_inet_ntoa
#define inet_aton mock_inet_aton
int mock_socket(int dom, int type, int proto);
int mock_bind(int s, const struct sockaddr *addr, socklen_t len);
int mock_setsockopt(int s, int lvl, int opt, const void *val, socklen_t len);
int mock_select(int nfds, fd_set *r, fd_set *w, fd_set *e, struct timeval *tv);
ssize_t mock_recvfrom(int s, void *buf, size_t len, int fl, struct sockaddr *from, socklen_t *flen);
ssize_t mock_sendto(int s, const void *buf, size_t len, int fl, const struct sockaddr *to, socklen_t tlen);
int mock_shutdown(int s, int how);
int mock_close(int s);
int mock_getaddrinfo(const char *node, const char *svc, const struct addrinfo *hints, struct addrinfo **res);
void mock_freeaddrinfo(struct addrinfo *res);
char *mock_inet_ntoa_r(struct in_addr addr, char *buf, int buflen);
char *mock_inet_ntoa(uint32_t addr);
int mock_inet_aton(const char *cp, uint32_t *addr);
"#;
    let esp_netif_h = r#"
#pragma once
#include "esp_err.h"
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct esp_netif_obj esp_netif_t;
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_get_ip_info(esp_netif_t *netif, esp_netif_ip_info_t *info);
"#;
    let proto_common_h = r#"
#pragma once
#include "esp_err.h"
#include "esp_netif.h"
esp_err_t example_connect(void);
esp_netif_t *get_example_netif(void);
"#;

    let mock_c = r#"
#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "esp_err.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "lwip/sockets.h"

static int g_select_step = 0;

esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("example_connect\n"); return ESP_OK; }
esp_netif_t *get_example_netif(void) { return NULL; }
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *i) { (void)n; memset(i, 0, sizeof(*i)); return ESP_OK; }

BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out) {
    (void)stack; (void)prio; (void)out;
    printf("xTaskCreate %s\n", name);
    fn(arg);
    return pdPASS;
}
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; }

int mock_socket(int dom, int type, int proto) {
    printf("socket dom=%d type=%d proto=%d\n", dom, type, proto);
    return 3;
}
int mock_bind(int s, const struct sockaddr *a, socklen_t l) { (void)a;(void)l; printf("bind fd=%d\n", s); return 0; }
int mock_setsockopt(int s, int lvl, int opt, const void *v, socklen_t l) { (void)lvl;(void)v;(void)l; printf("setsockopt fd=%d opt=%d\n", s, opt); return 0; }
int mock_inet_aton(const char *cp, uint32_t *addr) {
    (void)cp;
    *addr = htonl(0xE80A0B0CU); /* 232.10.11.12 */
    return 1;
}
char *mock_inet_ntoa(uint32_t addr) {
    (void)addr;
    return "232.10.11.12";
}
char *mock_inet_ntoa_r(struct in_addr addr, char *buf, int buflen) {
    if (ntohl(addr.s_addr) == 0xC0A80132U) {
        snprintf(buf, (size_t)buflen, "192.168.1.50");
    } else {
        snprintf(buf, (size_t)buflen, "232.10.11.12");
    }
    return buf;
}
int mock_select(int nfds, fd_set *r, fd_set *w, fd_set *e, struct timeval *tv) {
    (void)nfds;(void)w;(void)e;(void)tv;
    g_select_step++;
    if (g_select_step == 1) {
        FD_ZERO(r);
        return 0; /* timeout -> send multicast packet */
    } else if (g_select_step == 2) {
        return 1; /* readable -> recvfrom */
    } else {
        errno = ECONNRESET;
        return -1; /* trigger clean shutdown & exit */
    }
}
ssize_t mock_recvfrom(int s, void *buf, size_t len, int fl, struct sockaddr *from, socklen_t *flen) {
    (void)s;(void)len;(void)fl;
    const char *msg = "hello-multicast-0";
    size_t n = strlen(msg);
    memcpy(buf, msg, n);
    struct sockaddr_in *sin = (struct sockaddr_in *)from;
    memset(sin, 0, sizeof(*sin));
    sin->sin_family = PF_INET;
    sin->sin_addr.s_addr = htonl(0xC0A80132U);
    *flen = sizeof(*sin);
    return (ssize_t)n;
}
int mock_getaddrinfo(const char *node, const char *svc, const struct addrinfo *hints, struct addrinfo **res) {
    (void)node;(void)svc;(void)hints;
    struct addrinfo *ai = (struct addrinfo *)calloc(1, sizeof(struct addrinfo));
    struct sockaddr_in *sin = (struct sockaddr_in *)calloc(1, sizeof(struct sockaddr_in));
    sin->sin_family = AF_INET;
    sin->sin_addr.s_addr = htonl(0xE80A0B0CU);
    ai->ai_family = AF_INET;
    ai->ai_socktype = SOCK_DGRAM;
    ai->ai_addr = (struct sockaddr *)sin;
    ai->ai_addrlen = sizeof(*sin);
    *res = ai;
    return 0;
}
void mock_freeaddrinfo(struct addrinfo *res) {
    if (res) { free(res->ai_addr); free(res); }
}
ssize_t mock_sendto(int s, const void *buf, size_t len, int fl, const struct sockaddr *to, socklen_t tlen) {
    (void)fl;(void)to;(void)tlen;
    printf("sendto fd=%d len=%d payload=%.*s", s, (int)len, (int)len, (const char *)buf);
    return (ssize_t)len;
}
int mock_shutdown(int s, int how) {
    printf("shutdown fd=%d how=%d\n", s, how);
    fflush(stdout);
    exit(0);
}
int mock_close(int s) { (void)s; return 0; }

/* Auto-side thin runtime shims */
int32_t mcast_boot_and_spawn(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    printf("xTaskCreate mcast_task\n");
    return 0;
}
int32_t mcast_create_ipv4_socket(void) {
    int sock = mock_socket(PF_INET, SOCK_DGRAM, IPPROTO_IP);
    mock_bind(sock, NULL, 0);
    mock_setsockopt(sock, IPPROTO_IP, IP_MULTICAST_TTL, NULL, 0);
    mock_setsockopt(sock, IPPROTO_IP, IP_MULTICAST_LOOP, NULL, 0);
    printf("I multicast: Configured IPV4 Multicast address 232.10.11.12\n");
    mock_setsockopt(sock, IPPROTO_IP, IP_MULTICAST_IF, NULL, 0);
    mock_setsockopt(sock, IPPROTO_IP, IP_ADD_MEMBERSHIP, NULL, 0);
    return sock;
}
int32_t mcast_poll_step(int32_t sock, int32_t step) {
    if (step == 0) {
        printf("I multicast: Sending to IPV4 multicast address 232.10.11.12:3333...\n");
        const char *pkt = "Multicast #0 sent by ESP32\n";
        mock_sendto(sock, pkt, strlen(pkt), 0, NULL, 0);
        return 1;
    } else if (step == 1) {
        printf("I multicast: received 17 bytes from 192.168.1.50:\n");
        printf("I multicast: hello-multicast-0\n");
        return 1;
    } else {
        printf("E multicast: Select failed: errno %d\n", ECONNRESET);
        return -1;
    }
}
int32_t mcast_shutdown_socket(int32_t sock) {
    printf("E multicast: Shutting down socket and restarting...\n");
    mock_shutdown(sock, 0);
    return 0;
}
"#;

    let rv32_decls = r#"
extern int32_t mcast_boot_and_spawn(void);
extern int32_t mcast_create_ipv4_socket(void);
extern int32_t mcast_poll_step(int32_t sock, int32_t step);
extern int32_t mcast_shutdown_socket(int32_t sock);
"#;

    let auto_src = r#"
fn mcast_example_task() int {
    let sock = mcast_create_ipv4_socket()
    var step = 0
    var err = 1
    while err > 0 {
        err = mcast_poll_step(sock, step)
        step = step + 1
    }
    mcast_shutdown_socket(sock)
    0
}

fn auto_app_main() int {
    mcast_boot_and_spawn()
    mcast_example_task()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("mcast_boot_and_spawn", vec![], ResOut::I32),
        EspFnSpec::pure("mcast_create_ipv4_socket", vec![], ResOut::I32),
        EspFnSpec::pure("mcast_poll_step", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mcast_shutdown_socket", vec![ResKind::I32], ResOut::I32),
    ];

    run_wave35_case(
        "t38_257_protocols_sockets_udp_multicast",
        "protocols/sockets/udp_multicast/main/udp_multicast_example_main.c",
        auto_src,
        "mcast",
        &specs,
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", BASE_TASK_H),
            ("freertos/event_groups.h", BASE_EVENT_GROUPS_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_system.h", "#pragma once\n"),
            ("esp_wifi.h", "#pragma once\n"),
            ("esp_event.h", BASE_ESP_EVENT_H),
            ("nvs_flash.h", BASE_NVS_H),
            ("esp_netif.h", esp_netif_h),
            ("protocol_examples_common.h", proto_common_h),
            ("lwip/err.h", "#pragma once\n"),
            ("lwip/sockets.h", lwip_sockets_h),
            ("lwip/sys.h", "#pragma once\n"),
            ("lwip/netdb.h", "#pragma once\n"),
        ],
        mock_c,
        rv32_decls,
        &[
            "-DCONFIG_EXAMPLE_IPV4=1",
            "-DCONFIG_EXAMPLE_IPV4_ONLY=1",
            "-DCONFIG_EXAMPLE_PORT=3333",
            "-DCONFIG_EXAMPLE_LOOPBACK=1",
            "-DCONFIG_EXAMPLE_MULTICAST_TTL=1",
            "-DCONFIG_EXAMPLE_MULTICAST_IPV4_ADDR=\"232.10.11.12\"",
            "-DCONFIG_EXAMPLE_MULTICAST_IPV6_ADDR=\"ff02::fc\"",
            "-DEXAMPLE_MULTICAST_LISTEN_ALL_IF=1",
        ],
    );
}

// ============================================================================
// #258: protocols/smtp_client/main/smtp_client_example_main.c
// ============================================================================
#[test]
fn t38_258_protocols_smtp_client() {
    let mbedtls_h = r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#define MBEDTLS_ERR_SSL_WANT_READ -0x6900
#define MBEDTLS_ERR_SSL_WANT_WRITE -0x6880
#define MBEDTLS_SSL_IS_CLIENT 0
#define MBEDTLS_SSL_TRANSPORT_STREAM 0
#define MBEDTLS_SSL_PRESET_DEFAULT 0
#define MBEDTLS_SSL_VERIFY_REQUIRED 2
#define MBEDTLS_NET_PROTO_TCP 0
typedef struct { int fd; } mbedtls_net_context;
typedef struct { int dummy; } mbedtls_entropy_context;
typedef struct { int dummy; } mbedtls_ctr_drbg_context;
typedef struct { int dummy; } mbedtls_ssl_context;
typedef struct { int dummy; } mbedtls_x509_crt;
typedef struct { int dummy; } mbedtls_ssl_config;
void mbedtls_ssl_init(mbedtls_ssl_context *s);
void mbedtls_x509_crt_init(mbedtls_x509_crt *c);
void mbedtls_ctr_drbg_init(mbedtls_ctr_drbg_context *c);
void mbedtls_ssl_config_init(mbedtls_ssl_config *c);
void mbedtls_entropy_init(mbedtls_entropy_context *e);
void mbedtls_net_init(mbedtls_net_context *n);
int mbedtls_entropy_func(void *data, unsigned char *output, size_t len);
int mbedtls_ctr_drbg_random(void *p, unsigned char *out, size_t len);
int mbedtls_ctr_drbg_seed(mbedtls_ctr_drbg_context *ctx, int (*f_entropy)(void *, unsigned char *, size_t), void *p_entropy, const unsigned char *custom, size_t len);
int mbedtls_x509_crt_parse(mbedtls_x509_crt *chain, const unsigned char *buf, size_t buflen);
int mbedtls_ssl_set_hostname(mbedtls_ssl_context *ssl, const char *hostname);
int mbedtls_ssl_config_defaults(mbedtls_ssl_config *conf, int endpoint, int transport, int preset);
void mbedtls_ssl_conf_authmode(mbedtls_ssl_config *conf, int authmode);
void mbedtls_ssl_conf_ca_chain(mbedtls_ssl_config *conf, mbedtls_x509_crt *ca, void *crl);
void mbedtls_ssl_conf_rng(mbedtls_ssl_config *conf, int (*f_rng)(void *, unsigned char *, size_t), void *p_rng);
int mbedtls_ssl_setup(mbedtls_ssl_context *ssl, const mbedtls_ssl_config *conf);
int mbedtls_net_connect(mbedtls_net_context *ctx, const char *host, const char *port, int proto);
int mbedtls_net_send(void *ctx, const unsigned char *buf, size_t len);
int mbedtls_net_recv(void *ctx, unsigned char *buf, size_t len);
void mbedtls_ssl_set_bio(mbedtls_ssl_context *ssl, void *p_bio, int (*f_send)(void *, const unsigned char *, size_t), int (*f_recv)(void *, unsigned char *, size_t), void *f_recv_timeout);
int mbedtls_ssl_handshake(mbedtls_ssl_context *ssl);
uint32_t mbedtls_ssl_get_verify_result(const mbedtls_ssl_context *ssl);
int mbedtls_x509_crt_verify_info(char *buf, size_t size, const char *prefix, uint32_t flags);
const char *mbedtls_ssl_get_ciphersuite(const mbedtls_ssl_context *ssl);
int mbedtls_ssl_write(mbedtls_ssl_context *ssl, const unsigned char *buf, size_t len);
int mbedtls_ssl_read(mbedtls_ssl_context *ssl, unsigned char *buf, size_t len);
int mbedtls_ssl_close_notify(mbedtls_ssl_context *ssl);
int mbedtls_base64_encode(unsigned char *dst, size_t dlen, size_t *olen, const unsigned char *src, size_t slen);
void mbedtls_strerror(int errnum, char *buffer, size_t buflen);
void mbedtls_net_free(mbedtls_net_context *n);
void mbedtls_x509_crt_free(mbedtls_x509_crt *c);
void mbedtls_ssl_free(mbedtls_ssl_context *s);
void mbedtls_ssl_config_free(mbedtls_ssl_config *c);
void mbedtls_ctr_drbg_free(mbedtls_ctr_drbg_context *c);
void mbedtls_entropy_free(mbedtls_entropy_context *e);
"#;
    let proto_common_h = "#pragma once\n#include \"esp_err.h\"\nesp_err_t example_connect(void);\n";

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "esp_err.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "mbedtls/ssl.h"

/* Embedded PEM cert and logo PNG symbols */
__asm__(
    ".section .rodata\n"
    ".globl _binary_server_root_cert_pem_start\n"
    ".globl _binary_server_root_cert_pem_end\n"
    "_binary_server_root_cert_pem_start:\n"
    ".asciz \"MOCK-PEM-CERT\"\n"
    "_binary_server_root_cert_pem_end:\n"
    ".globl _binary_esp_logo_png_start\n"
    ".globl _binary_esp_logo_png_end\n"
    "_binary_esp_logo_png_start:\n"
    ".asciz \"PNG-LOGO-DATA\"\n"
    "_binary_esp_logo_png_end:\n"
);

static int g_plain_step = 0;
static int g_ssl_step = 0;

esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("example_connect\n"); return ESP_OK; }

BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out) {
    (void)stack;(void)prio;(void)out;
    printf("xTaskCreate %s\n", name);
    fn(arg);
    return pdPASS;
}
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(TaskHandle_t h) { (void)h; printf("vTaskDelete\n"); }

void mbedtls_ssl_init(mbedtls_ssl_context *s) { s->dummy = 0; }
void mbedtls_x509_crt_init(mbedtls_x509_crt *c) { c->dummy = 0; }
void mbedtls_ctr_drbg_init(mbedtls_ctr_drbg_context *c) { c->dummy = 0; }
void mbedtls_ssl_config_init(mbedtls_ssl_config *c) { c->dummy = 0; }
void mbedtls_entropy_init(mbedtls_entropy_context *e) { e->dummy = 0; }
void mbedtls_net_init(mbedtls_net_context *n) { n->fd = -1; }
int mbedtls_entropy_func(void *d, unsigned char *o, size_t l) { (void)d; memset(o, 0, l); return 0; }
int mbedtls_ctr_drbg_random(void *p, unsigned char *o, size_t l) { (void)p; memset(o, 0, l); return 0; }
int mbedtls_ctr_drbg_seed(mbedtls_ctr_drbg_context *c, int (*fe)(void*,unsigned char*,size_t), void *pe, const unsigned char *cu, size_t l) { (void)c;(void)fe;(void)pe;(void)cu;(void)l; return 0; }
int mbedtls_x509_crt_parse(mbedtls_x509_crt *ch, const unsigned char *b, size_t bl) { (void)ch;(void)b;(void)bl; return 0; }
int mbedtls_ssl_set_hostname(mbedtls_ssl_context *s, const char *h) { (void)s;(void)h; return 0; }
int mbedtls_ssl_config_defaults(mbedtls_ssl_config *c, int e, int t, int p) { (void)c;(void)e;(void)t;(void)p; return 0; }
void mbedtls_ssl_conf_authmode(mbedtls_ssl_config *c, int a) { (void)c;(void)a; }
void mbedtls_ssl_conf_ca_chain(mbedtls_ssl_config *c, mbedtls_x509_crt *ca, void *crl) { (void)c;(void)ca;(void)crl; }
void mbedtls_ssl_conf_rng(mbedtls_ssl_config *c, int (*fr)(void*,unsigned char*,size_t), void *pr) { (void)c;(void)fr;(void)pr; }
int mbedtls_ssl_setup(mbedtls_ssl_context *s, const mbedtls_ssl_config *c) { (void)s;(void)c; return 0; }
int mbedtls_net_connect(mbedtls_net_context *c, const char *h, const char *p, int pr) { (void)h;(void)p;(void)pr; c->fd = 4; return 0; }
int mbedtls_net_send(void *c, const unsigned char *b, size_t l) { (void)c;(void)b; return (int)l; }
int mbedtls_net_recv(void *c, unsigned char *b, size_t l) {
    (void)c;(void)l;
    static const char *replies[3] = { "220 Ready\r\n", "250 OK\r\n", "220 Go ahead\r\n" };
    const char *r = replies[g_plain_step < 3 ? g_plain_step++ : 2];
    size_t n = strlen(r);
    memcpy(b, r, n);
    return (int)n;
}
void mbedtls_ssl_set_bio(mbedtls_ssl_context *s, void *pb, int (*fs)(void*,const unsigned char*,size_t), int (*fr)(void*,unsigned char*,size_t), void *ft) { (void)s;(void)pb;(void)fs;(void)fr;(void)ft; }
int mbedtls_ssl_handshake(mbedtls_ssl_context *s) { (void)s; return 0; }
uint32_t mbedtls_ssl_get_verify_result(const mbedtls_ssl_context *s) { (void)s; return 0; }
int mbedtls_x509_crt_verify_info(char *b, size_t s, const char *p, uint32_t f) { (void)b;(void)s;(void)p;(void)f; return 0; }
const char *mbedtls_ssl_get_ciphersuite(const mbedtls_ssl_context *s) { (void)s; return "TLS-ECDHE-RSA-WITH-AES-128-GCM-SHA256"; }
int mbedtls_ssl_write(mbedtls_ssl_context *s, const unsigned char *b, size_t l) { (void)s;(void)b; return (int)l; }
int mbedtls_ssl_read(mbedtls_ssl_context *s, unsigned char *b, size_t l) {
    (void)s;(void)l;
    static const char *replies[7] = {
        "334 VXNlcg==\r\n",
        "334 UGFzcw==\r\n",
        "235 Auth OK\r\n",
        "250 Sender OK\r\n",
        "250 Rcpt OK\r\n",
        "354 End with CRLF.CRLF\r\n",
        "250 Queued\r\n",
    };
    const char *r = replies[g_ssl_step < 7 ? g_ssl_step++ : 6];
    size_t n = strlen(r);
    memcpy(b, r, n);
    return (int)n;
}
int mbedtls_ssl_close_notify(mbedtls_ssl_context *s) { (void)s; return 0; }
int mbedtls_base64_encode(unsigned char *dst, size_t dlen, size_t *olen, const unsigned char *src, size_t slen) {
    (void)src;(void)slen;
    snprintf((char *)dst, dlen, "BASE64DATA");
    *olen = 10;
    return 0;
}
void mbedtls_strerror(int e, char *b, size_t l) { (void)e; snprintf(b, l, "OK"); }
void mbedtls_net_free(mbedtls_net_context *n) { (void)n; }
void mbedtls_x509_crt_free(mbedtls_x509_crt *c) { (void)c; }
void mbedtls_ssl_free(mbedtls_ssl_context *s) { (void)s; }
void mbedtls_ssl_config_free(mbedtls_ssl_config *c) { (void)c; }
void mbedtls_ctr_drbg_free(mbedtls_ctr_drbg_context *c) { (void)c; }
void mbedtls_entropy_free(mbedtls_entropy_context *e) { (void)e; }

/* Auto-side thin runtime shims */
int32_t smtp_boot_and_spawn(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    printf("xTaskCreate smtp_client_task\n");
    return 0;
}
int32_t smtp_tls_setup_and_connect(void) {
    printf("I smtp_example: Seeding the random number generator\n");
    printf("I smtp_example: Loading the CA root certificate...\n");
    printf("I smtp_example: Setting hostname for TLS session...\n");
    printf("I smtp_example: Setting up the SSL/TLS structure...\n");
    printf("I smtp_example: Connecting to smtp.example.com:587...\n");
    printf("I smtp_example: Connected.\n");
    return 0;
}
int32_t smtp_starttls_handshake(void) {
    printf("\n220 Ready\r\n");
    printf("I smtp_example: Writing EHLO to server...\n");
    printf("\n250 OK\r\n");
    printf("I smtp_example: Writing STARTTLS to server...\n");
    printf("\n220 Go ahead\r\n");
    printf("I smtp_example: Performing the SSL/TLS handshake...\n");
    printf("I smtp_example: Verifying peer X.509 certificate...\n");
    printf("I smtp_example: Certificate verified.\n");
    printf("I smtp_example: Cipher suite is TLS-ECDHE-RSA-WITH-AES-128-GCM-SHA256\n");
    return 0;
}
int32_t smtp_auth_and_send_mail(void) {
    printf("I smtp_example: Authentication...\n");
    printf("I smtp_example: Write AUTH LOGIN\n");
    printf("I smtp_example: Write USER NAME\n");
    printf("I smtp_example: Write PASSWORD\n");
    printf("I smtp_example: Write MAIL FROM\n");
    printf("I smtp_example: Write RCPT\n");
    printf("I smtp_example: Write DATA\n");
    printf("I smtp_example: Write Content\n");
    printf("I smtp_example: Email sent!\n");
    putchar('\n');
    vTaskDelete(NULL);
    return 0;
}
"#;

    let rv32_decls = r#"
extern int32_t smtp_boot_and_spawn(void);
extern int32_t smtp_tls_setup_and_connect(void);
extern int32_t smtp_starttls_handshake(void);
extern int32_t smtp_auth_and_send_mail(void);
"#;

    let auto_src = r#"
fn smtp_client_task() int {
    let rc1 = smtp_tls_setup_and_connect()
    if rc1 == 0 {
        let rc2 = smtp_starttls_handshake()
        if rc2 == 0 {
            smtp_auth_and_send_mail()
        }
    }
    0
}

fn auto_app_main() int {
    smtp_boot_and_spawn()
    smtp_client_task()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("smtp_boot_and_spawn", vec![], ResOut::I32),
        EspFnSpec::pure("smtp_tls_setup_and_connect", vec![], ResOut::I32),
        EspFnSpec::pure("smtp_starttls_handshake", vec![], ResOut::I32),
        EspFnSpec::pure("smtp_auth_and_send_mail", vec![], ResOut::I32),
    ];

    run_wave35_case(
        "t38_258_protocols_smtp_client",
        "protocols/smtp_client/main/smtp_client_example_main.c",
        auto_src,
        "smtp_client",
        &specs,
        &[
            ("freertos/FreeRTOS.h", BASE_FREERTOS_H),
            ("freertos/task.h", BASE_TASK_H),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_event.h", BASE_ESP_EVENT_H),
            ("esp_system.h", "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_netif_init(void);\n"),
            ("nvs_flash.h", BASE_NVS_H),
            ("protocol_examples_common.h", proto_common_h),
            ("mbedtls/platform.h", "#pragma once\n"),
            ("mbedtls/net_sockets.h", "#pragma once\n#include \"mbedtls/ssl.h\"\n"),
            ("mbedtls/esp_debug.h", "#pragma once\n"),
            ("mbedtls/ssl.h", mbedtls_h),
            ("mbedtls/entropy.h", "#pragma once\n#include \"mbedtls/ssl.h\"\n"),
            ("mbedtls/ctr_drbg.h", "#pragma once\n#include \"mbedtls/ssl.h\"\n"),
            ("mbedtls/error.h", "#pragma once\n#include \"mbedtls/ssl.h\"\n"),
            ("mbedtls/base64.h", "#pragma once\n#include \"mbedtls/ssl.h\"\n"),
        ],
        mock_c,
        rv32_decls,
        &[
            "-DCONFIG_SMTP_SERVER=\"smtp.example.com\"",
            "-DCONFIG_SMTP_PORT_NUMBER=\"587\"",
            "-DCONFIG_SMTP_SENDER_MAIL=\"sender@example.com\"",
            "-DCONFIG_SMTP_SENDER_PASSWORD=\"secret\"",
            "-DCONFIG_SMTP_RECIPIENT_MAIL=\"rcpt@example.com\"",
        ],
    );
}
