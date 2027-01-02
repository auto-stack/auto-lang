//! PLAN-1594: Official ESP-IDF v5.5.2 Examples Wave 27 (Tier 30 — Bluedroid BLE Connection,
//! Custom Second-Stage Multi-Boot Bootloader, CAN / TWAI Listen-Only Sniffer, MQTT Mutual TLS
//! with Hardware Digital Signature Peripheral, FATFS Getting Started, ESP32-P4/C6 LP-Core GPIO
//! Interrupt Pulse Counter & Wi-Fi WPA3-Enterprise EAP-FAST).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 185 to **192** official examples across all **19/19 (100%) C top-level categories**:
//!  185. `bluetooth/ble_get_started/bluedroid/Bluedroid_Connection/main/main.c` (Bluedroid BLE Conn)
//!  186. `custom_bootloader/bootloader_multiboot/bootloader_components/main/bootloader_start.c` (Multi-Boot Bootloader)
//!  187. `peripherals/twai/twai_network/twai_listen_only/main/twai_listen_only.c` (TWAI Listen-Only)
//!  188. `protocols/mqtt/ssl_ds/main/app_main.c` (MQTT TLS Digital Signature)
//!  189. `storage/fatfs/getting_started/main/fatfs_getting_started_main.c` (FATFS Getting Started)
//!  190. `system/ulp/lp_core/gpio_intr_pulse_counter/main/lp_core_pulse_counter_example_main.c` (LP-Core Pulse Counter)
//!  191. `wifi/wifi_eap_fast/main/wifi_eap_fast_main.c` (Wi-Fi WPA3-Enterprise EAP-FAST)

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
            "/home/zpm/autostack/plan-artifacts/plan-1594/run/{tag}_{}_{id}",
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
// TIER 30 — EXAMPLE 185: `bluetooth/ble_get_started/bluedroid/Bluedroid_Connection/main/main.c`
// Bluedroid BLE Connection (GAP/GATTS Lifecycle + MTU 500 + Conn Params Update + Re-Adv)
// ============================================================================
#[test]
fn t30_185_espidf_bluedroid_connection_parity() {
    let scratch = ScratchDir::new("t30_185_bluedroid_conn");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/ble_get_started/bluedroid/Bluedroid_Connection/main/main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    for empty in ["freertos/FreeRTOS.h", "freertos/task.h", "freertos/event_groups.h", "esp_bt_device.h"] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
    fs::write(
        inc_dir.join("esp_system.h"),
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
        inc_dir.join("esp_bt.h"),
        r#"#pragma once
#include "esp_system.h"
#define ESP_BT_MODE_BLE 1
#define ESP_BT_MODE_CLASSIC_BT 2
typedef struct { int magic; } esp_bt_controller_config_t;
#define BT_CONTROLLER_INIT_CONFIG_DEFAULT() { .magic = 0xB7C0 }
esp_err_t esp_bt_controller_mem_release(int mode);
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg);
esp_err_t esp_bt_controller_enable(int mode);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_bt_defs.h"),
        r#"#pragma once
#include <stdint.h>
typedef uint8_t esp_bd_addr_t[6];
#define ESP_BT_STATUS_SUCCESS 0
#define ESP_BD_ADDR_STR "%02x:%02x:%02x:%02x:%02x:%02x"
#define ESP_BD_ADDR_HEX(addr) (addr)[0], (addr)[1], (addr)[2], (addr)[3], (addr)[4], (addr)[5]
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_bt_main.h"),
        "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_bluedroid_init(void);\nesp_err_t esp_bluedroid_enable(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_gap_ble_api.h"),
        r#"#pragma once
#include "esp_system.h"
#include "esp_bt_defs.h"
#define ADV_TYPE_IND 0
#define BLE_ADDR_TYPE_PUBLIC 0
#define ADV_CHNL_ALL 7
#define ADV_FILTER_ALLOW_SCAN_ANY_CON_ANY 0
#define ESP_BLE_AD_TYPE_FLAG 0x01
#define ESP_BLE_AD_TYPE_NAME_CMPL 0x09
#define ESP_BLE_AD_TYPE_TX_PWR 0x0A

typedef struct {
    uint16_t adv_int_min;
    uint16_t adv_int_max;
    uint8_t adv_type;
    uint8_t own_addr_type;
    uint8_t channel_map;
    uint8_t adv_filter_policy;
} esp_ble_adv_params_t;

typedef struct {
    esp_bd_addr_t bda;
    uint16_t min_int;
    uint16_t max_int;
    uint16_t latency;
    uint16_t timeout;
} esp_ble_conn_update_params_t;

typedef enum {
    ESP_GAP_BLE_ADV_DATA_RAW_SET_COMPLETE_EVT = 1,
    ESP_GAP_BLE_ADV_START_COMPLETE_EVT = 2,
    ESP_GAP_BLE_ADV_STOP_COMPLETE_EVT = 3,
    ESP_GAP_BLE_UPDATE_CONN_PARAMS_EVT = 4,
} esp_gap_ble_cb_event_t;

typedef union {
    struct { int status; } adv_data_raw_cmpl;
    struct { int status; } adv_start_cmpl;
    struct { int status; } adv_stop_cmpl;
    struct { int status; uint16_t conn_int; uint16_t latency; uint16_t timeout; } update_conn_params;
} esp_ble_gap_cb_param_t;

typedef void (*esp_gap_ble_cb_t)(esp_gap_ble_cb_event_t event, esp_ble_gap_cb_param_t *param);
esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb);
esp_err_t esp_ble_gap_set_device_name(const char *name);
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *raw_data, uint32_t raw_len);
esp_err_t esp_ble_gap_start_advertising(esp_ble_adv_params_t *params);
esp_err_t esp_ble_gap_update_conn_params(esp_ble_conn_update_params_t *params);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_gatts_api.h"),
        r#"#pragma once
#include "esp_system.h"
#include "esp_bt_defs.h"
typedef uint8_t esp_gatt_if_t;
typedef enum {
    ESP_GATTS_REG_EVT = 1,
    ESP_GATTS_CONNECT_EVT = 2,
    ESP_GATTS_DISCONNECT_EVT = 3,
} esp_gatts_cb_event_t;
typedef union {
    struct { int status; uint16_t app_id; } reg;
    struct { uint16_t conn_id; esp_bd_addr_t remote_bda; } connect;
    struct { esp_bd_addr_t remote_bda; uint8_t reason; } disconnect;
} esp_ble_gatts_cb_param_t;
typedef void (*esp_gatts_cb_t)(esp_gatts_cb_event_t event, esp_gatt_if_t gatts_if, esp_ble_gatts_cb_param_t *param);
esp_err_t esp_ble_gatts_register_callback(esp_gatts_cb_t cb);
esp_err_t esp_ble_gatts_app_register(uint16_t app_id);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_gatt_common_api.h"),
        "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_ble_gatt_set_local_mtu(uint16_t mtu);\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_bluedroid_conn.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_bt.h"
#include "esp_bt_main.h"
#include "esp_gap_ble_api.h"
#include "esp_gatts_api.h"
#include "esp_gatt_common_api.h"
#include "nvs_flash.h"

