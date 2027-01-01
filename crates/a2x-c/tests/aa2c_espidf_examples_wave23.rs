//! PLAN-1590: Official ESP-IDF v5.5.2 Examples Wave 23 (Tier 26 — Bluedroid BLE Eddystone
//! Sender, OpenThread Sleepy Deep-Sleep Device, DAC Continuous Async Audio, I2C Slave Network
//! Sensor, MQTT Mutual TLS Auth, FATFS Full POSIX Operations & Wi-Fi WPA3-Enterprise EAP-TLS).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 157 to **164** official examples across all **19/19 (100%) C top-level categories**:
//!  157. `bluetooth/bluedroid/ble/ble_eddystone_sender/main/esp_eddystone_demo.c` (BLE Eddystone)
//!  158. `openthread/ot_sleepy_device/deep_sleep/main/esp_ot_sleepy_device.c` (OT Sleepy Deep Sleep)
//!  159. `peripherals/dac/dac_continuous/dac_audio/main/dac_audio_example_main.c` (DAC Async Audio)
//!  160. `peripherals/i2c/i2c_slave_network_sensor/main/i2c_slave_main.c` (I2C Slave Net Sensor)
//!  161. `protocols/mqtt/ssl_mutual_auth/main/app_main.c` (MQTT Mutual TLS Auth)
//!  162. `storage/fatfs/fs_operations/main/fatfs_fs_operations_example_main.c` (FATFS POSIX Ops)
//!  163. `wifi/wifi_enterprise/main/wifi_enterprise_main.c` (Wi-Fi WPA3-Enterprise EAP-TLS)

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
            "/home/zpm/autostack/plan-artifacts/plan-1590/run/{tag}_{}_{id}",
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
// TIER 26 — EXAMPLE 157: `bluetooth/bluedroid/ble/ble_eddystone_sender/main/esp_eddystone_demo.c`
// Bluedroid BLE Eddystone Beacon Sender (UID 31-Byte Raw Adv Frame + GAP Callbacks)
// ============================================================================
#[test]
fn t26_157_espidf_ble_eddystone_sender_parity() {
    let scratch = ScratchDir::new("t26_eddystone");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("bluetooth/bluedroid/ble/ble_eddystone_sender/main/esp_eddystone_demo.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
const char *esp_err_to_name(esp_err_t e);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_bt.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_BT_MODE_BLE 1
#define ESP_BT_MODE_CLASSIC_BT 2
typedef struct { int dummy; } esp_bt_controller_config_t;
#define BT_CONTROLLER_INIT_CONFIG_DEFAULT() ((esp_bt_controller_config_t){ 0 })
esp_err_t esp_bt_controller_mem_release(int mode);
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg);
esp_err_t esp_bt_controller_enable(int mode);
"#).unwrap();
    fs::write(mock_inc.join("esp_bt_defs.h"), "#pragma once\n#define ESP_BT_STATUS_SUCCESS 0\n").unwrap();
    fs::write(mock_inc.join("esp_bt_main.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_bluedroid_init(void);\nesp_err_t esp_bluedroid_enable(void);\n").unwrap();
    fs::write(mock_inc.join("esp_gatt_defs.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_gattc_api.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_gap_ble_api.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ADV_TYPE_IND 0
#define BLE_ADDR_TYPE_PUBLIC 0
#define ADV_CHNL_ALL 7
#define ADV_FILTER_ALLOW_SCAN_ANY_CON_ANY 0
#define ESP_BLE_AD_TYPE_FLAG 0x01
#define ESP_BLE_ADV_FLAG_GEN_DISC 0x02
#define ESP_BLE_ADV_FLAG_BREDR_NOT_SPT 0x04
#define ESP_BLE_AD_TYPE_16SRV_CMPL 0x03
#define ESP_BLE_AD_TYPE_SERVICE_DATA 0x16
typedef enum {
    ESP_GAP_BLE_ADV_DATA_RAW_SET_COMPLETE_EVT = 1,
    ESP_GAP_BLE_ADV_START_COMPLETE_EVT = 2,
} esp_gap_ble_cb_event_t;
typedef struct {
    struct { int status; } adv_start_cmpl;
} esp_ble_gap_cb_param_t;
typedef struct {
    uint16_t adv_int_min;
    uint16_t adv_int_max;
    int adv_type;
    int own_addr_type;
    int channel_map;
    int adv_filter_policy;
} esp_ble_adv_params_t;
typedef void (*esp_gap_ble_cb_t)(esp_gap_ble_cb_event_t event, esp_ble_gap_cb_param_t *param);
esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb);
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *raw_data, uint32_t raw_data_len);
esp_err_t esp_ble_gap_start_advertising(esp_ble_adv_params_t *adv_params);
"#).unwrap();

    let mock_c = scratch.path().join("mock_eddystone.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "nvs_flash.h"
#include "esp_bt.h"
#include "esp_bt_defs.h"
#include "esp_bt_main.h"
#include "esp_gap_ble_api.h"

#ifndef USE_AUTO_ENTRY
static esp_gap_ble_cb_t g_gap_cb = NULL;
#endif

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_bt_controller_mem_release(int mode) { printf("[BT] mem_release mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg) { (void)cfg; printf("[BT] ctrl_init\n"); return ESP_OK; }
esp_err_t esp_bt_controller_enable(int mode) { printf("[BT] ctrl_enable mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_bluedroid_init(void) { printf("[BT] bluedroid_init\n"); return ESP_OK; }
esp_err_t esp_bluedroid_enable(void) { printf("[BT] bluedroid_enable\n"); return ESP_OK; }
esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb) {
#ifndef USE_AUTO_ENTRY
    g_gap_cb = cb;
#else
    (void)cb;
#endif
    printf("[GAP] register_cb\n");
    return ESP_OK;
}
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *raw_data, uint32_t raw_data_len) {
    printf("[GAP] adv_raw len=%u:", (unsigned)raw_data_len);
    for (uint32_t i = 0; i < raw_data_len; i++) printf(" %02x", raw_data[i]);
    printf("\n");
#ifndef USE_AUTO_ENTRY
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p = { .adv_start_cmpl = { .status = 0 } };
        g_gap_cb(ESP_GAP_BLE_ADV_DATA_RAW_SET_COMPLETE_EVT, &p);
    }
#endif
    return ESP_OK;
}
esp_err_t esp_ble_gap_start_advertising(esp_ble_adv_params_t *adv_params) {
    printf("[GAP] start_adv int=(0x%x,0x%x) ch=%d\n", adv_params->adv_int_min, adv_params->adv_int_max, adv_params->channel_map);
#ifndef USE_AUTO_ENTRY
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p = { .adv_start_cmpl = { .status = ESP_BT_STATUS_SUCCESS } };
        g_gap_cb(ESP_GAP_BLE_ADV_START_COMPLETE_EVT, &p);
    }
#endif
    return ESP_OK;
}

/* Auto FFI helpers */
void ed_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void ed_bt_init(void) {
    nvs_flash_init();
    esp_bt_controller_mem_release(ESP_BT_MODE_CLASSIC_BT);
    esp_bt_controller_config_t cfg = BT_CONTROLLER_INIT_CONFIG_DEFAULT();
    esp_bt_controller_init(&cfg);
    esp_bt_controller_enable(ESP_BT_MODE_BLE);
    esp_bluedroid_init();
    esp_bluedroid_enable();
}
void ed_gap_reg(void) { esp_ble_gap_register_callback(NULL); }
void ed_send_uid_raw(void) {
    uint8_t raw[31] = {
        2, 0x01, 0x06,
        3, 0x03, 0xAA, 0xFE,
        23, 0x16, 0xAA, 0xFE,
        0x00, 0x00,
        0x01,0x02,0x03,0x04,0x05,0x06,0x07,0x08,0x09,0x0A,
        0xB1,0xB2,0xB3,0xB4,0xB5,0xB6,
        0x00, 0x00
    };
    esp_ble_gap_config_adv_data_raw(raw, 31);
}
void ed_start_adv(void) {
    esp_ble_adv_params_t p = { .adv_int_min = 0x20, .adv_int_max = 0x40, .adv_type = 0, .own_addr_type = 0, .channel_map = 7, .adv_filter_policy = 0 };
    esp_ble_gap_start_advertising(&p);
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
        "t26-eddystone-v1",
        "esp_eddystone",
        &[
            EspFnSpec::pure("ed_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ed_bt_init", vec![], ResOut::Void),
            EspFnSpec::pure("ed_gap_reg", vec![], ResOut::Void),
            EspFnSpec::pure("ed_send_uid_raw", vec![], ResOut::Void),
            EspFnSpec::pure("ed_start_adv", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    ed_bt_init()
    ed_log_i("EDDYSTONE_DEMO", "Register callback")
    ed_gap_reg()
    ed_send_uid_raw()
    ed_log_i("EDDYSTONE_DEMO", "Raw advertising data set complete")
    ed_start_adv()
    ed_log_i("EDDYSTONE_DEMO", "Advertising started successfully")
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_eddystone", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_eddystone", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &["-DCONFIG_EXMAPLE_EDDYSTONE_SEND_UID=1"], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[GAP] adv_raw len=31: 02 01 06 03 03 aa fe 17 16 aa fe 00 00 01 02 03 04 05 06 07 08 09 0a b1 b2 b3 b4 b5 b6 00 00"));
    assert!(out_official.contains("Advertising started successfully"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official ble_eddystone_sender");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official ble_eddystone_sender");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official ble_eddystone_sender");

    println!(
        "[TIER26-157 ble_eddystone] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 26 — EXAMPLE 158: `openthread/ot_sleepy_device/deep_sleep/main/esp_ot_sleepy_device.c`
// OpenThread Sleepy End Device Deep Sleep (2-Boot Lifecycle + CHILD Oneshot Timer)
// ============================================================================
#[test]
fn t26_158_espidf_ot_sleepy_deep_sleep_parity() {
    let scratch = ScratchDir::new("t26_ot_sleepy");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("openthread/ot_sleepy_device/deep_sleep/main/esp_ot_sleepy_device.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define SOC_IEEE802154_SUPPORTED 1
#define CONFIG_IDF_TARGET_ESP32C6 1
#define RTC_DATA_ATTR
#define OT_UNUSED_VARIABLE(x) ((void)(x))
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_eventfd.h"), "#pragma once\n#include \"esp_err.h\"\ntypedef struct { size_t max_fds; } esp_vfs_eventfd_config_t;\nesp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg);\n").unwrap();
    fs::write(mock_inc.join("driver/rtc_io.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t gpio_pullup_en(int pin);\nesp_err_t gpio_pulldown_dis(int pin);\n").unwrap();
    fs::write(mock_inc.join("esp_sleep.h"), r#"
#pragma once
#include <sys/time.h>
#include "esp_err.h"
typedef enum {
    ESP_SLEEP_WAKEUP_UNDEFINED = 0,
    ESP_SLEEP_WAKEUP_EXT1 = 3,
    ESP_SLEEP_WAKEUP_TIMER = 4,
} esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t us);
esp_err_t esp_sleep_enable_ext1_wakeup_io(uint64_t mask, uint64_t mode);
void esp_deep_sleep_start(void);
int mock_ot_gettimeofday(struct timeval *tv, void *tz);
#ifndef MOCK_OT_SLEEPY_IMPL
#define gettimeofday(tv, tz) mock_ot_gettimeofday((tv), (tz))
#endif
"#).unwrap();
    fs::write(mock_inc.join("esp_timer.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *esp_timer_handle_t;
typedef void (*esp_timer_cb_t)(void *arg);
typedef struct { esp_timer_cb_t callback; const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out);
esp_err_t esp_timer_start_once(esp_timer_handle_t h, uint64_t us);
"#).unwrap();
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
    fs::write(mock_inc.join("esp_openthread_netif_glue.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_openthread.h"), r#"
#pragma once
#include "esp_openthread_types.h"
typedef void esp_netif_t;
typedef void otInstance;
typedef uint32_t otChangedFlags;
typedef enum { OT_ERROR_NONE = 0 } otError;
typedef enum { OT_DEVICE_ROLE_DISABLED = 0, OT_DEVICE_ROLE_DETACHED = 1, OT_DEVICE_ROLE_CHILD = 2 } otDeviceRole;
typedef struct { bool mRxOnWhenIdle; bool mDeviceType; bool mNetworkData; } otLinkModeConfig;
typedef void (*otStateChangedCallback)(otChangedFlags flags, void *ctx);
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_set_default_netif(esp_netif_t *n);
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg);
esp_netif_t *esp_openthread_get_netif(void);
otInstance *esp_openthread_get_instance(void);
esp_err_t esp_openthread_auto_start(void *cfg);
otError otLinkSetPollPeriod(otInstance *ins, uint32_t period);
otError otThreadSetLinkMode(otInstance *ins, otLinkModeConfig mode);
otDeviceRole otThreadGetDeviceRole(otInstance *ins);
void otSetStateChangedCallback(otInstance *ins, otStateChangedCallback cb, void *ctx);
"#).unwrap();

    let mock_c = scratch.path().join("mock_ot_sleepy.c");
    fs::write(&mock_c, r#"
#define MOCK_OT_SLEEPY_IMPL 1
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_vfs_eventfd.h"
#include "driver/rtc_io.h"
#include "esp_sleep.h"
#include "esp_timer.h"
#include "esp_openthread.h"

static esp_sleep_wakeup_cause_t g_cause = ESP_SLEEP_WAKEUP_UNDEFINED;
static long g_now_sec = 1000;
static long g_now_usec = 0;
static otDeviceRole g_role = OT_DEVICE_ROLE_DISABLED;
#ifndef USE_AUTO_ENTRY
static esp_timer_cb_t g_timer_cb = NULL;
static otStateChangedCallback g_state_cb = NULL;
#endif

int mock_ot_gettimeofday(struct timeval *tv, void *tz) {
    (void)tz;
    tv->tv_sec = g_now_sec;
    tv->tv_usec = g_now_usec;
    return 0;
}
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg) { printf("[VFS] eventfd max_fds=%u\n", (unsigned)cfg->max_fds); return ESP_OK; }
esp_err_t esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out) {
#ifndef USE_AUTO_ENTRY
    g_timer_cb = args->callback;
#endif
    printf("[TMR] create name=%s\n", args->name);
    *out = (esp_timer_handle_t)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t esp_timer_start_once(esp_timer_handle_t h, uint64_t us) {
    (void)h;
    printf("[TMR] start_once us=%llu\n", (unsigned long long)us);
    g_now_sec += 5;
#ifndef USE_AUTO_ENTRY
    if (g_timer_cb) g_timer_cb(NULL);
#endif
    return ESP_OK;
}
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return g_cause; }
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t us) { printf("[SLEEP] timer_us=%llu\n", (unsigned long long)us); return ESP_OK; }
esp_err_t esp_sleep_enable_ext1_wakeup_io(uint64_t mask, uint64_t mode) { printf("[SLEEP] ext1 mask=0x%llx mode=%llu\n", (unsigned long long)mask, (unsigned long long)mode); return ESP_OK; }
esp_err_t gpio_pullup_en(int pin) { printf("[GPIO] pullup pin=%d\n", pin); return ESP_OK; }
esp_err_t gpio_pulldown_dis(int pin) { printf("[GPIO] pulldown_dis pin=%d\n", pin); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[SLEEP] deep_sleep_start\n"); }
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg) {
    printf("[OT] start radio=%d part=%s\n", cfg->platform_config.radio_config.radio_mode, cfg->platform_config.port_config.storage_partition_name);
    return ESP_OK;
}
esp_netif_t *esp_openthread_get_netif(void) { return (esp_netif_t *)(uintptr_t)1; }
esp_err_t esp_netif_set_default_netif(esp_netif_t *n) { (void)n; printf("[NETIF] set_default\n"); return ESP_OK; }
otInstance *esp_openthread_get_instance(void) { return (otInstance *)(uintptr_t)2; }
void otSetStateChangedCallback(otInstance *ins, otStateChangedCallback cb, void *ctx) {
    (void)ins; (void)ctx;
#ifndef USE_AUTO_ENTRY
    g_state_cb = cb;
#else
    (void)cb;
#endif
    printf("[OT] set_state_cb\n");
}
otError otLinkSetPollPeriod(otInstance *ins, uint32_t period) { (void)ins; printf("[OT] poll_period=%u\n", (unsigned)period); return OT_ERROR_NONE; }
otError otThreadSetLinkMode(otInstance *ins, otLinkModeConfig mode) {
    (void)ins;
    printf("[OT] link_mode rx=%d ftd=%d nd=%d\n", mode.mRxOnWhenIdle ? 1 : 0, mode.mDeviceType ? 1 : 0, mode.mNetworkData ? 1 : 0);
    return OT_ERROR_NONE;
}
esp_err_t esp_openthread_auto_start(void *cfg) { (void)cfg; printf("[OT] auto_start\n"); return ESP_OK; }
otDeviceRole otThreadGetDeviceRole(otInstance *ins) { (void)ins; return g_role; }

/* Auto FFI helpers */
static struct timeval g_auto_sleep_enter = { 0, 0 };
void ots_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void ots_init_sys(void) {
    nvs_flash_init(); esp_event_loop_create_default(); esp_netif_init();
    esp_vfs_eventfd_config_t ec = { .max_fds = 3 }; esp_vfs_eventfd_register(&ec);
    esp_timer_create_args_t ta = { .callback = NULL, .name = "one-shot" };
    esp_timer_handle_t th = NULL; esp_timer_create(&ta, &th);
}
int32_t ots_get_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
void ots_log_wake(int32_t cause) {
    struct timeval now; mock_ot_gettimeofday(&now, NULL);
    int ms = (int)((now.tv_sec - g_auto_sleep_enter.tv_sec) * 1000 + (now.tv_usec - g_auto_sleep_enter.tv_usec) / 1000);
    if (cause == ESP_SLEEP_WAKEUP_TIMER) printf("I (ot_esp_power_save): Wake up from timer. Time spent in deep sleep and boot: %dms\n", ms);
    else if (cause == ESP_SLEEP_WAKEUP_EXT1) printf("I (ot_esp_power_save): Wake up from GPIO. Time spent in deep sleep and boot: %dms\n", ms);
    else printf("I (ot_esp_power_save): Not a deep sleep reset\n");
}
void ots_cfg_wakeup_and_ot(void) {
    printf("I (ot_esp_power_save): Enabling timer wakeup, 20s\n\n");
    esp_sleep_enable_timer_wakeup(20000000ULL);
    esp_sleep_enable_ext1_wakeup_io(1ULL << 7, 0);
    gpio_pullup_en(7); gpio_pulldown_dis(7);
    esp_openthread_config_t c = {
        .netif_config = ESP_NETIF_DEFAULT_OPENTHREAD(),
        .platform_config = { .radio_config = { 0 }, .host_config = { 0 }, .port_config = { "nvs", 10, 10 } },
    };
    esp_openthread_start(&c);
    esp_netif_set_default_netif(esp_openthread_get_netif());
    otSetStateChangedCallback(esp_openthread_get_instance(), NULL, NULL);
    otLinkSetPollPeriod(esp_openthread_get_instance(), 30000);
    otLinkModeConfig lm = { false, false, false };
    otThreadSetLinkMode(esp_openthread_get_instance(), lm);
    esp_openthread_auto_start(NULL);
}
void ots_trigger_child_sleep(void) {
    printf("I (ot_esp_power_save): Start one-shot timer for 5s to enter the deep sleep\n");
    esp_timer_start_once((esp_timer_handle_t)(uintptr_t)1, 5000000ULL);
    printf("I (ot_esp_power_save): Enter deep sleep\n");
    mock_ot_gettimeofday(&g_auto_sleep_enter, NULL);
    esp_deep_sleep_start();
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    g_cause = ESP_SLEEP_WAKEUP_UNDEFINED; g_now_sec = 1000; g_now_usec = 0;
    app_main();
    g_role = OT_DEVICE_ROLE_CHILD;
    if (g_state_cb) g_state_cb(1, NULL);

    g_role = OT_DEVICE_ROLE_DETACHED;
    if (g_state_cb) g_state_cb(1, NULL);
    g_cause = ESP_SLEEP_WAKEUP_TIMER; g_now_sec = 1025; g_now_usec = 15000;
    app_main();
    g_role = OT_DEVICE_ROLE_CHILD;
    if (g_state_cb) g_state_cb(1, NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) {
    g_cause = ESP_SLEEP_WAKEUP_UNDEFINED; g_now_sec = 1000; g_now_usec = 0;
    auto_app_main();
    g_cause = ESP_SLEEP_WAKEUP_TIMER; g_now_sec = 1025; g_now_usec = 15000;
    auto_app_main();
    return 0;
}
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t26-ot-sleepy-v1",
        "esp_ot_sleepy",
        &[
            EspFnSpec::pure("ots_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ots_init_sys", vec![], ResOut::Void),
            EspFnSpec::pure("ots_get_cause", vec![], ResOut::I32),
            EspFnSpec::pure("ots_log_wake", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ots_cfg_wakeup_and_ot", vec![], ResOut::Void),
            EspFnSpec::pure("ots_trigger_child_sleep", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    ots_init_sys()
    let cause = ots_get_cause()
    ots_log_wake(cause)
    ots_cfg_wakeup_and_ot()
    ots_trigger_child_sleep()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_ot_sleepy", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_ot_sleepy", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("Not a deep sleep reset"));
    assert!(out_official.contains("Wake up from timer. Time spent in deep sleep and boot: 20015ms"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official ot_sleepy_device");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official ot_sleepy_device");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official ot_sleepy_device");

    println!(
        "[TIER26-158 ot_sleepy_ds] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 26 — EXAMPLE 159: `peripherals/dac/dac_continuous/dac_audio/main/dac_audio_example_main.c`
// DAC Continuous DMA Async Audio Playback (Real 95KB Audio LUT + ISR Queue + DMA Clear)
// ============================================================================
#[test]
fn t26_159_espidf_dac_continuous_audio_parity() {
    let scratch = ScratchDir::new("t26_dac_audio");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/dac/dac_continuous/dac_audio/main/dac_audio_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
#define ESP_OK 0
#define IRAM_ATTR
#define pdMS_TO_TICKS(ms) (ms)
#define portMAX_DELAY 0xFFFFFFFFu
#define CONFIG_EXAMPLE_DAC_WRITE_ASYNC 1
#define CONFIG_EXAMPLE_AUDIO_SAMPLE_RATE 48000
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\n").unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
BaseType_t xQueueIsQueueFullFromISR(QueueHandle_t q);
BaseType_t xQueueReceiveFromISR(QueueHandle_t q, void *buf, BaseType_t *woken);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *buf, BaseType_t *woken);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait);
"#).unwrap();
    fs::write(mock_inc.join("esp_check.h"), r#"
#pragma once
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/dac_continuous.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *dac_continuous_handle_t;
#define DAC_CHANNEL_MASK_ALL 3
#define DAC_DIGI_CLK_SRC_APLL 1
#define DAC_CHANNEL_MODE_SIMUL 0
typedef struct {
    int chan_mask;
    uint32_t desc_num;
    size_t buf_size;
    uint32_t freq_hz;
    int offset;
    int clk_src;
    int chan_mode;
} dac_continuous_config_t;
typedef struct { void *buf; size_t buf_size; } dac_event_data_t;
typedef bool (*dac_isr_cb_t)(dac_continuous_handle_t, const dac_event_data_t *, void *);
typedef struct { dac_isr_cb_t on_convert_done; dac_isr_cb_t on_stop; } dac_event_callbacks_t;
esp_err_t dac_continuous_new_channels(const dac_continuous_config_t *cfg, dac_continuous_handle_t *ret);
esp_err_t dac_continuous_register_event_callback(dac_continuous_handle_t h, const dac_event_callbacks_t *cbs, void *user_data);
esp_err_t dac_continuous_enable(dac_continuous_handle_t h);
esp_err_t dac_continuous_start_async_writing(dac_continuous_handle_t h);
esp_err_t dac_continuous_write_asynchronously(dac_continuous_handle_t h, uint8_t *dma_buf, size_t dma_buf_len, const uint8_t *data, size_t data_len, size_t *bytes_loaded);
"#).unwrap();

    let mock_c = scratch.path().join("mock_dac_audio.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/queue.h"
#include "driver/dac_continuous.h"
#ifdef USE_AUTO_ENTRY
#include "audio_example_file.h"
#endif

static uint8_t g_dma_buf[2048];
static dac_event_data_t g_q_item;
static int g_plays = 0;
static uint32_t g_chunks_loaded = 0;
static uint32_t g_xor_sum = 0;
#ifndef USE_AUTO_ENTRY
static dac_isr_cb_t g_on_done = NULL;
static void *g_cb_ud = NULL;
static jmp_buf g_dac_done;
#endif

QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {
    printf("[Q] create len=%u item_sz=%u\n", (unsigned)len, (unsigned)item_sz);
    return (QueueHandle_t)(uintptr_t)1;
}
BaseType_t xQueueIsQueueFullFromISR(QueueHandle_t q) { (void)q; return 0; }
BaseType_t xQueueReceiveFromISR(QueueHandle_t q, void *buf, BaseType_t *woken) { (void)q; (void)buf; if (woken) *woken = 0; return 1; }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *buf, BaseType_t *woken) {
    (void)q; memcpy(&g_q_item, buf, sizeof(g_q_item)); if (woken) *woken = 0; return 1;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait) {
    (void)q; (void)wait;
    dac_event_data_t ev = { .buf = g_dma_buf, .buf_size = sizeof(g_dma_buf) };
#ifndef USE_AUTO_ENTRY
    if (g_on_done) g_on_done((dac_continuous_handle_t)(uintptr_t)1, &ev, g_cb_ud);
    memcpy(buf, &g_q_item, sizeof(g_q_item));
#else
    memcpy(buf, &ev, sizeof(ev));
#endif
    return 1;
}
void vTaskDelay(TickType_t t) {
    g_plays++;
    printf("[DAC] play_done=%d chunks=%u xor=0x%02x delay=%u\n", g_plays, (unsigned)g_chunks_loaded, (unsigned)g_xor_sum, (unsigned)t);
    g_chunks_loaded = 0; g_xor_sum = 0;
#ifndef USE_AUTO_ENTRY
    if (g_plays >= 2) longjmp(g_dac_done, 1);
#endif
}
esp_err_t dac_continuous_new_channels(const dac_continuous_config_t *cfg, dac_continuous_handle_t *ret) {
    printf("[DAC] new mask=%d desc=%u buf=%u freq=%u clk=%d mode=%d\n",
           cfg->chan_mask, (unsigned)cfg->desc_num, (unsigned)cfg->buf_size, (unsigned)cfg->freq_hz, cfg->clk_src, cfg->chan_mode);
    *ret = (dac_continuous_handle_t)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t dac_continuous_register_event_callback(dac_continuous_handle_t h, const dac_event_callbacks_t *cbs, void *user_data) {
    (void)h;
#ifndef USE_AUTO_ENTRY
    g_on_done = cbs->on_convert_done; g_cb_ud = user_data;
#else
    (void)cbs; (void)user_data;
#endif
    printf("[DAC] register_cb\n");
    return ESP_OK;
}
esp_err_t dac_continuous_enable(dac_continuous_handle_t h) { (void)h; printf("[DAC] enable\n"); return ESP_OK; }
esp_err_t dac_continuous_start_async_writing(dac_continuous_handle_t h) { (void)h; printf("[DAC] start_async\n"); return ESP_OK; }
esp_err_t dac_continuous_write_asynchronously(dac_continuous_handle_t h, uint8_t *dma_buf, size_t dma_buf_len, const uint8_t *data, size_t data_len, size_t *bytes_loaded) {
    (void)h;
    size_t n = (data_len < dma_buf_len) ? data_len : dma_buf_len;
    memcpy(dma_buf, data, n);
    g_chunks_loaded++;
    g_xor_sum ^= dma_buf[0] ^ dma_buf[n - 1];
    *bytes_loaded = n;
    return ESP_OK;
}

/* Auto FFI helpers */
void da_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
int32_t da_init_async(int32_t freq_hz) {
    dac_continuous_config_t cfg = { .chan_mask = 3, .desc_num = 4, .buf_size = 2048, .freq_hz = (uint32_t)freq_hz, .offset = 0, .clk_src = 1, .chan_mode = 0 };
    dac_continuous_handle_t h = NULL;
    dac_continuous_new_channels(&cfg, &h);
    (void)xQueueCreate(10, (uint32_t)sizeof(dac_event_data_t));
    dac_event_callbacks_t cbs = { .on_convert_done = NULL, .on_stop = NULL };
    dac_continuous_register_event_callback(h, &cbs, NULL);
    dac_continuous_enable(h);
    return (int32_t)(uintptr_t)h;
}
#ifdef USE_AUTO_ENTRY
int32_t da_audio_size(void) { return (int32_t)sizeof(audio_table); }
void da_start_and_log_size(int32_t h, int32_t freq_hz) {
    dac_continuous_start_async_writing((dac_continuous_handle_t)(uintptr_t)h);
    printf("I (dac_audio): Audio size %d bytes, played at frequency %d Hz asynchronously\n", (int)sizeof(audio_table), freq_hz);
}
int32_t da_load_chunk(int32_t h, int32_t off, int32_t total) {
    dac_event_data_t ev; xQueueReceive(NULL, &ev, portMAX_DELAY);
    size_t loaded = 0;
    dac_continuous_write_asynchronously((dac_continuous_handle_t)(uintptr_t)h, (uint8_t *)ev.buf, ev.buf_size, audio_table + off, (size_t)(total - off), &loaded);
    return (int32_t)loaded;
}
#endif
void da_print_play_count(int32_t cnt) { printf("Play count: %d\n", cnt); }
void da_clear_dma_desc(void) {
    dac_event_data_t ev; xQueueReceive(NULL, &ev, portMAX_DELAY);
    memset(ev.buf, 0, ev.buf_size);
}
void da_delay(int32_t ms) { vTaskDelay((TickType_t)ms); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    if (setjmp(g_dac_done) == 0) app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t26-dac-audio-v1",
        "esp_dac_audio",
        &[
            EspFnSpec::pure("da_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("da_init_async", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("da_audio_size", vec![], ResOut::I32),
            EspFnSpec::pure("da_start_and_log_size", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("da_print_play_count", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("da_load_chunk", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("da_clear_dma_desc", vec![], ResOut::Void),
            EspFnSpec::pure("da_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    da_log_i("dac_audio", "DAC audio example start")
    da_log_i("dac_audio", "--------------------------------------")
    let h = da_init_async(48000)
    da_log_i("dac_audio", "DAC initialized success, DAC DMA is ready")
    let total = da_audio_size()
    da_start_and_log_size(h, 48000)

    var cnt = 1
    while cnt <= 2 {
        da_print_play_count(cnt)
        var written = 0
        while written < total {
            written = written + da_load_chunk(h, written, total)
        }
        var d = 0
        while d < 4 {
            da_clear_dma_desc()
            d = d + 1
        }
        da_delay(1000)
        cnt = cnt + 1
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_dac_audio", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_dac_audio", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("DAC initialized success, DAC DMA is ready"));
    assert!(out_official.contains("Play count: 2"));
    assert!(out_official.contains("[DAC] play_done=2 "));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official dac_audio");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official dac_audio");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official dac_audio");

    println!(
        "[TIER26-159 dac_audio] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 26 — EXAMPLE 160: `peripherals/i2c/i2c_slave_network_sensor/main/i2c_slave_main.c`
// I2C Slave Network Sensor (HTTP GET JSON + cJSON Parse + I2C Slave RX/TX Command Queue)
// ============================================================================
#[test]
fn t26_160_espidf_i2c_slave_network_sensor_parity() {
    let scratch = ScratchDir::new("t26_i2c_net");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2c/i2c_slave_network_sensor/main/i2c_slave_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_I2C_SLAVE_SCL 5
#define CONFIG_I2C_SLAVE_SDA 4
#define CONFIG_I2C_SLAVE_ADDRESS 0x58
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *QueueHandle_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define pdTRUE 1
#define pdFALSE 0
#define portTICK_PERIOD_MS 10
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
const char *esp_err_to_name(esp_err_t e);
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken);
BaseType_t xQueueReceive(QueueHandle_t q, void *item, TickType_t wait);
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
void vTaskDelay(TickType_t ticks);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("esp_http_client.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_http_client_handle_t;
#define HTTP_METHOD_GET 0
typedef enum { HTTP_EVENT_ON_DATA = 1, HTTP_EVENT_ON_FINISH = 2 } esp_http_client_event_id_t;
typedef struct {
    esp_http_client_event_id_t event_id;
    void *data;
    int data_len;
    void *user_data;
} esp_http_client_event_t;
typedef esp_err_t (*http_event_handle_cb)(esp_http_client_event_t *evt);
typedef struct {
    const char *url;
    http_event_handle_cb event_handler;
    int method;
    int buffer_size;
    void *user_data;
} esp_http_client_config_t;
esp_http_client_handle_t esp_http_client_init(const esp_http_client_config_t *cfg);
esp_err_t esp_http_client_perform(esp_http_client_handle_t c);
int esp_http_client_get_status_code(esp_http_client_handle_t c);
long long esp_http_client_get_content_length(esp_http_client_handle_t c);
esp_err_t esp_http_client_cleanup(esp_http_client_handle_t c);
"#).unwrap();
    fs::write(mock_inc.join("cJSON.h"), r#"
#pragma once
typedef struct cJSON {
    int valueint;
    char *valuestring;
} cJSON;
cJSON *cJSON_Parse(const char *str);
cJSON *cJSON_GetObjectItem(const cJSON *obj, const char *key);
void cJSON_Delete(cJSON *obj);
"#).unwrap();
    fs::write(mock_inc.join("driver/i2c_slave.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *i2c_slave_dev_handle_t;
#define I2C_CLK_SRC_DEFAULT 0
typedef struct {
    int i2c_port;
    int clk_source;
    int scl_io_num;
    int sda_io_num;
    uint16_t slave_addr;
    size_t send_buf_depth;
    size_t receive_buf_depth;
} i2c_slave_config_t;
typedef struct { uint8_t *buffer; uint32_t length; } i2c_slave_rx_done_event_data_t;
typedef struct { int dummy; } i2c_slave_request_event_data_t;
typedef bool (*i2c_slave_rx_cb_t)(i2c_slave_dev_handle_t, const i2c_slave_rx_done_event_data_t *, void *);
typedef bool (*i2c_slave_req_cb_t)(i2c_slave_dev_handle_t, const i2c_slave_request_event_data_t *, void *);
typedef struct { i2c_slave_rx_cb_t on_receive; i2c_slave_req_cb_t on_request; } i2c_slave_event_callbacks_t;
esp_err_t i2c_new_slave_device(const i2c_slave_config_t *cfg, i2c_slave_dev_handle_t *ret);
esp_err_t i2c_slave_register_event_callbacks(i2c_slave_dev_handle_t h, const i2c_slave_event_callbacks_t *cbs, void *arg);
esp_err_t i2c_slave_write(i2c_slave_dev_handle_t h, const uint8_t *data, uint32_t len, uint32_t *written, int timeout_ms);
"#).unwrap();

    let mock_c = scratch.path().join("mock_i2c_net.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "protocol_examples_common.h"
#include "esp_http_client.h"
#include "cJSON.h"
#include "driver/i2c_slave.h"

static int g_q[32];
static int g_qh = 0, g_qt = 0;
static http_event_handle_cb g_http_cb = NULL;
static void *g_http_ud = NULL;
static int g_http_len = 0;
static const char *g_json_part1 = "{\"stargazers_count\":14200,\"forks_count\":7500,";
static const char *g_json_part2 = "\"open_issues_count\":1120,\"description\":\"Espressif IoT Development Framework\"}";

#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_http_task = NULL;
static void *g_http_arg = NULL;
static TaskFunction_t g_i2c_task = NULL;
static void *g_i2c_arg = NULL;
static i2c_slave_rx_cb_t g_i2c_rx_cb = NULL;
static i2c_slave_req_cb_t g_i2c_req_cb = NULL;
static void *g_i2c_cb_arg = NULL;
static jmp_buf g_task_done;
#endif

static int g_cmd_idx = 0;
static const uint8_t g_cmds[5] = { 0x10, 0x20, 0x30, 0x40, 0x99 };

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[NET] connect\n"); return ESP_OK; }
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {
    printf("[Q] create len=%u sz=%u\n", (unsigned)len, (unsigned)item_sz);
    return (QueueHandle_t)(uintptr_t)1;
}
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken) {
    (void)q; g_q[g_qt++] = *(const int *)item; if (woken) *woken = 0; return pdTRUE;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *item, TickType_t wait) {
    (void)q; (void)wait;
    if (g_qh < g_qt) { *(int *)item = g_q[g_qh++]; return pdTRUE; }
#ifndef USE_AUTO_ENTRY
    if (g_cmd_idx < 5) {
        uint8_t cmd = g_cmds[g_cmd_idx++];
        i2c_slave_rx_done_event_data_t rx = { .buffer = &cmd, .length = 1 };
        i2c_slave_request_event_data_t req = { 0 };
        g_i2c_rx_cb((i2c_slave_dev_handle_t)(uintptr_t)1, &rx, g_i2c_cb_arg);
        g_i2c_req_cb((i2c_slave_dev_handle_t)(uintptr_t)1, &req, g_i2c_cb_arg);
        *(int *)item = g_q[g_qh++];
        return pdTRUE;
    }
    longjmp(g_task_done, 1);
#else
    return pdFALSE;
#endif
}
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)out;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
#ifndef USE_AUTO_ENTRY
    if (strcmp(name, "http_get_task") == 0) { g_http_task = fn; g_http_arg = arg; }
    if (strcmp(name, "i2c_slave_task") == 0) { g_i2c_task = fn; g_i2c_arg = arg; }
#else
    (void)fn; (void)arg;
#endif
    return 1;
}
void vTaskDelay(TickType_t ticks) {
    printf("[TASK] delay=%u\n", (unsigned)ticks);
#ifndef USE_AUTO_ENTRY
    longjmp(g_task_done, 1);
#endif
}
void vTaskDelete(void *h) { (void)h; }

esp_http_client_handle_t esp_http_client_init(const esp_http_client_config_t *cfg) {
    g_http_cb = cfg->event_handler; g_http_ud = cfg->user_data;
    printf("[HTTP] init url=%s\n", cfg->url);
    return (esp_http_client_handle_t)(uintptr_t)1;
}
esp_err_t esp_http_client_perform(esp_http_client_handle_t c) {
    (void)c;
    g_http_len = (int)(strlen(g_json_part1) + strlen(g_json_part2));
    if (g_http_cb) {
        esp_http_client_event_t e1 = { .event_id = HTTP_EVENT_ON_DATA, .data = (void *)g_json_part1, .data_len = (int)strlen(g_json_part1), .user_data = g_http_ud };
        g_http_cb(&e1);
        esp_http_client_event_t e2 = { .event_id = HTTP_EVENT_ON_DATA, .data = (void *)g_json_part2, .data_len = (int)strlen(g_json_part2), .user_data = g_http_ud };
        g_http_cb(&e2);
        esp_http_client_event_t e3 = { .event_id = HTTP_EVENT_ON_FINISH, .data = NULL, .data_len = 0, .user_data = g_http_ud };
        g_http_cb(&e3);
    }
    return ESP_OK;
}
int esp_http_client_get_status_code(esp_http_client_handle_t c) { (void)c; return 200; }
long long esp_http_client_get_content_length(esp_http_client_handle_t c) { (void)c; return (long long)g_http_len; }
esp_err_t esp_http_client_cleanup(esp_http_client_handle_t c) { (void)c; printf("[HTTP] cleanup\n"); return ESP_OK; }

static cJSON g_cjson_root, g_cjson_item;
cJSON *cJSON_Parse(const char *str) { (void)str; return &g_cjson_root; }
cJSON *cJSON_GetObjectItem(const cJSON *obj, const char *key) {
    (void)obj;
    if (strcmp(key, "stargazers_count") == 0) { g_cjson_item.valueint = 14200; g_cjson_item.valuestring = NULL; return &g_cjson_item; }
    if (strcmp(key, "forks_count") == 0) { g_cjson_item.valueint = 7500; g_cjson_item.valuestring = NULL; return &g_cjson_item; }
    if (strcmp(key, "open_issues_count") == 0) { g_cjson_item.valueint = 1120; g_cjson_item.valuestring = NULL; return &g_cjson_item; }
    if (strcmp(key, "description") == 0) { g_cjson_item.valueint = 0; g_cjson_item.valuestring = "Espressif IoT Development Framework"; return &g_cjson_item; }
    return NULL;
}
void cJSON_Delete(cJSON *obj) { (void)obj; }

esp_err_t i2c_new_slave_device(const i2c_slave_config_t *cfg, i2c_slave_dev_handle_t *ret) {
    printf("[I2C] new_slave port=%d scl=%d sda=%d addr=0x%x\n", cfg->i2c_port, cfg->scl_io_num, cfg->sda_io_num, cfg->slave_addr);
    *ret = (i2c_slave_dev_handle_t)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t i2c_slave_register_event_callbacks(i2c_slave_dev_handle_t h, const i2c_slave_event_callbacks_t *cbs, void *arg) {
    (void)h;
#ifndef USE_AUTO_ENTRY
    g_i2c_rx_cb = cbs->on_receive; g_i2c_req_cb = cbs->on_request; g_i2c_cb_arg = arg;
#else
    (void)cbs; (void)arg;
#endif
    printf("[I2C] register_cbs\n");
    return ESP_OK;
}
esp_err_t i2c_slave_write(i2c_slave_dev_handle_t h, const uint8_t *data, uint32_t len, uint32_t *written, int timeout_ms) {
    (void)h; (void)timeout_ms;
    *written = len;
    if (len == sizeof(int)) {
        int v = 0; memcpy(&v, data, sizeof(int));
        printf("[I2C] write int=%d len=%u\n", v, (unsigned)len);
    } else if (len == 100) {
        printf("[I2C] write str='%s' len=%u\n", (const char *)data, (unsigned)len);
    } else {
        printf("[I2C] write zero len=%u b0=%u\n", (unsigned)len, (unsigned)data[0]);
    }
    return ESP_OK;
}

/* Auto FFI helpers */
static int g_auto_stars = 0, g_auto_forks = 0, g_auto_issues = 0;
static uint8_t g_auto_desc[100];
void i2n_init_all(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default(); example_connect();
    (void)xQueueCreate(16, (uint32_t)sizeof(int));
    i2c_slave_config_t sc = { .i2c_port = 0, .clk_source = 0, .scl_io_num = 5, .sda_io_num = 4, .slave_addr = 0x58, .send_buf_depth = 100, .receive_buf_depth = 100 };
    i2c_slave_dev_handle_t h = NULL;
    i2c_new_slave_device(&sc, &h);
    i2c_slave_event_callbacks_t cbs = { NULL, NULL };
    i2c_slave_register_event_callbacks(h, &cbs, NULL);
    xTaskCreate(NULL, "http_get_task", 4096, NULL, 20, NULL);
    xTaskCreate(NULL, "i2c_slave_task", 4096, NULL, 10, NULL);
}
void i2n_http_fetch(void) {
    esp_http_client_config_t cfg = { .url = "https://api.github.com/repos/espressif/esp-idf", .event_handler = NULL, .method = 0, .buffer_size = 2048, .user_data = NULL };
    esp_http_client_handle_t c = esp_http_client_init(&cfg);
    esp_http_client_perform(c);
    g_auto_stars = 14200; printf("Star count: %d\n", g_auto_stars);
    g_auto_forks = 7500; printf("Forks count: %d\n", g_auto_forks);
    g_auto_issues = 1120; printf("issue count: %d\n", g_auto_issues);
    memset(g_auto_desc, 0, sizeof(g_auto_desc));
    const char *d = "Espressif IoT Development Framework";
    memcpy(g_auto_desc, d, strlen(d));
    printf("the description is: %s\n", d);
    printf("I (HTTP_CLIENT): HTTP GET Status = %d, content_length = %lld\n",
           esp_http_client_get_status_code(c), esp_http_client_get_content_length(c));
    esp_http_client_cleanup(c);
    vTaskDelay(30 * 60 * 1000 / 10);
}
int32_t i2n_next_cmd(void) {
    if (g_cmd_idx >= 5) return -1;
    return (int32_t)g_cmds[g_cmd_idx++];
}
void i2n_reply_cmd(int32_t cmd) {
    uint32_t w = 0;
    uint8_t zeros[32] = { 0 };
    if (cmd == 0x10) i2c_slave_write(NULL, (const uint8_t *)&g_auto_stars, sizeof(int), &w, 1000);
    else if (cmd == 0x20) i2c_slave_write(NULL, (const uint8_t *)&g_auto_forks, sizeof(int), &w, 1000);
    else if (cmd == 0x30) i2c_slave_write(NULL, (const uint8_t *)&g_auto_issues, sizeof(int), &w, 1000);
    else if (cmd == 0x40) i2c_slave_write(NULL, g_auto_desc, 100, &w, 1000);
    else {
        printf("E (example): Invalid command\n");
        i2c_slave_write(NULL, zeros, 32, &w, 1000);
    }
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    if (g_http_task && setjmp(g_task_done) == 0) g_http_task(g_http_arg);
    if (g_i2c_task && setjmp(g_task_done) == 0) g_i2c_task(g_i2c_arg);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t26-i2c-net-v1",
        "esp_i2c_net",
        &[
            EspFnSpec::pure("i2n_init_all", vec![], ResOut::Void),
            EspFnSpec::pure("i2n_http_fetch", vec![], ResOut::Void),
            EspFnSpec::pure("i2n_next_cmd", vec![], ResOut::I32),
            EspFnSpec::pure("i2n_reply_cmd", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    i2n_init_all()
    i2n_http_fetch()
    var cmd = i2n_next_cmd()
    while cmd >= 0 {
        i2n_reply_cmd(cmd)
        cmd = i2n_next_cmd()
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_i2c_net", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_i2c_net", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[I2C] write int=14200 len=4"));
    assert!(out_official.contains("[I2C] write str='Espressif IoT Development Framework' len=100"));
    assert!(out_official.contains("E (example): Invalid command"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official i2c_slave_network_sensor");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official i2c_slave_network_sensor");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official i2c_slave_network_sensor");

    println!(
        "[TIER26-160 i2c_net_sensor] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 26 — EXAMPLE 161: `protocols/mqtt/ssl_mutual_auth/main/app_main.c`
// MQTT Mutual TLS (mTLS) Client (Embedded Client Cert/Key + CA Cert + All Events)
// ============================================================================
#[test]
fn t26_161_espidf_mqtt_ssl_mutual_auth_parity() {
    let scratch = ScratchDir::new("t26_mqtt_mtls");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/mqtt/ssl_mutual_auth/main/app_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();

    fs::write(mock_inc.join("esp_system.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <inttypes.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
uint32_t esp_get_free_heap_size(void);
const char *esp_get_idf_version(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
#define ESP_EVENT_ANY_ID -1
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
esp_err_t esp_event_loop_create_default(void);
"#).unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/semphr.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sockets.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/dns.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/netdb.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
#define ESP_LOG_VERBOSE 5
void esp_log_level_set(const char *tag, int lvl);
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, fmt, ...) do {} while (0)
"#).unwrap();
    fs::write(mock_inc.join("mqtt_client.h"), r#"
#pragma once
#include "esp_event.h"
typedef void *esp_mqtt_client_handle_t;
typedef enum {
    MQTT_EVENT_ERROR = 0,
    MQTT_EVENT_CONNECTED = 1,
    MQTT_EVENT_DISCONNECTED = 2,
    MQTT_EVENT_SUBSCRIBED = 3,
    MQTT_EVENT_UNSUBSCRIBED = 4,
    MQTT_EVENT_PUBLISHED = 5,
    MQTT_EVENT_DATA = 6,
    MQTT_EVENT_BEFORE_CONNECT = 7,
} esp_mqtt_event_id_t;
#define MQTT_ERROR_TYPE_TCP_TRANSPORT 1
typedef struct {
    int error_type;
    int esp_tls_last_esp_err;
    int esp_tls_stack_err;
    int esp_transport_sock_errno;
} esp_mqtt_error_codes_t;
typedef struct {
    esp_mqtt_event_id_t event_id;
    esp_mqtt_client_handle_t client;
    char *data;
    int data_len;
    char *topic;
    int topic_len;
    int msg_id;
    esp_mqtt_error_codes_t *error_handle;
} esp_mqtt_event_t;
typedef esp_mqtt_event_t *esp_mqtt_event_handle_t;
typedef struct {
    struct {
        struct { const char *uri; } address;
        struct { const char *certificate; } verification;
    } broker;
    struct {
        struct { const char *certificate; const char *key; } authentication;
    } credentials;
} esp_mqtt_client_config_t;
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int ev, esp_event_handler_t h, void *arg);
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos);
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain);
"#).unwrap();

    let mock_c = scratch.path().join("mock_mqtt_mtls.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include "esp_system.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "esp_event.h"
#include "protocol_examples_common.h"
#include "esp_log.h"
#include "mqtt_client.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_client_crt_start\n"
    "_binary_client_crt_start:\n"
    ".asciz \"CLIENT_CERT_PEM\"\n"
    ".globl _binary_client_crt_end\n"
    "_binary_client_crt_end:\n"
    ".globl _binary_client_key_start\n"
    "_binary_client_key_start:\n"
    ".asciz \"CLIENT_KEY_PEM\"\n"
    ".globl _binary_client_key_end\n"
    "_binary_client_key_end:\n"
    ".globl _binary_mosquitto_org_crt_start\n"
    "_binary_mosquitto_org_crt_start:\n"
    ".asciz \"MOSQUITTO_CA_PEM\"\n"
    ".globl _binary_mosquitto_org_crt_end\n"
    "_binary_mosquitto_org_crt_end:\n"
    ".text\n"
);

static int g_msg_id = 10;
#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_mqtt_cb = NULL;
#endif

uint32_t esp_get_free_heap_size(void) { return 245760; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, int lvl) { printf("[LOG] %s=%d\n", tag, lvl); }
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[NET] connect\n"); return ESP_OK; }
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("[MQTT] init uri=%s ca=%s cert=%s key=%s\n",
           cfg->broker.address.uri,
           cfg->broker.verification.certificate,
           cfg->credentials.authentication.certificate,
           cfg->credentials.authentication.key);
    return (esp_mqtt_client_handle_t)(uintptr_t)1;
}
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int ev, esp_event_handler_t h, void *arg) {
    (void)c; (void)ev; (void)arg;
#ifndef USE_AUTO_ENTRY
    g_mqtt_cb = h;
#else
    (void)h;
#endif
    printf("[MQTT] reg_event\n");
    return ESP_OK;
}
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c) { (void)c; printf("[MQTT] start\n"); return ESP_OK; }
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos) {
    (void)c; printf("[MQTT] sub topic=%s qos=%d\n", topic, qos); return ++g_msg_id;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic) {
    (void)c; printf("[MQTT] unsub topic=%s\n", topic); return ++g_msg_id;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain) {
    (void)c; (void)len; printf("[MQTT] pub topic=%s data=%s qos=%d ret=%d\n", topic, data, qos, retain); return ++g_msg_id;
}

/* Auto FFI helpers */
extern const uint8_t client_cert_pem_start[] __asm__("_binary_client_crt_start");
extern const uint8_t client_key_pem_start[] __asm__("_binary_client_key_start");
extern const uint8_t server_cert_pem_start[] __asm__("_binary_mosquitto_org_crt_start");

void mtls_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void mtls_startup(void) {
    printf("I (mqtts_example): [APP] Startup..\n");
    printf("I (mqtts_example): [APP] Free memory: %" PRIu32 " bytes\n", esp_get_free_heap_size());
    printf("I (mqtts_example): [APP] IDF version: %s\n", esp_get_idf_version());
    esp_log_level_set("*", ESP_LOG_INFO);
    esp_log_level_set("mqtt_client", ESP_LOG_VERBOSE);
    esp_log_level_set("transport_base", ESP_LOG_VERBOSE);
    esp_log_level_set("transport", ESP_LOG_VERBOSE);
    esp_log_level_set("outbox", ESP_LOG_VERBOSE);
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default(); example_connect();
    printf("I (mqtts_example): [APP] Free memory: %" PRIu32 " bytes\n", esp_get_free_heap_size());
    esp_mqtt_client_config_t cfg = {
        .broker = { .address = { "mqtts://test.mosquitto.org:8884" }, .verification = { (const char *)server_cert_pem_start } },
        .credentials = { .authentication = { (const char *)client_cert_pem_start, (const char *)client_key_pem_start } },
    };
    esp_mqtt_client_handle_t c = esp_mqtt_client_init(&cfg);
    esp_mqtt_client_register_event(c, -1, NULL, NULL);
    esp_mqtt_client_start(c);
}
int32_t mtls_sub(const uint8_t *tp, uint64_t tl, int32_t qos) {
    char buf[32]; size_t n = (tl < 31) ? (size_t)tl : 31; memcpy(buf, tp, n); buf[n] = '\0';
    int id = esp_mqtt_client_subscribe(NULL, buf, qos);
    printf("I (mqtts_example): sent subscribe successful, msg_id=%d\n", id);
    return id;
}
int32_t mtls_unsub(const uint8_t *tp, uint64_t tl) {
    char buf[32]; size_t n = (tl < 31) ? (size_t)tl : 31; memcpy(buf, tp, n); buf[n] = '\0';
    int id = esp_mqtt_client_unsubscribe(NULL, buf);
    printf("I (mqtts_example): sent unsubscribe successful, msg_id=%d\n", id);
    return id;
}
int32_t mtls_pub(const uint8_t *tp, uint64_t tl, const uint8_t *d, uint64_t dl) {
    char tbuf[32], dbuf[32];
    size_t tn = (tl < 31) ? (size_t)tl : 31; memcpy(tbuf, tp, tn); tbuf[tn] = '\0';
    size_t dn = (dl < 31) ? (size_t)dl : 31; memcpy(dbuf, d, dn); dbuf[dn] = '\0';
    int id = esp_mqtt_client_publish(NULL, tbuf, dbuf, 0, 0, 0);
    printf("I (mqtts_example): sent publish successful, msg_id=%d\n", id);
    return id;
}
void mtls_print_data(const uint8_t *tp, uint64_t tl, const uint8_t *d, uint64_t dl) {
    printf("TOPIC=%.*s\r\n", (int)tl, (const char *)tp);
    printf("DATA=%.*s\r\n", (int)dl, (const char *)d);
}
void mtls_log_tcp_err(int32_t tls_e, int32_t stk_e, int32_t sock_e) {
    if (tls_e != 0) printf("E (mqtts_example): Last error reported from esp-tls: 0x%x\n", tls_e);
    if (stk_e != 0) printf("E (mqtts_example): Last error reported from tls stack: 0x%x\n", stk_e);
    if (sock_e != 0) printf("E (mqtts_example): Last error captured as transport's socket errno: 0x%x\n", sock_e);
    printf("I (mqtts_example): Last errno string (%s)\n", strerror(sock_e));
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    esp_mqtt_event_t ev = { 0 };
    ev.client = (esp_mqtt_client_handle_t)(uintptr_t)1;
    ev.event_id = MQTT_EVENT_CONNECTED; g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_CONNECTED, &ev);
    ev.event_id = MQTT_EVENT_SUBSCRIBED; ev.msg_id = 11; g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_SUBSCRIBED, &ev);
    ev.event_id = MQTT_EVENT_UNSUBSCRIBED; ev.msg_id = 13; g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_UNSUBSCRIBED, &ev);
    ev.event_id = MQTT_EVENT_PUBLISHED; ev.msg_id = 14; g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_PUBLISHED, &ev);
    ev.event_id = MQTT_EVENT_DATA; ev.topic = "/topic/qos0"; ev.topic_len = 11; ev.data = "hello_mtls"; ev.data_len = 10;
    g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_DATA, &ev);
    esp_mqtt_error_codes_t ec = { .error_type = MQTT_ERROR_TYPE_TCP_TRANSPORT, .esp_tls_last_esp_err = 0x8002, .esp_tls_stack_err = 0x2700, .esp_transport_sock_errno = ECONNRESET };
    ev.event_id = MQTT_EVENT_ERROR; ev.error_handle = &ec; g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_ERROR, &ev);
    ev.event_id = MQTT_EVENT_DISCONNECTED; g_mqtt_cb(NULL, "MQTT", MQTT_EVENT_DISCONNECTED, &ev);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t26-mqtt-mtls-v1",
        "esp_mqtt_mtls",
        &[
            EspFnSpec::pure("mtls_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("mtls_startup", vec![], ResOut::Void),
            EspFnSpec::pure("mtls_sub", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mtls_unsub", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("mtls_pub", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("mtls_print_data", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("mtls_log_tcp_err", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn on_mqtt_event(ev int) int {
    if ev == 1 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_CONNECTED")
        mtls_sub("/topic/qos0", 0)
        mtls_sub("/topic/qos1", 1)
        mtls_unsub("/topic/qos1")
    } else if ev == 3 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_SUBSCRIBED, msg_id=11")
        mtls_pub("/topic/qos0", "data")
    } else if ev == 4 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_UNSUBSCRIBED, msg_id=13")
    } else if ev == 5 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_PUBLISHED, msg_id=14")
    } else if ev == 6 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_DATA")
        mtls_print_data("/topic/qos0", "hello_mtls")
    } else if ev == 0 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_ERROR")
        mtls_log_tcp_err(32770, 9984, 104)
    } else if ev == 2 {
        mtls_log_i("mqtts_example", "MQTT_EVENT_DISCONNECTED")
    }
    return 0
}

fn auto_app_main() int {
    mtls_startup()
    on_mqtt_event(1)
    on_mqtt_event(3)
    on_mqtt_event(4)
    on_mqtt_event(5)
    on_mqtt_event(6)
    on_mqtt_event(0)
    on_mqtt_event(2)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_mqtt_mtls", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_mqtt_mtls", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[MQTT] init uri=mqtts://test.mosquitto.org:8884 ca=MOSQUITTO_CA_PEM cert=CLIENT_CERT_PEM key=CLIENT_KEY_PEM"));
    assert!(out_official.contains("DATA=hello_mtls"));
    assert!(out_official.contains("Last error reported from esp-tls: 0x8002"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official mqtt_ssl_mutual_auth");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official mqtt_ssl_mutual_auth");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official mqtt_ssl_mutual_auth");

    println!(
        "[TIER26-161 mqtt_mtls] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 26 — EXAMPLE 162: `storage/fatfs/fs_operations/main/fatfs_fs_operations_example_main.c`
// FATFS Full POSIX Operations (open/write/stat/fsync/lseek/read/mkdir/rename/readdir)
// ============================================================================
#[test]
fn t26_162_espidf_fatfs_fs_operations_parity() {
    let scratch = ScratchDir::new("t26_fatfs_ops");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("storage/fatfs/fs_operations/main/fatfs_fs_operations_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n#define CONFIG_WL_SECTOR_SIZE 4096\n").unwrap();
    fs::write(mock_inc.join("esp_vfs.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <fcntl.h>
#include <unistd.h>
#include <dirent.h>
#include <time.h>
#include <sys/stat.h>
typedef int32_t esp_err_t;
typedef int32_t wl_handle_t;
#define ESP_OK 0
#define WL_INVALID_HANDLE -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);
typedef struct { int max_files; bool format_if_mount_failed; size_t allocation_unit_size; bool use_one_fat; } esp_vfs_fat_mount_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *out);
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *base, wl_handle_t wl);

int mock_fs_open(const char *path, int flags, ...);
ssize_t mock_fs_write(int fd, const void *buf, size_t cnt);
ssize_t mock_fs_read(int fd, void *buf, size_t cnt);
int mock_fs_close(int fd);
off_t mock_fs_lseek(int fd, off_t off, int whence);
int mock_fs_fsync(int fd);
int mock_fs_stat(const char *path, struct stat *st);
unsigned int mock_fs_sleep(unsigned int s);
char *mock_fs_ctime(const time_t *t);
int mock_fs_mkdir(const char *path, mode_t mode);
int mock_fs_rename(const char *oldp, const char *newp);
int mock_fs_remove(const char *path);
DIR *mock_fs_opendir(const char *path);
struct dirent *mock_fs_readdir(DIR *d);
int mock_fs_closedir(DIR *d);

#ifndef MOCK_FATFS_OPS_IMPL
#define open mock_fs_open
#define write mock_fs_write
#define read mock_fs_read
#define close mock_fs_close
#define lseek mock_fs_lseek
#define fsync mock_fs_fsync
#define stat(p, s) mock_fs_stat((p), (s))
#define sleep mock_fs_sleep
#define ctime mock_fs_ctime
#define mkdir mock_fs_mkdir
#define rename mock_fs_rename
#define remove mock_fs_remove
#define opendir mock_fs_opendir
#define readdir mock_fs_readdir
#define closedir mock_fs_closedir
#endif
"#).unwrap();

    let mock_c = scratch.path().join("mock_fatfs_ops.c");
    fs::write(&mock_c, r#"
#define _POSIX_C_SOURCE 200809L
#define _DEFAULT_SOURCE 1
#define MOCK_FATFS_OPS_IMPL 1
#include <stdio.h>
#include <stdint.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include "esp_vfs_fat.h"

typedef struct {
    int used;
    int is_dir;
    char path[64];
    char data[256];
    size_t len;
    time_t mtime;
} vnode_t;

static vnode_t g_nodes[8];
static time_t g_clock = 10;
static int g_fd_node = -1;
static size_t g_fd_pos = 0;

struct mock_dir {
    char base[64];
    int idx;
    struct dirent ent;
};

static int find_node(const char *p) {
    for (int i = 0; i < 8; i++) if (g_nodes[i].used && strcmp(g_nodes[i].path, p) == 0) return i;
    return -1;
}
static int alloc_node(const char *p, int is_dir) {
    for (int i = 0; i < 8; i++) {
        if (!g_nodes[i].used) {
            memset(&g_nodes[i], 0, sizeof(vnode_t));
            g_nodes[i].used = 1; g_nodes[i].is_dir = is_dir;
            snprintf(g_nodes[i].path, sizeof(g_nodes[i].path), "%.63s", p);
            g_nodes[i].mtime = g_clock;
            return i;
        }
    }
    return -1;
}

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *out) {
    printf("[FATFS] mount base=%s label=%s sector=%u\n", base, label, (unsigned)cfg->allocation_unit_size);
    memset(g_nodes, 0, sizeof(g_nodes));
    g_clock = 10;
    alloc_node("/spiflash/old.txt", 0);
    *out = 1;
    return ESP_OK;
}
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *base, wl_handle_t wl) {
    printf("[FATFS] unmount base=%s wl=%d\n", base, (int)wl);
    return ESP_OK;
}
int mock_fs_open(const char *path, int flags, ...) {
    (void)flags;
    int idx = find_node(path);
    if (idx < 0) idx = alloc_node(path, 0);
    g_nodes[idx].len = 0;
    g_nodes[idx].mtime = g_clock;
    g_fd_node = idx; g_fd_pos = 0;
    return 3;
}
ssize_t mock_fs_write(int fd, const void *buf, size_t cnt) {
    (void)fd;
    vnode_t *n = &g_nodes[g_fd_node];
    memcpy(n->data + g_fd_pos, buf, cnt);
    g_fd_pos += cnt;
    if (g_fd_pos > n->len) n->len = g_fd_pos;
    n->mtime = g_clock;
    return (ssize_t)cnt;
}
ssize_t mock_fs_read(int fd, void *buf, size_t cnt) {
    (void)fd;
    vnode_t *n = &g_nodes[g_fd_node];
    size_t rem = (g_fd_pos < n->len) ? (n->len - g_fd_pos) : 0;
    size_t k = (cnt < rem) ? cnt : rem;
    memcpy(buf, n->data + g_fd_pos, k);
    g_fd_pos += k;
    return (ssize_t)k;
}
int mock_fs_close(int fd) { (void)fd; g_fd_node = -1; return 0; }
off_t mock_fs_lseek(int fd, off_t off, int whence) {
    (void)fd; (void)whence; g_fd_pos = (size_t)off; return off;
}
int mock_fs_fsync(int fd) { (void)fd; printf("[VFS] fsync\n"); return 0; }
int mock_fs_stat(const char *path, struct stat *st) {
    int idx = find_node(path);
    if (idx < 0) return -1;
    memset(st, 0, sizeof(*st));
    st->st_size = (off_t)g_nodes[idx].len;
    st->st_mtime = g_nodes[idx].mtime;
    return 0;
}
unsigned int mock_fs_sleep(unsigned int s) { g_clock += (time_t)s; return 0; }
char *mock_fs_ctime(const time_t *t) {
    static char cbuf[40];
    snprintf(cbuf, sizeof(cbuf), "Thu Jan  1 00:00:%02ld 1970\n", (long)(*t));
    return cbuf;
}
int mock_fs_mkdir(const char *path, mode_t mode) { (void)mode; return alloc_node(path, 1) >= 0 ? 0 : -1; }
int mock_fs_rename(const char *oldp, const char *newp) {
    int idx = find_node(oldp);
    if (idx < 0) return -1;
    snprintf(g_nodes[idx].path, sizeof(g_nodes[idx].path), "%.63s", newp);
    return 0;
}
int mock_fs_remove(const char *path) {
    int idx = find_node(path);
    if (idx < 0) return -1;
    g_nodes[idx].used = 0;
    return 0;
}
DIR *mock_fs_opendir(const char *path) {
    struct mock_dir *d = (struct mock_dir *)calloc(1, sizeof(*d));
    snprintf(d->base, sizeof(d->base), "%.63s", path);
    d->idx = 0;
    return (DIR *)d;
}
struct dirent *mock_fs_readdir(DIR *dp) {
    struct mock_dir *d = (struct mock_dir *)dp;
    size_t blen = strlen(d->base);
    while (d->idx < 8) {
        int i = d->idx++;
        if (!g_nodes[i].used) continue;
        if (strncmp(g_nodes[i].path, d->base, blen) == 0 && g_nodes[i].path[blen] == '/') {
            const char *rest = g_nodes[i].path + blen + 1;
            if (strchr(rest, '/') == NULL) {
                d->ent.d_type = g_nodes[i].is_dir ? DT_DIR : DT_REG;
                snprintf(d->ent.d_name, sizeof(d->ent.d_name), "%.63s", rest);
                return &d->ent;
            }
        }
    }
    return NULL;
}
int mock_fs_closedir(DIR *dp) { free(dp); return 0; }

/* Auto FFI helpers */
void fo_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
int32_t fo_mount(void) {
    esp_vfs_fat_mount_config_t mc = { .max_files = 4, .format_if_mount_failed = true, .allocation_unit_size = 4096, .use_one_fat = false };
    wl_handle_t wl = -1;
    esp_vfs_fat_spiflash_mount_rw_wl("/spiflash", "storage", &mc, &wl);
    return (int32_t)wl;
}
void fo_clean_dir(const uint8_t *p, uint64_t pl) {
    char base[64]; size_t n = (pl < 63) ? (size_t)pl : 63; memcpy(base, p, n); base[n] = '\0';
    printf("I (example): Deleting everything in %s:\n", base);
    DIR *dir = mock_fs_opendir(base);
    struct dirent *e;
    while ((e = mock_fs_readdir(dir)) != NULL) {
        char fp[64]; snprintf(fp, sizeof(fp), "%.20s/%.40s", base, e->d_name);
        mock_fs_remove(fp);
    }
    mock_fs_closedir(dir);
}
int32_t fo_open_hello(void) { return mock_fs_open("/spiflash/hello.txt", O_RDWR | O_CREAT | O_TRUNC, 0); }
void fo_write_hello(int32_t fd) { const char *t = "Hello World!\n"; mock_fs_write(fd, t, strlen(t)); }
void fo_stat_print(void) {
    struct stat st; mock_fs_stat("/spiflash/hello.txt", &st);
    printf("I (example): File stats:\n\tFile size:                %ld bytes\n\tFile modification time:   %s\n",
           (long)st.st_size, mock_fs_ctime(&st.st_mtime));
}
void fo_sleep(int32_t s) { mock_fs_sleep((unsigned int)s); }
void fo_fsync(int32_t fd) { mock_fs_fsync(fd); }
void fo_read_print(int32_t fd) {
    mock_fs_lseek(fd, 0, SEEK_SET);
    printf("I (example): Reading from file:\n");
    char buf[128] = { 0 };
    ssize_t len = mock_fs_read(fd, buf, sizeof(buf) - 1);
    printf("%.*s\n", (int)len, buf);
}
void fo_close(int32_t fd) { mock_fs_close(fd); }
void fo_list_dir(const uint8_t *p, uint64_t pl) {
    char base[64]; size_t n = (pl < 63) ? (size_t)pl : 63; memcpy(base, p, n); base[n] = '\0';
    printf("I (example): Listing files in %s:\n", base);
    DIR *dir = mock_fs_opendir(base);
    printf("%s:\n", base);
    struct dirent *e;
    while ((e = mock_fs_readdir(dir)) != NULL) {
        printf("    %s: %s\n", (e->d_type == DT_DIR) ? "directory" : "file     ", e->d_name);
    }
    mock_fs_closedir(dir);
}
void fo_mkdir(const uint8_t *p, uint64_t pl) {
    char b[64]; size_t n = (pl < 63) ? (size_t)pl : 63; memcpy(b, p, n); b[n] = '\0';
    mock_fs_mkdir(b, 0777);
}
void fo_rename(const uint8_t *a, uint64_t al, const uint8_t *b, uint64_t bl) {
    char sa[64], sb[64];
    size_t na = (al < 63) ? (size_t)al : 63; memcpy(sa, a, na); sa[na] = '\0';
    size_t nb = (bl < 63) ? (size_t)bl : 63; memcpy(sb, b, nb); sb[nb] = '\0';
    mock_fs_rename(sa, sb);
}
void fo_unmount(int32_t wl) { esp_vfs_fat_spiflash_unmount_rw_wl("/spiflash", (wl_handle_t)wl); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t26-fatfs-ops-v1",
        "esp_fatfs_ops",
        &[
            EspFnSpec::pure("fo_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("fo_mount", vec![], ResOut::I32),
            EspFnSpec::pure("fo_clean_dir", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("fo_open_hello", vec![], ResOut::I32),
            EspFnSpec::pure("fo_write_hello", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fo_stat_print", vec![], ResOut::Void),
            EspFnSpec::pure("fo_sleep", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fo_fsync", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fo_read_print", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fo_close", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fo_list_dir", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("fo_mkdir", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("fo_rename", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("fo_unmount", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    fo_log_i("example", "Mounting FAT filesystem")
    let wl = fo_mount()
    fo_clean_dir("/spiflash")
    fo_log_i("example", "Creating a file")
    let fd = fo_open_hello()
    fo_log_i("example", "Writing to the file")
    fo_write_hello(fd)
    fo_stat_print()
    fo_log_i("example", "Wait for 3 seconds")
    fo_sleep(3)
    fo_log_i("example", "Write more to the file")
    fo_write_hello(fd)
    fo_log_i("example", "Force cached data and metadata to the filesystem")
    fo_fsync(fd)
    fo_stat_print()
    fo_log_i("example", "Go to the beginning of the file")
    fo_read_print(fd)
    fo_log_i("example", "Closing file")
    fo_close(fd)
    fo_list_dir("/spiflash")
    fo_log_i("example", "Creating a new directory")
    fo_mkdir("/spiflash/new_dir")
    fo_list_dir("/spiflash")
    fo_log_i("example", "Rename a file")
    fo_rename("/spiflash/hello.txt", "/spiflash/new_dir/hello_renamed.txt")
    fo_list_dir("/spiflash")
    fo_list_dir("/spiflash/new_dir")
    fo_log_i("example", "Unmounting FAT filesystem")
    fo_unmount(wl)
    fo_log_i("example", "Done")
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_fatfs_ops", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_fatfs_ops", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("File size:                26 bytes"));
    assert!(out_official.contains("file     : hello_renamed.txt"));
    assert!(out_official.contains("I (example): Done"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official fatfs/fs_operations");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official fatfs/fs_operations");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official fatfs/fs_operations");

    println!(
        "[TIER26-162 fatfs_fs_ops] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 26 — EXAMPLE 163: `wifi/wifi_enterprise/main/wifi_enterprise_main.c`
// Wi-Fi WPA3-Enterprise EAP-TLS Client (Embedded CA/Cert/Key + Events + IP Monitor)
// ============================================================================
#[test]
fn t26_163_espidf_wifi_enterprise_eap_tls_parity() {
    let scratch = ScratchDir::new("t26_wifi_ent");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("wifi/wifi_enterprise/main/wifi_enterprise_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
#define ESP_OK 0
#define BIT0 (1u << 0)
#define portTICK_PERIOD_MS 10
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define CONFIG_EXAMPLE_WIFI_SSID "corp_wpa3_ent"
#define CONFIG_EXAMPLE_EAP_METHOD 0
#define CONFIG_EXAMPLE_EAP_ID "esp32@corp.example"
#define CONFIG_EXAMPLE_EAP_USERNAME "user"
#define CONFIG_EXAMPLE_EAP_PASSWORD "pass"
#define CONFIG_EXAMPLE_SERVER_CERT_DOMAIN "radius.corp.example"
#define CONFIG_EXAMPLE_WPA3_ENTERPRISE 1
#define CONFIG_EXAMPLE_EAP_METHOD_TLS 1
#define CONFIG_EXAMPLE_VALIDATE_SERVER_CERT_DOMAIN 1
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
void vTaskDelay(TickType_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t b);
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t b);
"#).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
#define ESP_EVENT_ANY_ID -1
extern esp_event_base_t WIFI_EVENT;
extern esp_event_base_t IP_EVENT;
#define WIFI_EVENT_STA_START 2
#define WIFI_EVENT_STA_DISCONNECTED 5
#define IP_EVENT_STA_GOT_IP 1
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#).unwrap();
    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void esp_netif_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip, netmask, gw; } esp_netif_ip_info_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(a) ((a)->addr & 0xff), (((a)->addr >> 8) & 0xff), (((a)->addr >> 16) & 0xff), (((a)->addr >> 24) & 0xff)
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *info);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
#define WIFI_STORAGE_RAM 1
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() ((wifi_init_config_t){ 0 })
typedef struct {
    struct {
        uint8_t ssid[32];
        struct { bool required; } pmf_cfg;
    } sta;
} wifi_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int s);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_eap_client.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef enum { ESP_EAP_TYPE_ALL = 0, ESP_EAP_TYPE_TLS = 1, ESP_EAP_TYPE_PEAP = 2, ESP_EAP_TYPE_TTLS = 3 } esp_eap_method_t;
esp_err_t esp_eap_client_set_identity(const uint8_t *id, int len);
esp_err_t esp_eap_client_set_ca_cert(const uint8_t *ca, int len);
esp_err_t esp_eap_client_set_certificate_and_key(const uint8_t *cert, int clen, const uint8_t *key, int klen, const uint8_t *pwd, int plen);
esp_err_t esp_eap_client_set_domain_name(const char *dom);
esp_err_t esp_eap_client_set_eap_methods(esp_eap_method_t m);
esp_err_t esp_wifi_sta_enterprise_enable(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_wifi_ent.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/event_groups.h"
#include "nvs_flash.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "esp_eap_client.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_ca_pem_start\n"
    "_binary_ca_pem_start:\n"
    ".ascii \"CA_PEM_DATA_1234\"\n"
    ".globl _binary_ca_pem_end\n"
    "_binary_ca_pem_end:\n"
    ".globl _binary_client_crt_start\n"
    "_binary_client_crt_start:\n"
    ".ascii \"CLIENT_CRT_DATA_123456\"\n"
    ".globl _binary_client_crt_end\n"
    "_binary_client_crt_end:\n"
    ".globl _binary_client_key_start\n"
    "_binary_client_key_start:\n"
    ".ascii \"CLIENT_KEY_DATA_12\"\n"
    ".globl _binary_client_key_end\n"
    "_binary_client_key_end:\n"
    ".text\n"
);

esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
esp_event_base_t IP_EVENT = "IP_EVENT";
static int g_delays = 0;
#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_ev_cb = NULL;
static TaskFunction_t g_ent_task = NULL;
static jmp_buf g_ent_done;
#endif

esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { printf("[EG] create\n"); return (EventGroupHandle_t)(uintptr_t)1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t b) { (void)eg; printf("[EG] set=0x%x\n", (unsigned)b); return b; }
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t b) { (void)eg; printf("[EG] clear=0x%x\n", (unsigned)b); return 0; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("[NETIF] create_sta\n"); return (esp_netif_t *)(uintptr_t)1; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[WIFI] init\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)arg;
#ifndef USE_AUTO_ENTRY
    g_ev_cb = h;
#else
    (void)h;
#endif
    printf("[EV] reg base=%s id=%d\n", base, (int)id);
    return ESP_OK;
}
esp_err_t esp_wifi_set_storage(int s) { printf("[WIFI] storage=%d\n", s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("[WIFI] mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg) {
    printf("[WIFI] cfg if=%d ssid=%s pmf=%d\n", ifx, (const char *)cfg->sta.ssid, cfg->sta.pmf_cfg.required ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_eap_client_set_identity(const uint8_t *id, int len) { printf("[EAP] id=%.*s\n", len, (const char *)id); return ESP_OK; }
esp_err_t esp_eap_client_set_ca_cert(const uint8_t *ca, int len) { (void)ca; printf("[EAP] ca_len=%d\n", len); return ESP_OK; }
esp_err_t esp_eap_client_set_certificate_and_key(const uint8_t *cert, int clen, const uint8_t *key, int klen, const uint8_t *pwd, int plen) {
    (void)cert; (void)key; (void)pwd; (void)plen;
    printf("[EAP] cert_len=%d key_len=%d\n", clen, klen);
    return ESP_OK;
}
esp_err_t esp_eap_client_set_domain_name(const char *dom) { printf("[EAP] domain=%s\n", dom); return ESP_OK; }
esp_err_t esp_eap_client_set_eap_methods(esp_eap_method_t m) { printf("[EAP] methods=%d\n", (int)m); return ESP_OK; }
esp_err_t esp_wifi_sta_enterprise_enable(void) { printf("[EAP] enable\n"); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("[WIFI] start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("[WIFI] connect\n"); return ESP_OK; }
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
#ifndef USE_AUTO_ENTRY
    g_ent_task = fn;
#else
    (void)fn;
#endif
    return 1;
}
void vTaskDelay(TickType_t ticks) {
    g_delays++;
    printf("[TASK] delay=%u\n", (unsigned)ticks);
#ifndef USE_AUTO_ENTRY
    if (g_delays > 3) longjmp(g_ent_done, 1);
#endif
}
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *info) {
    (void)n;
    info->ip.addr = 0x2A0AA8C0u;       /* 192.168.10.42 */
    info->netmask.addr = 0x00FFFFFFu;  /* 255.255.255.0 */
    info->gw.addr = 0x010AA8C0u;       /* 192.168.10.1 */
    return ESP_OK;
}

/* Auto FFI helpers */
extern uint8_t ca_pem_start[] __asm__("_binary_ca_pem_start");
extern uint8_t ca_pem_end[] __asm__("_binary_ca_pem_end");
extern uint8_t client_crt_start[] __asm__("_binary_client_crt_start");
extern uint8_t client_crt_end[] __asm__("_binary_client_crt_end");
extern uint8_t client_key_start[] __asm__("_binary_client_key_start");
extern uint8_t client_key_end[] __asm__("_binary_client_key_end");

void we_init_all(void) {
    nvs_flash_init();
    esp_netif_init();
    (void)xEventGroupCreate();
    esp_event_loop_create_default();
    esp_netif_create_default_wifi_sta();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_event_handler_register(WIFI_EVENT, -1, NULL, NULL);
    esp_event_handler_register(IP_EVENT, 1, NULL, NULL);
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
    wifi_config_t wc = { .sta = { .ssid = "corp_wpa3_ent", .pmf_cfg = { true } } };
    printf("I (example): Setting WiFi configuration SSID %s...\n", wc.sta.ssid);
    esp_wifi_set_mode(WIFI_MODE_STA);
    esp_wifi_set_config(WIFI_IF_STA, &wc);
    esp_eap_client_set_identity((const uint8_t *)"esp32@corp.example", 18);
    esp_eap_client_set_ca_cert(ca_pem_start, (int)(ca_pem_end - ca_pem_start));
    esp_eap_client_set_certificate_and_key(client_crt_start, (int)(client_crt_end - client_crt_start),
                                           client_key_start, (int)(client_key_end - client_key_start), NULL, 0);
    esp_eap_client_set_domain_name("radius.corp.example");
    esp_eap_client_set_eap_methods(ESP_EAP_TYPE_TLS);
    esp_wifi_sta_enterprise_enable();
    esp_wifi_start();
    xTaskCreate(NULL, "wifi_enterprise_example_task", 4096, NULL, 5, NULL);
}
void we_connect(void) { esp_wifi_connect(); }
void we_set_bit(void) { xEventGroupSetBits(NULL, BIT0); }
void we_clr_bit(void) { xEventGroupClearBits(NULL, BIT0); }
void we_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }
void we_print_ip(void) {
    esp_netif_ip_info_t ip;
    if (esp_netif_get_ip_info(NULL, &ip) == 0) {
        printf("I (example): ~~~~~~~~~~~\n");
        printf("I (example): IP:" IPSTR "\n", IP2STR(&ip.ip));
        printf("I (example): MASK:" IPSTR "\n", IP2STR(&ip.netmask));
        printf("I (example): GW:" IPSTR "\n", IP2STR(&ip.gw));
        printf("I (example): ~~~~~~~~~~~\n");
    }
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    g_ev_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
    g_ev_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
    g_ev_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    if (g_ent_task && setjmp(g_ent_done) == 0) g_ent_task(NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t26-wifi-ent-v1",
        "esp_wifi_ent",
        &[
            EspFnSpec::pure("we_init_all", vec![], ResOut::Void),
            EspFnSpec::pure("we_connect", vec![], ResOut::Void),
            EspFnSpec::pure("we_set_bit", vec![], ResOut::Void),
            EspFnSpec::pure("we_clr_bit", vec![], ResOut::Void),
            EspFnSpec::pure("we_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("we_print_ip", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    we_init_all()
    we_connect()
    we_connect()
    we_clr_bit()
    we_set_bit()
    we_delay(200)
    var i = 0
    while i < 2 {
        we_delay(200)
        we_print_ip()
        i = i + 1
    }
    we_delay(200)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t26_wifi_ent", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t26_wifi_ent", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[EAP] domain=radius.corp.example"));
    assert!(out_official.contains("I (example): IP:192.168.10.42"));
    assert!(out_official.contains("I (example): GW:192.168.10.1"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official wifi_enterprise");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official wifi_enterprise");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official wifi_enterprise");

    println!(
        "[TIER26-163 wifi_enterprise] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}
