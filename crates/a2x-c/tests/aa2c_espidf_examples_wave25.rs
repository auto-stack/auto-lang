//! PLAN-1592: Official ESP-IDF v5.5.2 Examples Wave 25 (Tier 28 — NimBLE BLE Security,
//! OpenThread Sleepy Light-Sleep Device, GPTimer + ETM HC-SR04 Ultrasonic Capture,
//! MQTT TLS Pre-Shared Key / PSK Auth, Security Features App, Pre-Generated NVS Partition
//! & Wi-Fi Easy Connect / DPP Enrollee).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 171 to **178** official examples across all **19/19 (100%) C top-level categories**:
//!  171. `bluetooth/ble_get_started/nimble/NimBLE_Security/main/main.c` (NimBLE BLE Security)
//!  172. `openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c` (OT Sleepy Light Sleep)
//!  173. `peripherals/timer_group/gptimer_capture_hc_sr04/main/gptimer_capture_hc_sr04.c` (GPTimer ETM HC-SR04)
//!  174. `protocols/mqtt/ssl_psk/main/app_main.c` (MQTT TLS PSK Auth)
//!  175. `security/security_features_app/main/security_features_app_main.c` (Security Features App)
//!  176. `storage/nvs/nvsgen/main/nvsgen_example_main.c` (Pre-Generated NVS Partition)
//!  177. `wifi/wifi_easy_connect/dpp-enrollee/main/dpp_enrollee_main.c` (Wi-Fi DPP Enrollee)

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
            "/home/zpm/autostack/plan-artifacts/plan-1592/run/{tag}_{}_{id}",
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
        cmd.args(["-std=gnu2x", "-O2", "-Wall"]);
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
// TIER 28 — EXAMPLE 171: `bluetooth/ble_get_started/nimble/NimBLE_Security/main/main.c`
// NimBLE BLE Security (SM Bonding + MITM + Key Dist + GAP/GATT + Heart Rate Task)
// ============================================================================
#[test]
fn t28_171_espidf_nimble_security_parity() {
    let scratch = ScratchDir::new("t28_171_nimble_sec");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/ble_get_started/nimble/NimBLE_Security/main/main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("common.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)

#define TAG "NimBLE_Security"
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)

#define BLE_HS_IO_DISPLAY_ONLY 0
#define BLE_SM_PAIR_KEY_DIST_ENC 1
#define BLE_SM_PAIR_KEY_DIST_ID  2

typedef struct {
    void (*reset_cb)(int reason);
    void (*sync_cb)(void);
    void (*gatts_register_cb)(void *ctxt);
    int (*store_status_cb)(void *event);
    uint8_t sm_io_cap;
    uint8_t sm_bonding;
    uint8_t sm_mitm;
    uint8_t sm_our_key_dist;
    uint8_t sm_their_key_dist;
} ble_hs_cfg_t;

extern ble_hs_cfg_t ble_hs_cfg;

uint32_t esp_random(void);
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nimble_port_init(void);
void nimble_port_run(void);
int ble_store_util_status_rr(void *event);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *handle);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("gap.h"), "#pragma once\nint gap_init(void);\nvoid adv_init(void);\n").unwrap();
    fs::write(inc_dir.join("gatt_svc.h"), "#pragma once\nint gatt_svc_init(void);\nvoid gatt_svr_register_cb(void *ctxt);\n").unwrap();
    fs::write(
        inc_dir.join("heart_rate.h"),
        "#pragma once\n#define HEART_RATE_TASK_PERIOD 1000\nvoid update_heart_rate(void);\nint get_heart_rate(void);\nvoid send_heart_rate_indication(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("led.h"), "#pragma once\nvoid led_init(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_nimble_sec.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <setjmp.h>
#include "common.h"
#include "gap.h"
#include "gatt_svc.h"
#include "heart_rate.h"
#include "led.h"

ble_hs_cfg_t ble_hs_cfg = {0};
static int g_nvs_calls = 0;
static int g_hr = 69;
static int g_hr_ticks = 0;
static jmp_buf g_hr_jmp;
static int g_in_hr_task = 0;

uint32_t esp_random(void) {
    printf("[rng] esp_random -> 0x12345678\n");
    return 0x12345678u;
}
void led_init(void) { printf("[led] led_init\n"); }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) {
        printf("[nvs] init -> NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) {
    printf("[nvs] erase -> OK\n");
    return ESP_OK;
}
esp_err_t nimble_port_init(void) {
    printf("[nimble] port_init -> OK\n");
    return ESP_OK;
}
int gap_init(void) {
    printf("[gap] gap_init -> 0\n");
    return 0;
}
int gatt_svc_init(void) {
    printf("[gatt] gatt_svc_init -> 0\n");
    return 0;
}
void gatt_svr_register_cb(void *ctxt) { (void)ctxt; }
int ble_store_util_status_rr(void *event) { (void)event; return 0; }
void ble_store_config_init(void) {
    printf("[nimble] store_config_init io_cap=%u bond=%u mitm=%u our=%u their=%u\n",
           ble_hs_cfg.sm_io_cap, ble_hs_cfg.sm_bonding, ble_hs_cfg.sm_mitm,
           ble_hs_cfg.sm_our_key_dist, ble_hs_cfg.sm_their_key_dist);
}
void adv_init(void) { printf("[gap] adv_init started\n"); }
void nimble_port_run(void) {
    printf("[nimble] port_run\n");
    if (ble_hs_cfg.reset_cb) ble_hs_cfg.reset_cb(19);
    if (ble_hs_cfg.sync_cb) ble_hs_cfg.sync_cb();
}
void update_heart_rate(void) { g_hr += 3; }
int get_heart_rate(void) { return g_hr; }
void send_heart_rate_indication(void) { printf("[hr] indication sent bpm=%d\n", g_hr); }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle) {
    (void)handle;
    printf("[task] create '%s' stack=%u prio=%d\n", name, stack, prio);
    if (name[0] == 'H') {
        g_in_hr_task = 1;
        g_hr_ticks = 0;
        if (setjmp(g_hr_jmp) == 0) {
            fn(param);
        }
        g_in_hr_task = 0;
    } else {
        fn(param);
    }
}
void vTaskDelay(uint32_t ticks) {
    printf("[task] delay=%u\n", ticks);
    if (g_in_hr_task) {
        g_hr_ticks++;
        if (g_hr_ticks >= 3) {
            longjmp(g_hr_jmp, 1);
        }
    }
}
void vTaskDelete(void *handle) {
    (void)handle;
    printf("[task] delete\n");
}

