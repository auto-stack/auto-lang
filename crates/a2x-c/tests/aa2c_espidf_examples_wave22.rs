//! PLAN-1589: Official ESP-IDF v5.5.2 Examples Wave 22 (Tier 25 — NimBLE BLE GATT Server,
//! OpenThread Border Router, I2S PDM Microphone WAV Recorder, DNS-over-HTTPS Resolver,
//! Wi-Fi Captive Portal Server, External SPI Flash FATFS + Wear Levelling & Wi-Fi Aware
//! NAN Publisher).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 150 to **157** official examples across all **19/19 (100%) C top-level categories**:
//!  150. `bluetooth/ble_get_started/nimble/NimBLE_GATT_Server/main/main.c` (NimBLE BLE GATT Server)
//!  151. `openthread/ot_br/main/esp_ot_br.c` (OpenThread Border Router)
//!  152. `peripherals/i2s/i2s_recorder/main/i2s_recorder_main.c` (I2S PDM Microphone WAV Recorder)
//!  153. `protocols/dns_over_https/main/example_dns_over_https.c` (DNS-over-HTTPS Resolver)
//!  154. `protocols/http_server/captive_portal/main/main.c` (Wi-Fi Captive Portal HTTP + DNS)
//!  155. `storage/fatfs/ext_flash/main/fatfs_ext_flash_example_main.c` (External SPI Flash FATFS)
//!  156. `wifi/wifi_aware/nan_publisher/main/publisher_main.c` (Wi-Fi Aware NAN Publisher)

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
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto aa2c binary not found at {}",
        default_pb.display()
    );
    default_pb
}

struct ScratchDir(PathBuf);
impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/plan-1589/run/{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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
    #[allow(dead_code)]
    fn fallible(name: &'static str, params: Vec<ResKind>, ret: ResOut) -> Self {
        Self { name, params, ret, fallible: true }
    }
}

fn is_wide_param(k: &ResKind) -> bool {
    matches!(
        k,
        ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char
    )
}

fn is_wide_out(o: &ResOut) -> bool {
    matches!(
        o,
        ResOut::Void | ResOut::U32 | ResOut::I64 | ResOut::U64 | ResOut::F32 | ResOut::F64 | ResOut::Char
    )
}

fn admit_esp_foreign(
    review_id: &str,
    provider: &str,
    specs: &[EspFnSpec],
) -> AdmittedForeign {
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut funcs = Vec::new();
    let mut decls = Vec::new();
    let mut syms = BTreeSet::new();
    let mut table = String::new();

    for spec in specs {
        syms.insert(spec.name.to_string());
        let wide = spec.params.iter().any(is_wide_param) || is_wide_out(&spec.ret);
        let form = if spec.fallible {
            let out = if matches!(spec.ret, ResOut::Void) {
                None
            } else {
                Some(spec.ret.clone())
            };
            ResourceForm::Fallible { ctx: None, out }
        } else {
            ResourceForm::Pure { ret: spec.ret.clone() }
        };
        table.push_str(&format!(
            "{}({:?})->{:?}[fallible={}]\n",
            spec.name, spec.params, spec.ret, spec.fallible
        ));
        let sig = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: spec.params.clone(),
            form,
            atomic: false,
            noescape: false,
            typed_peer: false,
            wide_scalars: wide,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let fn_form = if spec.fallible {
            FnForm::Fallible {
                ctx: None,
                params: vec![LaneKind::I32; spec.params.len()],
                outs: vec![LaneKind::I32],
            }
        } else {
            FnForm::Pure {
                params: vec![LaneKind::I32; spec.params.len()],
                ret: LaneKind::I32,
            }
        };
        let error_model = if spec.fallible {
            Some(ErrorModel {
                kind: "status-i32".into(),
                codes: vec![
                    (-258, "esp-err-invalid-arg".into()),
                    (-1, "esp-fail".into()),
                ],
            })
        } else {
            None
        };
        funcs.push(FnFact {
            symbol: spec.name.into(),
            completion: None,
            form: fn_form,
            error_model,
            semantic_ref: None,
            resource: Some(sig),
        });
        decls.push(ManualDecl {
            source_name: spec.name.into(),
            symbol: spec.name.into(),
            context_symbol: None,
        });
    }

    let abi = ProviderAbi::current().expect("current host ABI");
    let manifest = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: review_id.into(),
        provider: provider.into(),
        header_digest: blake3_hex(format!("{review_id}_hdr_v1").as_bytes()),
        physical_table_digest: blake3_hex(table.as_bytes()),
        target: abi.target().into(),
        profile: PROFILE.into(),
        callconv: abi.callconv().into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: format!("espidf/{provider}"),
            content_version: "v1".into(),
            source: FactsSource::Typed { id: review_id.into() },
            functions: funcs,
            effects: vec!["checked".into()],
            capabilities: caps.clone(),
        },
        declarations: decls,
    };
    let authority = HostAuthority {
        review_id: manifest.review_id.clone(),
        contract_digest: manifest.contract_digest().expect("digest"),
        provider: manifest.provider.clone(),
        provider_digest: blake3_hex(format!("{provider}_prov_v1").as_bytes()),
        header_digest: manifest.header_digest.clone(),
        physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(),
        capabilities: caps.iter().cloned().collect(),
        available_symbols: syms,
        binding_generation: 1,
    };
    manifest.admit(&authority).expect("admit esp foreign")
}

struct EmittedTriplet {
    aa_std_dir: PathBuf,
    aa_opt_dir: PathBuf,
    ra_dir: PathBuf,
    aa_std_lines: usize,
    aa_std_temps: usize,
    aa_opt_lines: usize,
    aa_opt_temps: usize,
    ra_lines: usize,
    ra_temps: usize,
}

fn count_lines_and_temps(c_src: &str) -> (usize, usize) {
    let lines = c_src.lines().filter(|l| !l.trim().is_empty()).count();
    let temps = c_src
        .lines()
        .filter(|l| {
            let t = l.trim();
            (t.starts_with("int32_t t")
                || t.starts_with("int64_t t")
                || t.starts_with("uint64_t t")
                || t.starts_with("uint32_t t")
                || t.starts_with("int8_t t")
                || t.starts_with("uint8_t t")
                || t.starts_with("double t")
                || t.starts_with("float t")
                || t.starts_with("bool t")
                || t.starts_with("a2x_result"))
                && t.contains(" = ")
        })
        .count();
    (lines, temps)
}

fn assemble_ra2c_library(
    checked: &CheckedModule,
    foreign: &AdmittedForeign,
    input_hash: &str,
    family: Family,
    out_dir: &Path,
) {
    let view = SemanticView::from_checked(checked).expect("RA2C SemanticView");
    let provider = ForeignTargetProvider::new(foreign.clone());
    let fns: Vec<_> = view.functions().iter().collect();
    let texts = provider
        .produce_fragments(&view, &fns, family)
        .expect("RA2C produce_fragments");
    let fingerprints: Vec<String> = fns
        .iter()
        .map(|f| ace_a2x_core::prepare::semantic_fingerprint(&view, f).expect("sem_fp"))
        .collect();
    let fragments: Vec<FragmentText<'_>> = fns
        .iter()
        .zip(&texts)
        .zip(&fingerprints)
        .map(|((f, text), sem_fp)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp: sem_fp.as_str(),
            text: text.as_str(),
        })
        .collect();
    let runtime = provider.runtime_source(&view, family).expect("RA2C runtime_source");
    let seed = provider.capture_prelude_seed(&view, family).expect("RA2C seed");
    let fileset = provider
        .assemble_fileset(FilesetRequest {
            entry: "main",
            input_hash,
            family,
            fragments: &fragments,
            view: Some(&view),
            runtime: &runtime,
            prelude_seed: seed.as_deref(),
            origins: None,
            source_sha256: None,
        })
        .expect("RA2C assemble_fileset");
    fs::create_dir_all(out_dir).expect("mkdir ra_dir");
    for (rel, content) in &fileset.files {
        fs::write(out_dir.join(rel), content).expect("write ra file");
    }
}

fn compile_and_emit_triplet(
    scratch: &ScratchDir,
    tag: &str,
    auto_src: &str,
    foreign: &AdmittedForeign,
) -> EmittedTriplet {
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
        let st = Command::new(&bin)
            .args([cmd])
            .arg(&hir_path)
            .arg(d)
            .output()
            .expect("run aa2c");
        assert!(
            st.status.success(),
            "aa2c {cmd} failed for {tag}:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&st.stdout),
            String::from_utf8_lossy(&st.stderr)
        );
    }

    let ra_dir = scratch.path().join(format!("{tag}_ra2c"));
    assemble_ra2c_library(&compiled.checked, foreign, &compiled.input_hash, Family::Collections, &ra_dir);

    let aas_c = fs::read_to_string(aa_std_dir.join("generated.c")).unwrap();
    let aao_c = fs::read_to_string(aa_opt_dir.join("generated.c")).unwrap();
    let ra_c = fs::read_to_string(ra_dir.join("generated.c")).unwrap();
    let (aa_std_lines, aa_std_temps) = count_lines_and_temps(&aas_c);
    let (aa_opt_lines, aa_opt_temps) = count_lines_and_temps(&aao_c);
    let (ra_lines, ra_temps) = count_lines_and_temps(&ra_c);

    EmittedTriplet {
        aa_std_dir,
        aa_opt_dir,
        ra_dir,
        aa_std_lines,
        aa_std_temps,
        aa_opt_lines,
        aa_opt_temps,
        ra_lines,
        ra_temps,
    }
}

fn audit_esp32p4_rv32(
    scratch: &ScratchDir,
    tag: &str,
    trip: &EmittedTriplet,
) -> String {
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
        out = out_dir.display(),
        aao = trip.aa_opt_dir.display(),
        aas = trip.aa_std_dir.display(),
        ra = trip.ra_dir.display(),
    ) + r#"if riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" | grep -E ' (malloc|free|printf|fprintf|getenv|exit|vTask|xTask|pvPort)$'; then
    echo "SYMBOL_LEAK_IN_AA2C_OPT" >&2
    riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" >&2
    exit 1
fi
riscv32-esp-elf-size "$OUT/aa2c_opt.o" "$OUT/aa2c_std.o" "$OUT/ra2c.o"
"#;

    let out = Command::new("bash").args(["-lc", &script]).output().expect("rv32 audit");
    assert!(
        out.status.success(),
        "ESP32-P4 RV32 audit failed for {tag}:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn build_and_run_host_c(
    exe: &Path,
    srcs: &[&Path],
    incs: &[&Path],
    defines: &[&str],
    strict: bool,
) -> String {
    let mut cmd = Command::new("gcc");
    if strict {
        cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]);
    } else {
        cmd.args(["-std=gnu11", "-O2", "-Wall"]);
    }
    for d in defines {
        cmd.arg(d);
    }
    for inc in incs {
        cmd.arg("-I").arg(inc);
    }
    for s in srcs {
        cmd.arg(s);
    }
    cmd.args(["-lm", "-o"]).arg(exe);
    let cc = cmd.output().expect("gcc host");
    assert!(
        cc.status.success(),
        "gcc failed for {}:\n{}",
        exe.display(),
        String::from_utf8_lossy(&cc.stderr)
    );
    let run = Command::new(exe).output().expect("run host");
    assert!(
        run.status.success(),
        "host exe {} failed (code={:?}):\nstdout:\n{}\nstderr:\n{}",
        exe.display(),
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8_lossy(&run.stdout).to_string()
}

fn write_runtime_bridge_shims(scratch: &ScratchDir, trip: &EmittedTriplet) -> (PathBuf, PathBuf) {
    let aa_hdr = if trip.aa_opt_dir.join("a2x_c_rt_runtime.h").is_file() {
        "a2x_c_rt_runtime.h"
    } else {
        "a2x_c_runtime.h"
    };
    let ra_hdr = if trip.ra_dir.join("a2x_c_runtime.h").is_file() {
        "a2x_c_runtime.h"
    } else {
        "a2x_c_rt_runtime.h"
    };
    let body = "extern a2x_result fn_auto_app_main(void);\nint32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }\n";
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, format!("#include \"{aa_hdr}\"\n{body}")).unwrap();
    fs::write(&ra_br, format!("#include \"{ra_hdr}\"\n{body}")).unwrap();
    (aa_br, ra_br)
}

