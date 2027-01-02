//! Shared 4-way parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) and
//! ESP32-P4 RV32 freestanding audit harness for official ESP-IDF v5.5.2 example waves.

#![allow(dead_code)]

pub mod bt_nimble;
pub mod bt_ble_mesh;
pub mod bt_bluedroid;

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

pub const ESPIDF_EXAMPLES: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/sdk/esp-idf/examples";
pub const ACTIVATE_RV32: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/sdk/activate-local.sh";

pub fn aa2c_bin() -> PathBuf {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN missing: {}", pb.display());
        return pb;
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1548/aa2c-bin/aa2c");
    assert!(default_pb.is_file(), "aa2c missing: {}", default_pb.display());
    default_pb
}

pub struct ScratchDir(PathBuf);
impl ScratchDir {
    pub fn new(plan_tag: &str, tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/{plan_tag}/run/{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
    pub fn path(&self) -> &Path { &self.0 }
}
impl Drop for ScratchDir {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

pub struct EspFnSpec {
    pub name: &'static str,
    pub params: Vec<ResKind>,
    pub ret: ResOut,
    pub fallible: bool,
}
impl EspFnSpec {
    pub fn pure(name: &'static str, params: Vec<ResKind>, ret: ResOut) -> Self {
        Self { name, params, ret, fallible: false }
    }
}

fn is_wide_param(k: &ResKind) -> bool {
    matches!(k, ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char)
}
fn is_wide_out(o: &ResOut) -> bool {
    matches!(o, ResOut::Void | ResOut::U32 | ResOut::I64 | ResOut::U64 | ResOut::F32 | ResOut::F64 | ResOut::Char)
}

pub fn admit_esp_foreign(review_id: &str, provider: &str, specs: &[EspFnSpec]) -> AdmittedForeign {
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut funcs = Vec::new();
    let mut decls = Vec::new();
    let mut syms = BTreeSet::new();
    let mut table = String::new();
    for spec in specs {
        syms.insert(spec.name.to_string());
        let wide = spec.params.iter().any(is_wide_param) || is_wide_out(&spec.ret);
        let form = if spec.fallible {
            ResourceForm::Fallible {
                ctx: None,
                out: if matches!(spec.ret, ResOut::Void) { None } else { Some(spec.ret.clone()) },
            }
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

pub struct EmittedTriplet {
    pub aa_std_dir: PathBuf, pub aa_opt_dir: PathBuf, pub ra_dir: PathBuf,
    pub aa_std_lines: usize, pub aa_std_temps: usize,
    pub aa_opt_lines: usize, pub aa_opt_temps: usize,
    pub ra_lines: usize, pub ra_temps: usize,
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

pub fn compile_and_emit_triplet(scratch: &ScratchDir, tag: &str, auto_src: &str, foreign: &AdmittedForeign) -> EmittedTriplet {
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

pub fn audit_esp32p4_rv32(scratch: &ScratchDir, tag: &str, trip: &EmittedTriplet) -> String {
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

pub fn build_and_run_host_c(exe: &Path, srcs: &[&Path], incs: &[&Path], defines: &[&str], strict: bool) -> String {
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

pub fn write_file_tree(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    if let Some(par) = p.parent() { fs::create_dir_all(par).expect("mkdir"); }
    fs::write(p, content).expect("write file");
}

pub fn run_espidf_parity_case(
    plan_tag: &str,
    tag: &str,
    rel_c: &str,
    auto_src: &str,
    provider: &str,
    specs: &[EspFnSpec],
    mock_headers: &[(&str, &str)],
    mock_c_src: &str,
    off_defs: &[&str],
) {
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join(rel_c);
    assert!(official_c.is_file(), "official example missing: {}", official_c.display());

    let scratch = ScratchDir::new(plan_tag, tag);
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

// ============================================================================
// Reusable Minimal ESP-IDF Base Mock Headers
// ============================================================================
pub const BASE_ESP_ERR_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <inttypes.h>
#include <assert.h>
typedef int esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERR_INVALID_ARG 0x102
#define ESP_ERR_INVALID_STATE 0x103
#define ESP_ERR_INVALID_SIZE 0x104
#define ESP_ERR_NOT_FOUND 0x105
#define ESP_ERR_NOT_SUPPORTED 0x106
#define ESP_ERR_TIMEOUT 0x107
#define ESP_ERR_NOT_FINISHED 0x108
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
static inline const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_ERR_TIMEOUT) return "ESP_ERR_TIMEOUT";
    if (e == ESP_ERR_NOT_FOUND) return "ESP_ERR_NOT_FOUND";
    return "ESP_FAIL";
}
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { fprintf(stderr, "ESP_ERROR_CHECK failed: %d\n", _e); exit(1); } } while (0)
#define ESP_ERROR_CHECK_WITHOUT_ABORT(x) ((void)(x))
"#;

pub const BASE_ESP_CHECK_H: &str = r#"
#pragma once
#include "esp_err.h"
#include "esp_log.h"
#define ESP_GOTO_ON_ERROR(x, goto_tag, log_tag, format, ...) do { esp_err_t _err = (x); if (_err != ESP_OK) { ESP_LOGE(log_tag, format, ##__VA_ARGS__); goto goto_tag; } } while (0)
#define ESP_GOTO_ON_FALSE(a, err_code, goto_tag, log_tag, format, ...) do { if (!(a)) { ESP_LOGE(log_tag, format, ##__VA_ARGS__); ret = (err_code); goto goto_tag; } } while (0)
#define ESP_RETURN_ON_ERROR(x, log_tag, format, ...) do { esp_err_t _err = (x); if (_err != ESP_OK) { ESP_LOGE(log_tag, format, ##__VA_ARGS__); return _err; } } while (0)
#define ESP_RETURN_ON_FALSE(a, err_code, log_tag, format, ...) do { if (!(a)) { ESP_LOGE(log_tag, format, ##__VA_ARGS__); return (err_code); } } while (0)
"#;

pub const BASE_ESP_LOG_H: &str = r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include "esp_err.h"
typedef enum { ESP_LOG_NONE=0, ESP_LOG_ERROR, ESP_LOG_WARN, ESP_LOG_INFO, ESP_LOG_DEBUG, ESP_LOG_VERBOSE } esp_log_level_t;
static inline void esp_log_level_set(const char *tag, esp_log_level_t level) { (void)tag; (void)level; }
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) ((void)0)
#define ESP_LOGV(tag, fmt, ...) ((void)0)
#define ESP_LOG_BUFFER_HEX(tag, buf, len) do { printf("HEX %s len=%d\n", tag, (int)(len)); (void)(buf); } while (0)
#define ESP_LOG_BUFFER_HEX_LEVEL(tag, buf, len, lvl) do { printf("HEX %s len=%d\n", tag, (int)(len)); (void)(buf); (void)(lvl); } while (0)
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) do { printf("HEXDUMP %s len=%d\n", tag, (int)(len)); (void)(buf); (void)(lvl); } while (0)
#define LOG_COLOR_I ""
#define LOG_RESET_COLOR ""
"#;

pub const BASE_FREERTOS_H: &str = r#"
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
#define pdFAIL 0
#define portTICK_PERIOD_MS 1
#define portMAX_DELAY 0xFFFFFFFFU
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
#define tskNO_AFFINITY (-1)
#define BIT0 (1U << 0)
#define BIT1 (1U << 1)
#define BIT2 (1U << 2)
#define BIT3 (1U << 3)
#define BIT(n) (1U << (n))
#define BIT64(n) (1ULL << (n))
#define portYIELD_FROM_ISR() ((void)0)
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef int BaseType_t;
typedef unsigned int UBaseType_t;
typedef void *TaskHandle_t;
typedef void *QueueHandle_t;
typedef void *SemaphoreHandle_t;
typedef void *EventGroupHandle_t;
typedef void (*TaskFunction_t)(void *);
#define MALLOC_CAP_DMA (1U << 0)
#define MALLOC_CAP_INTERNAL (1U << 1)
#define MALLOC_CAP_SPIRAM (1U << 2)
#define MALLOC_CAP_8BIT (1U << 3)
#define MALLOC_CAP_DEFAULT (1U << 4)
static inline void *heap_caps_malloc(size_t sz, uint32_t caps) { (void)caps; return malloc(sz); }
static inline void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps) { (void)caps; return calloc(n, sz); }
static inline void heap_caps_free(void *p) { free(p); }
"#;

pub const BASE_TASK_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out);
BaseType_t xTaskCreatePinnedToCore(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out, BaseType_t core);
void vTaskDelay(TickType_t ticks);
void vTaskDelete(TaskHandle_t h);
"#;

pub const BASE_QUEUE_H: &str = r#"
#pragma once
#include "freertos/FreeRTOS.h"
QueueHandle_t xQueueCreate(UBaseType_t len, UBaseType_t item_sz);
BaseType_t xQueueSend(QueueHandle_t q, const void *item, TickType_t tout);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t tout);
void vQueueDelete(QueueHandle_t q);
static inline BaseType_t xQueueReset(QueueHandle_t q) { (void)q; return pdPASS; }
"#;

pub const BASE_ESP_CONSOLE_H: &str = r#"
#pragma once
#include "esp_err.h"
typedef struct esp_console_repl_s esp_console_repl_t;
typedef struct { const char *prompt; const char *history_save_path; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int channel; } esp_console_dev_uart_config_t;
typedef struct { int channel; } esp_console_dev_usb_cdc_config_t;
typedef struct { int channel; } esp_console_dev_usb_serial_jtag_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .history_save_path = NULL, .max_cmdline_length = 256 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .channel = 0 }
#define ESP_CONSOLE_DEV_CDC_CONFIG_DEFAULT() { .channel = 0 }
#define ESP_CONSOLE_DEV_USB_SERIAL_JTAG_CONFIG_DEFAULT() { .channel = 0 }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_new_repl_usb_cdc(const esp_console_dev_usb_cdc_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_new_repl_usb_serial_jtag(const esp_console_dev_usb_serial_jtag_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#;