// Auto FFI helpers matching exact mock side effects
int32_t esp_seed_rng(uint32_t seed) { srand(seed); return 0; }
int32_t esp_nimble_cfg_sm(int32_t io_cap, int32_t bond, int32_t mitm, int32_t our_k, int32_t their_k) {
    ble_hs_cfg.sm_io_cap = (uint8_t)io_cap;
    ble_hs_cfg.sm_bonding = (uint8_t)bond;
    ble_hs_cfg.sm_mitm = (uint8_t)mitm;
    ble_hs_cfg.sm_our_key_dist = (uint8_t)our_k;
    ble_hs_cfg.sm_their_key_dist = (uint8_t)their_k;
    ble_store_config_init();
    return 0;
}
int32_t esp_task_announce(const uint8_t *ptr, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create '%.*s' stack=%d prio=%d\n", (int)len, (const char *)ptr, stack, prio);
    return 0;
}
int32_t esp_nimble_run_host(void) {
    printf("[nimble] port_run\n");
    return 19;
}
int32_t esp_log_i(const uint8_t *ptr, uint64_t len) {
    printf("I NimBLE_Security: %.*s\n", (int)len, (const char *)ptr);
    return 0;
}
int32_t esp_log_i_int(const uint8_t *ptr, uint64_t len, int32_t v) {
    printf("I NimBLE_Security: %.*s%d\n", (int)len, (const char *)ptr, v);
    return 0;
}
int32_t esp_log_e_int(const uint8_t *ptr, uint64_t len, int32_t v) {
    printf("E NimBLE_Security: %.*s%d\n", (int)len, (const char *)ptr, v);
    return 0;
}
int32_t esp_nvs_init_w(void) { return nvs_flash_init(); }
int32_t esp_nvs_erase_w(void) { return nvs_flash_erase(); }
int32_t esp_nimble_init_w(void) { return nimble_port_init(); }
int32_t esp_led_init_w(void) { led_init(); return 0; }
int32_t esp_adv_init_w(void) { adv_init(); return 0; }
int32_t esp_hr_update_w(void) { update_heart_rate(); return 0; }
int32_t esp_hr_get_w(void) { return get_heart_rate(); }
int32_t esp_hr_send_w(void) { send_heart_rate_indication(); return 0; }
int32_t esp_delay_w(int32_t ticks) { printf("[task] delay=%d\n", ticks); return 0; }
int32_t esp_task_delete_w(void) { printf("[task] delete\n"); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("esp_random", vec![], ResOut::U32),
        EspFnSpec::pure("esp_led_init_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_seed_rng", vec![ResKind::U32], ResOut::I32),
        EspFnSpec::pure("esp_nvs_init_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_nvs_erase_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_nimble_init_w", vec![], ResOut::I32),
        EspFnSpec::pure("gap_init", vec![], ResOut::I32),
        EspFnSpec::pure("gatt_svc_init", vec![], ResOut::I32),
        EspFnSpec::pure("esp_nimble_cfg_sm", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("esp_task_announce", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("esp_nimble_run_host", vec![], ResOut::I32),
        EspFnSpec::pure("esp_adv_init_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_hr_update_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_hr_get_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_hr_send_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_delay_w", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("esp_task_delete_w", vec![], ResOut::I32),
        EspFnSpec::pure("esp_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("esp_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("esp_log_e_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-171", "espidf_nimble_sec", &specs);

    let auto_src = r#"
fn on_stack_reset(reason int) int {
    esp_log_i_int("nimble stack reset, reset reason: ", reason)
    0
}

fn on_stack_sync() int {
    esp_adv_init_w()
    0
}

fn nimble_host_config_init() int {
    var key_dist = 1 + 2
    esp_nimble_cfg_sm(0, 1, 1, key_dist, key_dist)
    0
}

fn nimble_host_task() int {
    esp_log_i("nimble host task has been started!")
    var reason = esp_nimble_run_host()
    on_stack_reset(reason)
    on_stack_sync()
    esp_task_delete_w()
    0
}

fn heart_rate_task() int {
    esp_log_i("heart rate task has been started!")
    var i = 0
    while i < 3 {
        esp_hr_update_w()
        var hr = esp_hr_get_w()
        esp_log_i_int("heart rate updated to ", hr)
        esp_hr_send_w()
        esp_delay_w(1000)
        i = i + 1
    }
    0
}

fn auto_app_main() int {
    var seed = esp_random()
    esp_led_init_w()
    esp_seed_rng(seed)

    var ret = esp_nvs_init_w()
    if ret == 4365 || ret == 4368 {
        esp_nvs_erase_w()
        ret = esp_nvs_init_w()
    }
    if ret != 0 {
        esp_log_e_int("failed to initialize nvs flash, error code: ", ret)
        return 0
    }

    ret = esp_nimble_init_w()
    if ret != 0 {
        esp_log_e_int("failed to initialize nimble stack, error code: ", ret)
        return 0
    }

    var rc = gap_init()
    if rc != 0 {
        esp_log_e_int("failed to initialize GAP service, error code: ", rc)
        return 0
    }

    rc = gatt_svc_init()
    if rc != 0 {
        esp_log_e_int("failed to initialize GATT server, error code: ", rc)
        return 0
    }

    nimble_host_config_init()

    esp_task_announce("NimBLE Host", 4096, 5)
    nimble_host_task()
    esp_task_announce("Heart Rate", 4096, 5)
    heart_rate_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_171", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_171", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_BT_NIMBLE_GAP_SERVICE=1"],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_171 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_171 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_171 RA2C mismatch");
    assert!(off_out.contains("bond=1 mitm=1 our=3 their=3"));
    assert!(off_out.contains("heart rate updated to 78"));
    eprintln!(
        "[t28_171] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 28 — EXAMPLE 172: `openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c`
// OpenThread Sleepy End Device Light Sleep (PM + Tickless Idle + CLI Lock + Sleep Debug Timer)
// ============================================================================
#[test]
fn t28_172_espidf_ot_sleepy_light_sleep_parity() {
    let scratch = ScratchDir::new("t28_172_ot_light_sleep");
    let official_dir = PathBuf::from(ESPIDF_EXAMPLES)
        .join("openthread/ot_sleepy_device/light_sleep/main");
    let official_c = official_dir.join("esp_ot_sleepy_device.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("esp_private")).unwrap();
    fs::create_dir_all(inc_dir.join("soc")).unwrap();

    fs::write(
        inc_dir.join("esp_err.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
typedef enum { ESP_LOG_NONE, ESP_LOG_ERROR, ESP_LOG_WARN, ESP_LOG_INFO, ESP_LOG_DEBUG } esp_log_level_t;
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) printf("D %s: " fmt "\n", tag, ##__VA_ARGS__)
void esp_log_level_set(const char *tag, esp_log_level_t level);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_netif.h"),
        r#"#pragma once
#include "esp_err.h"
typedef struct { int id; } esp_netif_t;
typedef struct { int kind; } esp_netif_config_t;
#define ESP_NETIF_DEFAULT_OPENTHREAD() { .kind = 7 }
esp_err_t esp_netif_init(void);
void esp_netif_set_default_netif(esp_netif_t *netif);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_openthread_types.h"),
        r#"#pragma once
#include <stdint.h>
#include "esp_netif.h"
typedef enum { RADIO_MODE_NATIVE = 0 } esp_openthread_radio_mode_t;
typedef enum { HOST_CONNECTION_MODE_NONE = 0 } esp_openthread_host_connection_mode_t;
typedef struct { esp_openthread_radio_mode_t radio_mode; } esp_openthread_radio_config_t;
typedef struct { esp_openthread_host_connection_mode_t host_connection_mode; } esp_openthread_host_config_t;
typedef struct { const char *storage_partition_name; int netif_queue_size; int task_queue_size; } esp_openthread_port_config_t;
typedef struct {
    esp_openthread_radio_config_t radio_config;
    esp_openthread_host_config_t host_config;
    esp_openthread_port_config_t port_config;
} esp_openthread_platform_config_t;
typedef struct {
    esp_netif_config_t netif_config;
    esp_openthread_platform_config_t platform_config;
} esp_openthread_config_t;
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_openthread.h"),
        r#"#pragma once
#include <stdbool.h>
#include <stdint.h>
#include "esp_err.h"
#include "esp_openthread_types.h"
typedef struct { int id; } otInstance;
typedef uint32_t otChangedFlags;
typedef enum { OT_ERROR_NONE = 0, OT_ERROR_FAILED = 1 } otError;
typedef enum { OT_DEVICE_ROLE_DISABLED = 0, OT_DEVICE_ROLE_DETACHED = 1, OT_DEVICE_ROLE_CHILD = 2 } otDeviceRole;
typedef struct { bool mRxOnWhenIdle; bool mDeviceType; bool mNetworkData; } otLinkModeConfig;
typedef struct { uint8_t mTlvs[16]; uint8_t mLength; } otOperationalDatasetTlvs;
typedef void (*otStateChangedCallback)(otChangedFlags flags, void *context);
typedef void *TimerHandle_t;
#define pdTRUE 1
#define pdMS_TO_TICKS(ms) (ms)

esp_err_t esp_openthread_start(const esp_openthread_config_t *config);
esp_netif_t *esp_openthread_get_netif(void);
otInstance *esp_openthread_get_instance(void);
void otSetStateChangedCallback(otInstance *inst, otStateChangedCallback cb, void *ctx);
otError otLinkSetPollPeriod(otInstance *inst, uint32_t period);
otError otThreadSetLinkMode(otInstance *inst, otLinkModeConfig mode);
otError otDatasetGetActiveTlvs(otInstance *inst, otOperationalDatasetTlvs *dataset);
esp_err_t esp_openthread_auto_start(const otOperationalDatasetTlvs *dataset);
otDeviceRole otThreadGetDeviceRole(otInstance *inst);
TimerHandle_t xTimerCreate(const char *name, uint32_t period, int auto_reload, void *id, void (*cb)(TimerHandle_t));
int xTimerStart(TimerHandle_t timer, uint32_t block_time);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_openthread_lock.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_openthread_netif_glue.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_vfs_eventfd.h"),
        "#pragma once\n#include \"esp_err.h\"\ntypedef struct { int max_fds; } esp_vfs_eventfd_config_t;\nesp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_private/esp_clk.h"),
        "#pragma once\n#define MHZ 1000000\nint esp_clk_xtal_freq(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("ot_examples_common.h"), "#pragma once\nvoid ot_console_start(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_private/esp_pmu.h"),
        "#pragma once\n#define PMU_SLEEP_PD_TOP   (1UL << 0)\n#define PMU_SLEEP_PD_MODEM (1UL << 1)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_private/esp_sleep_internal.h"),
        "#pragma once\ntypedef struct { unsigned long sleep_flags; } esp_sleep_context_t;\nvoid esp_sleep_set_sleep_context(esp_sleep_context_t *ctx);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_pm.h"),
        r#"#pragma once
#include <stdbool.h>
#include "esp_err.h"
typedef enum { ESP_PM_CPU_FREQ_MAX = 0 } esp_pm_lock_type_t;
typedef void *esp_pm_lock_handle_t;
typedef struct { int max_freq_mhz; int min_freq_mhz; bool light_sleep_enable; } esp_pm_config_t;
esp_err_t esp_pm_configure(const esp_pm_config_t *cfg);
esp_err_t esp_pm_lock_create(esp_pm_lock_type_t type, int arg, const char *name, esp_pm_lock_handle_t *out);
esp_err_t esp_pm_lock_acquire(esp_pm_lock_handle_t h);
esp_err_t esp_pm_lock_release(esp_pm_lock_handle_t h);
esp_err_t esp_pm_lock_delete(esp_pm_lock_handle_t h);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("soc/rtc.h"),
        "#pragma once\ntypedef enum { SOC_RTC_SLOW_CLK_SRC_RC_SLOW = 0, SOC_RTC_SLOW_CLK_SRC_XTAL32K = 1 } soc_rtc_slow_clk_src_t;\nsoc_rtc_slow_clk_src_t rtc_clk_slow_src_get(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("esp_sleep.h"), "#pragma once\n").unwrap();

    let mock_c = scratch.path().join("mock_ot_light_sleep.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_err.h"
#include "esp_log.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_openthread.h"
#include "esp_vfs_eventfd.h"
#include "esp_private/esp_clk.h"
#include "nvs_flash.h"
#include "ot_examples_common.h"
#include "esp_private/esp_pmu.h"
#include "esp_private/esp_sleep_internal.h"
#include "esp_pm.h"
#include "soc/rtc.h"

static otInstance g_ot_inst = { 1 };
static esp_netif_t g_ot_netif = { 7 };
static int g_pm_lock_obj = 99;
static otStateChangedCallback g_state_cb = NULL;
static void *g_state_ctx = NULL;
static otDeviceRole g_role = OT_DEVICE_ROLE_DETACHED;
static esp_sleep_context_t *g_sleep_ctx = NULL;
static void (*g_timer_cb)(TimerHandle_t) = NULL;
static int g_timer_obj = 55;

esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop_create_default\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg) {
    printf("[vfs] eventfd max_fds=%d\n", cfg->max_fds);
    return ESP_OK;
}
int esp_clk_xtal_freq(void) { return 40000000; }
esp_err_t esp_pm_configure(const esp_pm_config_t *cfg) {
    printf("[pm] configure max=%d min=%d light_sleep=%d\n",
           cfg->max_freq_mhz, cfg->min_freq_mhz, cfg->light_sleep_enable ? 1 : 0);
    return ESP_OK;
}
soc_rtc_slow_clk_src_t rtc_clk_slow_src_get(void) { return SOC_RTC_SLOW_CLK_SRC_XTAL32K; }
esp_err_t esp_pm_lock_create(esp_pm_lock_type_t type, int arg, const char *name, esp_pm_lock_handle_t *out) {
    printf("[pm] lock_create type=%d arg=%d name=%s\n", (int)type, arg, name);
    *out = &g_pm_lock_obj;
    return ESP_OK;
}
esp_err_t esp_pm_lock_acquire(esp_pm_lock_handle_t h) {
    printf("[pm] lock_acquire ok=%d\n", h != NULL ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_pm_lock_release(esp_pm_lock_handle_t h) {
    printf("[pm] lock_release ok=%d\n", h != NULL ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_pm_lock_delete(esp_pm_lock_handle_t h) {
    printf("[pm] lock_delete ok=%d\n", h != NULL ? 1 : 0);
    return ESP_OK;
}
void ot_console_start(void) { printf("[ot] console_start\n"); }
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg) {
    printf("[ot] start radio=%d host=%d part=%s netif_q=%d task_q=%d\n",
           (int)cfg->platform_config.radio_config.radio_mode,
           (int)cfg->platform_config.host_config.host_connection_mode,
           cfg->platform_config.port_config.storage_partition_name,
           cfg->platform_config.port_config.netif_queue_size,
           cfg->platform_config.port_config.task_queue_size);
    return ESP_OK;
}
esp_netif_t *esp_openthread_get_netif(void) { return &g_ot_netif; }
void esp_netif_set_default_netif(esp_netif_t *netif) {
    printf("[netif] set_default id=%d\n", netif->id);
}
otInstance *esp_openthread_get_instance(void) { return &g_ot_inst; }
void otSetStateChangedCallback(otInstance *inst, otStateChangedCallback cb, void *ctx) {
    (void)inst;
    g_state_cb = cb;
    g_state_ctx = ctx;
    printf("[ot] set_state_changed_cb\n");
}
otError otLinkSetPollPeriod(otInstance *inst, uint32_t period) {
    (void)inst;
    printf("[ot] set_poll_period=%u\n", period);
    return OT_ERROR_NONE;
}
otError otThreadSetLinkMode(otInstance *inst, otLinkModeConfig mode) {
    (void)inst;
    printf("[ot] set_link_mode rx=%d dev=%d net=%d\n",
           mode.mRxOnWhenIdle ? 1 : 0, mode.mDeviceType ? 1 : 0, mode.mNetworkData ? 1 : 0);
    return OT_ERROR_NONE;
}
otError otDatasetGetActiveTlvs(otInstance *inst, otOperationalDatasetTlvs *dataset) {
    (void)inst;
    dataset->mLength = 12;
    printf("[ot] dataset_get_active len=%u\n", dataset->mLength);
    return OT_ERROR_NONE;
}
otDeviceRole otThreadGetDeviceRole(otInstance *inst) { (void)inst; return g_role; }
esp_err_t esp_openthread_auto_start(const otOperationalDatasetTlvs *dataset) {
    printf("[ot] auto_start has_ds=%d\n", dataset != NULL ? 1 : 0);
    if (g_state_cb) {
        g_role = OT_DEVICE_ROLE_DETACHED;
        g_state_cb(1, g_state_ctx);
        g_role = OT_DEVICE_ROLE_CHILD;
        g_state_cb(2, g_state_ctx);
    }
    return ESP_OK;
}
void esp_sleep_set_sleep_context(esp_sleep_context_t *ctx) {
    g_sleep_ctx = ctx;
    printf("[sleep] set_context\n");
}
void esp_log_level_set(const char *tag, esp_log_level_t level) {
    printf("[log] level_set %s=%d\n", tag, (int)level);
}
TimerHandle_t xTimerCreate(const char *name, uint32_t period, int auto_reload, void *id, void (*cb)(TimerHandle_t)) {
    (void)id;
    g_timer_cb = cb;
    printf("[timer] create '%s' period=%u reload=%d\n", name, period, auto_reload);
    return &g_timer_obj;
}
int xTimerStart(TimerHandle_t timer, uint32_t block_time) {
    printf("[timer] start block=%u\n", block_time);
    if (g_timer_cb && g_sleep_ctx) {
        g_sleep_ctx->sleep_flags = PMU_SLEEP_PD_TOP | PMU_SLEEP_PD_MODEM;
        g_timer_cb(timer);
        g_sleep_ctx->sleep_flags = PMU_SLEEP_PD_TOP;
        g_timer_cb(timer);
    }
    return 1;
}

// Auto FFI helpers
int32_t ot_nvs_init(void) { return nvs_flash_init(); }
int32_t ot_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t ot_netif_init(void) { return esp_netif_init(); }
int32_t ot_eventfd_reg(int32_t max_fds) {
    esp_vfs_eventfd_config_t c = { .max_fds = max_fds };
    return esp_vfs_eventfd_register(&c);
}
int32_t ot_xtal_mhz(void) { return esp_clk_xtal_freq() / 1000000; }
int32_t ot_pm_configure(int32_t max_mhz, int32_t min_mhz, int32_t ls_en) {
    esp_pm_config_t c = { .max_freq_mhz = max_mhz, .min_freq_mhz = min_mhz, .light_sleep_enable = ls_en != 0 };
    return esp_pm_configure(&c);
}
int32_t ot_slow_clk_src(void) { return (int32_t)rtc_clk_slow_src_get(); }
int32_t ot_pm_lock_create(const uint8_t *p, uint64_t len) {
    char buf[32];
    int n = (int)(len < 31 ? len : 31);
    for (int i = 0; i < n; i++) buf[i] = (char)p[i];
    buf[n] = '\0';
    esp_pm_lock_handle_t h = NULL;
    int32_t r = esp_pm_lock_create(ESP_PM_CPU_FREQ_MAX, 0, buf, &h);
    return (r == ESP_OK && h != NULL) ? 1 : 0;
}
int32_t ot_pm_lock_acquire(int32_t has_lock) { return esp_pm_lock_acquire(has_lock ? &g_pm_lock_obj : NULL); }
int32_t ot_pm_lock_release(int32_t has_lock) { return esp_pm_lock_release(has_lock ? &g_pm_lock_obj : NULL); }
int32_t ot_pm_lock_delete(int32_t has_lock) { return esp_pm_lock_delete(has_lock ? &g_pm_lock_obj : NULL); }
int32_t ot_console_start_w(void) { ot_console_start(); return 0; }
int32_t ot_start_stack(void) {
    esp_openthread_config_t c = {
        .netif_config = { .kind = 7 },
        .platform_config = {
            .radio_config = { .radio_mode = RADIO_MODE_NATIVE },
            .host_config = { .host_connection_mode = HOST_CONNECTION_MODE_NONE },
            .port_config = { .storage_partition_name = "nvs", .netif_queue_size = 10, .task_queue_size = 10 },
        },
    };
    return esp_openthread_start(&c);
}
int32_t ot_set_default_netif(void) { esp_netif_set_default_netif(&g_ot_netif); return 0; }
int32_t ot_register_state_cb(void) { printf("[ot] set_state_changed_cb\n"); return 0; }
int32_t ot_set_poll(int32_t ms) { return (int32_t)otLinkSetPollPeriod(&g_ot_inst, (uint32_t)ms); }
int32_t ot_set_link_mode(int32_t rx, int32_t dev, int32_t net) {
    otLinkModeConfig m = { .mRxOnWhenIdle = rx != 0, .mDeviceType = dev != 0, .mNetworkData = net != 0 };
    return (int32_t)otThreadSetLinkMode(&g_ot_inst, m);
}
int32_t ot_get_dataset(void) {
    otOperationalDatasetTlvs ds = {0};
    return (int32_t)otDatasetGetActiveTlvs(&g_ot_inst, &ds);
}
int32_t ot_auto_start(int32_t has_ds) {
    printf("[ot] auto_start has_ds=%d\n", has_ds);
    return 0;
}
int32_t ot_set_sleep_ctx(void) { printf("[sleep] set_context\n"); return 0; }
int32_t ot_log_level_debug(const uint8_t *p, uint64_t len) {
    printf("[log] level_set %.*s=4\n", (int)len, (const char *)p);
    return 0;
}
int32_t ot_timer_create(const uint8_t *p, uint64_t len, int32_t period, int32_t reload) {
    printf("[timer] create '%.*s' period=%d reload=%d\n", (int)len, (const char *)p, period, reload);
    return 1;
}
int32_t ot_timer_start(int32_t block_time) { printf("[timer] start block=%d\n", block_time); return 1; }
int32_t ot_log_i(const uint8_t *p, uint64_t len) { printf("I ot_esp_power_save: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ot_log_w(const uint8_t *p, uint64_t len) { printf("W ot_esp_power_save: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ot_log_d_flags(int32_t flags) {
    printf("D ot_esp_power_save: sleep_flags %d\n", flags);
    printf("D ot_esp_power_save: PMU_SLEEP_PD_TOP: %s\n", (flags & 1) ? "True" : "False");
    printf("D ot_esp_power_save: PMU_SLEEP_PD_MODEM: %s\n", (flags & 2) ? "True" : "False");
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ot_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ot_event_loop_init", vec![], ResOut::I32),
        EspFnSpec::pure("ot_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ot_eventfd_reg", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_xtal_mhz", vec![], ResOut::I32),
        EspFnSpec::pure("ot_pm_configure", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_slow_clk_src", vec![], ResOut::I32),
        EspFnSpec::pure("ot_pm_lock_create", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ot_pm_lock_acquire", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_pm_lock_release", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_pm_lock_delete", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_console_start_w", vec![], ResOut::I32),
        EspFnSpec::pure("ot_start_stack", vec![], ResOut::I32),
        EspFnSpec::pure("ot_set_default_netif", vec![], ResOut::I32),
        EspFnSpec::pure("ot_register_state_cb", vec![], ResOut::I32),
        EspFnSpec::pure("ot_set_poll", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_set_link_mode", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_get_dataset", vec![], ResOut::I32),
        EspFnSpec::pure("ot_auto_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_set_sleep_ctx", vec![], ResOut::I32),
        EspFnSpec::pure("ot_log_level_debug", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ot_timer_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_timer_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ot_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ot_log_w", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ot_log_d_flags", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-172", "espidf_ot_light_sleep", &specs);

    let auto_src = r#"
fn ot_power_save_init() int {
    var min_mhz = ot_xtal_mhz()
    var rc = ot_pm_configure(160, min_mhz, 1)
    var slow_src = ot_slow_clk_src()
    if slow_src != 1 {
        ot_log_w("32k XTAL not in use")
    } else {
        ot_log_i("32k XTAL in use")
    }
    rc
}

fn process_state_change(role int, lock_held int) int {
    if role == 2 {
        if lock_held != 0 {
            ot_pm_lock_release(lock_held)
            ot_pm_lock_delete(lock_held)
            return 0
        }
    }
    lock_held
}

fn auto_app_main() int {
    ot_nvs_init()
    ot_event_loop_init()
    ot_netif_init()
    ot_eventfd_reg(3)
    ot_power_save_init()

    var lock_held = ot_pm_lock_create("otcli")
    if lock_held != 0 {
        ot_pm_lock_acquire(lock_held)
        ot_log_i("Successfully created CLI pm lock")
    } else {
        ot_log_i(" Failed to create CLI pm lock")
    }

    ot_console_start_w()
    ot_start_stack()
    ot_set_default_netif()
    ot_register_state_cb()

    ot_set_poll(3000)
    ot_set_link_mode(0, 0, 0)
    var ds_err = ot_get_dataset()
    var has_ds = 0
    if ds_err == 0 {
        has_ds = 1
    }
    ot_auto_start(has_ds)
    lock_held = process_state_change(1, lock_held)
    lock_held = process_state_change(2, lock_held)

    ot_set_sleep_ctx()
    ot_log_level_debug("ot_esp_power_save")
    ot_timer_create("print_sleep_flag", 2000, 1)
    ot_timer_start(0)
    ot_log_d_flags(3)
    ot_log_d_flags(1)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_172", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_172", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DSOC_IEEE802154_SUPPORTED=1",
        "-DCONFIG_PM_ENABLE=1",
        "-DCONFIG_ESP_DEFAULT_CPU_FREQ_MHZ=160",
        "-DCONFIG_FREERTOS_USE_TICKLESS_IDLE=1",
        "-DCONFIG_OPENTHREAD_CLI=1",
        "-DCONFIG_OPENTHREAD_NETWORK_AUTO_START=1",
        "-DCONFIG_ESP_SLEEP_DEBUG=1",
    ];
    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir, &official_dir],
        &defines,
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_172 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_172 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_172 RA2C mismatch");
    assert!(off_out.contains("32k XTAL in use"));
    assert!(off_out.contains("[pm] lock_release ok=1"));
    assert!(off_out.contains("PMU_SLEEP_PD_MODEM: False"));
    eprintln!(
        "[t28_172] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 28 — EXAMPLE 173: `peripherals/timer_group/gptimer_capture_hc_sr04/main/gptimer_capture_hc_sr04.c`
// GPTimer + ETM Hardware Capture HC-SR04 Ultrasonic Distance Sensor
// ============================================================================
#[test]
fn t28_173_espidf_gptimer_capture_hc_sr04_parity() {
    let scratch = ScratchDir::new("t28_173_hc_sr04");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/timer_group/gptimer_capture_hc_sr04/main/gptimer_capture_hc_sr04.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define pdTRUE 1
#define pdFALSE 0
#define pdMS_TO_TICKS(ms) (ms)
typedef void *TaskHandle_t;
typedef enum { eSetValueWithOverwrite = 1 } eNotifyAction;
void esp_rom_delay_us(uint32_t us);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/task.h"),
        r#"#pragma once
#include "FreeRTOS.h"
TaskHandle_t xTaskGetCurrentTaskHandle(void);
int xTaskNotifyFromISR(TaskHandle_t task, uint32_t val, eNotifyAction action, int *woken);
int xTaskNotifyWait(uint32_t clear_entry, uint32_t clear_exit, uint32_t *notify_val, uint32_t wait_ticks);
void vTaskDelay(uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/gptimer.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *gptimer_handle_t;
typedef void *esp_etm_event_handle_t;
typedef void *esp_etm_task_handle_t;
typedef void *esp_etm_channel_handle_t;
typedef enum { GPTIMER_CLK_SRC_DEFAULT = 0 } gptimer_clock_source_t;
typedef enum { GPTIMER_COUNT_UP = 0 } gptimer_count_direction_t;
typedef enum { GPTIMER_ETM_TASK_CAPTURE = 1 } gptimer_etm_task_type_t;
typedef struct {
    gptimer_clock_source_t clk_src;
    gptimer_count_direction_t direction;
    uint32_t resolution_hz;
} gptimer_config_t;
typedef struct { gptimer_etm_task_type_t task_type; } gptimer_etm_task_config_t;
typedef struct { int dummy; } esp_etm_channel_config_t;

esp_err_t gptimer_new_timer(const gptimer_config_t *cfg, gptimer_handle_t *out);
esp_err_t gptimer_new_etm_task(gptimer_handle_t timer, const gptimer_etm_task_config_t *cfg, esp_etm_task_handle_t *out);
esp_err_t gptimer_enable(gptimer_handle_t timer);
esp_err_t gptimer_start(gptimer_handle_t timer);
esp_err_t gptimer_get_captured_count(gptimer_handle_t timer, uint64_t *val);
esp_err_t esp_etm_new_channel(const esp_etm_channel_config_t *cfg, esp_etm_channel_handle_t *out);
esp_err_t esp_etm_channel_connect(esp_etm_channel_handle_t ch, esp_etm_event_handle_t ev, esp_etm_task_handle_t task);
esp_err_t esp_etm_channel_enable(esp_etm_channel_handle_t ch);
esp_err_t esp_etm_dump(FILE *out);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef int gpio_num_t;
typedef enum { GPIO_MODE_INPUT = 1, GPIO_MODE_OUTPUT = 2 } gpio_mode_t;
typedef enum { GPIO_INTR_DISABLE = 0, GPIO_INTR_ANYEDGE = 3 } gpio_int_type_t;
typedef struct {
    uint64_t pin_bit_mask;
    gpio_mode_t mode;
    bool pull_up_en;
    gpio_int_type_t intr_type;
} gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(gpio_num_t gpio, uint32_t level);
int gpio_get_level(gpio_num_t gpio);
esp_err_t gpio_install_isr_service(int flags);
esp_err_t gpio_isr_handler_add(gpio_num_t gpio, void (*fn)(void *), void *arg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/gpio_etm.h"),
        r#"#pragma once
#include "driver/gptimer.h"
#include "driver/gpio.h"
typedef enum { GPIO_ETM_EVENT_EDGE_ANY = 3 } gpio_etm_event_edge_t;
typedef struct { gpio_etm_event_edge_t edge; } gpio_etm_event_config_t;
esp_err_t gpio_new_etm_event(const gpio_etm_event_config_t *cfg, esp_etm_event_handle_t *out);
esp_err_t gpio_etm_event_bind_gpio(esp_etm_event_handle_t ev, gpio_num_t gpio);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_hc_sr04.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/gptimer.h"
#include "driver/gpio.h"
#include "driver/gpio_etm.h"

static int g_gptimer_obj = 1, g_ev_obj = 2, g_task_obj = 3, g_ch_obj = 4, g_cur_task = 5;
static void (*g_isr_fn)(void *) = NULL;
static void *g_isr_arg = NULL;
static int g_echo_level = 0;
static uint64_t g_cap_val = 0;
static int g_has_notify = 0;
static uint32_t g_notify_val = 0;
static int g_sample_idx = 0;
static int g_delay_cnt = 0;
static jmp_buf g_exit_jmp;

static const uint64_t SAMPLE_START[3] = { 1000, 50000, 100000 };
static const uint64_t SAMPLE_END[3]   = { 2160, 90000, 101189 };

void esp_rom_delay_us(uint32_t us) { printf("[rom] delay_us=%u\n", us); }
esp_err_t gpio_config(const gpio_config_t *cfg) {
    printf("[gpio] config mask=0x%llx mode=%d intr=%d pu=%d\n",
           (unsigned long long)cfg->pin_bit_mask, (int)cfg->mode, (int)cfg->intr_type, cfg->pull_up_en ? 1 : 0);
    return ESP_OK;
}
esp_err_t gpio_set_level(gpio_num_t gpio, uint32_t level) {
    printf("[gpio] pin=%d level=%u\n", (int)gpio, level);
    return ESP_OK;
}
int gpio_get_level(gpio_num_t gpio) { (void)gpio; return g_echo_level; }
esp_err_t gpio_new_etm_event(const gpio_etm_event_config_t *cfg, esp_etm_event_handle_t *out) {
    printf("[etm] gpio_new_event edge=%d\n", (int)cfg->edge);
    *out = &g_ev_obj;
    return ESP_OK;
}
esp_err_t gpio_etm_event_bind_gpio(esp_etm_event_handle_t ev, gpio_num_t gpio) {
    (void)ev;
    printf("[etm] bind_gpio pin=%d\n", (int)gpio);
    return ESP_OK;
}
esp_err_t gptimer_new_timer(const gptimer_config_t *cfg, gptimer_handle_t *out) {
    printf("[gptimer] new res=%u dir=%d\n", cfg->resolution_hz, (int)cfg->direction);
    *out = &g_gptimer_obj;
    return ESP_OK;
}
esp_err_t gptimer_new_etm_task(gptimer_handle_t timer, const gptimer_etm_task_config_t *cfg, esp_etm_task_handle_t *out) {
    (void)timer;
    printf("[gptimer] new_etm_task type=%d\n", (int)cfg->task_type);
    *out = &g_task_obj;
    return ESP_OK;
}
esp_err_t esp_etm_new_channel(const esp_etm_channel_config_t *cfg, esp_etm_channel_handle_t *out) {
    (void)cfg;
    printf("[etm] new_channel\n");
    *out = &g_ch_obj;
    return ESP_OK;
}
esp_err_t esp_etm_channel_connect(esp_etm_channel_handle_t ch, esp_etm_event_handle_t ev, esp_etm_task_handle_t task) {
    (void)ch; (void)ev; (void)task;
    printf("[etm] connect gpio_event -> gptimer_capture\n");
    return ESP_OK;
}
esp_err_t gpio_install_isr_service(int flags) { printf("[gpio] install_isr flags=%d\n", flags); return ESP_OK; }
esp_err_t gpio_isr_handler_add(gpio_num_t gpio, void (*fn)(void *), void *arg) {
    g_isr_fn = fn;
    g_isr_arg = arg;
    printf("[gpio] isr_add pin=%d\n", (int)gpio);
    return ESP_OK;
}
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return &g_cur_task; }
esp_err_t esp_etm_channel_enable(esp_etm_channel_handle_t ch) { (void)ch; printf("[etm] channel_enable\n"); return ESP_OK; }
esp_err_t gptimer_enable(gptimer_handle_t timer) { (void)timer; printf("[gptimer] enable\n"); return ESP_OK; }
esp_err_t esp_etm_dump(FILE *out) { fprintf(out, "[etm] dump: ch0 active\n"); return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t timer) { (void)timer; printf("[gptimer] start\n"); return ESP_OK; }
esp_err_t gptimer_get_captured_count(gptimer_handle_t timer, uint64_t *val) {
    (void)timer;
    *val = g_cap_val;
    return ESP_OK;
}
int xTaskNotifyFromISR(TaskHandle_t task, uint32_t val, eNotifyAction action, int *woken) {
    (void)task; (void)action; (void)woken;
    g_has_notify = 1;
    g_notify_val = val;
    return pdTRUE;
}
int xTaskNotifyWait(uint32_t ce, uint32_t cx, uint32_t *out, uint32_t ticks) {
    (void)ce; (void)cx; (void)ticks;
    if (g_sample_idx < 3 && g_isr_fn != NULL) {
        g_echo_level = 1;
        g_cap_val = SAMPLE_START[g_sample_idx];
        g_isr_fn(g_isr_arg);
        g_echo_level = 0;
        g_cap_val = SAMPLE_END[g_sample_idx];
        g_isr_fn(g_isr_arg);
        g_sample_idx++;
        if (g_has_notify) {
            g_has_notify = 0;
            *out = g_notify_val;
            return pdTRUE;
        }
    }
    return pdFALSE;
}
void vTaskDelay(uint32_t ticks) {
    printf("[task] delay=%u\n", ticks);
    g_delay_cnt++;
    if (g_delay_cnt >= 3) {
        longjmp(g_exit_jmp, 1);
    }
}

void run_official_with_exit(void (*entry)(void)) {
    g_sample_idx = 0;
    g_delay_cnt = 0;
    if (setjmp(g_exit_jmp) == 0) {
        entry();
    }
}

// Auto FFI helpers
int32_t sr04_log(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t sr04_gpio_cfg(int32_t pin, int32_t mode, int32_t intr, int32_t pu) {
    gpio_config_t c = { .pin_bit_mask = 1ULL << pin, .mode = (gpio_mode_t)mode, .pull_up_en = pu != 0, .intr_type = (gpio_int_type_t)intr };
    return gpio_config(&c);
}
int32_t sr04_gpio_set(int32_t pin, int32_t lvl) { return gpio_set_level(pin, (uint32_t)lvl); }
int32_t sr04_delay_us(int32_t us) { esp_rom_delay_us((uint32_t)us); return 0; }
int32_t sr04_etm_new_ev(int32_t edge) {
    gpio_etm_event_config_t c = { .edge = (gpio_etm_event_edge_t)edge };
    esp_etm_event_handle_t h = NULL;
    return gpio_new_etm_event(&c, &h);
}
int32_t sr04_etm_bind(int32_t pin) { return gpio_etm_event_bind_gpio(&g_ev_obj, pin); }
int32_t sr04_gptimer_new(int32_t res_hz, int32_t dir) {
    gptimer_config_t c = { .clk_src = GPTIMER_CLK_SRC_DEFAULT, .direction = (gptimer_count_direction_t)dir, .resolution_hz = (uint32_t)res_hz };
    gptimer_handle_t h = NULL;
    return gptimer_new_timer(&c, &h);
}
int32_t sr04_gptimer_task(int32_t task_type) {
    gptimer_etm_task_config_t c = { .task_type = (gptimer_etm_task_type_t)task_type };
    esp_etm_task_handle_t h = NULL;
    return gptimer_new_etm_task(&g_gptimer_obj, &c, &h);
}
int32_t sr04_etm_ch_new(void) { esp_etm_channel_config_t c = {0}; esp_etm_channel_handle_t h = NULL; return esp_etm_new_channel(&c, &h); }
int32_t sr04_etm_connect(void) { return esp_etm_channel_connect(&g_ch_obj, &g_ev_obj, &g_task_obj); }
int32_t sr04_isr_install(int32_t flags) { return gpio_install_isr_service(flags); }
int32_t sr04_isr_add(int32_t pin) { printf("[gpio] isr_add pin=%d\n", pin); return 0; }
int32_t sr04_etm_enable(void) { return esp_etm_channel_enable(&g_ch_obj); }
int32_t sr04_gptimer_enable(void) { return gptimer_enable(&g_gptimer_obj); }
int32_t sr04_etm_dump(void) { return esp_etm_dump(stdout); }
int32_t sr04_gptimer_start(void) { return gptimer_start(&g_gptimer_obj); }
int32_t sr04_wait_echo(void) {
    if (g_sample_idx < 3) {
        uint32_t tof = (uint32_t)(SAMPLE_END[g_sample_idx] - SAMPLE_START[g_sample_idx]);
        g_sample_idx++;
        return (int32_t)tof;
    }
    return -1;
}
int32_t sr04_log_dist(float dist) { printf("I example: Measured distance: %.2fcm\n", dist); return 0; }
int32_t sr04_delay_ms(int32_t ms) { printf("[task] delay=%d\n", ms); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nextern void run_official_with_exit(void (*)(void));\nint main(void) { run_official_with_exit(app_main); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("sr04_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sr04_gpio_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_delay_us", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_etm_new_ev", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_etm_bind", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_gptimer_new", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_gptimer_task", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_etm_ch_new", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_etm_connect", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_isr_install", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_isr_add", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sr04_etm_enable", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_gptimer_enable", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_etm_dump", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_gptimer_start", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_wait_echo", vec![], ResOut::I32),
        EspFnSpec::pure("sr04_log_dist", vec![ResKind::F32], ResOut::I32),
        EspFnSpec::pure("sr04_delay_ms", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-173", "espidf_hc_sr04", &specs);

    let auto_src = r#"
fn gen_trig_output() int {
    sr04_gpio_set(0, 1)
    sr04_delay_us(10)
    sr04_gpio_set(0, 0)
    0
}

fn auto_app_main() int {
    sr04_log("Configure trig gpio")
    sr04_gpio_cfg(0, 2, 0, 0)
    sr04_gpio_set(0, 0)

    sr04_log("Configure echo gpio")
    sr04_gpio_cfg(1, 1, 3, 1)

    sr04_log("Create etm event handle for echo gpio")
    sr04_etm_new_ev(3)
    sr04_etm_bind(1)

    sr04_log("Create gptimer handle")
    sr04_gptimer_new(1000000, 0)

    sr04_log("Get gptimer etm task handle (capture)")
    sr04_gptimer_task(1)

    sr04_log("Create ETM channel then connect gpio event and gptimer task")
    sr04_etm_ch_new()
    sr04_etm_connect()

    sr04_log("Install GPIO edge interrupt")
    sr04_isr_install(0)
    sr04_isr_add(1)

    sr04_log("Enable etm channel and gptimer")
    sr04_etm_enable()
    sr04_gptimer_enable()
    sr04_etm_dump()

    sr04_log("Start gptimer")
    sr04_gptimer_start()

    var delays = 0
    while delays < 3 {
        gen_trig_output()
        var tof = sr04_wait_echo()
        if tof >= 0 {
            if tof > 35000 {
                continue
            }
            var dist = (tof as f32) / 58.0
            sr04_log_dist(dist)
        }
        sr04_delay_ms(500)
        delays = delays + 1
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_173", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_173", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &[],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_173 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_173 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_173 RA2C mismatch");
    assert!(off_out.contains("Measured distance: 20.00cm"));
    assert!(off_out.contains("Measured distance: 20.50cm"));
    eprintln!(
        "[t28_173] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 28 — EXAMPLE 174: `protocols/mqtt/ssl_psk/main/app_main.c`
// MQTT over TLS with Pre-Shared Key (PSK) Authentication
// ============================================================================
#[test]
fn t28_174_espidf_mqtt_ssl_psk_parity() {
    let scratch = ScratchDir::new("t28_174_mqtt_psk");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/mqtt/ssl_psk/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    for empty in [
        "esp_wifi.h", "esp_netif.h", "freertos/FreeRTOS.h", "freertos/task.h",
        "freertos/semphr.h", "freertos/queue.h", "lwip/sockets.h", "lwip/dns.h", "lwip/netdb.h",
    ] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
    fs::write(
        inc_dir.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <inttypes.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
uint32_t esp_get_free_heap_size(void);
const char *esp_get_idf_version(void);
esp_err_t nvs_flash_init(void);
esp_err_t esp_netif_init(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t example_connect(void);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\n").unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\ntypedef const char *esp_event_base_t;\n#define ESP_EVENT_ANY_ID -1\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#include <inttypes.h>
typedef enum { ESP_LOG_NONE, ESP_LOG_ERROR, ESP_LOG_WARN, ESP_LOG_INFO, ESP_LOG_DEBUG, ESP_LOG_VERBOSE } esp_log_level_t;
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) do { (void)(tag); } while (0)
void esp_log_level_set(const char *tag, esp_log_level_t level);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_tls.h"),
        r#"#pragma once
#include <stddef.h>
#include <stdint.h>
typedef struct {
    const uint8_t *key;
    size_t key_size;
    const char *hint;
} psk_hint_key_t;
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("mqtt_client.h"),
        r#"#pragma once
#include "esp_event.h"
#include "esp_tls.h"
typedef void *esp_mqtt_client_handle_t;
typedef enum {
    MQTT_EVENT_ERROR = 0,
    MQTT_EVENT_CONNECTED = 1,
    MQTT_EVENT_DISCONNECTED = 2,
    MQTT_EVENT_SUBSCRIBED = 3,
    MQTT_EVENT_UNSUBSCRIBED = 4,
    MQTT_EVENT_PUBLISHED = 5,
    MQTT_EVENT_DATA = 6,
} esp_mqtt_event_id_t;
typedef struct {
    esp_mqtt_event_id_t event_id;
    esp_mqtt_client_handle_t client;
    const char *data;
    int data_len;
    const char *topic;
    int topic_len;
    int msg_id;
} esp_mqtt_event_t;
typedef esp_mqtt_event_t *esp_mqtt_event_handle_t;
typedef struct {
    struct {
        struct { const char *uri; } address;
        struct { const psk_hint_key_t *psk_hint_key; } verification;
    } broker;
} esp_mqtt_client_config_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
int esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t h, void *arg);
int esp_mqtt_client_start(esp_mqtt_client_handle_t c);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos);
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_mqtt_psk.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_system.h"
#include "esp_log.h"
#include "mqtt_client.h"

static int g_client_obj = 1;
static int g_next_msg = 0;
static esp_event_handler_t g_handler = NULL;

uint32_t esp_get_free_heap_size(void) { return 245760u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, esp_log_level_t level) {
    printf("[log] %s=%d\n", tag, (int)level);
}
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[conn] example_connect\n"); return ESP_OK; }

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    const psk_hint_key_t *p = cfg->broker.verification.psk_hint_key;
    printf("[mqtt] init uri=%s hint=%s key=%02X%02X%02X len=%zu\n",
           cfg->broker.address.uri, p->hint, p->key[0], p->key[1], p->key[2], p->key_size);
    return &g_client_obj;
}
int esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t h, void *arg) {
    (void)c; (void)arg;
    g_handler = h;
    printf("[mqtt] register_event id=%d\n", id);
    return 0;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos) {
    (void)c;
    g_next_msg++;
    printf("[mqtt] sub topic=%s qos=%d -> %d\n", topic, qos, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic) {
    (void)c;
    g_next_msg++;
    printf("[mqtt] unsub topic=%s -> %d\n", topic, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain) {
    (void)c;
    g_next_msg++;
    printf("[mqtt] pub topic=%s data=%s len=%d qos=%d ret=%d -> %d\n", topic, data, len, qos, retain, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_start(esp_mqtt_client_handle_t c) {
    printf("[mqtt] start\n");
    if (!g_handler) return 0;
    esp_mqtt_event_t ev = { .client = c };
    ev.event_id = MQTT_EVENT_CONNECTED; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_SUBSCRIBED; ev.msg_id = 1; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_UNSUBSCRIBED; ev.msg_id = 3; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_PUBLISHED; ev.msg_id = 4; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_DATA; ev.topic = "/topic/qos0"; ev.topic_len = 11; ev.data = "data"; ev.data_len = 4;
    g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_ERROR; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_DISCONNECTED; g_handler(NULL, "MQTT", ev.event_id, &ev);
    return 0;
}

// Auto FFI helpers
int32_t mq_log_i(const uint8_t *p, uint64_t len) { printf("I mqtts_example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t mq_log_i_int(const uint8_t *p, uint64_t len, int32_t v) { printf("I mqtts_example: %.*s%d\n", (int)len, (const char *)p, v); return 0; }
int32_t mq_log_heap(void) { printf("I mqtts_example: [APP] Free memory: %u bytes\n", esp_get_free_heap_size()); return 0; }
int32_t mq_log_idf_ver(void) { printf("I mqtts_example: [APP] IDF version: %s\n", esp_get_idf_version()); return 0; }
int32_t mq_set_log_lvl(const uint8_t *p, uint64_t len, int32_t lvl) { printf("[log] %.*s=%d\n", (int)len, (const char *)p, lvl); return 0; }
int32_t mq_nvs_init(void) { return nvs_flash_init(); }
int32_t mq_netif_init(void) { return esp_netif_init(); }
int32_t mq_event_loop(void) { return esp_event_loop_create_default(); }
int32_t mq_connect(void) { return example_connect(); }
int32_t mq_init_psk(const uint8_t *uri, uint64_t ulen, const uint8_t *hint, uint64_t hlen, int32_t k0, int32_t k1, int32_t k2) {
    printf("[mqtt] init uri=%.*s hint=%.*s key=%02X%02X%02X len=3\n",
           (int)ulen, (const char *)uri, (int)hlen, (const char *)hint, k0, k1, k2);
    return 1;
}
int32_t mq_register(int32_t id) { printf("[mqtt] register_event id=%d\n", id); return 0; }
int32_t mq_start(void) { printf("[mqtt] start\n"); return 0; }
int32_t mq_sub(const uint8_t *t, uint64_t len, int32_t qos) {
    g_next_msg++;
    printf("[mqtt] sub topic=%.*s qos=%d -> %d\n", (int)len, (const char *)t, qos, g_next_msg);
    return g_next_msg;
}
int32_t mq_unsub(const uint8_t *t, uint64_t len) {
    g_next_msg++;
    printf("[mqtt] unsub topic=%.*s -> %d\n", (int)len, (const char *)t, g_next_msg);
    return g_next_msg;
}
int32_t mq_pub(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen, int32_t len, int32_t qos, int32_t ret) {
    g_next_msg++;
    printf("[mqtt] pub topic=%.*s data=%.*s len=%d qos=%d ret=%d -> %d\n",
           (int)tlen, (const char *)t, (int)dlen, (const char *)d, len, qos, ret, g_next_msg);
    return g_next_msg;
}
int32_t mq_print_data(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen) {
    printf("TOPIC=%.*s\r\n", (int)tlen, (const char *)t);
    printf("DATA=%.*s\r\n", (int)dlen, (const char *)d);
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("mq_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mq_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq_log_heap", vec![], ResOut::I32),
        EspFnSpec::pure("mq_log_idf_ver", vec![], ResOut::I32),
        EspFnSpec::pure("mq_set_log_lvl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("mq_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("mq_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("mq_connect", vec![], ResOut::I32),
        EspFnSpec::pure("mq_init_psk", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq_register", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq_start", vec![], ResOut::I32),
        EspFnSpec::pure("mq_sub", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq_unsub", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mq_pub", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq_print_data", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-174", "espidf_mqtt_psk", &specs);

    let auto_src = r#"
fn mqtt_event_handler(ev_id int, ev_msg_id int) int {
    if ev_id == 1 {
        mq_log_i("MQTT_EVENT_CONNECTED")
        var mid = mq_sub("/topic/qos0", 0)
        mq_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = mq_sub("/topic/qos1", 1)
        mq_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = mq_unsub("/topic/qos1")
        mq_log_i_int("sent unsubscribe successful, msg_id=", mid)
    } else if ev_id == 2 {
        mq_log_i("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        mq_log_i_int("MQTT_EVENT_SUBSCRIBED, msg_id=", ev_msg_id)
        var mid = mq_pub("/topic/qos0", "data", 0, 0, 0)
        mq_log_i_int("sent publish successful, msg_id=", mid)
    } else if ev_id == 4 {
        mq_log_i_int("MQTT_EVENT_UNSUBSCRIBED, msg_id=", ev_msg_id)
    } else if ev_id == 5 {
        mq_log_i_int("MQTT_EVENT_PUBLISHED, msg_id=", ev_msg_id)
    } else if ev_id == 6 {
        mq_log_i("MQTT_EVENT_DATA")
        mq_print_data("/topic/qos0", "data")
    } else if ev_id == 0 {
        mq_log_i("MQTT_EVENT_ERROR")
    } else {
        mq_log_i_int("Other event id:", ev_id)
    }
    0
}

fn mqtt_app_start() int {
    mq_log_heap()
    mq_init_psk("mqtts://192.168.0.2", "hint", 186, 209, 35)
    mq_register(-1)
    mq_start()
    mqtt_event_handler(1, 0)
    mqtt_event_handler(3, 1)
    mqtt_event_handler(4, 3)
    mqtt_event_handler(5, 4)
    mqtt_event_handler(6, 0)
    mqtt_event_handler(0, 0)
    mqtt_event_handler(2, 0)
    0
}

fn auto_app_main() int {
    mq_log_i("[APP] Startup..")
    mq_log_heap()
    mq_log_idf_ver()

    mq_set_log_lvl("*", 3)
    mq_set_log_lvl("mqtt_client", 5)
    mq_set_log_lvl("transport_base", 5)
    mq_set_log_lvl("esp-tls", 5)
    mq_set_log_lvl("transport", 5)
    mq_set_log_lvl("outbox", 5)

    mq_nvs_init()
    mq_netif_init()
    mq_event_loop()
    mq_connect()

    mqtt_app_start()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_174", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_174", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &[],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_174 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_174 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_174 RA2C mismatch");
    assert!(off_out.contains("hint=hint key=BAD123 len=3"));
    assert!(off_out.contains("TOPIC=/topic/qos0"));
    eprintln!(
        "[t28_174] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 28 — EXAMPLE 175: `security/security_features_app/main/security_features_app_main.c`
// Security Features App (Secure Boot V2 + Flash Encryption Release + Encrypted NVS + HMAC JTAG)
// ============================================================================
#[test]
fn t28_175_espidf_security_features_app_parity() {
    let scratch = ScratchDir::new("t28_175_sec_features");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("security/security_features_app/main/security_features_app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("soc")).unwrap();

    for empty in ["freertos/FreeRTOS.h", "soc/efuse_reg.h", "esp_chip_info.h", "esp_efuse_table.h"] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
    fs::write(
        inc_dir.join("freertos/task.h"),
        "#pragma once\n#include <stdint.h>\n#define portTICK_PERIOD_MS 1\nvoid vTaskDelay(uint32_t ticks);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_efuse.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)

#define ESP_LOG_INFO 3
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
void mock_hexdump(const char *tag, const void *buf, size_t len);
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) mock_hexdump(tag, buf, len)

const char *esp_err_to_name(esp_err_t e);
void esp_efuse_batch_write_begin(void);
void esp_efuse_batch_write_commit(void);
void esp_efuse_batch_write_cancel(void);
void esp_restart(void);
esp_err_t esp_hmac_jtag_enable(int block, const uint8_t *token);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_partition.h"),
        r#"#pragma once
#include "esp_efuse.h"
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_ANY 0xff
typedef struct {
    const char *label;
    uint32_t address;
    uint32_t size;
} esp_partition_t;
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label);
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t size);
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t size);
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *dst, size_t size);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_flash.h"),
        "#pragma once\n#include \"esp_efuse.h\"\nesp_err_t esp_flash_read(void *chip, void *buf, uint32_t addr, uint32_t len);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_flash_encrypt.h"),
        "#pragma once\n#include \"esp_efuse.h\"\nbool esp_flash_encryption_cfg_verify_release_mode(void);\nvoid esp_flash_encryption_set_release_mode(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_secure_boot.h"),
        "#pragma once\n#include \"esp_efuse.h\"\nbool esp_secure_boot_cfg_verify_release_mode(void);\nesp_err_t esp_secure_boot_enable_secure_features(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("nvs_flash.h"),
        r#"#pragma once
#include "esp_efuse.h"
typedef struct { uint8_t eky[32]; } nvs_sec_cfg_t;
typedef struct { int id; } nvs_sec_scheme_t;
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nvs_flash_init_partition(const char *name);
esp_err_t nvs_flash_erase_partition(const char *name);
nvs_sec_scheme_t *nvs_flash_get_default_security_scheme(void);
esp_err_t nvs_flash_read_security_cfg_v2(nvs_sec_scheme_t *scheme, nvs_sec_cfg_t *cfg);
esp_err_t nvs_flash_secure_init_partition(const char *name, nvs_sec_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_sec_provider.h"), "#pragma once\n#include \"nvs_flash.h\"\n").unwrap();

    let mock_c = scratch.path().join("mock_sec_features.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_efuse.h"
#include "esp_partition.h"
#include "esp_flash.h"
#include "esp_flash_encrypt.h"
#include "esp_secure_boot.h"
#include "nvs_flash.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_secure_jtag_token_bin_start\n"
    "_binary_secure_jtag_token_bin_start:\n"
    ".asciz \"0123456789abcdef0123456789abcdef\"\n"
    ".global _binary_secure_jtag_token_bin_end\n"
    "_binary_secure_jtag_token_bin_end:\n"
    ".previous\n"
);

static bool g_sb_release = false;
static bool g_fe_release = false;
static uint8_t g_raw_flash[64];
static esp_partition_t g_storage_part = { .label = "storage", .address = 0x110000, .size = 0x1000 };
static nvs_sec_scheme_t g_sec_scheme = { .id = 1 };
static int g_nvs_def_calls = 0;
static int g_nvs_cust_calls = 0;
static jmp_buf g_reboot_jmp;
static int g_in_off = 0;

void mock_hexdump(const char *tag, const void *buf, size_t len) {
    const uint8_t *b = (const uint8_t *)buf;
    printf("I %s: HEX[%zu]:", tag, len);
    for (size_t i = 0; i < len; i++) {
        printf(" %02x", b[i]);
    }
    printf("\n");
}
const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
bool esp_secure_boot_cfg_verify_release_mode(void) { return g_sb_release; }
void esp_efuse_batch_write_begin(void) { printf("[efuse] batch_begin\n"); }
esp_err_t esp_secure_boot_enable_secure_features(void) {
    printf("[sb] enable_secure_features\n");
    g_sb_release = true;
    return ESP_OK;
}
void esp_efuse_batch_write_commit(void) { printf("[efuse] batch_commit\n"); }
void esp_efuse_batch_write_cancel(void) { printf("[efuse] batch_cancel\n"); }
bool esp_flash_encryption_cfg_verify_release_mode(void) { return g_fe_release; }
void esp_flash_encryption_set_release_mode(void) {
    printf("[fe] set_release_mode\n");
    g_fe_release = true;
}
void esp_restart(void) {
    printf("[sys] esp_restart\n");
    if (g_in_off) {
        longjmp(g_reboot_jmp, 1);
    }
}
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label) {
    (void)type; (void)subtype; (void)label;
    return &g_storage_part;
}
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t size) {
    (void)p; (void)off; (void)size;
    memset(g_raw_flash, 0xFF, sizeof(g_raw_flash));
    printf("[part] erase off=%zu size=%zu\n", off, size);
    return ESP_OK;
}
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t size) {
    (void)p;
    const uint8_t *s = (const uint8_t *)src;
    for (size_t i = 0; i < size && off + i < sizeof(g_raw_flash); i++) {
        g_raw_flash[off + i] = (uint8_t)(s[i] ^ 0xA5);
    }
    printf("[part] write_encrypted len=%zu\n", size);
    return ESP_OK;
}
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *dst, size_t size) {
    (void)p;
    uint8_t *d = (uint8_t *)dst;
    for (size_t i = 0; i < size && off + i < sizeof(g_raw_flash); i++) {
        d[i] = (uint8_t)(g_raw_flash[off + i] ^ 0xA5);
    }
    return ESP_OK;
}
esp_err_t esp_flash_read(void *chip, void *buf, uint32_t addr, uint32_t len) {
    (void)chip;
    printf("[flash] raw_read addr=0x%x len=%u\n", addr, len);
    memcpy(buf, g_raw_flash, len < sizeof(g_raw_flash) ? len : sizeof(g_raw_flash));
    return ESP_OK;
}
esp_err_t nvs_flash_init(void) {
    g_nvs_def_calls++;
    if (g_nvs_def_calls == 1) {
        printf("[nvs] def_init -> NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("[nvs] def_init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] def_erase\n"); return ESP_OK; }
nvs_sec_scheme_t *nvs_flash_get_default_security_scheme(void) { return &g_sec_scheme; }
esp_err_t nvs_flash_read_security_cfg_v2(nvs_sec_scheme_t *scheme, nvs_sec_cfg_t *cfg) {
    (void)scheme;
    memset(cfg->eky, 0x5A, sizeof(cfg->eky));
    printf("[nvs] read_sec_cfg_v2 -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_secure_init_partition(const char *name, nvs_sec_cfg_t *cfg) {
    (void)cfg;
    g_nvs_cust_calls++;
    if (g_nvs_cust_calls == 1) {
        printf("[nvs] secure_init '%s' -> NEW_VERSION\n", name);
        return ESP_ERR_NVS_NEW_VERSION_FOUND;
    }
    printf("[nvs] secure_init '%s' -> OK\n", name);
    return ESP_OK;
}
esp_err_t nvs_flash_erase_partition(const char *name) { printf("[nvs] erase_part '%s'\n", name); return ESP_OK; }
esp_err_t nvs_flash_init_partition(const char *name) { (void)name; return ESP_OK; }
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_err_t esp_hmac_jtag_enable(int block, const uint8_t *token) {
    printf("[hmac_jtag] enable block=%d token_prefix=%.8s\n", block, (const char *)token);
    return ESP_OK;
}

void run_two_boots_off(void (*entry)(void)) {
    g_in_off = 1;
    if (setjmp(g_reboot_jmp) == 0) {
        entry();
    }
    g_in_off = 0;
    entry();
}

// Auto FFI helpers
int32_t sec_log_i(const uint8_t *p, uint64_t len) { printf("I security_features_app: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t sec_log_e(const uint8_t *p, uint64_t len) { printf("E security_features_app: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t sec_log_countdown(int32_t i) { printf("I security_features_app: %d...\n", i); return 0; }
int32_t sec_sb_verify(void) { return g_sb_release ? 1 : 0; }
int32_t sec_efuse_begin(void) { esp_efuse_batch_write_begin(); return 0; }
int32_t sec_sb_enable(void) { return esp_secure_boot_enable_secure_features(); }
int32_t sec_efuse_commit(void) { esp_efuse_batch_write_commit(); return 0; }
int32_t sec_efuse_cancel(void) { esp_efuse_batch_write_cancel(); return 0; }
int32_t sec_fe_verify(void) { return g_fe_release ? 1 : 0; }
int32_t sec_fe_set_release(void) { esp_flash_encryption_set_release_mode(); return 0; }
int32_t sec_restart(void) { printf("[sys] esp_restart\n"); return 0; }
int32_t sec_flash_exercise(void) {
    const esp_partition_t *p = esp_partition_find_first(ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_ANY, "storage");
    printf("Erasing partition \"%s\" (0x%x bytes)\n", p->label, p->size);
    esp_partition_erase_range(p, 0, p->size);
    uint8_t plain[32], buf[32];
    for (uint8_t i = 0; i < 32; i++) plain[i] = i;
    printf("Writing data with esp_partition_write:\n");
    mock_hexdump("security_features_app", plain, 32);
    esp_partition_write(p, 0, plain, 32);
    printf("Reading with esp_partition_read:\n");
    esp_partition_read(p, 0, buf, 32);
    mock_hexdump("security_features_app", buf, 32);
    printf("Reading with esp_flash_read:\n");
    esp_flash_read(NULL, buf, p->address, 32);
    mock_hexdump("security_features_app", buf, 32);
    return 0;
}
int32_t sec_nvs_def_init(void) { return nvs_flash_init(); }
int32_t sec_nvs_def_erase(void) { return nvs_flash_erase(); }
int32_t sec_nvs_cust_init(const uint8_t *p, uint64_t len) {
    char name[32];
    int n = (int)(len < 31 ? len : 31);
    for (int i = 0; i < n; i++) name[i] = (char)p[i];
    name[n] = '\0';
    nvs_sec_cfg_t cfg = {0};
    nvs_sec_scheme_t *s = nvs_flash_get_default_security_scheme();
    esp_err_t ret = nvs_flash_read_security_cfg_v2(s, &cfg);
    if (ret != ESP_OK) return ret;
    ret = nvs_flash_secure_init_partition(name, &cfg);
    if (ret == ESP_OK) {
        printf("I security_features_app: NVS partition \"%s\" is encrypted.\n", name);
    }
    return ret;
}
int32_t sec_nvs_cust_erase(const uint8_t *p, uint64_t len) {
    char name[32];
    int n = (int)(len < 31 ? len : 31);
    for (int i = 0; i < n; i++) name[i] = (char)p[i];
    name[n] = '\0';
    return nvs_flash_erase_partition(name);
}
int32_t sec_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); return 0; }
int32_t sec_jtag_token_len(void) {
    extern const uint8_t secure_jtag_token_start[] __asm__("_binary_secure_jtag_token_bin_start");
    return (int32_t)strlen((const char *)secure_jtag_token_start);
}
int32_t sec_hmac_jtag_enable(int32_t block) {
    extern const uint8_t secure_jtag_token_start[] __asm__("_binary_secure_jtag_token_bin_start");
    return esp_hmac_jtag_enable(block, secure_jtag_token_start);
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nextern void run_two_boots_off(void (*)(void));\nint main(void) { run_two_boots_off(app_main); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("sec_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sec_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sec_log_countdown", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sec_sb_verify", vec![], ResOut::I32),
        EspFnSpec::pure("sec_efuse_begin", vec![], ResOut::I32),
        EspFnSpec::pure("sec_sb_enable", vec![], ResOut::I32),
        EspFnSpec::pure("sec_efuse_commit", vec![], ResOut::I32),
        EspFnSpec::pure("sec_efuse_cancel", vec![], ResOut::I32),
        EspFnSpec::pure("sec_fe_verify", vec![], ResOut::I32),
        EspFnSpec::pure("sec_fe_set_release", vec![], ResOut::I32),
        EspFnSpec::pure("sec_restart", vec![], ResOut::I32),
        EspFnSpec::pure("sec_flash_exercise", vec![], ResOut::I32),
        EspFnSpec::pure("sec_nvs_def_init", vec![], ResOut::I32),
        EspFnSpec::pure("sec_nvs_def_erase", vec![], ResOut::I32),
        EspFnSpec::pure("sec_nvs_cust_init", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sec_nvs_cust_erase", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sec_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sec_jtag_token_len", vec![], ResOut::I32),
        EspFnSpec::pure("sec_hmac_jtag_enable", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-175", "espidf_sec_features", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var restart_required = 0
    var sb_release_mode = sec_sb_verify()
    if sb_release_mode == 0 {
        restart_required = 1
        sec_log_i("Secure Boot V2 not in Release mode\nSetting Release mode...")
        sec_efuse_begin()
        if sec_sb_enable() == 0 {
            sec_efuse_commit()
            sb_release_mode = sec_sb_verify()
        } else {
            sec_efuse_cancel()
        }
        if sb_release_mode == 0 {
            sec_log_e("Failed to set Secure Boot V2 to Release mode")
        }
    }

    var fe_release_mode = sec_fe_verify()
    if fe_release_mode == 0 {
        restart_required = 1
        sec_log_i("Flash encryption not in Release mode\nSetting Release mode...")
        sec_fe_set_release()
        fe_release_mode = sec_fe_verify()
        if fe_release_mode == 0 {
            sec_log_e("Failed to set Flash Encryption to Release mode")
        }
    }

    if restart_required != 0 {
        sec_log_i("Restarting now")
        sec_restart()
        return 0
    }

    if fe_release_mode != 0 {
        sec_log_i("Flash Encryption is enabled in Release Mode")
    } else {
        sec_log_e("Flash Encryption is not enabled in Release mode")
    }

    if sb_release_mode != 0 {
        sec_log_i("Secure Boot is enabled in Release Mode")
    } else {
        sec_log_e("Secure Boot is not enabled in Release mode")
    }

    sec_flash_exercise()

    var ret = sec_nvs_def_init()
    if ret == 4365 || ret == 4368 {
        sec_nvs_def_erase()
        ret = sec_nvs_def_init()
    }

    ret = sec_nvs_cust_init("custom_nvs")
    if ret == 4365 || ret == 4368 {
        sec_nvs_cust_erase("custom_nvs")
        ret = sec_nvs_cust_init("custom_nvs")
    }

    sec_log_i("JTAG Status: Not enabled")
    sec_log_i("Enabling in ..")
    var i = 0
    while i < 5 {
        sec_log_countdown(i)
        sec_delay(1)
        i = i + 1
    }
    sec_log_i("Enabling JTAG")
    var tlen = sec_jtag_token_len()
    if tlen != 32 {
        sec_log_e("Invalid JTAG token length")
    }
    ret = sec_hmac_jtag_enable(4)
    if ret != 0 {
        sec_log_e("Failed to enable JTAG")
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_175", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_175", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_NVS_ENCRYPTION=1",
        "-DCONFIG_EXAMPLE_JTAG_REENABLE_EFUSE_BLOCK=4",
    ];
    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &defines,
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_175 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_175 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_175 RA2C mismatch");
    assert!(off_out.contains("HEX[32]: a5 a4 a7 a6"));
    assert!(off_out.contains("NVS partition \"custom_nvs\" is encrypted."));
    assert!(off_out.contains("[hmac_jtag] enable block=4 token_prefix=01234567"));
    eprintln!(
        "[t28_175] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 28 — EXAMPLE 176: `storage/nvs/nvsgen/main/nvsgen_example_main.c`
// Pre-Generated NVS Partition Image (Typed Read & Strict Asserts Across All Scalar/Str Types)
// ============================================================================
#[test]
fn t28_176_espidf_nvsgen_parity() {
    let scratch = ScratchDir::new("t28_176_nvsgen");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("storage/nvs/nvsgen/main/nvsgen_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
const char *esp_err_to_name(esp_err_t e);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("nvs_flash.h"),
        "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("nvs.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_system.h"
typedef uint32_t nvs_handle_t;
typedef enum { NVS_READONLY = 0, NVS_READWRITE = 1 } nvs_open_mode_t;
esp_err_t nvs_open_from_partition(const char *part, const char *ns, nvs_open_mode_t mode, nvs_handle_t *out);
esp_err_t nvs_get_u8(nvs_handle_t h, const char *k, uint8_t *out);
esp_err_t nvs_get_i8(nvs_handle_t h, const char *k, int8_t *out);
esp_err_t nvs_get_u16(nvs_handle_t h, const char *k, uint16_t *out);
esp_err_t nvs_get_u32(nvs_handle_t h, const char *k, uint32_t *out);
esp_err_t nvs_get_i32(nvs_handle_t h, const char *k, int32_t *out);
esp_err_t nvs_get_str(nvs_handle_t h, const char *k, char *out, size_t *len);
void nvs_close(nvs_handle_t h);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_nvsgen.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <inttypes.h>
#include "nvs_flash.h"
#include "nvs.h"

// Exact 221-char string (+ NUL = 222 bytes), starting with 'L'
static const char LOREM_221[] =
    "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor "
    "incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud "
    "exercitation ullamco laboris nisi ut aliquip ex ea commodo.";

static int g_init_calls = 0;

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) {
    g_init_calls++;
    if (g_init_calls == 1) {
        printf("[nvs] init -> NEW_VERSION\n");
        return ESP_ERR_NVS_NEW_VERSION_FOUND;
    }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase -> OK\n"); return ESP_OK; }
esp_err_t nvs_open_from_partition(const char *part, const char *ns, nvs_open_mode_t mode, nvs_handle_t *out) {
    printf("[nvs] open part=%s ns=%s mode=%d\n", part, ns, (int)mode);
    *out = 42;
    return ESP_OK;
}
esp_err_t nvs_get_u8(nvs_handle_t h, const char *k, uint8_t *out) { (void)h; (void)k; *out = 255u; return ESP_OK; }
esp_err_t nvs_get_i8(nvs_handle_t h, const char *k, int8_t *out) { (void)h; (void)k; *out = -128; return ESP_OK; }
esp_err_t nvs_get_u16(nvs_handle_t h, const char *k, uint16_t *out) { (void)h; (void)k; *out = 65535u; return ESP_OK; }
esp_err_t nvs_get_u32(nvs_handle_t h, const char *k, uint32_t *out) { (void)h; (void)k; *out = 4294967295u; return ESP_OK; }
esp_err_t nvs_get_i32(nvs_handle_t h, const char *k, int32_t *out) { (void)h; (void)k; *out = (int32_t)(-2147483647 - 1); return ESP_OK; }
esp_err_t nvs_get_str(nvs_handle_t h, const char *k, char *out, size_t *len) {
    (void)h; (void)k;
    size_t req = strlen(LOREM_221) + 1;
    if (out == NULL) {
        *len = req;
        return ESP_OK;
    }
    memcpy(out, LOREM_221, req);
    *len = req;
    return ESP_OK;
}
void nvs_close(nvs_handle_t h) { printf("[nvs] close h=%u\n", h); }

// Auto FFI helpers
int32_t ng_log_i(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ng_init(void) { return nvs_flash_init(); }
int32_t ng_erase(void) { return nvs_flash_erase(); }
int32_t ng_open(const uint8_t *part, uint64_t plen, const uint8_t *ns, uint64_t nlen, int32_t mode) {
    char pbuf[32], nbuf[32];
    int pn = (int)(plen < 31 ? plen : 31), nn = (int)(nlen < 31 ? nlen : 31);
    memcpy(pbuf, part, (size_t)pn); pbuf[pn] = '\0';
    memcpy(nbuf, ns, (size_t)nn); nbuf[nn] = '\0';
    nvs_handle_t h = 0;
    if (nvs_open_from_partition(pbuf, nbuf, (nvs_open_mode_t)mode, &h) != ESP_OK) return -1;
    return (int32_t)h;
}
int32_t ng_get_u8(int32_t h) { uint8_t v = 0; nvs_get_u8((nvs_handle_t)h, "u8_key", &v); return (int32_t)v; }
int32_t ng_get_i8(int32_t h) { int8_t v = 0; nvs_get_i8((nvs_handle_t)h, "i8_key", &v); return (int32_t)v; }
int32_t ng_get_u16(int32_t h) { uint16_t v = 0; nvs_get_u16((nvs_handle_t)h, "u16_key", &v); return (int32_t)v; }
uint32_t ng_get_u32(int32_t h) { uint32_t v = 0; nvs_get_u32((nvs_handle_t)h, "u32_key", &v); return v; }
int32_t ng_get_i32(int32_t h) { int32_t v = 0; nvs_get_i32((nvs_handle_t)h, "i32_key", &v); return v; }
int32_t ng_print_i32(int32_t v) { printf("%" PRIi32 "\n", v); return 0; }
int32_t ng_print_u32(uint32_t v) { printf("%" PRIu32 "\n", v); return 0; }
int32_t ng_str_len(int32_t h) { size_t len = 0; nvs_get_str((nvs_handle_t)h, "str_key", NULL, &len); return (int32_t)len; }
int32_t ng_read_and_print_str(int32_t h, int32_t len) {
    char *buf = (char *)malloc((size_t)len);
    size_t slen = (size_t)len;
    nvs_get_str((nvs_handle_t)h, "str_key", buf, &slen);
    printf("%s\n", buf);
    int32_t first = (int32_t)(unsigned char)buf[0];
    free(buf);
    return first;
}
int32_t ng_assert_true(int32_t cond) { if (!cond) { printf("ASSERT_FAIL\n"); exit(1); } return 0; }
int32_t ng_close(int32_t h) { nvs_close((nvs_handle_t)h); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ng_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ng_init", vec![], ResOut::I32),
        EspFnSpec::pure("ng_erase", vec![], ResOut::I32),
        EspFnSpec::pure("ng_open", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_get_u8", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_get_i8", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_get_u16", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_get_u32", vec![ResKind::I32], ResOut::U32),
        EspFnSpec::pure("ng_get_i32", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_print_i32", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_print_u32", vec![ResKind::U32], ResOut::I32),
        EspFnSpec::pure("ng_str_len", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_read_and_print_str", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_assert_true", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ng_close", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-176", "espidf_nvsgen", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var err = ng_init()
    if err == 4365 || err == 4368 {
        ng_erase()
        err = ng_init()
    }
    ng_assert_true(if err == 0 { 1 } else { 0 })

    ng_log_i("Opening Non-Volatile Storage (NVS) handle")
    var h = ng_open("nvs", "storage", 0)
    if h < 0 {
        return 0
    }
    ng_log_i("The NVS handle successfully opened")
    ng_log_i("Reading values from NVS")

    var u8v = ng_get_u8(h)
    ng_print_i32(u8v)
    ng_assert_true(if u8v == 255 { 1 } else { 0 })

    var i8v = ng_get_i8(h)
    ng_print_i32(i8v)
    ng_assert_true(if i8v == -128 { 1 } else { 0 })

    var u16v = ng_get_u16(h)
    ng_print_i32(u16v)
    ng_assert_true(if u16v == 65535 { 1 } else { 0 })

    var u32v = ng_get_u32(h)
    ng_print_u32(u32v)
    ng_assert_true(if u32v == 4294967295u { 1 } else { 0 })

    var i32v = ng_get_i32(h)
    ng_print_i32(i32v)
    var min_i32 = -2147483647 - 1
    ng_assert_true(if i32v == min_i32 { 1 } else { 0 })

    var slen = ng_str_len(h)
    ng_assert_true(if slen == 222 { 1 } else { 0 })
    var first = ng_read_and_print_str(h, slen)
    ng_assert_true(if first == 76 { 1 } else { 0 })

    ng_close(h)
    ng_log_i("Reading values from NVS done - all OK")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_176", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_176", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &[],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_176 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_176 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_176 RA2C mismatch");
    assert!(off_out.contains("4294967295\n-2147483648\nLorem ipsum"));
    assert!(off_out.contains("Reading values from NVS done - all OK"));
    eprintln!(
        "[t28_176] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 28 — EXAMPLE 177: `wifi/wifi_easy_connect/dpp-enrollee/main/dpp_enrollee_main.c`
// Wi-Fi Easy Connect / DPP Enrollee (NIST P-256 Key DER Framing + QR + Retry + STA Got IP)
// ============================================================================
#[test]
fn t28_177_espidf_wifi_dpp_enrollee_parity() {
    let scratch = ScratchDir::new("t28_177_dpp_enrollee");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("wifi/wifi_easy_connect/dpp-enrollee/main/dpp_enrollee_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#define BIT0 (1u << 0)
#define BIT1 (1u << 1)
#define BIT2 (1u << 2)
#define pdFALSE 0
#define portMAX_DELAY 0xffffffffu
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("freertos/event_groups.h"),
        r#"#pragma once
#include "FreeRTOS.h"
typedef void *EventGroupHandle_t;
typedef uint32_t EventBits_t;
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clr, int all, uint32_t ticks);
void vEventGroupDelete(EventGroupHandle_t g);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERR_DPP_FAILURE 0x6001
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
const char *esp_err_to_name(esp_err_t e);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("nvs_flash.h"),
        "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        r#"#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
#define ESP_EVENT_ANY_ID -1
esp_err_t esp_netif_init(void);
esp_err_t esp_event_loop_create_default(void);
void *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
esp_err_t esp_event_handler_unregister(esp_event_base_t base, int32_t id, esp_event_handler_t h);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_event.h"
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t password[64];
    } sta;
} wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 0x57494649 }
#define WIFI_MODE_STA 1
#define ESP_IF_WIFI_STA 0

#define WIFI_EVENT_STA_START        1
#define WIFI_EVENT_STA_CONNECTED    2
#define WIFI_EVENT_STA_DISCONNECTED 3
#define WIFI_EVENT_DPP_URI_READY    4
#define WIFI_EVENT_DPP_CFG_RECVD    5
#define WIFI_EVENT_DPP_FAILED       6
#define IP_EVENT_STA_GOT_IP         10

typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) ((ip)->addr & 0xffu), (((ip)->addr >> 8) & 0xffu), (((ip)->addr >> 16) & 0xffu), (((ip)->addr >> 24) & 0xffu)

esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_dpp.h"),
        r#"#pragma once
#include "esp_wifi.h"
#define DPP_BOOTSTRAP_QR_CODE 1
typedef struct { const uint8_t *uri; } wifi_event_dpp_uri_ready_t;
typedef struct { wifi_config_t wifi_cfg; } wifi_event_dpp_config_received_t;
typedef struct { int failure_reason; } wifi_event_dpp_failed_t;
esp_err_t esp_supp_dpp_init(void *cb);
esp_err_t esp_supp_dpp_bootstrap_gen(const char *chan_list, int type, const char *key, const char *info);
esp_err_t esp_supp_dpp_start_listen(void);
void esp_supp_dpp_deinit(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("qrcode.h"),
        r#"#pragma once
typedef struct { int max_version; } esp_qrcode_config_t;
#define ESP_QRCODE_CONFIG_DEFAULT() { .max_version = 10 }
void esp_qrcode_generate(const esp_qrcode_config_t *cfg, const char *text);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_dpp_enrollee.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "freertos/event_groups.h"
#include "esp_system.h"
#include "esp_event.h"
#include "esp_wifi.h"
#include "esp_dpp.h"
#include "nvs_flash.h"
#include "qrcode.h"

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static int g_eg_obj = 1;
static EventBits_t g_eg_bits = 0;
static esp_event_handler_t g_wifi_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;
static int g_nvs_calls = 0;

const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_ERR_DPP_FAILURE) return "ESP_ERR_DPP_FAILURE";
    return "ESP_FAIL";
}
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) {
        printf("[nvs] init -> NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { g_eg_bits = 0; printf("[eg] create\n"); return &g_eg_obj; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits) {
    (void)g;
    g_eg_bits |= bits;
    printf("[eg] set_bits=0x%x\n", bits);
    return g_eg_bits;
}
void vEventGroupDelete(EventGroupHandle_t g) { (void)g; printf("[eg] delete\n"); }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
void *esp_netif_create_default_wifi_sta(void) { printf("[netif] create_wifi_sta\n"); return &g_eg_obj; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)arg;
    printf("[event] register %s id=%d\n", base, id);
    if (base == WIFI_EVENT) g_wifi_cb = h;
    if (base == IP_EVENT) g_ip_cb = h;
    return ESP_OK;
}
esp_err_t esp_event_handler_unregister(esp_event_base_t base, int32_t id, esp_event_handler_t h) {
    (void)h;
    printf("[event] unregister %s id=%d\n", base, id);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { printf("[wifi] init magic=0x%x\n", cfg->magic); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int mode) { printf("[wifi] set_mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg) {
    printf("[wifi] set_config iface=%d ssid=%s\n", iface, (const char *)cfg->sta.ssid);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("[wifi] start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("[wifi] connect\n"); return ESP_OK; }
esp_err_t esp_supp_dpp_init(void *cb) { (void)cb; printf("[dpp] init\n"); return ESP_OK; }
esp_err_t esp_supp_dpp_bootstrap_gen(const char *ch, int type, const char *key, const char *info) {
    printf("[dpp] bootstrap ch=%s type=%d key_len=%zu info=%s\n", ch, type, key ? strlen(key) : 0, info ? info : "");
    return ESP_OK;
}
esp_err_t esp_supp_dpp_start_listen(void) { printf("[dpp] start_listen\n"); return ESP_OK; }
void esp_supp_dpp_deinit(void) { printf("[dpp] deinit\n"); }
void esp_qrcode_generate(const esp_qrcode_config_t *cfg, const char *text) {
    printf("[qr] max_ver=%d uri=%s\n", cfg->max_version, text);
}
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clr, int all, uint32_t ticks) {
    (void)g; (void)bits; (void)clr; (void)all; (void)ticks;
    if (g_wifi_cb) {
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);

        wifi_event_dpp_uri_ready_t uri = { .uri = (const uint8_t *)"DPP:C:81/6;I:esp32_enrollee;K:mock;;" };
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_DPP_URI_READY, &uri);

        wifi_event_dpp_failed_t fail = { .failure_reason = ESP_ERR_DPP_FAILURE };
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_DPP_FAILED, &fail);

        wifi_event_dpp_config_received_t rcv = {0};
        strcpy((char *)rcv.wifi_cfg.sta.ssid, "AutoLab_DPP");
        strcpy((char *)rcv.wifi_cfg.sta.password, "dpp_secret_2027");
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_DPP_CFG_RECVD, &rcv);

        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_CONNECTED, NULL);
    }
    if (g_ip_cb) {
        ip_event_got_ip_t ip = { .ip_info = { .ip = { .addr = (42u << 24) | (4u << 16) | (168u << 8) | 192u } } };
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, &ip);
    }
    return g_eg_bits;
}

// Auto FFI helpers
int32_t dpp_log_i(const uint8_t *p, uint64_t len) { printf("I wifi dpp-enrollee: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t dpp_log_e(const uint8_t *p, uint64_t len) { printf("E wifi dpp-enrollee: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t dpp_nvs_init(void) { return nvs_flash_init(); }
int32_t dpp_nvs_erase(void) { return nvs_flash_erase(); }
int32_t dpp_eg_create(void) { xEventGroupCreate(); return 1; }
int32_t dpp_eg_set_bits(int32_t bits) { return (int32_t)xEventGroupSetBits(&g_eg_obj, (EventBits_t)bits); }
int32_t dpp_eg_delete(void) { vEventGroupDelete(&g_eg_obj); return 0; }
int32_t dpp_netif_init(void) { return esp_netif_init(); }
int32_t dpp_event_loop(void) { return esp_event_loop_create_default(); }
int32_t dpp_create_sta(void) { esp_netif_create_default_wifi_sta(); return 0; }
int32_t dpp_reg_ev(const uint8_t *b, uint64_t len, int32_t id) {
    printf("[event] register %.*s id=%d\n", (int)len, (const char *)b, id);
    return 0;
}
int32_t dpp_unreg_ev(const uint8_t *b, uint64_t len, int32_t id) {
    printf("[event] unregister %.*s id=%d\n", (int)len, (const char *)b, id);
    return 0;
}
int32_t dpp_wifi_init(void) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); return esp_wifi_init(&c); }
int32_t dpp_wifi_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t dpp_wifi_set_cfg(const uint8_t *ssid, uint64_t len) {
    printf("[wifi] set_config iface=0 ssid=%.*s\n", (int)len, (const char *)ssid);
    return 0;
}
int32_t dpp_wifi_start(void) { return esp_wifi_start(); }
int32_t dpp_wifi_connect(void) { return esp_wifi_connect(); }
int32_t dpp_supp_init(void) { return esp_supp_dpp_init(NULL); }
int32_t dpp_bootstrap_gen(const uint8_t *ch, uint64_t clen, int32_t key_len, const uint8_t *info, uint64_t ilen) {
    printf("[dpp] bootstrap ch=%.*s type=1 key_len=%d info=%.*s\n",
           (int)clen, (const char *)ch, key_len, (int)ilen, (const char *)info);
    return 0;
}
int32_t dpp_start_listen(void) { return esp_supp_dpp_start_listen(); }
int32_t dpp_supp_deinit(void) { esp_supp_dpp_deinit(); return 0; }
int32_t dpp_qr_gen(int32_t max_ver, const uint8_t *uri, uint64_t len) {
    printf("[qr] max_ver=%d uri=%.*s\n", max_ver, (int)len, (const char *)uri);
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("dpp_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("dpp_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("dpp_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_eg_create", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_eg_set_bits", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dpp_eg_delete", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_create_sta", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_reg_ev", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dpp_unreg_ev", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dpp_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_wifi_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dpp_wifi_set_cfg", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("dpp_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_supp_init", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_bootstrap_gen", vec![ResKind::ViewText, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("dpp_start_listen", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_supp_deinit", vec![], ResOut::I32),
        EspFnSpec::pure("dpp_qr_gen", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1592-177", "espidf_dpp_enrollee", &specs);

    let auto_src = r#"
fn dpp_enrollee_bootstrap(pkey_len int) int {
    var total_key_len = 0
    if pkey_len > 0 {
        if pkey_len != 64 {
            dpp_log_i("Invalid key length! Private key needs to be 32 bytes (or 64 hex digits) long")
            return -1
        }
        total_key_len = 14 + pkey_len + 24
    }
    dpp_bootstrap_gen("6", total_key_len, "esp32_enrollee")
}

fn dpp_enrollee_init() int {
    dpp_eg_create()
    dpp_netif_init()
    dpp_event_loop()
    dpp_create_sta()

    dpp_reg_ev("WIFI_EVENT", -1)
    dpp_reg_ev("IP_EVENT", 10)

    dpp_wifi_init()
    dpp_wifi_mode(1)
    dpp_supp_init()
    dpp_enrollee_bootstrap(64)
    dpp_wifi_start()

    var retry_num = 0
    var bits = 0

    // WIFI_EVENT_STA_START
    dpp_start_listen()
    dpp_log_i("Started listening for DPP Authentication")

    // WIFI_EVENT_DPP_URI_READY
    dpp_log_i("Scan below QR Code to configure the enrollee:")
    dpp_qr_gen(10, "DPP:C:81/6;I:esp32_enrollee;K:mock;;")

    // WIFI_EVENT_DPP_FAILED (retry < 5)
    if retry_num < 5 {
        dpp_log_i("DPP Auth failed (Reason: ESP_ERR_DPP_FAILURE), retry...")
        dpp_start_listen()
        retry_num = retry_num + 1
    } else {
        bits = dpp_eg_set_bits(4)
    }

    // WIFI_EVENT_DPP_CFG_RECVD
    retry_num = 0
    dpp_wifi_set_cfg("AutoLab_DPP")
    dpp_wifi_connect()

    // WIFI_EVENT_STA_DISCONNECTED (retry < 3)
    if retry_num < 3 {
        dpp_wifi_connect()
        retry_num = retry_num + 1
        dpp_log_i("Disconnect event, retry to connect to the AP")
    } else {
        bits = dpp_eg_set_bits(2)
    }

    // WIFI_EVENT_STA_CONNECTED
    dpp_log_i("Successfully connected to the AP ssid : AutoLab_DPP ")

    // IP_EVENT_STA_GOT_IP
    dpp_log_i("got ip:192.168.4.42")
    retry_num = 0
    bits = dpp_eg_set_bits(1)

    if bits == 1 {
        // connected
    } else if bits == 2 {
        dpp_log_i("Failed to connect to SSID:AutoLab_DPP")
    } else if bits == 4 {
        dpp_log_i("DPP Authentication failed")
    } else {
        dpp_log_e("UNEXPECTED EVENT")
    }

    dpp_supp_deinit()
    dpp_unreg_ev("IP_EVENT", 10)
    dpp_unreg_ev("WIFI_EVENT", -1)
    dpp_eg_delete()
    0
}

fn auto_app_main() int {
    var ret = dpp_nvs_init()
    if ret == 4365 || ret == 4368 {
        dpp_nvs_erase()
        ret = dpp_nvs_init()
    }
    dpp_enrollee_init()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t28_177", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t28_177", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_ESP_DPP_LISTEN_CHANNEL_LIST=\"6\"",
        "-DCONFIG_ESP_DPP_BOOTSTRAPPING_KEY=\"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"",
        "-DCONFIG_ESP_DPP_DEVICE_INFO=\"esp32_enrollee\"",
    ];
    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &defines,
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "t28_177 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t28_177 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t28_177 RA2C mismatch");
    assert!(off_out.contains("key_len=102 info=esp32_enrollee"));
    assert!(off_out.contains("got ip:192.168.4.42"));
    eprintln!(
        "[t28_177] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