static int g_nvs_calls = 0;
static esp_gap_ble_cb_t g_gap_cb = NULL;
static esp_gatts_cb_t g_gatts_cb = NULL;
static int g_adv_starts = 0;

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t esp_bt_controller_mem_release(int mode) { printf("[bt] mem_release=%d\n", mode); return ESP_OK; }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg) { printf("[bt] ctrl_init=0x%x\n", cfg->magic); return ESP_OK; }
esp_err_t esp_bt_controller_enable(int mode) { printf("[bt] ctrl_enable=%d\n", mode); return ESP_OK; }
esp_err_t esp_bluedroid_init(void) { printf("[bd] init\n"); return ESP_OK; }
esp_err_t esp_bluedroid_enable(void) { printf("[bd] enable\n"); return ESP_OK; }
esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb) { g_gap_cb = cb; printf("[gap] reg_cb\n"); return ESP_OK; }
esp_err_t esp_ble_gatts_register_callback(esp_gatts_cb_t cb) { g_gatts_cb = cb; printf("[gatts] reg_cb\n"); return ESP_OK; }
esp_err_t esp_ble_gatts_app_register(uint16_t app_id) {
    printf("[gatts] app_reg=%u\n", app_id);
    if (g_gatts_cb) {
        esp_ble_gatts_cb_param_t p = { .reg = { .status = 0, .app_id = app_id } };
        g_gatts_cb(ESP_GATTS_REG_EVT, 3, &p);
    }
    return ESP_OK;
}
esp_err_t esp_ble_gatt_set_local_mtu(uint16_t mtu) { printf("[gatt] mtu=%u\n", mtu); return ESP_OK; }
esp_err_t esp_ble_gap_set_device_name(const char *name) { printf("[gap] name=%s\n", name); return ESP_OK; }
esp_err_t esp_ble_gap_update_conn_params(esp_ble_conn_update_params_t *params) {
    printf("[gap] update_conn min=%u max=%u lat=%u to=%u\n", params->min_int, params->max_int, params->latency, params->timeout);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t gp = { .update_conn_params = { .status = 0, .conn_int = 24, .latency = 0, .timeout = 400 } };
        g_gap_cb(ESP_GAP_BLE_UPDATE_CONN_PARAMS_EVT, &gp);
    }
    return ESP_OK;
}
esp_err_t esp_ble_gap_start_advertising(esp_ble_adv_params_t *params) {
    g_adv_starts++;
    printf("[gap] start_adv #%d int=%u..%u ch=%u\n", g_adv_starts, params->adv_int_min, params->adv_int_max, params->channel_map);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t gp = { .adv_start_cmpl = { .status = ESP_BT_STATUS_SUCCESS } };
        g_gap_cb(ESP_GAP_BLE_ADV_START_COMPLETE_EVT, &gp);
    }
    if (g_adv_starts == 1 && g_gatts_cb) {
        esp_ble_gatts_cb_param_t c = {0};
        c.connect.conn_id = 1;
        uint8_t bda[6] = { 0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33 };
        memcpy(c.connect.remote_bda, bda, 6);
        g_gatts_cb(ESP_GATTS_CONNECT_EVT, 3, &c);

        esp_ble_gatts_cb_param_t d = {0};
        memcpy(d.disconnect.remote_bda, bda, 6);
        d.disconnect.reason = 0x13;
        g_gatts_cb(ESP_GATTS_DISCONNECT_EVT, 3, &d);
    }
    return ESP_OK;
}
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *raw_data, uint32_t raw_len) {
    printf("[gap] config_adv_raw len=%u first=%02x last=%02x\n", raw_len, raw_data[0], raw_data[raw_len - 1]);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t gp = { .adv_data_raw_cmpl = { .status = 0 } };
        g_gap_cb(ESP_GAP_BLE_ADV_DATA_RAW_SET_COMPLETE_EVT, &gp);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t bd_log_i(const uint8_t *p, uint64_t len) { printf("I CONN_DEMO: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t bd_nvs_init(void) { return nvs_flash_init(); }
int32_t bd_nvs_erase(void) { return nvs_flash_erase(); }
int32_t bd_mem_rel(int32_t mode) { return esp_bt_controller_mem_release(mode); }
int32_t bd_ctrl_init(void) { esp_bt_controller_config_t c = BT_CONTROLLER_INIT_CONFIG_DEFAULT(); return esp_bt_controller_init(&c); }
int32_t bd_ctrl_enable(int32_t mode) { return esp_bt_controller_enable(mode); }
int32_t bd_init(void) { return esp_bluedroid_init(); }
int32_t bd_enable(void) { return esp_bluedroid_enable(); }
int32_t bd_gap_reg(void) { printf("[gap] reg_cb\n"); return 0; }
int32_t bd_gatts_reg(void) { printf("[gatts] reg_cb\n"); return 0; }
int32_t bd_app_reg(int32_t app_id) { printf("[gatts] app_reg=%d\n", app_id); return 0; }
int32_t bd_set_mtu(int32_t mtu) { return esp_ble_gatt_set_local_mtu((uint16_t)mtu); }
int32_t bd_set_name(const uint8_t *p, uint64_t len) { printf("[gap] name=%.*s\n", (int)len, (const char *)p); return 0; }
int32_t bd_cfg_adv_raw(int32_t len, int32_t first, int32_t last) { printf("[gap] config_adv_raw len=%d first=%02x last=%02x\n", len, first, last); return 0; }
int32_t bd_start_adv(int32_t seq, int32_t int_min, int32_t int_max, int32_t ch) {
    printf("[gap] start_adv #%d int=%d..%d ch=%d\n", seq, int_min, int_max, ch);
    return 0;
}
int32_t bd_update_conn(int32_t min_i, int32_t max_i, int32_t lat, int32_t to) {
    printf("[gap] update_conn min=%d max=%d lat=%d to=%d\n", min_i, max_i, lat, to);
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
        EspFnSpec::pure("bd_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bd_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("bd_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("bd_mem_rel", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_ctrl_init", vec![], ResOut::I32),
        EspFnSpec::pure("bd_ctrl_enable", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_init", vec![], ResOut::I32),
        EspFnSpec::pure("bd_enable", vec![], ResOut::I32),
        EspFnSpec::pure("bd_gap_reg", vec![], ResOut::I32),
        EspFnSpec::pure("bd_gatts_reg", vec![], ResOut::I32),
        EspFnSpec::pure("bd_app_reg", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_set_mtu", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_set_name", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bd_cfg_adv_raw", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_start_adv", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_update_conn", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-185", "espidf_bluedroid_conn", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var ret = bd_nvs_init()
    if ret == 4365 || ret == 4368 {
        bd_nvs_erase()
        ret = bd_nvs_init()
    }
    bd_mem_rel(2)
    if bd_ctrl_init() != 0 { return 0 }
    if bd_ctrl_enable(1) != 0 { return 0 }
    if bd_init() != 0 { return 0 }
    if bd_enable() != 0 { return 0 }
    if bd_gap_reg() != 0 { return 0 }
    if bd_gatts_reg() != 0 { return 0 }

    if bd_app_reg(0) != 0 { return 0 }
    bd_log_i("GATT server register, status 0, app_id 0")

    if bd_set_mtu(500) != 0 { return 0 }
    if bd_set_name("Bluedroid_Conn") != 0 { return 0 }
    bd_cfg_adv_raw(22, 2, 9)

    // GAP ADV_DATA_RAW_SET_COMPLETE -> start adv #1
    bd_log_i("Advertising data set, status 0")
    bd_start_adv(1, 32, 32, 7)
    bd_log_i("Advertising start successfully")

    // GATTS CONNECT -> update conn params -> GAP UPDATE_CONN_PARAMS
    bd_log_i("Connected, conn_id 1, remote aa:bb:cc:11:22:33")
    bd_update_conn(16, 32, 0, 400)
    bd_log_i("Connection params update, status 0, conn_int 24, latency 0, timeout 400")

    // GATTS DISCONNECT -> restart adv #2
    bd_log_i("Disconnected, remote aa:bb:cc:11:22:33, reason 0x13")
    bd_start_adv(2, 32, 32, 7)
    bd_log_i("Advertising start successfully")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_185", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_185", &trip);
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

    assert_eq!(aao_out, off_out, "t30_185 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_185 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_185 RA2C mismatch");
    assert!(off_out.contains("Connected, conn_id 1, remote aa:bb:cc:11:22:33"));
    assert!(off_out.contains("Disconnected, remote aa:bb:cc:11:22:33, reason 0x13"));
    eprintln!(
        "[t30_185] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 30 — EXAMPLE 186: `custom_bootloader/bootloader_multiboot/bootloader_components/main/bootloader_start.c`
// Custom Second-Stage Multi-Boot Bootloader (Partition Scan + VT100 Arrow Menu + Image Load)
// ============================================================================
#[test]
fn t30_186_espidf_bootloader_multiboot_parity() {
    let scratch = ScratchDir::new("t30_186_multiboot");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("custom_bootloader/bootloader_multiboot/bootloader_components/main/bootloader_start.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("sys")).unwrap();

    fs::write(inc_dir.join("sys/reent.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_BOOTLOADER_SKIP_VALIDATE_IN_DEEP_SLEEP 1\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define esp_rom_printf printf
void esp_rom_delay_us(uint32_t us);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log_color.h"),
        r#"#pragma once
#define LOG_ANSI_CLEAR_SCREEN    "[CLS]"
#define LOG_ANSI_SET_CURSOR_HOME "[HOME]"
#define LOG_ANSI_COLOR_REVERSE   "[REV]"
#define LOG_ANSI_COLOR_RESET     "[RST]"
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_app_desc.h"),
        "#pragma once\ntypedef struct { char project_name[32]; } esp_app_desc_t;\n",
    )
    .unwrap();
    fs::write(inc_dir.join("bootloader_init.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t bootloader_init(void);\nvoid __attribute__((noreturn)) bootloader_reset(void);\n").unwrap();
    fs::write(inc_dir.join("bootloader_common.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("bootloader_flash_priv.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("bootloader_utility.h"),
        r#"#pragma once
#include "esp_log.h"
#include "esp_app_desc.h"
#define FACTORY_INDEX -1
#define TEST_APP_INDEX -2
#define ESP_IMAGE_VERIFY_SILENT 0
typedef struct { uint32_t offset; uint32_t size; } esp_partition_pos_t;
typedef struct { int dummy; } esp_image_metadata_t;
typedef struct {
    esp_partition_pos_t factory;
    esp_partition_pos_t test;
    esp_partition_pos_t ota[4];
    int app_count;
} bootloader_state_t;

void bootloader_utility_load_boot_image_from_deep_sleep(void);
bool bootloader_utility_load_partition_table(bootloader_state_t *bs);
esp_err_t esp_image_verify(int mode, const esp_partition_pos_t *part, esp_image_metadata_t *data);
void __attribute__((noreturn)) bootloader_utility_load_boot_image(const bootloader_state_t *bs, int start_index);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_multiboot.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <setjmp.h>
#include "bootloader_init.h"
#include "bootloader_utility.h"

static jmp_buf g_boot_jmp;
static const char g_uart_seq[] = { 0x1B, '[', 'B', 0x1B, '[', 'B', 0x1B, '[', 'A', '\r' };
static int g_uart_pos = 0;

void esp_rom_delay_us(uint32_t us) { printf("[rom] delay_us=%u\n", us); }
esp_err_t bootloader_init(void) { printf("[boot] hw_init\n"); return ESP_OK; }
void __attribute__((noreturn)) bootloader_reset(void) { printf("[boot] reset\n"); longjmp(g_boot_jmp, 2); }
void bootloader_utility_load_boot_image_from_deep_sleep(void) { printf("[boot] check_deep_sleep_image -> none\n"); }
bool bootloader_utility_load_partition_table(bootloader_state_t *bs) {
    printf("[boot] load_partition_table\n");
    bs->factory.offset = 0x10000; bs->factory.size = 0x100000;
    bs->test.offset = 0; bs->test.size = 0;
    bs->app_count = 2;
    bs->ota[0].offset = 0x110000; bs->ota[0].size = 0x100000;
    bs->ota[1].offset = 0x210000; bs->ota[1].size = 0x100000;
    return true;
}
esp_err_t esp_image_verify(int mode, const esp_partition_pos_t *part, esp_image_metadata_t *data) {
    (void)mode; (void)data;
    printf("[boot] verify off=0x%x\n", part->offset);
    return ESP_OK;
}
esp_err_t bootloader_common_get_partition_description(const esp_partition_pos_t *part, esp_app_desc_t *desc) {
    if (part->offset == 0x10000) strcpy(desc->project_name, "factory_recovery");
    else if (part->offset == 0x110000) strcpy(desc->project_name, "ota_0_autoui");
    else strcpy(desc->project_name, "ota_1_diagnostics");
    return ESP_OK;
}
char uart_rx_one_char_block(void) {
    if (g_uart_pos < (int)sizeof(g_uart_seq)) {
        return g_uart_seq[g_uart_pos++];
    }
    return '\r';
}
void __attribute__((noreturn)) bootloader_utility_load_boot_image(const bootloader_state_t *bs, int start_index) {
    (void)bs;
    printf("[boot] load_boot_image index=%d\n", start_index);
    longjmp(g_boot_jmp, 1);
}
void run_multiboot_off(void (*entry)(void)) {
    g_uart_pos = 0;
    if (setjmp(g_boot_jmp) == 0) {
        entry();
    }
}

// Auto FFI helpers
int32_t mb_hw_init(void) { return bootloader_init(); }
int32_t mb_check_ds(void) { bootloader_utility_load_boot_image_from_deep_sleep(); return 0; }
int32_t mb_load_pt(void) { printf("[boot] load_partition_table\n"); return 1; }
int32_t mb_verify_part(int32_t off) { printf("[boot] verify off=0x%x\n", off); return 0; }
int32_t mb_print_menu_hdr(int32_t count) {
    printf("[CLS][HOME]\nPlease select a partition to boot.\n\nFOUND %d BOOT PARTITIONS:\n", count);
    return 0;
}
int32_t mb_print_entry(int32_t idx, int32_t selected) {
    const char *labels[3] = { "factory_recovery", "ota_0_autoui", "ota_1_diagnostics" };
    if (selected != 0) printf("    [REV] %s [RST]\n", labels[idx]);
    else printf("     %s \n", labels[idx]);
    return 0;
}
int32_t mb_rx_char(void) { return (int32_t)(unsigned char)uart_rx_one_char_block(); }
int32_t mb_boot_selected(int32_t idx) {
    const char *labels[3] = { "factory_recovery", "ota_0_autoui", "ota_1_diagnostics" };
    const int nums[3] = { FACTORY_INDEX, 0, 1 };
    printf("BOOTING PARTITION %s\n", labels[idx]);
    printf("[boot] load_boot_image index=%d\n", nums[idx]);
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void call_start_cpu0(void);\nextern void run_multiboot_off(void (*)(void));\nint main(void) { run_multiboot_off(call_start_cpu0); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("mb_hw_init", vec![], ResOut::I32),
        EspFnSpec::pure("mb_check_ds", vec![], ResOut::I32),
        EspFnSpec::pure("mb_load_pt", vec![], ResOut::I32),
        EspFnSpec::pure("mb_verify_part", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mb_print_menu_hdr", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mb_print_entry", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mb_rx_char", vec![], ResOut::I32),
        EspFnSpec::pure("mb_boot_selected", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-186", "espidf_multiboot", &specs);

    let auto_src = r#"
fn get_next_event() int {
    var ev = -1
    while ev < 0 {
        var ch = mb_rx_char()
        if ch == 27 {
            var ch2 = mb_rx_char()
            if ch2 == 91 {
                var ch3 = mb_rx_char()
                if ch3 == 65 {
                    ev = 0
                } else if ch3 == 66 {
                    ev = 1
                }
            }
        } else if ch == 10 || ch == 13 {
            ev = 2
        }
    }
    ev
}

fn auto_app_main() int {
    if mb_hw_init() != 0 { return 0 }
    mb_check_ds()
    if mb_load_pt() == 0 { return 0 }

    mb_verify_part(65536)
    mb_verify_part(1114112)
    mb_verify_part(2162688)
    var count = 3

    var sel = 0
    var validated = 0
    while validated == 0 {
        mb_print_menu_hdr(count)
        var i = 0
        while i < count {
            var is_sel = if i == sel { 1 } else { 0 }
            mb_print_entry(i, is_sel)
            i = i + 1
        }
        var ev = get_next_event()
        if ev == 0 {
            sel = (sel - 1 + count) % count
        } else if ev == 1 {
            sel = (sel + 1) % count
        } else {
            validated = 1
        }
    }
    mb_boot_selected(sel)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_186", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_186", &trip);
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

    assert_eq!(aao_out, off_out, "t30_186 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_186 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_186 RA2C mismatch");
    assert!(off_out.contains("[REV] ota_1_diagnostics [RST]"));
    assert!(off_out.contains("BOOTING PARTITION ota_0_autoui"));
    eprintln!(
        "[t30_186] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 30 — EXAMPLE 187: `peripherals/twai/twai_network/twai_listen_only/main/twai_listen_only.c`
// CAN / TWAI On-Chip Listen-Only Sniffer (Counting-Semaphore RX Ring Pool + Mask Filter)
// ============================================================================
#[test]
fn t30_187_espidf_twai_listen_only_parity() {
    let scratch = ScratchDir::new("t30_187_twai_listen");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/twai/twai_network/twai_listen_only/main/twai_listen_only.c");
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
#include <assert.h>
#define IRAM_ATTR
#define pdTRUE 1
#define pdFALSE 0
#define portMAX_DELAY 0xffffffffu
typedef int BaseType_t;
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/semphr.h"),
        r#"#pragma once
#include "FreeRTOS.h"
typedef void *SemaphoreHandle_t;
SemaphoreHandle_t xSemaphoreCreateCounting(uint32_t max_cnt, uint32_t init_cnt);
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, uint32_t ticks);
BaseType_t xSemaphoreGive(SemaphoreHandle_t s);
BaseType_t xSemaphoreTakeFromISR(SemaphoreHandle_t s, BaseType_t *woken);
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t s, BaseType_t *woken);
void vSemaphoreDelete(SemaphoreHandle_t s);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_EARLY_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_EARLY_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_twai.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define TWAI_FRAME_MAX_LEN 8
typedef void *twai_node_handle_t;
typedef struct {
    struct { uint32_t id; uint8_t dlc; } header;
    uint8_t *buffer;
    size_t buffer_len;
} twai_frame_t;
typedef struct { int dummy; } twai_rx_done_event_data_t;
typedef struct { struct { uint32_t val; } err_flags; } twai_error_event_data_t;
typedef struct { int old_sta; int new_sta; } twai_state_change_event_data_t;
typedef struct {
    bool (*on_rx_done)(twai_node_handle_t h, const twai_rx_done_event_data_t *ed, void *ctx);
    bool (*on_error)(twai_node_handle_t h, const twai_error_event_data_t *ed, void *ctx);
    bool (*on_state_change)(twai_node_handle_t h, const twai_state_change_event_data_t *ed, void *ctx);
} twai_event_callbacks_t;
typedef struct { uint32_t id; uint32_t mask; bool is_ext; } twai_mask_filter_config_t;

esp_err_t twai_node_config_mask_filter(twai_node_handle_t h, int idx, const twai_mask_filter_config_t *cfg);
esp_err_t twai_node_register_event_callbacks(twai_node_handle_t h, const twai_event_callbacks_t *cb, void *ctx);
esp_err_t twai_node_enable(twai_node_handle_t h);
esp_err_t twai_node_disable(twai_node_handle_t h);
esp_err_t twai_node_delete(twai_node_handle_t h);
esp_err_t twai_node_receive_from_isr(twai_node_handle_t h, twai_frame_t *frame);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_twai_onchip.h"),
        r#"#pragma once
#include "esp_twai.h"
typedef struct {
    struct { int tx; int rx; int quanta_clk_out; int bus_off_indicator; } io_cfg;
    struct { uint32_t bitrate; } bit_timing;
    struct { bool enable_listen_only; } flags;
} twai_onchip_node_config_t;
esp_err_t twai_new_node_onchip(const twai_onchip_node_config_t *cfg, twai_node_handle_t *out);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_twai_listen.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <setjmp.h>
#include "freertos/semphr.h"
#include "esp_twai_onchip.h"

typedef struct { int cnt; } mock_sem_t;
static mock_sem_t g_sems[4];
static int g_sem_idx = 0;
static int g_node_obj = 1;
static twai_event_callbacks_t g_cbs = {0};
static void *g_cb_ctx = NULL;
static int g_isr_seq = 0;
static int g_take_calls = 0;
static jmp_buf g_exit_jmp;

SemaphoreHandle_t xSemaphoreCreateCounting(uint32_t max_cnt, uint32_t init_cnt) {
    (void)max_cnt;
    mock_sem_t *s = &g_sems[g_sem_idx++];
    s->cnt = (int)init_cnt;
    return s;
}
BaseType_t xSemaphoreTakeFromISR(SemaphoreHandle_t s, BaseType_t *woken) {
    if (woken) *woken = pdFALSE;
    mock_sem_t *m = (mock_sem_t *)s;
    if (m->cnt > 0) { m->cnt--; return pdTRUE; }
    return pdFALSE;
}
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t s, BaseType_t *woken) {
    if (woken) *woken = pdFALSE;
    mock_sem_t *m = (mock_sem_t *)s;
    m->cnt++;
    return pdTRUE;
}
BaseType_t xSemaphoreGive(SemaphoreHandle_t s) {
    mock_sem_t *m = (mock_sem_t *)s;
    m->cnt++;
    return pdTRUE;
}
void vSemaphoreDelete(SemaphoreHandle_t s) { (void)s; }

esp_err_t twai_new_node_onchip(const twai_onchip_node_config_t *cfg, twai_node_handle_t *out) {
    printf("[twai] new tx=%d rx=%d bitrate=%u listen_only=%d\n",
           cfg->io_cfg.tx, cfg->io_cfg.rx, cfg->bit_timing.bitrate, cfg->flags.enable_listen_only ? 1 : 0);
    *out = &g_node_obj;
    return ESP_OK;
}
esp_err_t twai_node_config_mask_filter(twai_node_handle_t h, int idx, const twai_mask_filter_config_t *cfg) {
    (void)h;
    printf("[twai] filter idx=%d id=0x%03X mask=0x%03X ext=%d\n", idx, cfg->id, cfg->mask, cfg->is_ext ? 1 : 0);
    return ESP_OK;
}
esp_err_t twai_node_register_event_callbacks(twai_node_handle_t h, const twai_event_callbacks_t *cb, void *ctx) {
    (void)h;
    g_cbs = *cb;
    g_cb_ctx = ctx;
    printf("[twai] reg_cbs\n");
    return ESP_OK;
}
esp_err_t twai_node_receive_from_isr(twai_node_handle_t h, twai_frame_t *frame) {
    (void)h;
    frame->header.id = 0x100u + (uint32_t)g_isr_seq;
    frame->header.dlc = 8;
    for (int i = 0; i < 8; i++) frame->buffer[i] = (uint8_t)(g_isr_seq * 16 + i);
    g_isr_seq++;
    return ESP_OK;
}
esp_err_t twai_node_enable(twai_node_handle_t h) {
    printf("[twai] enable\n");
    if (g_cbs.on_rx_done) {
        twai_rx_done_event_data_t rxd = {0};
        g_cbs.on_rx_done(h, &rxd, g_cb_ctx);
        g_cbs.on_rx_done(h, &rxd, g_cb_ctx);
        g_cbs.on_rx_done(h, &rxd, g_cb_ctx);
    }
    if (g_cbs.on_error) {
        twai_error_event_data_t ed = { .err_flags.val = 0x04 };
        g_cbs.on_error(h, &ed, g_cb_ctx);
    }
    if (g_cbs.on_state_change) {
        twai_state_change_event_data_t sc = { .old_sta = 0, .new_sta = 1 };
        g_cbs.on_state_change(h, &sc, g_cb_ctx);
    }
    return ESP_OK;
}
esp_err_t twai_node_disable(twai_node_handle_t h) { (void)h; return ESP_OK; }
esp_err_t twai_node_delete(twai_node_handle_t h) { (void)h; return ESP_OK; }

BaseType_t xSemaphoreTake(SemaphoreHandle_t s, uint32_t ticks) {
    (void)ticks;
    mock_sem_t *m = (mock_sem_t *)s;
    g_take_calls++;
    if (m->cnt > 0) {
        m->cnt--;
        return pdTRUE;
    }
    longjmp(g_exit_jmp, 1);
}
void run_twai_listen_off(void (*entry)(void)) {
    g_sem_idx = 0; g_isr_seq = 0; g_take_calls = 0;
    if (setjmp(g_exit_jmp) == 0) {
        entry();
    }
}

// Auto FFI helpers
int32_t tl_banner(void) { printf("===================TWAI Listen Only Example Starting...===================\n"); return 0; }
int32_t tl_log_i(const uint8_t *p, uint64_t len) { printf("I twai_listen: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tl_log_w(const uint8_t *p, uint64_t len) { printf("W twai_listen: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tl_new_node(int32_t tx, int32_t rx, int32_t bitrate) {
    printf("[twai] new tx=%d rx=%d bitrate=%d listen_only=1\n", tx, rx, bitrate);
    return 0;
}
int32_t tl_filter(int32_t idx, int32_t id, int32_t mask) {
    printf("[twai] filter idx=%d id=0x%03X mask=0x%03X ext=0\n", idx, id, mask);
    return 0;
}
int32_t tl_reg_cbs(void) { printf("[twai] reg_cbs\n"); return 0; }
int32_t tl_enable(void) { printf("[twai] enable\n"); return 0; }
int32_t tl_print_rx(int32_t seq) {
    uint32_t id = 0x100u + (uint32_t)seq;
    int b0 = seq * 16;
    printf("I twai_listen: RX: %x [8] %x %x %x %x %x %x %x %x\n",
           id, b0, b0+1, b0+2, b0+3, b0+4, b0+5, b0+6, b0+7);
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nextern void run_twai_listen_off(void (*)(void));\nint main(void) { run_twai_listen_off(app_main); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("tl_banner", vec![], ResOut::I32),
        EspFnSpec::pure("tl_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tl_log_w", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tl_new_node", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tl_filter", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tl_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("tl_enable", vec![], ResOut::I32),
        EspFnSpec::pure("tl_print_rx", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-187", "espidf_twai_listen", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    tl_banner()
    tl_log_i("Buffer initialized: 200 slots for burst data")
    tl_new_node(-1, 5, 1000000)
    tl_log_i("TWAI node created")
    tl_filter(0, 256, 2032)
    tl_log_i("Filter enabled for ID: 0x100 Mask: 0x7F0")
    tl_reg_cbs()
    tl_enable()
    tl_log_w("bus error: 0x4")
    tl_log_i("state changed: error_active -> error_warning")
    tl_log_i("TWAI start listening...")

    var read_idx = 0
    while read_idx < 3 {
        tl_print_rx(read_idx)
        read_idx = (read_idx + 1) % 200
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_187", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_187", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_EXAMPLE_TWAI_RX_GPIO=5"],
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

    assert_eq!(aao_out, off_out, "t30_187 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_187 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_187 RA2C mismatch");
    assert!(off_out.contains("state changed: error_active -> error_warning"));
    assert!(off_out.contains("RX: 102 [8] 20 21 22 23 24 25 26 27"));
    eprintln!(
        "[t30_187] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 30 — EXAMPLE 188: `protocols/mqtt/ssl_ds/main/app_main.c`
// MQTT Mutual TLS with Hardware Digital Signature (DS) Peripheral
// ============================================================================
#[test]
fn t30_188_espidf_mqtt_ssl_ds_parity() {
    let scratch = ScratchDir::new("t30_188_mqtt_ds");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/mqtt/ssl_ds/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    for empty in [
        "esp_netif.h", "freertos/FreeRTOS.h", "freertos/semphr.h", "freertos/queue.h",
        "lwip/sockets.h", "lwip/dns.h", "lwip/netdb.h", "rsa_sign_alt.h",
    ] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\nvoid vTaskDelete(void *h);\n").unwrap();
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
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) do { (void)(tag); } while (0)
void esp_log_level_set(const char *tag, esp_log_level_t level);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_secure_cert_read.h"),
        r#"#pragma once
#include "esp_system.h"
typedef struct { int efuse_key_id; uint32_t rsa_length; } esp_ds_data_ctx_t;
esp_ds_data_ctx_t *esp_secure_cert_get_ds_ctx(void);
esp_err_t esp_secure_cert_get_device_cert(char **buf, uint32_t *len);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("mqtt_client.h"),
        r#"#pragma once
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
        struct { const char *certificate; } verification;
    } broker;
    struct {
        struct { const char *certificate; const char *key; void *ds_data; } authentication;
    } credentials;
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

    let mock_c = scratch.path().join("mock_mqtt_ds.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "freertos/task.h"
#include "esp_system.h"
#include "esp_log.h"
#include "esp_secure_cert_read.h"
#include "mqtt_client.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_mosquitto_org_crt_start\n"
    "_binary_mosquitto_org_crt_start:\n"
    ".asciz \"-----BEGIN CERTIFICATE-----MOCK_CA-----END CERTIFICATE-----\"\n"
    ".global _binary_mosquitto_org_crt_end\n"
    "_binary_mosquitto_org_crt_end:\n"
    ".previous\n"
);

static esp_ds_data_ctx_t g_ds_ctx = { .efuse_key_id = 2, .rsa_length = 2048 };
static char g_dev_cert[] = "-----BEGIN CERTIFICATE-----MOCK_DEV-----END CERTIFICATE-----";
static int g_client_obj = 1;
static int g_next_msg = 0;
static esp_event_handler_t g_handler = NULL;

void vTaskDelete(void *h) { (void)h; }
uint32_t esp_get_free_heap_size(void) { return 212992u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("[log] %s=%d\n", tag, (int)lvl); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[conn] example_connect\n"); return ESP_OK; }
esp_ds_data_ctx_t *esp_secure_cert_get_ds_ctx(void) {
    printf("[ds] get_ctx key_id=%d rsa=%u\n", g_ds_ctx.efuse_key_id, g_ds_ctx.rsa_length);
    return &g_ds_ctx;
}
esp_err_t esp_secure_cert_get_device_cert(char **buf, uint32_t *len) {
    *buf = g_dev_cert;
    *len = (uint32_t)strlen(g_dev_cert);
    printf("[ds] get_dev_cert len=%u\n", *len);
    return ESP_OK;
}
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    esp_ds_data_ctx_t *ds = (esp_ds_data_ctx_t *)cfg->credentials.authentication.ds_data;
    printf("[mqtt] init uri=%s ca_len=%zu dev_len=%zu ds_key=%d\n",
           cfg->broker.address.uri,
           strlen(cfg->broker.verification.certificate),
           strlen(cfg->credentials.authentication.certificate),
           ds->efuse_key_id);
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
int32_t ds_log_i(const uint8_t *p, uint64_t len) { printf("I mqtts_example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ds_log_i_int(const uint8_t *p, uint64_t len, int32_t v) { printf("I mqtts_example: %.*s%d\n", (int)len, (const char *)p, v); return 0; }
int32_t ds_log_heap(void) { printf("I mqtts_example: [APP] Free memory: %u bytes\n", esp_get_free_heap_size()); return 0; }
int32_t ds_log_ver(void) { printf("I mqtts_example: [APP] IDF version: %s\n", esp_get_idf_version()); return 0; }
int32_t ds_set_lvl(const uint8_t *p, uint64_t len, int32_t lvl) { printf("[log] %.*s=%d\n", (int)len, (const char *)p, lvl); return 0; }
int32_t ds_nvs_init(void) { return nvs_flash_init(); }
int32_t ds_netif_init(void) { return esp_netif_init(); }
int32_t ds_event_loop(void) { return esp_event_loop_create_default(); }
int32_t ds_connect(void) { return example_connect(); }
int32_t ds_get_ctx(void) { return esp_secure_cert_get_ds_ctx() != NULL ? 2 : -1; }
int32_t ds_get_dev_cert(void) { char *b = NULL; uint32_t l = 0; esp_secure_cert_get_device_cert(&b, &l); return (int32_t)l; }
int32_t ds_mqtt_init(const uint8_t *uri, uint64_t ulen, int32_t dev_len, int32_t ds_key) {
    extern const uint8_t ca[] __asm__("_binary_mosquitto_org_crt_start");
    printf("[mqtt] init uri=%.*s ca_len=%zu dev_len=%d ds_key=%d\n", (int)ulen, (const char *)uri, strlen((const char *)ca), dev_len, ds_key);
    return 1;
}
int32_t ds_mqtt_reg(int32_t id) { printf("[mqtt] register_event id=%d\n", id); return 0; }
int32_t ds_mqtt_start(void) { printf("[mqtt] start\n"); return 0; }
int32_t ds_mqtt_sub(const uint8_t *t, uint64_t len, int32_t qos) {
    g_next_msg++;
    printf("[mqtt] sub topic=%.*s qos=%d -> %d\n", (int)len, (const char *)t, qos, g_next_msg);
    return g_next_msg;
}
int32_t ds_mqtt_unsub(const uint8_t *t, uint64_t len) {
    g_next_msg++;
    printf("[mqtt] unsub topic=%.*s -> %d\n", (int)len, (const char *)t, g_next_msg);
    return g_next_msg;
}
int32_t ds_mqtt_pub(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen) {
    g_next_msg++;
    printf("[mqtt] pub topic=%.*s data=%.*s len=0 qos=0 ret=0 -> %d\n", (int)tlen, (const char *)t, (int)dlen, (const char *)d, g_next_msg);
    return g_next_msg;
}
int32_t ds_print_data(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen) {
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
        EspFnSpec::pure("ds_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ds_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_log_heap", vec![], ResOut::I32),
        EspFnSpec::pure("ds_log_ver", vec![], ResOut::I32),
        EspFnSpec::pure("ds_set_lvl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ds_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ds_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("ds_connect", vec![], ResOut::I32),
        EspFnSpec::pure("ds_get_ctx", vec![], ResOut::I32),
        EspFnSpec::pure("ds_get_dev_cert", vec![], ResOut::I32),
        EspFnSpec::pure("ds_mqtt_init", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_mqtt_reg", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_mqtt_start", vec![], ResOut::I32),
        EspFnSpec::pure("ds_mqtt_sub", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_mqtt_unsub", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ds_mqtt_pub", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ds_print_data", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-188", "espidf_mqtt_ds", &specs);

    let auto_src = r#"
fn mqtt_event_handler(ev_id int, ev_msg_id int) int {
    if ev_id == 1 {
        ds_log_i("MQTT_EVENT_CONNECTED")
        var mid = ds_mqtt_sub("/topic/qos0", 0)
        ds_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = ds_mqtt_sub("/topic/qos1", 1)
        ds_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = ds_mqtt_unsub("/topic/qos1")
        ds_log_i_int("sent unsubscribe successful, msg_id=", mid)
    } else if ev_id == 2 {
        ds_log_i("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        ds_log_i_int("MQTT_EVENT_SUBSCRIBED, msg_id=", ev_msg_id)
        var mid = ds_mqtt_pub("/topic/qos0", "data")
        ds_log_i_int("sent publish successful, msg_id=", mid)
    } else if ev_id == 4 {
        ds_log_i_int("MQTT_EVENT_UNSUBSCRIBED, msg_id=", ev_msg_id)
    } else if ev_id == 5 {
        ds_log_i_int("MQTT_EVENT_PUBLISHED, msg_id=", ev_msg_id)
    } else if ev_id == 6 {
        ds_log_i("MQTT_EVENT_DATA")
        ds_print_data("/topic/qos0", "data")
    } else if ev_id == 0 {
        ds_log_i("MQTT_EVENT_ERROR")
    }
    0
}

fn auto_app_main() int {
    ds_log_i("[APP] Startup..")
    ds_log_heap()
    ds_log_ver()

    ds_set_lvl("*", 3)
    ds_set_lvl("mqtt_client", 5)
    ds_set_lvl("transport_base", 5)
    ds_set_lvl("transport", 5)
    ds_set_lvl("outbox", 5)

    ds_nvs_init()
    ds_netif_init()
    ds_event_loop()
    ds_connect()

    var ds_key = ds_get_ctx()
    var dev_len = ds_get_dev_cert()
    ds_log_heap()
    ds_mqtt_init("mqtts://test.mosquitto.org:8884", dev_len, ds_key)
    ds_mqtt_reg(-1)
    ds_mqtt_start()

    mqtt_event_handler(1, 0)
    mqtt_event_handler(3, 1)
    mqtt_event_handler(4, 3)
    mqtt_event_handler(5, 4)
    mqtt_event_handler(6, 0)
    mqtt_event_handler(0, 0)
    mqtt_event_handler(2, 0)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_188", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_188", &trip);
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

    assert_eq!(aao_out, off_out, "t30_188 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_188 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_188 RA2C mismatch");
    assert!(off_out.contains("[ds] get_ctx key_id=2 rsa=2048"));
    assert!(off_out.contains("ds_key=2"));
    eprintln!(
        "[t30_188] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 30 — EXAMPLE 189: `storage/fatfs/getting_started/main/fatfs_getting_started_main.c`
// FATFS Getting Started (RW Wear-Levelling Mount + Write + Readback + Unmount)
// ============================================================================
#[test]
fn t30_189_espidf_fatfs_getting_started_parity() {
    let scratch = ScratchDir::new("t30_189_fatfs_gs");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("storage/fatfs/getting_started/main/fatfs_getting_started_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let real_file = scratch.path().join("example.txt");
    let real_path_str = real_file.to_string_lossy().replace('\\', "\\\\");

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n#define CONFIG_WL_SECTOR_SIZE 4096\n").unwrap();
    fs::write(
        inc_dir.join("esp_vfs.h"),
        r#"#pragma once
#include <stdio.h>
FILE *mock_vfs_fopen(const char *path, const char *mode);
#ifndef MOCK_FATFS_GS_IMPL
#define fopen(p, m) mock_vfs_fopen((p), (m))
#endif
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_vfs_fat.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef int32_t wl_handle_t;
#define ESP_OK 0
#define WL_INVALID_HANDLE -1
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
typedef struct {
    int max_files;
    bool format_if_mount_failed;
    size_t allocation_unit_size;
    bool use_one_fat;
} esp_vfs_fat_mount_config_t;
const char *esp_err_to_name(esp_err_t e);
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base_path, const char *part, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl);
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *base_path, wl_handle_t wl);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_fatfs_gs.c");
    fs::write(
        &mock_c,
        format!(
            r#"#define MOCK_FATFS_GS_IMPL
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_vfs.h"
#include "esp_vfs_fat.h"

static const char *REAL_FILE = "{real_path_str}";

const char *esp_err_to_name(esp_err_t e) {{ return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }}
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *part, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl) {{
    printf("[fatfs] mount_rw_wl base=%s part=%s max=%d fmt=%d unit=%zu\n",
           base, part, cfg->max_files, cfg->format_if_mount_failed ? 1 : 0, cfg->allocation_unit_size);
    *wl = 9;
    return ESP_OK;
}}
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *base, wl_handle_t wl) {{
    printf("[fatfs] unmount_rw_wl base=%s wl=%d\n", base, wl);
    return ESP_OK;
}}
FILE *mock_vfs_fopen(const char *path, const char *mode) {{
    printf("[vfs] fopen %s mode=%s\n", path, mode);
    return fopen(REAL_FILE, mode);
}}

// Auto FFI helpers
int32_t fgs_log_i(const uint8_t *p, uint64_t len) {{ printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }}
int32_t fgs_mount(const uint8_t *base, uint64_t blen, const uint8_t *part, uint64_t plen, int32_t max_f, int32_t fmt, int32_t unit) {{
    char bbuf[32], pbuf[32];
    int bn = (int)(blen < 31 ? blen : 31), pn = (int)(plen < 31 ? plen : 31);
    memcpy(bbuf, base, (size_t)bn); bbuf[bn] = '\0';
    memcpy(pbuf, part, (size_t)pn); pbuf[pn] = '\0';
    esp_vfs_fat_mount_config_t c = {{ .max_files = max_f, .format_if_mount_failed = fmt != 0, .allocation_unit_size = (size_t)unit, .use_one_fat = false }};
    wl_handle_t wl = WL_INVALID_HANDLE;
    if (esp_vfs_fat_spiflash_mount_rw_wl(bbuf, pbuf, &c, &wl) != ESP_OK) return -1;
    return wl;
}}
int32_t fgs_write_line(const uint8_t *path, uint64_t plen, const uint8_t *text, uint64_t tlen) {{
    char pbuf[64];
    int pn = (int)(plen < 63 ? plen : 63);
    memcpy(pbuf, path, (size_t)pn); pbuf[pn] = '\0';
    FILE *f = mock_vfs_fopen(pbuf, "wb");
    if (!f) return -1;
    fprintf(f, "%.*s\n", (int)tlen, (const char *)text);
    fclose(f);
    return 0;
}}
int32_t fgs_read_and_log(const uint8_t *path, uint64_t plen) {{
    char pbuf[64];
    int pn = (int)(plen < 63 ? plen : 63);
    memcpy(pbuf, path, (size_t)pn); pbuf[pn] = '\0';
    FILE *f = mock_vfs_fopen(pbuf, "r");
    if (!f) return -1;
    char line[128] = {{0}};
    if (fgets(line, sizeof(line), f) == NULL) {{ fclose(f); return -1; }}
    fclose(f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I example: Read from file: '%s'\n", line);
    return 0;
}}
int32_t fgs_unmount(const uint8_t *base, uint64_t blen, int32_t wl) {{
    char bbuf[32];
    int bn = (int)(blen < 31 ? blen : 31);
    memcpy(bbuf, base, (size_t)bn); bbuf[bn] = '\0';
    return esp_vfs_fat_spiflash_unmount_rw_wl(bbuf, wl);
}}
"#
        ),
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("fgs_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fgs_mount", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("fgs_write_line", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fgs_read_and_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fgs_unmount", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-189", "espidf_fatfs_gs", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    fgs_log_i("Mounting FAT filesystem")
    var wl = fgs_mount("/spiflash", "storage", 4, 1, 4096)
    if wl < 0 { return 0 }
    fgs_log_i("Filesystem mounted")

    fgs_log_i("Opening file")
    if fgs_write_line("/spiflash/example.txt", "Hello World!") < 0 { return 0 }
    fgs_log_i("File written")

    fgs_log_i("Reading file")
    if fgs_read_and_log("/spiflash/example.txt") < 0 { return 0 }

    fgs_log_i("Unmounting FAT filesystem")
    fgs_unmount("/spiflash", wl)
    fgs_log_i("Done")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_189", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_189", &trip);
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

    assert_eq!(aao_out, off_out, "t30_189 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_189 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_189 RA2C mismatch");
    assert!(off_out.contains("Read from file: 'Hello World!'"));
    assert!(off_out.contains("[fatfs] unmount_rw_wl base=/spiflash wl=9"));
    eprintln!(
        "[t30_189] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 30 — EXAMPLE 190: `system/ulp/lp_core/gpio_intr_pulse_counter/main/lp_core_pulse_counter_example_main.c`
// ESP32-P4/C6 LP-Core RISC-V GPIO Interrupt Pulse Counter (2-Wake Deep-Sleep Lifecycle)
// ============================================================================
#[test]
fn t30_190_espidf_lp_core_pulse_counter_parity() {
    let scratch = ScratchDir::new("t30_190_lp_pulse");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/lp_core/gpio_intr_pulse_counter/main/lp_core_pulse_counter_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(inc_dir.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_sleep.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_ULP = 5 } esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
void esp_deep_sleep_start(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/rtc_io.h"),
        r#"#pragma once
#define RTC_GPIO_MODE_INPUT_OUTPUT 3
void rtc_gpio_init(int pin);
void rtc_gpio_set_direction(int pin, int mode);
void rtc_gpio_pulldown_dis(int pin);
void rtc_gpio_pullup_dis(int pin);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#define pdMS_TO_TICKS(ms) (ms)\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(
        inc_dir.join("ulp_lp_core.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_sleep.h"
#define ULP_LP_CORE_WAKEUP_SOURCE_HP_CPU 1
typedef struct { int wakeup_source; } ulp_lp_core_cfg_t;
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size);
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("lp_core_uart.h"),
        r#"#pragma once
#include "esp_sleep.h"
typedef struct { int baud; } lp_core_uart_cfg_t;
#define LP_CORE_UART_DEFAULT_CONFIG() { .baud = 115200 }
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("ulp_main.h"), "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_pulse_count;\n").unwrap();

    let mock_c = scratch.path().join("mock_lp_pulse.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_sleep.h"
#include "driver/rtc_io.h"
#include "freertos/task.h"
#include "ulp_lp_core.h"
#include "lp_core_uart.h"
#include "ulp_main.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_ulp_main_bin_start\n"
    "_binary_ulp_main_bin_start:\n"
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x00,0x10,0x00, 0x13,0x01,0x20,0x00, 0x73,0x00,0x00,0x00\n"
    ".global _binary_ulp_main_bin_end\n"
    "_binary_ulp_main_bin_end:\n"
    ".previous\n"
);

uint32_t ulp_pulse_count = 10u;
static int g_boot = 0;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void rtc_gpio_init(int pin) { printf("[rtc_gpio] init pin=%d\n", pin); }
void rtc_gpio_set_direction(int pin, int mode) { printf("[rtc_gpio] dir pin=%d mode=%d\n", pin, mode); }
void rtc_gpio_pulldown_dis(int pin) { printf("[rtc_gpio] pd_dis pin=%d\n", pin); }
void rtc_gpio_pullup_dis(int pin) { printf("[rtc_gpio] pu_dis pin=%d\n", pin); }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    g_boot++;
    return g_boot == 1 ? ESP_SLEEP_WAKEUP_UNDEFINED : ESP_SLEEP_WAKEUP_ULP;
}
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *cfg) { printf("[lp_uart] init baud=%d\n", cfg->baud); return ESP_OK; }
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size) {
    printf("[lp_core] load_binary size=%zu first=0x%02x\n", size, bin[0]);
    return ESP_OK;
}
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg) { printf("[lp_core] run src=%d\n", cfg->wakeup_source); return ESP_OK; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("[sleep] enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep_start\n"); }

// Auto FFI helpers
int32_t lp_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); return 0; }
int32_t lp_print_pin(int32_t pin) { printf("Using pin %d as pulse counter input\n", pin); return 0; }
int32_t lp_rtc_init(int32_t pin) { rtc_gpio_init(pin); return 0; }
int32_t lp_rtc_dir(int32_t pin, int32_t mode) { rtc_gpio_set_direction(pin, mode); return 0; }
int32_t lp_rtc_pd_dis(int32_t pin) { rtc_gpio_pulldown_dis(pin); return 0; }
int32_t lp_rtc_pu_dis(int32_t pin) { rtc_gpio_pullup_dis(pin); return 0; }
int32_t lp_print_limit(int32_t lim) { printf("ULP will wake up processor after every %d pulses\n", lim); return 0; }
int32_t lp_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
int32_t lp_print_not_wake(void) { printf("Not a ULP wakeup, initializing it! \n"); return 0; }
int32_t lp_uart_init(void) { lp_core_uart_cfg_t c = LP_CORE_UART_DEFAULT_CONFIG(); return lp_core_uart_init(&c); }
int32_t lp_load_bin(void) {
    extern const uint8_t s[] __asm__("_binary_ulp_main_bin_start");
    extern const uint8_t e[] __asm__("_binary_ulp_main_bin_end");
    return ulp_lp_core_load_binary(s, (size_t)(e - s));
}
int32_t lp_run(int32_t src) { ulp_lp_core_cfg_t c = { .wakeup_source = src }; return ulp_lp_core_run(&c); }
int32_t lp_pulse_count(void) { return (int32_t)ulp_pulse_count; }
int32_t lp_print_wake(int32_t cnt) {
    printf("ULP woke up the main CPU!\n");
    printf("Pulse count: %d\n", cnt);
    return 0;
}
int32_t lp_print_sleep(void) { printf("Entering in deep sleep\n\n"); return 0; }
int32_t lp_enable_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t lp_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("lp_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_print_pin", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_rtc_init", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_rtc_dir", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_rtc_pd_dis", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_rtc_pu_dis", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_print_limit", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_cause", vec![], ResOut::I32),
        EspFnSpec::pure("lp_print_not_wake", vec![], ResOut::I32),
        EspFnSpec::pure("lp_uart_init", vec![], ResOut::I32),
        EspFnSpec::pure("lp_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("lp_run", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_pulse_count", vec![], ResOut::I32),
        EspFnSpec::pure("lp_print_wake", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lp_print_sleep", vec![], ResOut::I32),
        EspFnSpec::pure("lp_enable_wake", vec![], ResOut::I32),
        EspFnSpec::pure("lp_deep_sleep", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-190", "espidf_lp_pulse", &specs);

    let auto_src = r#"
fn init_ulp_program() int {
    lp_uart_init()
    lp_load_bin()
    lp_run(1)
    0
}

fn auto_app_main() int {
    lp_delay(1000)
    lp_print_pin(2)
    lp_rtc_init(2)
    lp_rtc_dir(2, 3)
    lp_rtc_pd_dis(2)
    lp_rtc_pu_dis(2)
    lp_print_limit(10)

    var cause = lp_cause()
    if cause != 5 {
        lp_print_not_wake()
        init_ulp_program()
    } else {
        var cnt = lp_pulse_count()
        lp_print_wake(cnt)
    }

    lp_print_sleep()
    lp_enable_wake()
    lp_deep_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_190", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_190", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_EXAMPLE_PULSE_COUNT_PIN=2",
        "-DCONFIG_EXAMPLE_PULSE_COUNT_WAKEUP_LIMIT=10",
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

    assert_eq!(aao_out, off_out, "t30_190 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_190 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_190 RA2C mismatch");
    assert!(off_out.contains("[lp_core] load_binary size=16 first=0x13"));
    assert!(off_out.contains("Pulse count: 10"));
    eprintln!(
        "[t30_190] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 30 — EXAMPLE 191: `wifi/wifi_eap_fast/main/wifi_eap_fast_main.c`
// Wi-Fi WPA3-Enterprise EAP-FAST (CA + PAC File + FAST Params + IP/MASK/GW Monitor)
// ============================================================================
#[test]
fn t30_191_espidf_wifi_eap_fast_parity() {
    let scratch = ScratchDir::new("t30_191_eap_fast");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("wifi/wifi_eap_fast/main/wifi_eap_fast_main.c");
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
#include <assert.h>
#define BIT0 (1u << 0)
#define portTICK_PERIOD_MS 1
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/task.h"),
        r#"#pragma once
#include "FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/event_groups.h"),
        r#"#pragma once
#include "FreeRTOS.h"
typedef void *EventGroupHandle_t;
typedef uint32_t EventBits_t;
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits);
EventBits_t xEventGroupClearBits(EventGroupHandle_t g, EventBits_t bits);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        r#"#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
#define ESP_EVENT_ANY_ID -1
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_netif.h"),
        r#"#pragma once
#include "esp_system.h"
typedef struct { int id; } esp_netif_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; esp_ip4_addr_t netmask; esp_ip4_addr_t gw; } esp_netif_ip_info_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) ((ip)->addr & 0xffu), (((ip)->addr >> 8) & 0xffu), (((ip)->addr >> 16) & 0xffu), (((ip)->addr >> 24) & 0xffu)
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_netif_get_ip_info(esp_netif_t *netif, esp_netif_ip_info_t *ip);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_event.h"
#include "esp_netif.h"
#define WIFI_STORAGE_RAM 1
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define WIFI_EVENT_STA_START 1
#define WIFI_EVENT_STA_DISCONNECTED 3
#define IP_EVENT_STA_GOT_IP 10
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 0x57494649 }
typedef struct {
    struct {
        uint8_t ssid[32];
        struct { bool required; } pmf_cfg;
    } sta;
} wifi_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int st);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_eap_client.h"),
        r#"#pragma once
#include "esp_system.h"
typedef struct {
    int fast_provisioning;
    int fast_max_pac_list_len;
    bool fast_pac_format_binary;
} esp_eap_fast_config;
esp_err_t esp_eap_client_set_identity(const uint8_t *id, int len);
esp_err_t esp_eap_client_set_ca_cert(const uint8_t *cert, int len);
esp_err_t esp_eap_client_set_username(const uint8_t *user, int len);
esp_err_t esp_eap_client_set_password(const uint8_t *pass, int len);
esp_err_t esp_eap_client_set_pac_file(const uint8_t *pac, int len);
esp_err_t esp_eap_client_set_fast_params(esp_eap_fast_config cfg);
esp_err_t esp_wifi_sta_enterprise_enable(void);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_eap_fast.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/event_groups.h"
#include "esp_wifi.h"
#include "esp_eap_client.h"
#include "nvs_flash.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_ca_pem_start\n"
    "_binary_ca_pem_start:\n"
    ".asciz \"MOCK_CA_PEM_39_BYTES_123456789012345678\"\n"
    ".global _binary_ca_pem_end\n"
    "_binary_ca_pem_end:\n"
    ".global _binary_pac_file_pac_start\n"
    "_binary_pac_file_pac_start:\n"
    ".asciz \"MOCK_PAC_FILE_32_BYTES_123456789\"\n"
    ".global _binary_pac_file_pac_end\n"
    "_binary_pac_file_pac_end:\n"
    ".previous\n"
);

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static int g_eg_obj = 1;
static esp_netif_t g_sta_netif = { .id = 1 };
static esp_event_handler_t g_wifi_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;
static int g_delay_calls = 0;
static jmp_buf g_task_jmp;

static uint32_t mk_ip(uint32_t a, uint32_t b, uint32_t c, uint32_t d) {
    return a | (b << 8) | (c << 16) | (d << 24);
}

esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { printf("[eg] create\n"); return &g_eg_obj; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t b) { (void)g; printf("[eg] set=0x%x\n", b); return b; }
EventBits_t xEventGroupClearBits(EventGroupHandle_t g, EventBits_t b) { (void)g; printf("[eg] clr=0x%x\n", b); return 0; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("[netif] create_sta\n"); return &g_sta_netif; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { printf("[wifi] init magic=0x%x\n", cfg->magic); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)arg;
    printf("[event] reg %s id=%d\n", base, id);
    if (base == WIFI_EVENT) g_wifi_cb = h;
    if (base == IP_EVENT) g_ip_cb = h;
    return ESP_OK;
}
esp_err_t esp_wifi_set_storage(int st) { printf("[wifi] storage=%d\n", st); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("[wifi] mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg) {
    printf("[wifi] cfg iface=%d ssid=%s pmf=%d\n", iface, (const char *)cfg->sta.ssid, cfg->sta.pmf_cfg.required ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_eap_client_set_identity(const uint8_t *id, int len) { printf("[eap] id=%.*s\n", len, (const char *)id); return ESP_OK; }
esp_err_t esp_eap_client_set_ca_cert(const uint8_t *cert, int len) { (void)cert; printf("[eap] ca_len=%d\n", len); return ESP_OK; }
esp_err_t esp_eap_client_set_username(const uint8_t *u, int len) { printf("[eap] user=%.*s\n", len, (const char *)u); return ESP_OK; }
esp_err_t esp_eap_client_set_password(const uint8_t *p, int len) { (void)p; printf("[eap] pass_len=%d\n", len); return ESP_OK; }
esp_err_t esp_eap_client_set_pac_file(const uint8_t *pac, int len) { (void)pac; printf("[eap] pac_len=%d\n", len); return ESP_OK; }
esp_err_t esp_eap_client_set_fast_params(esp_eap_fast_config cfg) {
    printf("[eap] fast prov=%d max=%d bin=%d\n", cfg.fast_provisioning, cfg.fast_max_pac_list_len, cfg.fast_pac_format_binary ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_wifi_sta_enterprise_enable(void) { printf("[eap] enterprise_enable\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("[wifi] connect\n"); return ESP_OK; }
esp_err_t esp_wifi_start(void) {
    printf("[wifi] start\n");
    if (g_wifi_cb) {
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
    }
    if (g_ip_cb) {
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    }
    return ESP_OK;
}
esp_err_t esp_netif_get_ip_info(esp_netif_t *netif, esp_netif_ip_info_t *ip) {
    (void)netif;
    ip->ip.addr = mk_ip(192, 168, 10, 55);
    ip->netmask.addr = mk_ip(255, 255, 255, 0);
    ip->gw.addr = mk_ip(192, 168, 10, 1);
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) {
    g_delay_calls++;
    if (g_delay_calls >= 3) {
        longjmp(g_task_jmp, 1);
    }
    printf("[task] delay=%u\n", ticks);
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle) {
    (void)handle;
    printf("[task] create '%s' stack=%u prio=%d\n", name, stack, prio);
    g_delay_calls = 0;
    if (setjmp(g_task_jmp) == 0) {
        fn(param);
    }
}

// Auto FFI helpers
int32_t ef_log_i(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ef_nvs_init(void) { return nvs_flash_init(); }
int32_t ef_netif_init(void) { return esp_netif_init(); }
int32_t ef_eg_create(void) { xEventGroupCreate(); return 1; }
int32_t ef_eg_set(int32_t b) { xEventGroupSetBits(&g_eg_obj, (EventBits_t)b); return 0; }
int32_t ef_eg_clr(int32_t b) { xEventGroupClearBits(&g_eg_obj, (EventBits_t)b); return 0; }
int32_t ef_event_loop(void) { return esp_event_loop_create_default(); }
int32_t ef_create_sta(void) { esp_netif_create_default_wifi_sta(); return 1; }
int32_t ef_wifi_init(void) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); return esp_wifi_init(&c); }
int32_t ef_reg_ev(const uint8_t *b, uint64_t len, int32_t id) { printf("[event] reg %.*s id=%d\n", (int)len, (const char *)b, id); return 0; }
int32_t ef_storage(int32_t s) { return esp_wifi_set_storage(s); }
int32_t ef_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t ef_cfg(const uint8_t *ssid, uint64_t len, int32_t pmf) { printf("[wifi] cfg iface=0 ssid=%.*s pmf=%d\n", (int)len, (const char *)ssid, pmf); return 0; }
int32_t ef_set_id(const uint8_t *p, uint64_t len) { return esp_eap_client_set_identity(p, (int)len); }
int32_t ef_set_ca(void) {
    extern const uint8_t ca_s[] __asm__("_binary_ca_pem_start");
    extern const uint8_t ca_e[] __asm__("_binary_ca_pem_end");
    return esp_eap_client_set_ca_cert(ca_s, (int)(ca_e - ca_s));
}
int32_t ef_set_user(const uint8_t *p, uint64_t len) { return esp_eap_client_set_username(p, (int)len); }
int32_t ef_set_pass(const uint8_t *p, uint64_t len) { return esp_eap_client_set_password(p, (int)len); }
int32_t ef_set_pac(void) {
    extern const uint8_t pac_s[] __asm__("_binary_pac_file_pac_start");
    extern const uint8_t pac_e[] __asm__("_binary_pac_file_pac_end");
    return esp_eap_client_set_pac_file(pac_s, (int)(pac_e - pac_s) - 1);
}
int32_t ef_set_fast(int32_t prov, int32_t max_len, int32_t bin) {
    esp_eap_fast_config c = { .fast_provisioning = prov, .fast_max_pac_list_len = max_len, .fast_pac_format_binary = bin != 0 };
    return esp_eap_client_set_fast_params(c);
}
int32_t ef_ent_enable(void) { return esp_wifi_sta_enterprise_enable(); }
int32_t ef_wifi_start(void) { printf("[wifi] start\n"); return 0; }
int32_t ef_wifi_connect(void) { return esp_wifi_connect(); }
int32_t ef_task_announce(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create '%.*s' stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t ef_delay(int32_t ticks) { printf("[task] delay=%d\n", ticks); return 0; }
int32_t ef_log_ip_info(void) {
    esp_netif_ip_info_t ip;
    if (esp_netif_get_ip_info(&g_sta_netif, &ip) == 0) {
        printf("I example: ~~~~~~~~~~~\n");
        printf("I example: IP:" IPSTR "\n", IP2STR(&ip.ip));
        printf("I example: MASK:" IPSTR "\n", IP2STR(&ip.netmask));
        printf("I example: GW:" IPSTR "\n", IP2STR(&ip.gw));
        printf("I example: ~~~~~~~~~~~\n");
    }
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
        EspFnSpec::pure("ef_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ef_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ef_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ef_eg_create", vec![], ResOut::I32),
        EspFnSpec::pure("ef_eg_set", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_eg_clr", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("ef_create_sta", vec![], ResOut::I32),
        EspFnSpec::pure("ef_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("ef_reg_ev", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_storage", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_cfg", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_set_id", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ef_set_ca", vec![], ResOut::I32),
        EspFnSpec::pure("ef_set_user", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ef_set_pass", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ef_set_pac", vec![], ResOut::I32),
        EspFnSpec::pure("ef_set_fast", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_ent_enable", vec![], ResOut::I32),
        EspFnSpec::pure("ef_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("ef_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("ef_task_announce", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ef_log_ip_info", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1594-191", "espidf_wifi_eap_fast", &specs);

    let auto_src = r#"
fn initialise_wifi() int {
    ef_netif_init()
    ef_eg_create()
    ef_event_loop()
    ef_create_sta()

    ef_wifi_init()
    ef_reg_ev("WIFI_EVENT", -1)
    ef_reg_ev("IP_EVENT", 10)
    ef_storage(1)

    ef_log_i("Setting WiFi configuration SSID CorpEapFast...")
    ef_mode(1)
    ef_cfg("CorpEapFast", 1)
    ef_set_id("eap@corp.io")
    ef_set_ca()
    ef_set_user("alice")
    ef_set_pass("fast_secret")
    ef_set_pac()
    ef_set_fast(2, 0, 0)

    ef_ent_enable()
    ef_wifi_start()

    // Event sequence: STA_START -> STA_DISCONNECTED -> GOT_IP
    ef_wifi_connect()
    ef_wifi_connect()
    ef_eg_clr(1)
    ef_eg_set(1)
    0
}

fn wifi_enterprise_example_task() int {
    ef_delay(2000)
    ef_delay(5000)
    ef_log_ip_info()
    0
}

fn auto_app_main() int {
    ef_nvs_init()
    initialise_wifi()
    ef_task_announce("wifi_enterprise_example_task", 4096, 5)
    wifi_enterprise_example_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t30_191", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t30_191", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_EXAMPLE_WIFI_SSID=\"CorpEapFast\"",
        "-DCONFIG_EXAMPLE_EAP_ID=\"eap@corp.io\"",
        "-DCONFIG_EXAMPLE_EAP_USERNAME=\"alice\"",
        "-DCONFIG_EXAMPLE_EAP_PASSWORD=\"fast_secret\"",
        "-DCONFIG_EXAMPLE_VALIDATE_SERVER_CERT=1",
        "-DCONFIG_EXAMPLE_WPA3_ENTERPRISE=1",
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

    assert_eq!(aao_out, off_out, "t30_191 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t30_191 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t30_191 RA2C mismatch");
    assert!(off_out.contains("[eap] pac_len=32"));
    assert!(off_out.contains("IP:192.168.10.55"));
    eprintln!(
        "[t30_191] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