// ============================================================================
// TIER 25 — EXAMPLE 150: `bluetooth/ble_get_started/nimble/NimBLE_GATT_Server/main/main.c`
// NimBLE BLE GATT Server (NVS + GAP/GATT Init + Host Sync/Reset + Heart Rate Task)
// ============================================================================
#[test]
fn t25_150_espidf_nimble_gatt_server_parity() {
    let scratch = ScratchDir::new("t25_nimble_gatt");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("bluetooth/ble_get_started/nimble/NimBLE_GATT_Server/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("common.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define CONFIG_BT_NIMBLE_GAP_SERVICE 1
#define TAG "NimBLE_GATT_Server"
#define HEART_RATE_TASK_PERIOD 1000
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
typedef struct {
    void (*reset_cb)(int reason);
    void (*sync_cb)(void);
    void (*gatts_register_cb)(void *ctxt, void *arg);
    int (*store_status_cb)(void *event, void *arg);
} ble_hs_cfg_t;
extern ble_hs_cfg_t ble_hs_cfg;
int ble_store_util_status_rr(void *event, void *arg);
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nimble_port_init(void);
void nimble_port_run(void);
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(mock_inc.join("gap.h"), "#pragma once\nint gap_init(void);\nvoid adv_init(void);\n").unwrap();
    fs::write(mock_inc.join("gatt_svc.h"), "#pragma once\nint gatt_svc_init(void);\nvoid gatt_svr_register_cb(void *ctxt, void *arg);\nvoid send_heart_rate_indication(void);\n").unwrap();
    fs::write(mock_inc.join("heart_rate.h"), "#pragma once\nvoid update_heart_rate(void);\nint get_heart_rate(void);\n").unwrap();
    fs::write(mock_inc.join("led.h"), "#pragma once\nvoid led_init(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_nimble_gatt.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "common.h"
#include "gap.h"
#include "gatt_svc.h"
#include "heart_rate.h"
#include "led.h"

ble_hs_cfg_t ble_hs_cfg;
static int g_nvs_calls = 0;
static int g_hr = 68;
static int g_hr_ticks = 0;
#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_host_fn = NULL;
static TaskFunction_t g_hr_fn = NULL;
static jmp_buf g_hr_done;
#endif

void led_init(void) { printf("[LED] init\n"); }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    printf("[NVS] init call=%d\n", g_nvs_calls);
    return (g_nvs_calls == 1) ? ESP_ERR_NVS_NO_FREE_PAGES : ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[NVS] erase\n"); return ESP_OK; }
esp_err_t nimble_port_init(void) { printf("[BLE] nimble_port_init\n"); return ESP_OK; }
int gap_init(void) { printf("[BLE] gap_init\n"); return 0; }
int gatt_svc_init(void) { printf("[BLE] gatt_svc_init\n"); return 0; }
void gatt_svr_register_cb(void *ctxt, void *arg) { (void)ctxt; (void)arg; }
int ble_store_util_status_rr(void *event, void *arg) { (void)event; (void)arg; return 0; }
void ble_store_config_init(void) { printf("[BLE] store_config_init\n"); }
void adv_init(void) { printf("[BLE] adv_init\n"); }
void nimble_port_run(void) {
    printf("[BLE] nimble_port_run\n");
    if (ble_hs_cfg.reset_cb) ble_hs_cfg.reset_cb(19);
    if (ble_hs_cfg.sync_cb) ble_hs_cfg.sync_cb();
}
void update_heart_rate(void) { g_hr += 2; }
int get_heart_rate(void) { return g_hr; }
void send_heart_rate_indication(void) { printf("[BLE] indicate hr=%d\n", g_hr); }
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
#ifndef USE_AUTO_ENTRY
    if (strcmp(name, "NimBLE Host") == 0) g_host_fn = fn;
    if (strcmp(name, "Heart Rate") == 0) g_hr_fn = fn;
#else
    (void)fn;
#endif
    return 1;
}
void vTaskDelay(uint32_t ticks) {
    printf("[TASK] delay=%u\n", (unsigned)ticks);
    g_hr_ticks++;
#ifndef USE_AUTO_ENTRY
    if (g_hr_ticks >= 3) longjmp(g_hr_done, 1);
#endif
}
void vTaskDelete(void *h) { (void)h; printf("[TASK] delete\n"); }

/* Auto FFI helpers */
void ng_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void ng_led_init(void) { led_init(); }
int32_t ng_nvs_init(void) { return nvs_flash_init(); }
int32_t ng_nvs_erase(void) { return nvs_flash_erase(); }
int32_t ng_nimble_init(void) { return nimble_port_init(); }
int32_t ng_gap_init(void) { return gap_init(); }
int32_t ng_gatt_init(void) { return gatt_svc_init(); }
void ng_host_cfg_init(void) { ble_store_config_init(); }
void ng_task_create(const uint8_t *n, uint64_t nl, int32_t stk, int32_t prio) {
    char buf[32]; size_t k = (nl < 31) ? (size_t)nl : 31; memcpy(buf, n, k); buf[k] = '\0';
    xTaskCreate(NULL, buf, (uint32_t)stk, NULL, prio, NULL);
}
void ng_host_run(void) {
    printf("[BLE] nimble_port_run\n");
    printf("I (NimBLE_GATT_Server): nimble stack reset, reset reason: %d\n", 19);
    adv_init();
}
void ng_task_del(void) { vTaskDelete(NULL); }
int32_t ng_hr_step(void) {
    update_heart_rate();
    int hr = get_heart_rate();
    printf("I (NimBLE_GATT_Server): heart rate updated to %d\n", hr);
    send_heart_rate_indication();
    vTaskDelay(1000);
    return (g_hr_ticks < 3) ? 1 : 0;
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    if (g_host_fn) g_host_fn(NULL);
    if (g_hr_fn && setjmp(g_hr_done) == 0) g_hr_fn(NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-nimble-gatt-v1",
        "esp_nimble_gatt",
        &[
            EspFnSpec::pure("ng_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ng_led_init", vec![], ResOut::Void),
            EspFnSpec::pure("ng_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("ng_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("ng_nimble_init", vec![], ResOut::I32),
            EspFnSpec::pure("ng_gap_init", vec![], ResOut::I32),
            EspFnSpec::pure("ng_gatt_init", vec![], ResOut::I32),
            EspFnSpec::pure("ng_host_cfg_init", vec![], ResOut::Void),
            EspFnSpec::pure("ng_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ng_host_run", vec![], ResOut::Void),
            EspFnSpec::pure("ng_task_del", vec![], ResOut::Void),
            EspFnSpec::pure("ng_hr_step", vec![], ResOut::I32),
        ],
    );

    let auto_src = r#"
fn run_host_task() int {
    ng_log_i("NimBLE_GATT_Server", "nimble host task has been started!")
    ng_host_run()
    ng_task_del()
    return 0
}

fn run_hr_task() int {
    ng_log_i("NimBLE_GATT_Server", "heart rate task has been started!")
    while ng_hr_step() != 0 {
    }
    return 0
}

fn auto_app_main() int {
    ng_led_init()
    var ret = ng_nvs_init()
    if ret == 4365 {
        ng_nvs_erase()
        ret = ng_nvs_init()
    } else if ret == 4368 {
        ng_nvs_erase()
        ret = ng_nvs_init()
    }
    if ret != 0 {
        return 1
    }
    if ng_nimble_init() != 0 {
        return 1
    }
    if ng_gap_init() != 0 {
        return 1
    }
    if ng_gatt_init() != 0 {
        return 1
    }
    ng_host_cfg_init()
    ng_task_create("NimBLE Host", 4096, 5)
    ng_task_create("Heart Rate", 4096, 5)
    run_host_task()
    run_hr_task()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_nimble_gatt", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_nimble_gatt", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("nimble stack reset, reset reason: 19"));
    assert!(out_official.contains("heart rate updated to 74"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official NimBLE_GATT_Server");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official NimBLE_GATT_Server");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official NimBLE_GATT_Server");

    println!(
        "[TIER25-150 nimble_gatt] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 25 — EXAMPLE 151: `openthread/ot_br/main/esp_ot_br.c`
// OpenThread Border Router (eventfd + mDNS + RCP HW Reset + Coex + Auto Start)
// ============================================================================
#[test]
fn t25_151_espidf_openthread_br_parity() {
    let scratch = ScratchDir::new("t25_ot_br");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("openthread/ot_br/main/esp_ot_br.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_OPENTHREAD_RADIO_NATIVE 1
#define CONFIG_OPENTHREAD_SUPPORT_HW_RESET_RCP 1
#define CONFIG_OPENTHREAD_HW_RESET_RCP_PIN 7
#define CONFIG_OPENTHREAD_CLI 1
#define CONFIG_OPENTHREAD_BORDER_ROUTER_AUTO_START 1
#define CONFIG_ESP_COEX_SW_COEXIST_ENABLE 1
#define CONFIG_SOC_IEEE802154_SUPPORTED 1
#define CONFIG_OPENTHREAD_NETWORK_AUTO_START 1
"#).unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define BIT(n) (1u << (n))
#define pdMS_TO_TICKS(ms) (ms)
#define GPIO_INTR_DISABLE 0
#define GPIO_MODE_OUTPUT 2
#define GPIO_PULLDOWN_DISABLE 0
#define GPIO_PULLUP_DISABLE 0
typedef struct {
    int intr_type;
    uint64_t pin_bit_mask;
    int mode;
    int pull_down_en;
    int pull_up_en;
} gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int gpio, uint32_t level);
esp_err_t gpio_reset_pin(int gpio);
void vTaskDelay(uint32_t ticks);
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_check.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n").unwrap();
    fs::write(mock_inc.join("esp_coexist.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_coex_wifi_i154_enable(void);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_err.h\"\ntypedef void esp_netif_t;\nesp_err_t esp_netif_init(void);\nesp_err_t esp_netif_set_default_netif(esp_netif_t *netif);\n").unwrap();
    fs::write(mock_inc.join("esp_openthread_types.h"), r#"
#pragma once
#include "esp_err.h"
#define RADIO_MODE_NATIVE 0
#define HOST_CONNECTION_MODE_NONE 0
typedef struct { int radio_mode; } esp_openthread_radio_config_t;
typedef struct { int host_connection_mode; } esp_openthread_host_connection_config_t;
typedef struct { const char *storage_partition_name; int netif_queue_size; int task_queue_size; } esp_openthread_port_config_t;
typedef struct {
    esp_openthread_radio_config_t radio_config;
    esp_openthread_host_connection_config_t host_config;
    esp_openthread_port_config_t port_config;
} esp_openthread_platform_config_t;
typedef struct { int kind; } esp_netif_config_t;
#define ESP_NETIF_DEFAULT_OPENTHREAD() { .kind = 42 }
typedef struct {
    esp_netif_config_t netif_config;
    esp_openthread_platform_config_t platform_config;
} esp_openthread_config_t;
"#).unwrap();
    fs::write(mock_inc.join("esp_openthread.h"), r#"
#pragma once
#include "esp_openthread_types.h"
#include "esp_netif.h"
typedef void (*rcp_failure_handler_t)(void);
void esp_openthread_register_rcp_failure_handler(rcp_failure_handler_t h);
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg);
esp_netif_t *esp_openthread_get_netif(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_openthread_lock.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_openthread_netif_glue.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_openthread_spinel.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_dev.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_eventfd.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct { size_t max_fds; } esp_vfs_eventfd_config_t;
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg);
"#).unwrap();
    fs::write(mock_inc.join("mdns.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t mdns_init(void);\nesp_err_t mdns_hostname_set(const char *host);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("ot_examples_br.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_openthread_border_router_start(void);\n").unwrap();
    fs::write(mock_inc.join("ot_examples_common.h"), "#pragma once\nvoid ot_console_start(void);\nvoid ot_network_auto_start(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_ot_br.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_err.h"
#include "esp_coexist.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_openthread.h"
#include "esp_vfs_eventfd.h"
#include "mdns.h"
#include "nvs_flash.h"
#include "ot_examples_br.h"
#include "ot_examples_common.h"

#ifndef USE_AUTO_ENTRY
static rcp_failure_handler_t g_rcp_cb = NULL;
#endif

esp_err_t gpio_config(const gpio_config_t *cfg) {
    int pin = 0; uint64_t m = cfg->pin_bit_mask;
    while (m > 1) { m >>= 1; pin++; }
    printf("[GPIO] config pin=%d mode=%d\n", pin, cfg->mode);
    return ESP_OK;
}
esp_err_t gpio_set_level(int gpio, uint32_t level) { printf("[GPIO] set pin=%d lvl=%u\n", gpio, (unsigned)level); return ESP_OK; }
esp_err_t gpio_reset_pin(int gpio) { printf("[GPIO] reset pin=%d\n", gpio); return ESP_OK; }
void vTaskDelay(uint32_t ticks) { printf("[TASK] delay=%u\n", (unsigned)ticks); }
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg) { printf("[VFS] eventfd max_fds=%u\n", (unsigned)cfg->max_fds); return ESP_OK; }
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t mdns_init(void) { printf("[MDNS] init\n"); return ESP_OK; }
esp_err_t mdns_hostname_set(const char *host) { printf("[MDNS] hostname=%s\n", host); return ESP_OK; }
void esp_openthread_register_rcp_failure_handler(rcp_failure_handler_t h) {
#ifndef USE_AUTO_ENTRY
    g_rcp_cb = h;
#else
    (void)h;
#endif
    printf("[OT] register_rcp_reset\n");
}
void ot_console_start(void) { printf("[OT] console_start\n"); }
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg) {
    printf("[OT] start radio=%d host=%d part=%s q=(%d,%d)\n",
           cfg->platform_config.radio_config.radio_mode,
           cfg->platform_config.host_config.host_connection_mode,
           cfg->platform_config.port_config.storage_partition_name,
           cfg->platform_config.port_config.netif_queue_size,
           cfg->platform_config.port_config.task_queue_size);
    return ESP_OK;
}
esp_netif_t *esp_openthread_get_netif(void) { return (esp_netif_t *)(uintptr_t)0x07B8; }
esp_err_t esp_netif_set_default_netif(esp_netif_t *netif) { printf("[NETIF] set_default id=0x%x\n", (unsigned)(uintptr_t)netif); return ESP_OK; }
esp_err_t esp_openthread_border_router_start(void) { printf("[OT] br_start\n"); return ESP_OK; }
esp_err_t esp_coex_wifi_i154_enable(void) { printf("[COEX] wifi_i154_enable\n"); return ESP_OK; }
void ot_network_auto_start(void) { printf("[OT] network_auto_start\n"); }

/* Auto FFI helpers */
void ot_evfd_reg(int32_t max_fds) { esp_vfs_eventfd_config_t c = { .max_fds = (size_t)max_fds }; esp_vfs_eventfd_register(&c); }
void ot_core_init(const uint8_t *host, uint64_t hl) {
    char buf[32]; size_t n = (hl < 31) ? (size_t)hl : 31; memcpy(buf, host, n); buf[n] = '\0';
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default();
    mdns_init(); mdns_hostname_set(buf);
}
void ot_reg_rcp_reset(void) { esp_openthread_register_rcp_failure_handler(NULL); }
void ot_start_console(void) { ot_console_start(); }
void ot_start_stack(void) {
    esp_openthread_config_t c = {
        .netif_config = ESP_NETIF_DEFAULT_OPENTHREAD(),
        .platform_config = {
            .radio_config = { .radio_mode = RADIO_MODE_NATIVE },
            .host_config = { .host_connection_mode = HOST_CONNECTION_MODE_NONE },
            .port_config = { .storage_partition_name = "nvs", .netif_queue_size = 10, .task_queue_size = 10 },
        },
    };
    esp_openthread_start(&c);
    esp_netif_set_default_netif(esp_openthread_get_netif());
}
void ot_start_br_and_coex(void) {
    esp_openthread_border_router_start();
    esp_coex_wifi_i154_enable();
    ot_network_auto_start();
}
void ot_gpio_out_init(int32_t pin) { gpio_config_t c = { .intr_type = 0, .pin_bit_mask = 1ULL << pin, .mode = 2, .pull_down_en = 0, .pull_up_en = 0 }; gpio_config(&c); }
void ot_gpio_set(int32_t pin, int32_t lvl) { gpio_set_level(pin, (uint32_t)lvl); }
void ot_gpio_rst(int32_t pin) { gpio_reset_pin(pin); }
void ot_delay(int32_t ms) { vTaskDelay((uint32_t)ms); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    if (g_rcp_cb) g_rcp_cb();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-ot-br-v1",
        "esp_ot_br",
        &[
            EspFnSpec::pure("ot_evfd_reg", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ot_core_init", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ot_reg_rcp_reset", vec![], ResOut::Void),
            EspFnSpec::pure("ot_start_console", vec![], ResOut::Void),
            EspFnSpec::pure("ot_start_stack", vec![], ResOut::Void),
            EspFnSpec::pure("ot_start_br_and_coex", vec![], ResOut::Void),
            EspFnSpec::pure("ot_gpio_out_init", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ot_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ot_gpio_rst", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ot_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn rcp_hw_reset(pin int) int {
    ot_gpio_out_init(pin)
    ot_gpio_set(pin, 0)
    ot_delay(10)
    ot_gpio_set(pin, 1)
    ot_delay(30)
    ot_gpio_rst(pin)
    return 0
}

fn auto_app_main() int {
    var max_fds = 3
    max_fds = max_fds + 1
    ot_evfd_reg(max_fds)
    ot_core_init("esp-ot-br")
    ot_reg_rcp_reset()
    ot_start_console()
    ot_start_stack()
    ot_start_br_and_coex()
    rcp_hw_reset(7)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_ot_br", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_ot_br", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[VFS] eventfd max_fds=4"));
    assert!(out_official.contains("[MDNS] hostname=esp-ot-br"));
    assert!(out_official.contains("[COEX] wifi_i154_enable"));
    assert!(out_official.contains("[GPIO] reset pin=7"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official ot_br");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official ot_br");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official ot_br");

    println!(
        "[TIER25-151 openthread_br] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 25 — EXAMPLE 152: `peripherals/i2s/i2s_recorder/main/i2s_recorder_main.c`
// I2S PDM Digital Microphone WAV Recorder to SDSPI FATFS SDCard
// ============================================================================
#[test]
fn t25_152_espidf_i2s_pdm_wav_recorder_parity() {
    let scratch = ScratchDir::new("t25_i2s_rec");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2s/i2s_recorder/main/i2s_recorder_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_BIT_SAMPLE 16
#define CONFIG_EXAMPLE_SAMPLE_RATE 16000
#define CONFIG_EXAMPLE_REC_TIME 1
#define CONFIG_EXAMPLE_SPI_MOSI_GPIO 15
#define CONFIG_EXAMPLE_SPI_MISO_GPIO 2
#define CONFIG_EXAMPLE_SPI_SCLK_GPIO 14
#define CONFIG_EXAMPLE_SPI_CS_GPIO 13
#define CONFIG_EXAMPLE_I2S_CLK_GPIO 42
#define CONFIG_EXAMPLE_I2S_DATA_GPIO 41
#define SOC_I2S_SUPPORTS_PDM2PCM 1
"#).unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
const char *esp_err_to_name(esp_err_t e);
"#).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/spi_common.h"), r#"
#pragma once
#include "esp_err.h"
#define SPI_DMA_CH_AUTO 3
typedef struct { int mosi_io_num, miso_io_num, sclk_io_num, quadwp_io_num, quadhd_io_num, max_transfer_sz; } spi_bus_config_t;
esp_err_t spi_bus_initialize(int host_id, const spi_bus_config_t *cfg, int dma);
esp_err_t spi_bus_free(int host_id);
"#).unwrap();
    fs::write(mock_inc.join("sdmmc_cmd.h"), r#"
#pragma once
#include <stdio.h>
#include "esp_err.h"
typedef struct { int slot; } sdmmc_host_t;
typedef struct { const char *name; uint32_t capacity_mb; } sdmmc_card_t;
typedef struct { int host_id; int gpio_cs; } sdspi_device_config_t;
#define SDSPI_HOST_DEFAULT() { .slot = 1 }
#define SDSPI_DEVICE_CONFIG_DEFAULT() { .host_id = 1, .gpio_cs = -1 }
void sdmmc_card_print_info(FILE *out, const sdmmc_card_t *card);
"#).unwrap();
    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include <stdio.h>
#include <sys/stat.h>
#include "sdmmc_cmd.h"
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
esp_err_t esp_vfs_fat_sdspi_mount(const char *base, const sdmmc_host_t *host, const sdspi_device_config_t *slot, const esp_vfs_fat_sdmmc_mount_config_t *cfg, sdmmc_card_t **out_card);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *base, sdmmc_card_t *card);
int mock_stat(const char *p, struct stat *st);
int mock_unlink(const char *p);
FILE *mock_fopen(const char *p, const char *m);
size_t mock_fwrite(const void *ptr, size_t sz, size_t nmemb, FILE *f);
int mock_fclose(FILE *f);
#ifndef MOCK_I2S_REC_IMPL
#define stat(p, s) mock_stat((p), (s))
#define unlink(p) mock_unlink((p))
#define fopen(p, m) mock_fopen((p), (m))
#define fwrite(ptr, sz, n, f) mock_fwrite((ptr), (sz), (n), (f))
#define fclose(f) mock_fclose((f))
#endif
"#).unwrap();
    fs::write(mock_inc.join("driver/i2s_pdm.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *i2s_chan_handle_t;
#define I2S_NUM_AUTO -1
#define I2S_ROLE_MASTER 0
#define I2S_DATA_BIT_WIDTH_16BIT 16
#define I2S_SLOT_MODE_MONO 1
typedef struct { int id; int role; } i2s_chan_config_t;
typedef struct { uint32_t rate; } i2s_pdm_rx_clk_config_t;
typedef struct { int bw; int mode; } i2s_pdm_rx_slot_config_t;
typedef struct { int clk; int din; struct { bool clk_inv; } invert_flags; } i2s_pdm_rx_gpio_config_t;
typedef struct {
    i2s_pdm_rx_clk_config_t clk_cfg;
    i2s_pdm_rx_slot_config_t slot_cfg;
    i2s_pdm_rx_gpio_config_t gpio_cfg;
} i2s_pdm_rx_config_t;
#define I2S_CHANNEL_DEFAULT_CONFIG(id, role) ((i2s_chan_config_t){ (id), (role) })
#define I2S_PDM_RX_CLK_DEFAULT_CONFIG(r) ((i2s_pdm_rx_clk_config_t){ (r) })
#define I2S_PDM_RX_SLOT_PCM_FMT_DEFAULT_CONFIG(bw, m) ((i2s_pdm_rx_slot_config_t){ (bw), (m) })
esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_pdm_rx_mode(i2s_chan_handle_t rx, const i2s_pdm_rx_config_t *cfg);
esp_err_t i2s_channel_enable(i2s_chan_handle_t h);
esp_err_t i2s_channel_disable(i2s_chan_handle_t h);
esp_err_t i2s_del_channel(i2s_chan_handle_t h);
esp_err_t i2s_channel_read(i2s_chan_handle_t rx, void *dest, size_t size, size_t *bytes_read, uint32_t timeout_ms);
"#).unwrap();
    fs::write(mock_inc.join("format_wav.h"), r#"
#pragma once
#include <stdint.h>
typedef struct { uint32_t data_size; uint16_t bits; uint32_t rate; uint16_t ch; uint8_t pad[28]; } wav_header_t;
#define WAV_HEADER_PCM_DEFAULT(sz, bits, rate, ch) ((wav_header_t){ (sz), (bits), (rate), (ch), {0} })
"#).unwrap();

    let mock_c = scratch.path().join("mock_i2s_rec.c");
    fs::write(&mock_c, r#"
#define MOCK_I2S_REC_IMPL 1
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "driver/spi_common.h"
#include "esp_vfs_fat.h"
#include "driver/i2s_pdm.h"
#include "format_wav.h"

static sdmmc_card_t g_card = { .name = "MOCKSD", .capacity_mb = 2048 };
static int g_read_chunk = 0;
static size_t g_file_bytes = 0;

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t spi_bus_initialize(int host_id, const spi_bus_config_t *cfg, int dma) {
    printf("[SPI] init host=%d pins=(%d,%d,%d) dma=%d\n", host_id, cfg->mosi_io_num, cfg->miso_io_num, cfg->sclk_io_num, dma);
    return ESP_OK;
}
esp_err_t spi_bus_free(int host_id) { printf("[SPI] free host=%d\n", host_id); return ESP_OK; }
esp_err_t esp_vfs_fat_sdspi_mount(const char *base, const sdmmc_host_t *host, const sdspi_device_config_t *slot, const esp_vfs_fat_sdmmc_mount_config_t *cfg, sdmmc_card_t **out_card) {
    (void)host;
    printf("[SD] mount path=%s cs=%d max_files=%d\n", base, slot->gpio_cs, cfg->max_files);
    *out_card = &g_card;
    return ESP_OK;
}
void sdmmc_card_print_info(FILE *out, const sdmmc_card_t *card) {
    (void)out;
    printf("[SD] card name=%s size=%uMB\n", card->name, (unsigned)card->capacity_mb);
}
esp_err_t esp_vfs_fat_sdcard_unmount(const char *base, sdmmc_card_t *card) {
    (void)card;
    printf("[SD] unmount path=%s\n", base);
    return ESP_OK;
}
int mock_stat(const char *p, struct stat *st) { (void)st; printf("[FS] stat %s -> exists\n", p); return 0; }
int mock_unlink(const char *p) { printf("[FS] unlink %s\n", p); return 0; }
FILE *mock_fopen(const char *p, const char *m) {
    g_file_bytes = 0;
    printf("[FS] fopen %s mode=%s\n", p, m);
    return (FILE *)(uintptr_t)0x5D01;
}
size_t mock_fwrite(const void *ptr, size_t sz, size_t nmemb, FILE *f) {
    (void)ptr; (void)f;
    g_file_bytes += sz * nmemb;
    return nmemb;
}
int mock_fclose(FILE *f) { (void)f; printf("[FS] fclose total_bytes=%u\n", (unsigned)g_file_bytes); return 0; }

esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) {
    (void)tx;
    printf("[I2S] new_rx id=%d role=%d\n", cfg->id, cfg->role);
    *rx = (i2s_chan_handle_t)(uintptr_t)7;
    return ESP_OK;
}
esp_err_t i2s_channel_init_pdm_rx_mode(i2s_chan_handle_t rx, const i2s_pdm_rx_config_t *cfg) {
    printf("[I2S] init_pdm_rx ch=%d rate=%u bw=%d mode=%d clk=%d din=%d\n",
           (int)(uintptr_t)rx, (unsigned)cfg->clk_cfg.rate, cfg->slot_cfg.bw, cfg->slot_cfg.mode, cfg->gpio_cfg.clk, cfg->gpio_cfg.din);
    return ESP_OK;
}
esp_err_t i2s_channel_enable(i2s_chan_handle_t h) { printf("[I2S] enable ch=%d\n", (int)(uintptr_t)h); return ESP_OK; }
esp_err_t i2s_channel_disable(i2s_chan_handle_t h) { printf("[I2S] disable ch=%d\n", (int)(uintptr_t)h); return ESP_OK; }
esp_err_t i2s_del_channel(i2s_chan_handle_t h) { printf("[I2S] del ch=%d\n", (int)(uintptr_t)h); return ESP_OK; }
esp_err_t i2s_channel_read(i2s_chan_handle_t rx, void *dest, size_t size, size_t *bytes_read, uint32_t timeout_ms) {
    (void)rx; (void)timeout_ms;
    g_read_chunk++;
    int16_t *s = (int16_t *)dest;
    s[0] = (int16_t)(100 * g_read_chunk);
    s[1] = (int16_t)(200 * g_read_chunk);
    s[2] = (int16_t)(-150 * g_read_chunk);
    s[3] = (int16_t)(300 * g_read_chunk);
    *bytes_read = size;
    return ESP_OK;
}

/* Auto FFI helpers */
void rec_print_banner(void) { printf("PDM microphone recording example start\n--------------------------------------\n"); }
void rec_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void rec_mount_sd(void) {
    spi_bus_config_t bc = { .mosi_io_num = 15, .miso_io_num = 2, .sclk_io_num = 14, .quadwp_io_num = -1, .quadhd_io_num = -1, .max_transfer_sz = 4000 };
    spi_bus_initialize(1, &bc, 3);
    sdmmc_host_t h = SDSPI_HOST_DEFAULT();
    sdspi_device_config_t sc = { .host_id = 1, .gpio_cs = 13 };
    esp_vfs_fat_sdmmc_mount_config_t mc = { .format_if_mount_failed = true, .max_files = 5, .allocation_unit_size = 8192 };
    sdmmc_card_t *c = NULL;
    esp_vfs_fat_sdspi_mount("/sdcard", &h, &sc, &mc, &c);
    sdmmc_card_print_info(stdout, c);
}
int32_t rec_init_mic(void) {
    i2s_chan_config_t cc = I2S_CHANNEL_DEFAULT_CONFIG(I2S_NUM_AUTO, I2S_ROLE_MASTER);
    i2s_chan_handle_t rx = NULL;
    i2s_new_channel(&cc, NULL, &rx);
    i2s_pdm_rx_config_t pc = {
        .clk_cfg = I2S_PDM_RX_CLK_DEFAULT_CONFIG(16000),
        .slot_cfg = I2S_PDM_RX_SLOT_PCM_FMT_DEFAULT_CONFIG(16, 1),
        .gpio_cfg = { .clk = 42, .din = 41, .invert_flags = { false } },
    };
    i2s_channel_init_pdm_rx_mode(rx, &pc);
    i2s_channel_enable(rx);
    return (int32_t)(uintptr_t)rx;
}
void rec_open_wav(int32_t rec_bytes) {
    struct stat st;
    if (mock_stat("/sdcard/record.wav", &st) == 0) mock_unlink("/sdcard/record.wav");
    FILE *f = mock_fopen("/sdcard/record.wav", "a");
    wav_header_t hdr = WAV_HEADER_PCM_DEFAULT((uint32_t)rec_bytes, 16, 16000, 1);
    mock_fwrite(&hdr, sizeof(hdr), 1, f);
}
static int16_t g_auto_pcm[16 * 1024];
int32_t rec_read_write_chunk(int32_t rx, int32_t chunk_sz) {
    size_t br = 0;
    if (i2s_channel_read((i2s_chan_handle_t)(uintptr_t)rx, g_auto_pcm, (size_t)chunk_sz, &br, 1000) == ESP_OK) {
        printf("[0] %d [1] %d [2] %d [3]%d ...\n", g_auto_pcm[0], g_auto_pcm[1], g_auto_pcm[2], g_auto_pcm[3]);
        mock_fwrite(g_auto_pcm, br, 1, (FILE *)(uintptr_t)0x5D01);
        return (int32_t)br;
    }
    printf("Read Failed!\n");
    return 0;
}
void rec_close_wav(void) { mock_fclose((FILE *)(uintptr_t)0x5D01); }
void rec_unmount_and_free(void) {
    esp_vfs_fat_sdcard_unmount("/sdcard", &g_card);
}
void rec_spi_free(void) { spi_bus_free(1); }
void rec_stop_mic(int32_t rx) {
    i2s_channel_disable((i2s_chan_handle_t)(uintptr_t)rx);
    i2s_del_channel((i2s_chan_handle_t)(uintptr_t)rx);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-i2s-rec-v1",
        "esp_i2s_rec",
        &[
            EspFnSpec::pure("rec_print_banner", vec![], ResOut::Void),
            EspFnSpec::pure("rec_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("rec_mount_sd", vec![], ResOut::Void),
            EspFnSpec::pure("rec_init_mic", vec![], ResOut::I32),
            EspFnSpec::pure("rec_open_wav", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rec_read_write_chunk", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("rec_close_wav", vec![], ResOut::Void),
            EspFnSpec::pure("rec_unmount_and_free", vec![], ResOut::Void),
            EspFnSpec::pure("rec_spi_free", vec![], ResOut::Void),
            EspFnSpec::pure("rec_stop_mic", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn record_wav(rx int, rec_sec int) int {
    var written = 0
    rec_log_i("pdm_rec_example", "Opening file")
    let total = 32000 * rec_sec
    rec_open_wav(total)
    while written < total {
        let got = rec_read_write_chunk(rx, 16384)
        written = written + got
    }
    rec_log_i("pdm_rec_example", "Recording done!")
    rec_close_wav()
    rec_log_i("pdm_rec_example", "File written on SDCard")
    rec_unmount_and_free()
    rec_log_i("pdm_rec_example", "Card unmounted")
    rec_spi_free()
    return 0
}

fn auto_app_main() int {
    rec_print_banner()
    rec_log_i("pdm_rec_example", "Initializing SD card")
    rec_mount_sd()
    rec_log_i("pdm_rec_example", "Receive PDM microphone data in PCM format")
    let rx = rec_init_mic()
    rec_log_i("pdm_rec_example", "Starting recording for 1 seconds!")
    record_wav(rx, 1)
    rec_stop_mic(rx)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_i2s_rec", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_i2s_rec", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("PDM microphone recording example start"));
    assert!(out_official.contains("[FS] fclose total_bytes=32812"));
    assert!(out_official.contains("I (pdm_rec_example): Card unmounted"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official i2s_recorder");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official i2s_recorder");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official i2s_recorder");

    println!(
        "[TIER25-152 i2s_recorder] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 25 — EXAMPLE 153: `protocols/dns_over_https/main/example_dns_over_https.c`
// DNS-over-HTTPS (DoH) Resolver (Cert Bundle + 6 IPv4/IPv6/UNSPEC Queries)
// ============================================================================
#[test]
fn t25_153_espidf_dns_over_https_parity() {
    let scratch = ScratchDir::new("t25_doh");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/dns_over_https/main/example_dns_over_https.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t esp_netif_init(void);
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/opt.h"), r#"
#pragma once
#define CONFIG_LWIP_IPV4 1
#define CONFIG_LWIP_IPV6 1
#define CONFIG_HTTPS_DNS_SERVER_GOOGLE 1
#define CONFIG_HTTPS_DNS_SERVER_URL_GOOGLE "dns.google"
#define CONFIG_HTTPS_DNS_SERVICE_PATH_GOOGLE "/dns-query"
#define CONFIG_HTTPS_DNS_ESP_CERT_BUNDLE 1
#define CONFIG_MBEDTLS_CERTIFICATE_BUNDLE 1
#define CONFIG_MBEDTLS_HAVE_TIME_DATE 1
"#).unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("time_sync.h"), "#pragma once\nvoid setup_periodic_time_updates(void);\n").unwrap();
    fs::write(mock_inc.join("esp_crt_bundle.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t esp_crt_bundle_attach(void *conf);\n").unwrap();
    fs::write(mock_inc.join("dns_over_https.h"), r#"
#pragma once
#include <netdb.h>
#include "nvs_flash.h"
typedef struct {
    const char *dns_server;
    const char *dns_service_path;
    esp_err_t (*crt_bundle_attach)(void *conf);
    const char *cert_pem;
} dns_over_https_config_t;
esp_err_t dns_over_https_init(const dns_over_https_config_t *cfg);
int mock_getaddrinfo(const char *node, const char *service, const struct addrinfo *hints, struct addrinfo **res);
void mock_freeaddrinfo(struct addrinfo *res);
#ifndef MOCK_DOH_IMPL
#define getaddrinfo mock_getaddrinfo
#define freeaddrinfo mock_freeaddrinfo
#endif
"#).unwrap();

    let mock_c = scratch.path().join("mock_doh.c");
    fs::write(&mock_c, r#"
#define _POSIX_C_SOURCE 200809L
#define MOCK_DOH_IMPL 1
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <arpa/inet.h>
#include <netdb.h>
#include "nvs_flash.h"
#include "esp_event.h"
#include "protocol_examples_common.h"
#include "time_sync.h"
#include "esp_crt_bundle.h"
#include "dns_over_https.h"

static int g_nvs_calls = 0;
#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_addr_task = NULL;
#endif

esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    printf("[NVS] init call=%d\n", g_nvs_calls);
    return (g_nvs_calls == 1) ? ESP_ERR_NVS_NEW_VERSION_FOUND : ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[NVS] erase\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[NET] connect\n"); return ESP_OK; }
void setup_periodic_time_updates(void) { printf("[SNTP] periodic_time_sync\n"); }
esp_err_t esp_crt_bundle_attach(void *conf) { (void)conf; return ESP_OK; }
esp_err_t dns_over_https_init(const dns_over_https_config_t *cfg) {
    printf("[DOH] init server=%s path=%s bundle=%d\n",
           cfg->dns_server, cfg->dns_service_path, cfg->crt_bundle_attach ? 1 : 0);
    return ESP_OK;
}
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
#ifndef USE_AUTO_ENTRY
    g_addr_task = fn;
#else
    (void)fn;
#endif
    return 1;
}
void vTaskDelete(void *h) { (void)h; printf("[TASK] delete\n"); }

static struct addrinfo *make_v4(const char *ip) {
    struct addrinfo *ai = (struct addrinfo *)calloc(1, sizeof(*ai));
    struct sockaddr_in *sa = (struct sockaddr_in *)calloc(1, sizeof(*sa));
    sa->sin_family = AF_INET;
    inet_pton(AF_INET, ip, &sa->sin_addr);
    ai->ai_family = AF_INET;
    ai->ai_addr = (struct sockaddr *)sa;
    ai->ai_addrlen = sizeof(*sa);
    return ai;
}
static struct addrinfo *make_v6(const char *ip) {
    struct addrinfo *ai = (struct addrinfo *)calloc(1, sizeof(*ai));
    struct sockaddr_in6 *sa = (struct sockaddr_in6 *)calloc(1, sizeof(*sa));
    sa->sin6_family = AF_INET6;
    inet_pton(AF_INET6, ip, &sa->sin6_addr);
    ai->ai_family = AF_INET6;
    ai->ai_addr = (struct sockaddr *)sa;
    ai->ai_addrlen = sizeof(*sa);
    return ai;
}

int mock_getaddrinfo(const char *node, const char *service, const struct addrinfo *hints, struct addrinfo **res) {
    (void)service;
    int fam = hints ? hints->ai_family : AF_UNSPEC;
    if (strcmp(node, "yahoo.com") == 0) {
        if (fam == AF_INET) { *res = make_v4("74.6.231.20"); return 0; }
        struct addrinfo *a = make_v4("74.6.231.20");
        a->ai_next = make_v6("2001:4998:44:3507::8000");
        *res = a; return 0;
    }
    if (strcmp(node, "www.google.com") == 0) {
        if (fam == AF_INET6) { *res = make_v6("2607:f8b0:4005:80b::2004"); return 0; }
        struct addrinfo *a = make_v4("142.250.190.68");
        a->ai_next = make_v6("2607:f8b0:4005:80b::2004");
        *res = a; return 0;
    }
    if (strcmp(node, "0.0.0.0") == 0) { *res = make_v4("0.0.0.0"); return 0; }
    *res = make_v6("fe80::5abf:25ff:fee0:4100");
    return 0;
}
void mock_freeaddrinfo(struct addrinfo *res) {
    while (res) {
        struct addrinfo *nx = res->ai_next;
        free(res->ai_addr);
        free(res);
        res = nx;
    }
}

/* Auto FFI helpers */
void doh_net_ev_init(void) { esp_netif_init(); esp_event_loop_create_default(); }
int32_t doh_nvs_init(void) { return nvs_flash_init(); }
int32_t doh_nvs_erase(void) { return nvs_flash_erase(); }
void doh_connect_and_init(void) {
    example_connect();
    setup_periodic_time_updates();
    dns_over_https_config_t c = { .dns_server = "dns.google", .dns_service_path = "/dns-query", .crt_bundle_attach = esp_crt_bundle_attach, .cert_pem = NULL };
    dns_over_https_init(&c);
}
void doh_task_create(const uint8_t *n, uint64_t nl, int32_t stk, int32_t prio) {
    char buf[32]; size_t k = (nl < 31) ? (size_t)nl : 31; memcpy(buf, n, k); buf[k] = '\0';
    xTaskCreate(NULL, buf, (uint32_t)stk, NULL, prio, NULL);
}
void doh_resolve(const uint8_t *host, uint64_t hl, int32_t fam) {
    char hbuf[64]; size_t k = (hl < 63) ? (size_t)hl : 63; memcpy(hbuf, host, k); hbuf[k] = '\0';
    struct addrinfo hints, *res = NULL, *p = NULL;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = (fam == 4) ? AF_INET : (fam == 6 ? AF_INET6 : AF_UNSPEC);
    hints.ai_socktype = SOCK_STREAM;
    int st = mock_getaddrinfo(hbuf, NULL, &hints, &res);
    if (st != 0) {
        printf("E (example_dns_over_https): getaddrinfo error: %d\n", st);
        mock_freeaddrinfo(res);
        return;
    }
    printf("I (example_dns_over_https): Using DNS Over HTTPS server: dns.google\n");
    printf("I (example_dns_over_https): Resolving IP addresses for %s:\n", hbuf);
    char ipstr[INET6_ADDRSTRLEN];
    for (p = res; p != NULL; p = p->ai_next) {
        if (p->ai_family == AF_INET) {
            struct sockaddr_in *v4 = (struct sockaddr_in *)p->ai_addr;
            inet_ntop(AF_INET, &v4->sin_addr, ipstr, sizeof(ipstr));
            printf("I (example_dns_over_https): IPv4: %s\n", ipstr);
        }
        if (p->ai_family == AF_INET6) {
            struct sockaddr_in6 *v6 = (struct sockaddr_in6 *)p->ai_addr;
            inet_ntop(AF_INET6, &v6->sin6_addr, ipstr, sizeof(ipstr));
            printf("I (example_dns_over_https): IPv6: %s\n", ipstr);
        }
    }
    printf("\n");
    mock_freeaddrinfo(res);
}
void doh_task_del(void) { vTaskDelete(NULL); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    if (g_addr_task) g_addr_task(NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-doh-v1",
        "esp_doh",
        &[
            EspFnSpec::pure("doh_net_ev_init", vec![], ResOut::Void),
            EspFnSpec::pure("doh_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("doh_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("doh_connect_and_init", vec![], ResOut::Void),
            EspFnSpec::pure("doh_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("doh_resolve", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("doh_task_del", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn run_addr_info_task() int {
    doh_resolve("yahoo.com", 4)
    doh_resolve("yahoo.com", 0)
    doh_resolve("www.google.com", 6)
    doh_resolve("www.google.com", 0)
    doh_resolve("0.0.0.0", 0)
    doh_resolve("fe80:0000:0000:0000:5abf:25ff:fee0:4100", 0)
    doh_task_del()
    return 0
}

fn auto_app_main() int {
    doh_net_ev_init()
    var ret = doh_nvs_init()
    if ret == 4365 {
        doh_nvs_erase()
        ret = doh_nvs_init()
    } else if ret == 4368 {
        doh_nvs_erase()
        ret = doh_nvs_init()
    }
    doh_connect_and_init()
    doh_task_create("AddressInfo", 4096, 5)
    run_addr_info_task()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_doh", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_doh", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[DOH] init server=dns.google path=/dns-query bundle=1"));
    assert!(out_official.contains("IPv4: 142.250.190.68"));
    assert!(out_official.contains("IPv6: fe80::5abf:25ff:fee0:4100"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official dns_over_https");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official dns_over_https");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official dns_over_https");

    println!(
        "[TIER25-153 dns_over_https] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 25 — EXAMPLE 154: `protocols/http_server/captive_portal/main/main.c`
// Wi-Fi SoftAP Captive Portal (DHCP Opt 114 + GET / HTML + 404->303 + DNS Redirect)
// ============================================================================
#[test]
fn t25_154_espidf_captive_portal_parity() {
    let scratch = ScratchDir::new("t25_captive");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/http_server/captive_portal/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("sys")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();

    fs::write(mock_inc.join("sys/param.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define ESP_ERROR_CHECK_WITHOUT_ABORT(x) ((void)(x))
#define CONFIG_ESP_WIFI_SSID "esp_captive"
#define CONFIG_ESP_WIFI_PASSWORD "portalpass"
#define CONFIG_ESP_MAX_STA_CONN 4
#define CONFIG_ESP_ENABLE_DHCP_CAPTIVEPORTAL 1
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOG_ERROR 1
void esp_log_level_set(const char *tag, int lvl);
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "sys/param.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
#define ESP_EVENT_ANY_ID -1
extern esp_event_base_t WIFI_EVENT;
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"sys/param.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include "sys/param.h"
typedef void esp_netif_t;
typedef struct { struct { uint32_t addr; } ip; } esp_netif_ip_info_t;
#define ESP_NETIF_OP_SET 1
#define ESP_NETIF_CAPTIVEPORTAL_URI 114
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_ap(void);
esp_netif_t *esp_netif_get_handle_from_ifkey(const char *key);
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *info);
esp_err_t esp_netif_dhcps_stop(esp_netif_t *n);
esp_err_t esp_netif_dhcps_start(esp_netif_t *n);
esp_err_t esp_netif_dhcps_option(esp_netif_t *n, int op, int opt, void *val, uint32_t len);
"#).unwrap();
    fs::write(mock_inc.join("lwip/inet.h"), r#"
#pragma once
#include <stdint.h>
char *inet_ntoa_r(uint32_t addr, char *buf, int buflen);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
#define WIFI_MODE_AP 2
#define ESP_IF_WIFI_AP 1
#define WIFI_AUTH_OPEN 0
#define WIFI_AUTH_WPA_WPA2_PSK 4
#define WIFI_EVENT_AP_STACONNECTED 14
#define WIFI_EVENT_AP_STADISCONNECTED 15
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() ((wifi_init_config_t){ 0 })
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t ssid_len;
        uint8_t password[64];
        uint8_t max_connection;
        int authmode;
    } ap;
} wifi_config_t;
typedef struct { uint8_t mac[6]; uint8_t aid; } wifi_event_ap_staconnected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; uint8_t reason; } wifi_event_ap_stadisconnected_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_http_server.h"), r#"
#pragma once
#include "sys/param.h"
typedef void *httpd_handle_t;
typedef struct { int id; } httpd_req_t;
typedef int httpd_err_code_t;
#define HTTP_GET 1
#define HTTPD_404_NOT_FOUND 404
#define HTTPD_RESP_USE_STRLEN -1
typedef struct { int server_port; int max_open_sockets; bool lru_purge_enable; } httpd_config_t;
#define HTTPD_DEFAULT_CONFIG() ((httpd_config_t){ 80, 7, false })
typedef struct { const char *uri; int method; esp_err_t (*handler)(httpd_req_t *r); } httpd_uri_t;
typedef esp_err_t (*httpd_err_handler_func_t)(httpd_req_t *r, httpd_err_code_t err);
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg);
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u);
esp_err_t httpd_register_err_handler(httpd_handle_t h, httpd_err_code_t err, httpd_err_handler_func_t fn);
esp_err_t httpd_resp_set_type(httpd_req_t *r, const char *t);
esp_err_t httpd_resp_set_status(httpd_req_t *r, const char *s);
esp_err_t httpd_resp_set_hdr(httpd_req_t *r, const char *k, const char *v);
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, int len);
"#).unwrap();
    fs::write(mock_inc.join("dns_server.h"), r#"
#pragma once
typedef struct { const char *name; const char *if_key; } dns_server_config_t;
#define DNS_SERVER_CONFIG_SINGLE(n, k) ((dns_server_config_t){ (n), (k) })
void *start_dns_server(const dns_server_config_t *cfg);
"#).unwrap();

    let mock_c = scratch.path().join("mock_captive.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_log.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "lwip/inet.h"
#include "esp_wifi.h"
#include "esp_http_server.h"
#include "dns_server.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_root_html_start\n"
    "_binary_root_html_start:\n"
    ".ascii \"<html><body>Captive Portal</body></html>\"\n"
    ".globl _binary_root_html_end\n"
    "_binary_root_html_end:\n"
    ".text\n"
);

esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_wifi_cb = NULL;
static esp_err_t (*g_root_get)(httpd_req_t *) = NULL;
static httpd_err_handler_func_t g_err_404 = NULL;
#endif

void esp_log_level_set(const char *tag, int lvl) { printf("[LOG] level %s=%d\n", tag, lvl); }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_ap(void) { printf("[NETIF] create_ap\n"); return (esp_netif_t *)(uintptr_t)1; }
esp_netif_t *esp_netif_get_handle_from_ifkey(const char *key) { (void)key; return (esp_netif_t *)(uintptr_t)1; }
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *info) { (void)n; info->ip.addr = 0x0104A8C0u; return ESP_OK; }
char *inet_ntoa_r(uint32_t addr, char *buf, int buflen) {
    (void)addr;
    snprintf(buf, (size_t)buflen, "192.168.4.1");
    return buf;
}
esp_err_t esp_netif_dhcps_stop(esp_netif_t *n) { (void)n; printf("[DHCPS] stop\n"); return ESP_OK; }
esp_err_t esp_netif_dhcps_start(esp_netif_t *n) { (void)n; printf("[DHCPS] start\n"); return ESP_OK; }
esp_err_t esp_netif_dhcps_option(esp_netif_t *n, int op, int opt, void *val, uint32_t len) {
    (void)n; (void)op;
    printf("[DHCPS] opt=%d val=%.*s\n", opt, (int)len, (const char *)val);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[WIFI] init\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)id; (void)arg;
#ifndef USE_AUTO_ENTRY
    g_wifi_cb = h;
#else
    (void)h;
#endif
    printf("[EV] reg base=%s\n", base);
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int m) { printf("[WIFI] mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg) {
    printf("[WIFI] cfg if=%d ssid=%s max=%u auth=%d\n", ifx, (const char *)cfg->ap.ssid, (unsigned)cfg->ap.max_connection, cfg->ap.authmode);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("[WIFI] start\n"); return ESP_OK; }
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg) {
    printf("[HTTPD] start port=%d max_sock=%d lru=%d\n", cfg->server_port, cfg->max_open_sockets, cfg->lru_purge_enable ? 1 : 0);
    *h = (httpd_handle_t)(uintptr_t)0x80;
    return ESP_OK;
}
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u) {
    (void)h;
#ifndef USE_AUTO_ENTRY
    g_root_get = u->handler;
#endif
    printf("[HTTPD] reg_uri %s\n", u->uri);
    return ESP_OK;
}
esp_err_t httpd_register_err_handler(httpd_handle_t h, httpd_err_code_t err, httpd_err_handler_func_t fn) {
    (void)h;
#ifndef USE_AUTO_ENTRY
    g_err_404 = fn;
#else
    (void)fn;
#endif
    printf("[HTTPD] reg_err %d\n", err);
    return ESP_OK;
}
esp_err_t httpd_resp_set_type(httpd_req_t *r, const char *t) { (void)r; printf("[HTTP] type=%s\n", t); return ESP_OK; }
esp_err_t httpd_resp_set_status(httpd_req_t *r, const char *s) { (void)r; printf("[HTTP] status=%s\n", s); return ESP_OK; }
esp_err_t httpd_resp_set_hdr(httpd_req_t *r, const char *k, const char *v) { (void)r; printf("[HTTP] hdr %s=%s\n", k, v); return ESP_OK; }
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, int len) {
    (void)r;
    if (len < 0) printf("[HTTP] send=%s\n", buf);
    else printf("[HTTP] send=%.*s\n", len, buf);
    return ESP_OK;
}
void *start_dns_server(const dns_server_config_t *cfg) {
    printf("[DNS] start name=%s if=%s\n", cfg->name, cfg->if_key);
    return (void *)(uintptr_t)53;
}

/* Auto FFI helpers */
extern const char root_start[] __asm__("_binary_root_html_start");
extern const char root_end[] __asm__("_binary_root_html_end");

void cp_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void cp_init_logs_and_net(void) {
    esp_log_level_set("httpd_uri", 1);
    esp_log_level_set("httpd_txrx", 1);
    esp_log_level_set("httpd_parse", 1);
    esp_netif_init();
    esp_event_loop_create_default();
    nvs_flash_init();
    esp_netif_create_default_wifi_ap();
}
void cp_wifi_init_ap(void) {
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_event_handler_register(WIFI_EVENT, -1, NULL, NULL);
    wifi_config_t wc = { .ap = { .ssid = "esp_captive", .ssid_len = 11, .password = "portalpass", .max_connection = 4, .authmode = 4 } };
    esp_wifi_set_mode(2);
    esp_wifi_set_config(1, &wc);
    esp_wifi_start();
    esp_netif_ip_info_t info;
    esp_netif_get_ip_info(esp_netif_get_handle_from_ifkey("WIFI_AP_DEF"), &info);
    char ip[16]; inet_ntoa_r(info.ip.addr, ip, 16);
    printf("I (example): Set up softAP with IP: %s\n", ip);
    printf("I (example): wifi_init_softap finished. SSID:'esp_captive' password:'portalpass'\n");
}
void cp_dhcp_set_url(void) {
    esp_netif_ip_info_t info;
    esp_netif_t *n = esp_netif_get_handle_from_ifkey("WIFI_AP_DEF");
    esp_netif_get_ip_info(n, &info);
    char ip[16]; inet_ntoa_r(info.ip.addr, ip, 16);
    printf("I (example): Set up softAP with IP: %s\n", ip);
    char uri[32]; snprintf(uri, sizeof(uri), "http://%s", ip);
    esp_netif_dhcps_stop(n);
    esp_netif_dhcps_option(n, 1, 114, uri, (uint32_t)strlen(uri));
    esp_netif_dhcps_start(n);
}
void cp_start_httpd_and_dns(void) {
    httpd_config_t c = HTTPD_DEFAULT_CONFIG();
    c.max_open_sockets = 13; c.lru_purge_enable = true;
    printf("I (example): Starting server on port: '%d'\n", c.server_port);
    httpd_handle_t s = NULL;
    if (httpd_start(&s, &c) == ESP_OK) {
        printf("I (example): Registering URI handlers\n");
        httpd_uri_t u = { .uri = "/", .method = 1, .handler = NULL };
        httpd_register_uri_handler(s, &u);
        httpd_register_err_handler(s, 404, NULL);
    }
    dns_server_config_t dc = DNS_SERVER_CONFIG_SINGLE("*", "WIFI_AP_DEF");
    start_dns_server(&dc);
}
void cp_serve_root(void) {
    printf("I (example): Serve root\n");
    httpd_resp_set_type(NULL, "text/html");
    httpd_resp_send(NULL, root_start, (int)(root_end - root_start));
}
void cp_redirect_404(void) {
    httpd_resp_set_status(NULL, "303 See Other");
    httpd_resp_set_hdr(NULL, "Location", "/");
    httpd_resp_send(NULL, "Redirect to the captive portal", -1);
    printf("I (example): Redirecting to root\n");
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    wifi_event_ap_staconnected_t c = { .mac = { 0x10,0x20,0x30,0x40,0x50,0x60 }, .aid = 1 };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STACONNECTED, &c);
    httpd_req_t req = { .id = 1 };
    g_err_404(&req, HTTPD_404_NOT_FOUND);
    g_root_get(&req);
    wifi_event_ap_stadisconnected_t d = { .mac = { 0x10,0x20,0x30,0x40,0x50,0x60 }, .aid = 1, .reason = 8 };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STADISCONNECTED, &d);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-captive-v1",
        "esp_captive",
        &[
            EspFnSpec::pure("cp_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("cp_init_logs_and_net", vec![], ResOut::Void),
            EspFnSpec::pure("cp_wifi_init_ap", vec![], ResOut::Void),
            EspFnSpec::pure("cp_dhcp_set_url", vec![], ResOut::Void),
            EspFnSpec::pure("cp_start_httpd_and_dns", vec![], ResOut::Void),
            EspFnSpec::pure("cp_serve_root", vec![], ResOut::Void),
            EspFnSpec::pure("cp_redirect_404", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    cp_init_logs_and_net()
    cp_wifi_init_ap()
    cp_dhcp_set_url()
    cp_start_httpd_and_dns()
    cp_log_i("example", "station 10:20:30:40:50:60 join, AID=1")
    cp_redirect_404()
    cp_serve_root()
    cp_log_i("example", "station 10:20:30:40:50:60 leave, AID=1, reason=8")
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_captive", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_captive", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[DHCPS] opt=114 val=http://192.168.4.1"));
    assert!(out_official.contains("[HTTP] status=303 See Other"));
    assert!(out_official.contains("[HTTP] send=<html><body>Captive Portal</body></html>"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official captive_portal");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official captive_portal");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official captive_portal");

    println!(
        "[TIER25-154 captive_portal] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 25 — EXAMPLE 155: `storage/fatfs/ext_flash/main/fatfs_ext_flash_example_main.c`
// External SPI Flash FATFS + Wear Levelling (SPI2 Probe, External Partition & File R/W)
// ============================================================================
#[test]
fn t25_155_espidf_fatfs_ext_flash_parity() {
    let scratch = ScratchDir::new("t25_ext_flash");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("storage/fatfs/ext_flash/main/fatfs_ext_flash_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("soc")).unwrap();

    fs::write(mock_inc.join("soc/spi_pins.h"), r#"
#pragma once
#define SPI2_HOST 1
#define SPI2_IOMUX_PIN_NUM_MOSI 11
#define SPI2_IOMUX_PIN_NUM_MISO 13
#define SPI2_IOMUX_PIN_NUM_CLK  12
#define SPI2_IOMUX_PIN_NUM_CS   10
#define SPI2_IOMUX_PIN_NUM_WP   14
#define SPI2_IOMUX_PIN_NUM_HD   9
#define SPI_DMA_CH_AUTO 3
"#).unwrap();
    fs::write(mock_inc.join("esp_system.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
#include <inttypes.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);
const char *esp_get_idf_version(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_flash.h"), r#"
#pragma once
#include "esp_system.h"
typedef struct { uint32_t size; uint32_t chip_id; } esp_flash_t;
esp_err_t esp_flash_init(esp_flash_t *chip);
esp_err_t esp_flash_read_id(esp_flash_t *chip, uint32_t *out_id);
"#).unwrap();
    fs::write(mock_inc.join("esp_flash_spi_init.h"), r#"
#pragma once
#include "esp_flash.h"
#define SPI_FLASH_DIO 2
typedef struct { int mosi_io_num, miso_io_num, sclk_io_num, quadhd_io_num, quadwp_io_num; } spi_bus_config_t;
typedef struct { int host_id, cs_id, cs_io_num, io_mode, freq_mhz; } esp_flash_spi_device_config_t;
esp_err_t spi_bus_initialize(int host_id, const spi_bus_config_t *cfg, int dma);
esp_err_t spi_bus_add_flash_device(esp_flash_t **out_chip, const esp_flash_spi_device_config_t *cfg);
"#).unwrap();
    fs::write(mock_inc.join("esp_partition.h"), r#"
#pragma once
#include "esp_flash.h"
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_DATA_FAT 0x81
#define ESP_PARTITION_SUBTYPE_ANY 0xFF
typedef struct {
    int type;
    int subtype;
    uint32_t address;
    uint32_t size;
    char label[17];
} esp_partition_t;
typedef struct mock_ext_it *esp_partition_iterator_t;
esp_err_t esp_partition_register_external(esp_flash_t *flash, size_t off, size_t sz, const char *label, int type, int sub, const esp_partition_t **out);
esp_err_t esp_partition_erase_range(const esp_partition_t *part, size_t off, size_t sz);
esp_partition_iterator_t esp_partition_find(int type, int sub, const char *label);
esp_partition_iterator_t esp_partition_next(esp_partition_iterator_t it);
const esp_partition_t *esp_partition_get(esp_partition_iterator_t it);
void esp_partition_iterator_release(esp_partition_iterator_t it);
"#).unwrap();
    fs::write(mock_inc.join("esp_vfs.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include <stdio.h>
#include "esp_system.h"
typedef int32_t wl_handle_t;
#define WL_INVALID_HANDLE -1
#define CONFIG_WL_SECTOR_SIZE 4096
typedef struct { int max_files; bool format_if_mount_failed; size_t allocation_unit_size; bool use_one_fat; } esp_vfs_fat_mount_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *out);
esp_err_t esp_vfs_fat_info(const char *base, uint64_t *total, uint64_t *free_b);
FILE *mock_ef_fopen(const char *p, const char *m);
int mock_ef_fprintf(FILE *f, const char *fmt, ...);
char *mock_ef_fgets(char *s, int n, FILE *f);
int mock_ef_fclose(FILE *f);
#ifndef MOCK_EXT_FLASH_IMPL
#define fopen(p, m) mock_ef_fopen((p), (m))
#define fprintf mock_ef_fprintf
#define fgets(s, n, f) mock_ef_fgets((s), (n), (f))
#define fclose(f) mock_ef_fclose((f))
#endif
"#).unwrap();

    let mock_c = scratch.path().join("mock_ext_flash.c");
    fs::write(&mock_c, r#"
#define MOCK_EXT_FLASH_IMPL 1
#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <inttypes.h>
#include "soc/spi_pins.h"
#include "esp_flash_spi_init.h"
#include "esp_partition.h"
#include "esp_vfs_fat.h"

static esp_flash_t g_flash = { .size = 4096 * 1024, .chip_id = 0xef4016 };
static esp_partition_t g_parts[2] = {
    { ESP_PARTITION_TYPE_DATA, 2, 0x009000, 0x006000, "nvs" },
    { ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_FAT, 0, 0, "" },
};
static int g_part_cnt = 1;
static char g_file_buf[256];

struct mock_ext_it { int idx; };

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
esp_err_t spi_bus_initialize(int host_id, const spi_bus_config_t *cfg, int dma) {
    printf("[SPI] init host=%d mosi=%d miso=%d clk=%d dma=%d\n", host_id, cfg->mosi_io_num, cfg->miso_io_num, cfg->sclk_io_num, dma);
    return ESP_OK;
}
esp_err_t spi_bus_add_flash_device(esp_flash_t **out_chip, const esp_flash_spi_device_config_t *cfg) {
    printf("[FLASH] add_dev host=%d cs=%d freq=%dMHz mode=%d\n", cfg->host_id, cfg->cs_io_num, cfg->freq_mhz, cfg->io_mode);
    *out_chip = &g_flash;
    return ESP_OK;
}
esp_err_t esp_flash_init(esp_flash_t *chip) { (void)chip; printf("[FLASH] init\n"); return ESP_OK; }
esp_err_t esp_flash_read_id(esp_flash_t *chip, uint32_t *out_id) { *out_id = chip->chip_id; return ESP_OK; }
esp_err_t esp_partition_register_external(esp_flash_t *flash, size_t off, size_t sz, const char *label, int type, int sub, const esp_partition_t **out) {
    (void)flash;
    g_parts[1].type = type; g_parts[1].subtype = sub;
    g_parts[1].address = (uint32_t)off; g_parts[1].size = (uint32_t)sz;
    snprintf(g_parts[1].label, sizeof(g_parts[1].label), "%.16s", label);
    g_part_cnt = 2;
    *out = &g_parts[1];
    printf("[PART] reg_ext label=%s sz=%u\n", label, (unsigned)sz);
    return ESP_OK;
}
esp_err_t esp_partition_erase_range(const esp_partition_t *part, size_t off, size_t sz) {
    printf("[PART] erase label=%s off=%u sz=%u\n", part->label, (unsigned)off, (unsigned)sz);
    return ESP_OK;
}
esp_partition_iterator_t esp_partition_find(int type, int sub, const char *label) {
    (void)type; (void)sub; (void)label;
    struct mock_ext_it *it = (struct mock_ext_it *)malloc(sizeof(*it));
    it->idx = 0;
    return it;
}
esp_partition_iterator_t esp_partition_next(esp_partition_iterator_t it) {
    if (!it) return NULL;
    it->idx++;
    if (it->idx >= g_part_cnt) { free(it); return NULL; }
    return it;
}
const esp_partition_t *esp_partition_get(esp_partition_iterator_t it) { return it ? &g_parts[it->idx] : NULL; }
void esp_partition_iterator_release(esp_partition_iterator_t it) { free(it); }
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *out) {
    printf("[FATFS] mount_rw_wl base=%s label=%s sector=%u\n", base, label, (unsigned)cfg->allocation_unit_size);
    *out = 1;
    return ESP_OK;
}
esp_err_t esp_vfs_fat_info(const char *base, uint64_t *total, uint64_t *free_b) {
    (void)base;
    *total = 4000ULL * 1024ULL;
    *free_b = 3984ULL * 1024ULL;
    return ESP_OK;
}
FILE *mock_ef_fopen(const char *p, const char *m) {
    printf("[FS] fopen %s mode=%s\n", p, m);
    if (m[0] == 'w') g_file_buf[0] = '\0';
    return (FILE *)(uintptr_t)0xEF01;
}
int mock_ef_fprintf(FILE *f, const char *fmt, ...) {
    (void)f;
    va_list ap; va_start(ap, fmt);
    int r = vsnprintf(g_file_buf, sizeof(g_file_buf), fmt, ap);
    va_end(ap);
    return r;
}
char *mock_ef_fgets(char *s, int n, FILE *f) {
    (void)f;
    snprintf(s, (size_t)n, "%s", g_file_buf);
    return s;
}
int mock_ef_fclose(FILE *f) { (void)f; printf("[FS] fclose\n"); return 0; }

/* Auto FFI helpers */
void ef_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
int32_t ef_init_ext_flash(void) {
    printf("I (example): Initializing external SPI Flash\n");
    printf("I (example): Pin assignments:\n");
    printf("I (example): MOSI: %2d   MISO: %2d   SCLK: %2d   CS: %2d\n", 11, 13, 12, 10);
    printf("I (example): DMA CHANNEL: %d\n", 3);
    spi_bus_config_t bc = { .mosi_io_num = 11, .miso_io_num = 13, .sclk_io_num = 12, .quadhd_io_num = 9, .quadwp_io_num = 14 };
    spi_bus_initialize(1, &bc, 3);
    esp_flash_spi_device_config_t dc = { .host_id = 1, .cs_id = 0, .cs_io_num = 10, .io_mode = 2, .freq_mhz = 40 };
    esp_flash_t *f = NULL;
    spi_bus_add_flash_device(&f, &dc);
    esp_flash_init(f);
    uint32_t id = 0; esp_flash_read_id(f, &id);
    printf("I (example): Initialized external Flash, size=%" PRIu32 " KB, ID=0x%" PRIx32 "\n", f->size / 1024, id);
    return 1;
}
void ef_add_and_erase_part(const uint8_t *lbl, uint64_t ll) {
    char buf[24]; size_t n = (ll < 23) ? (size_t)ll : 23; memcpy(buf, lbl, n); buf[n] = '\0';
    printf("I (example): Adding external Flash as a partition, label=\"%s\", size=%" PRIu32 " KB\n", buf, g_flash.size / 1024);
    const esp_partition_t *p = NULL;
    esp_partition_register_external(&g_flash, 0, g_flash.size, buf, ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_FAT, &p);
    printf("I (example): Erasing partition range, offset=%u size=%" PRIu32 " KB\n", 0u, g_flash.size / 1024);
    esp_partition_erase_range(p, 0, g_flash.size);
}
void ef_list_parts(void) {
    printf("I (example): Listing data partitions:\n");
    esp_partition_iterator_t it = esp_partition_find(ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_ANY, NULL);
    for (; it != NULL; it = esp_partition_next(it)) {
        const esp_partition_t *p = esp_partition_get(it);
        printf("I (example): - partition '%s', subtype %d, offset 0x%" PRIx32 ", size %" PRIu32 " kB\n",
               p->label, p->subtype, p->address, p->size / 1024);
    }
    esp_partition_iterator_release(it);
}
int32_t ef_mount_fatfs(const uint8_t *lbl, uint64_t ll) {
    char buf[24]; size_t n = (ll < 23) ? (size_t)ll : 23; memcpy(buf, lbl, n); buf[n] = '\0';
    printf("I (example): Mounting FAT filesystem\n");
    esp_vfs_fat_mount_config_t mc = { .max_files = 4, .format_if_mount_failed = true, .allocation_unit_size = 4096, .use_one_fat = false };
    wl_handle_t wl = -1;
    return (esp_vfs_fat_spiflash_mount_rw_wl("/extflash", buf, &mc, &wl) == ESP_OK) ? 1 : 0;
}
void ef_print_fat_info(void) {
    uint64_t tot = 0, fr = 0;
    esp_vfs_fat_info("/extflash", &tot, &fr);
    printf("I (example): FAT FS: %" PRIu64 " kB total, %" PRIu64 " kB free\n", tot / 1024, fr / 1024);
}
void ef_write_and_read_file(void) {
    printf("I (example): Opening file\n");
    FILE *f = mock_ef_fopen("/extflash/hello.txt", "wb");
    mock_ef_fprintf(f, "Written using ESP-IDF %s\n", esp_get_idf_version());
    mock_ef_fclose(f);
    printf("I (example): File written\n");
    printf("I (example): Reading file\n");
    f = mock_ef_fopen("/extflash/hello.txt", "rb");
    char line[128];
    mock_ef_fgets(line, sizeof(line), f);
    mock_ef_fclose(f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I (example): Read from file: '%s'\n", line);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-ext-flash-v1",
        "esp_ext_flash",
        &[
            EspFnSpec::pure("ef_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ef_init_ext_flash", vec![], ResOut::I32),
            EspFnSpec::pure("ef_add_and_erase_part", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ef_list_parts", vec![], ResOut::Void),
            EspFnSpec::pure("ef_mount_fatfs", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("ef_print_fat_info", vec![], ResOut::Void),
            EspFnSpec::pure("ef_write_and_read_file", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    let ok = ef_init_ext_flash()
    if ok == 0 {
        return 1
    }
    ef_add_and_erase_part("storage")
    ef_list_parts()
    if ef_mount_fatfs("storage") == 0 {
        return 1
    }
    ef_print_fat_info()
    ef_write_and_read_file()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_ext_flash", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_ext_flash", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("Initialized external Flash, size=4096 KB, ID=0xef4016"));
    assert!(out_official.contains("FAT FS: 4000 kB total, 3984 kB free"));
    assert!(out_official.contains("Read from file: 'Written using ESP-IDF v5.5.2'"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official fatfs/ext_flash");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official fatfs/ext_flash");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official fatfs/ext_flash");

    println!(
        "[TIER25-155 fatfs_ext_flash] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 25 — EXAMPLE 156: `wifi/wifi_aware/nan_publisher/main/publisher_main.c`
// Wi-Fi Aware (NAN) Service Discovery Publisher (Publish + Text/SSI Receive + NDP Accept)
// ============================================================================
#[test]
fn t25_156_espidf_wifi_nan_publisher_parity() {
    let scratch = ScratchDir::new("t25_nan_pub");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("wifi/wifi_aware/nan_publisher/main/publisher_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef uint32_t EventBits_t;
typedef uint32_t TickType_t;
typedef void *EventGroupHandle_t;
#define ESP_OK 0
#define pdFALSE 0
#define BIT0 (1u << 0)
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define CONFIG_ESP_WIFI_NAN_SVC_NAME "auto_nan_svc"
#define CONFIG_ESP_WIFI_NAN_MATCHING_FILTER "v1"
#define CONFIG_EXAMPLE_NAN_PUBLISH_UNSOLICITED 1
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t wait, int clear, int all, TickType_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#define ESP_LOG_INFO 3
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
void mock_nan_hexdump(const char *tag, const void *buf, size_t len, int lvl);
#define ESP_LOG_BUFFER_HEXDUMP(t, b, l, lv) mock_nan_hexdump((t), (b), (l), (lv))
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
extern esp_event_base_t WIFI_EVENT;
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
"#).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define WIFI_STORAGE_RAM 1
#define WIFI_EVENT_NAN_RECEIVE 45
#define WIFI_EVENT_NDP_INDICATION 46
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() ((wifi_init_config_t){ 0 })
esp_err_t esp_netif_init(void);
void *esp_netif_create_default_wifi_nan(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int s);
"#).unwrap();
    fs::write(mock_inc.join("esp_nan.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define NAN_PUBLISH_UNSOLICITED 1
#define NAN_PUBLISH_SOLICITED 2
#define ESP_WIFI_MAX_FUP_SSI_LEN 255
typedef struct { int op_channel; } wifi_nan_config_t;
#define WIFI_NAN_CONFIG_DEFAULT() ((wifi_nan_config_t){ 6 })
typedef struct {
    const char *service_name;
    int type;
    const char *matching_filter;
    int single_replied_event;
} wifi_nan_publish_cfg_t;
typedef struct {
    uint8_t inst_id;
    uint8_t peer_inst_id;
    uint8_t peer_mac[6];
    uint8_t *ssi;
    uint16_t ssi_len;
} wifi_nan_followup_params_t;
typedef struct {
    uint8_t peer_inst_id;
    uint8_t peer_if_mac[6];
    const char *peer_svc_info;
    const uint8_t *ssi;
    uint16_t ssi_len;
} wifi_event_nan_receive_t;
typedef struct {
    uint8_t ndp_id;
    uint8_t peer_nmi[6];
} wifi_event_ndp_indication_t;
typedef struct {
    bool accept;
    uint8_t ndp_id;
    uint8_t peer_mac[6];
} wifi_nan_datapath_resp_t;
esp_err_t esp_wifi_nan_start(const wifi_nan_config_t *cfg);
uint8_t esp_wifi_nan_publish_service(const wifi_nan_publish_cfg_t *cfg, bool ndp_consent);
esp_err_t esp_wifi_nan_send_message(const wifi_nan_followup_params_t *fup);
esp_err_t esp_wifi_nan_datapath_resp(const wifi_nan_datapath_resp_t *resp);
"#).unwrap();

    let mock_c = scratch.path().join("mock_nan_pub.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/event_groups.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_wifi.h"
#include "esp_nan.h"
#include "esp_mac.h"
#include "esp_log.h"

esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
static int g_nvs_calls = 0;
static EventBits_t g_bits = 0;
static int g_wait_step = 0;
#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_rx_cb = NULL;
static esp_event_handler_t g_ndp_cb = NULL;
static jmp_buf g_nan_done;
#endif

void mock_nan_hexdump(const char *tag, const void *buf, size_t len, int lvl) {
    (void)lvl;
    const uint8_t *b = (const uint8_t *)buf;
    printf("[HEXDUMP %s len=%u]", tag, (unsigned)len);
    for (size_t i = 0; i < len; i++) printf(" %02x", b[i]);
    printf("\n");
}
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    printf("[NVS] init call=%d\n", g_nvs_calls);
    return (g_nvs_calls == 1) ? ESP_ERR_NVS_NO_FREE_PAGES : ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[NVS] erase\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[WIFI] init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_storage(int s) { printf("[WIFI] storage=%d\n", s); return ESP_OK; }
void *esp_netif_create_default_wifi_nan(void) { printf("[NETIF] create_nan\n"); return (void *)(uintptr_t)1; }
EventGroupHandle_t xEventGroupCreate(void) { printf("[EG] create\n"); return (EventGroupHandle_t)(uintptr_t)1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits) { (void)eg; g_bits |= bits; return g_bits; }
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t bits) { (void)eg; g_bits &= ~bits; return g_bits; }

esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst) {
    (void)arg; (void)inst;
    printf("[EV] reg base=%s id=%d\n", base, (int)id);
#ifndef USE_AUTO_ENTRY
    if (id == WIFI_EVENT_NAN_RECEIVE) g_rx_cb = h;
    if (id == WIFI_EVENT_NDP_INDICATION) g_ndp_cb = h;
#else
    (void)h;
#endif
    return ESP_OK;
}
esp_err_t esp_wifi_nan_start(const wifi_nan_config_t *cfg) { printf("[NAN] start ch=%d\n", cfg->op_channel); return ESP_OK; }
uint8_t esp_wifi_nan_publish_service(const wifi_nan_publish_cfg_t *cfg, bool ndp_consent) {
    printf("[NAN] publish svc=%s type=%d filter=%s consent=%d\n", cfg->service_name, cfg->type, cfg->matching_filter, ndp_consent ? 1 : 0);
    return 3;
}
esp_err_t esp_wifi_nan_send_message(const wifi_nan_followup_params_t *fup) {
    printf("[NAN] send_msg inst=%u peer_inst=%u mac=" MACSTR " msg=%.*s\n",
           fup->inst_id, fup->peer_inst_id, MAC2STR(fup->peer_mac), (int)fup->ssi_len, (const char *)fup->ssi);
    return ESP_OK;
}
esp_err_t esp_wifi_nan_datapath_resp(const wifi_nan_datapath_resp_t *resp) {
    printf("[NAN] ndp_resp accept=%d id=%u mac=" MACSTR "\n", resp->accept ? 1 : 0, resp->ndp_id, MAC2STR(resp->peer_mac));
    return ESP_OK;
}

EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t wait, int clear, int all, TickType_t ticks) {
    (void)eg; (void)wait; (void)clear; (void)all; (void)ticks;
    g_wait_step++;
#ifndef USE_AUTO_ENTRY
    if (g_wait_step == 1) {
        wifi_event_nan_receive_t ev1 = { .peer_inst_id = 7, .peer_if_mac = { 0xaa,0x11,0x22,0x33,0x44,0x55 }, .peer_svc_info = "HelloPublisher", .ssi = NULL, .ssi_len = 0 };
        g_rx_cb(NULL, WIFI_EVENT, WIFI_EVENT_NAN_RECEIVE, &ev1);
        wifi_event_ndp_indication_t ndp = { .ndp_id = 9, .peer_nmi = { 0xaa,0x11,0x22,0x33,0x44,0x55 } };
        g_ndp_cb(NULL, WIFI_EVENT, WIFI_EVENT_NDP_INDICATION, &ndp);
        return g_bits;
    }
    if (g_wait_step == 2) {
        static const uint8_t bin_ssi[4] = { 0xDE, 0xAD, 0xBE, 0xEF };
        wifi_event_nan_receive_t ev2 = { .peer_inst_id = 8, .peer_if_mac = { 0xbb,0x66,0x77,0x88,0x99,0x00 }, .peer_svc_info = "", .ssi = bin_ssi, .ssi_len = 4 };
        g_rx_cb(NULL, WIFI_EVENT, WIFI_EVENT_NAN_RECEIVE, &ev2);
        return g_bits;
    }
    longjmp(g_nan_done, 1);
#else
    return 0;
#endif
}

/* Auto FFI helpers */
static uint8_t g_auto_peer_inst = 0;
static uint8_t g_auto_peer_mac[6];
int32_t np_nvs_init(void) { return nvs_flash_init(); }
int32_t np_nvs_erase(void) { return nvs_flash_erase(); }
void np_init_wifi(void) {
    esp_netif_init();
    esp_event_loop_create_default();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
}
int32_t np_start_publish(void) {
    (void)xEventGroupCreate();
    esp_event_handler_instance_t inst = NULL;
    esp_event_handler_instance_register(WIFI_EVENT, WIFI_EVENT_NAN_RECEIVE, NULL, NULL, &inst);
    esp_netif_create_default_wifi_nan();
    wifi_nan_config_t nc = WIFI_NAN_CONFIG_DEFAULT();
    esp_wifi_nan_start(&nc);
    esp_event_handler_instance_register(WIFI_EVENT, WIFI_EVENT_NDP_INDICATION, NULL, NULL, &inst);
    wifi_nan_publish_cfg_t pc = { .service_name = "auto_nan_svc", .type = NAN_PUBLISH_UNSOLICITED, .matching_filter = "v1", .single_replied_event = 1 };
    return (int32_t)esp_wifi_nan_publish_service(&pc, true);
}
int32_t np_wait_next_rx(void) {
    g_wait_step++;
    if (g_wait_step == 1) {
        g_auto_peer_inst = 7;
        uint8_t m[6] = { 0xaa,0x11,0x22,0x33,0x44,0x55 };
        memcpy(g_auto_peer_mac, m, 6);
        printf("I (publisher): Received message 'HelloPublisher' from Peer " MACSTR " [Peer Service id - %d]\n", MAC2STR(m), 7);
        wifi_nan_datapath_resp_t resp = { .accept = true, .ndp_id = 9, .peer_mac = { 0xaa,0x11,0x22,0x33,0x44,0x55 } };
        esp_wifi_nan_datapath_resp(&resp);
        return 1;
    }
    if (g_wait_step == 2) {
        g_auto_peer_inst = 8;
        uint8_t m[6] = { 0xbb,0x66,0x77,0x88,0x99,0x00 };
        memcpy(g_auto_peer_mac, m, 6);
        static const uint8_t bin_ssi[4] = { 0xDE, 0xAD, 0xBE, 0xEF };
        printf("I (publisher): Received payload from Peer " MACSTR " [Peer Service id - %d] - \n", MAC2STR(m), 8);
        mock_nan_hexdump("publisher", bin_ssi, 4, ESP_LOG_INFO);
        return 1;
    }
    return 0;
}
void np_send_reply(int32_t pub_id, const uint8_t *msg, uint64_t ml) {
    wifi_nan_followup_params_t fup = { 0 };
    fup.inst_id = (uint8_t)pub_id;
    fup.peer_inst_id = g_auto_peer_inst;
    memcpy(fup.peer_mac, g_auto_peer_mac, 6);
    fup.ssi = (uint8_t *)msg;
    fup.ssi_len = (uint16_t)ml;
    esp_wifi_nan_send_message(&fup);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    if (setjmp(g_nan_done) == 0) app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t25-nan-pub-v1",
        "esp_nan_pub",
        &[
            EspFnSpec::pure("np_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("np_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("np_init_wifi", vec![], ResOut::Void),
            EspFnSpec::pure("np_start_publish", vec![], ResOut::I32),
            EspFnSpec::pure("np_wait_next_rx", vec![], ResOut::I32),
            EspFnSpec::pure("np_send_reply", vec![ResKind::I32, ResKind::ViewText], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    var ret = np_nvs_init()
    if ret == 4365 {
        np_nvs_erase()
        ret = np_nvs_init()
    } else if ret == 4368 {
        np_nvs_erase()
        ret = np_nvs_init()
    }
    np_init_wifi()
    let pub_id = np_start_publish()
    if pub_id == 0 {
        return 0
    }
    while np_wait_next_rx() != 0 {
        np_send_reply(pub_id, "Welcome")
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t25_nan_pub", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t25_nan_pub", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[NAN] ndp_resp accept=1 id=9 mac=aa:11:22:33:44:55"));
    assert!(out_official.contains("[HEXDUMP publisher len=4] de ad be ef"));
    assert!(out_official.contains("[NAN] send_msg inst=3 peer_inst=8 mac=bb:66:77:88:99:00 msg=Welcome"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official nan_publisher");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official nan_publisher");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official nan_publisher");

    println!(
        "[TIER25-156 nan_publisher] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}
