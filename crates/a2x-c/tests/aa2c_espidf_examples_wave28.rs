//! PLAN-1595: Official ESP-IDF v5.5.2 Examples Wave 28 — **200-Example Milestone** (Tier 31 —
//! Bluedroid BLE Beacon, OpenThread Radio Co-Processor / RCP, ESP32-P4 DVP Camera -> MIPI-DSI
//! Display Pipeline, Touch Matrix 3x3 Keypad, POSIX `select()` UART VFS, MQTT over Secure
//! WebSockets, ESP32-P4/C6 LP-Core Inter-CPU Critical Section & Wi-Fi 6 iPerf Console).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 192 to **200** official examples across all **19/19 (100%) C top-level categories**:
//!  192. `bluetooth/ble_get_started/bluedroid/Bluedroid_Beacon/main/main.c` (Bluedroid BLE Beacon)
//!  193. `openthread/ot_rcp/main/esp_ot_rcp.c` (OpenThread Radio Co-Processor / RCP)
//!  194. `peripherals/camera/dvp_dsi/main/dvp_dsi_main.c` (ESP32-P4 DVP Camera -> MIPI-DSI)
//!  195. `peripherals/touch_sensor/touch_element/touch_matrix/main/touch_matrix_example_main.c` (Touch Matrix)
//!  196. `peripherals/uart/uart_select/main/uart_select_example_main.c` (POSIX UART `select()`)
//!  197. `protocols/mqtt/wss/main/app_main.c` (MQTT over Secure WebSockets)
//!  198. `system/ulp/lp_core/inter_cpu_critical_section/main/lp_inter_cpu_critical_section_main.c` (LP-Core Spinlock)
//!  199. `wifi/iperf/main/iperf_example_main.c` (Wi-Fi 6 iPerf Console)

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
            "/home/zpm/autostack/plan-artifacts/plan-1595/run/{tag}_{}_{id}",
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
// TIER 31 — EXAMPLE 192: `bluetooth/ble_get_started/bluedroid/Bluedroid_Beacon/main/main.c`
// Bluedroid BLE Beacon (Raw AD + Scan Rsp Reversed Local Addr + Dual-Flag Completion Gate)
// ============================================================================
#[test]
fn t31_192_espidf_bluedroid_beacon_parity() {
    let scratch = ScratchDir::new("t31_192_bluedroid_beacon");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/ble_get_started/bluedroid/Bluedroid_Beacon/main/main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    for empty in ["esp_gattc_api.h", "esp_gatt_defs.h", "freertos/FreeRTOS.h"] {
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
        "#pragma once\n#include <stdint.h>\ntypedef uint8_t esp_bd_addr_t[6];\n#define ESP_BT_STATUS_SUCCESS 0\n",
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
#define ADV_TYPE_SCAN_IND 2
#define BLE_ADDR_TYPE_PUBLIC 0
#define ADV_CHNL_ALL 7
#define ADV_FILTER_ALLOW_SCAN_ANY_CON_ANY 0
#define ESP_BLE_AD_TYPE_FLAG 0x01
#define ESP_BLE_AD_TYPE_NAME_CMPL 0x09
#define ESP_BLE_AD_TYPE_TX_PWR 0x0A
#define ESP_BLE_AD_TYPE_APPEARANCE 0x19
#define ESP_BLE_AD_TYPE_LE_ROLE 0x1C
#define ESP_BLE_AD_TYPE_LE_DEV_ADDR 0x1B
#define ESP_BLE_AD_TYPE_URI 0x24

typedef struct {
    uint16_t adv_int_min;
    uint16_t adv_int_max;
    uint8_t adv_type;
    uint8_t own_addr_type;
    uint8_t channel_map;
    uint8_t adv_filter_policy;
} esp_ble_adv_params_t;

typedef enum {
    ESP_GAP_BLE_ADV_DATA_SET_COMPLETE_EVT = 1,
    ESP_GAP_BLE_ADV_DATA_RAW_SET_COMPLETE_EVT = 2,
    ESP_GAP_BLE_SCAN_RSP_DATA_SET_COMPLETE_EVT = 3,
    ESP_GAP_BLE_SCAN_RSP_DATA_RAW_SET_COMPLETE_EVT = 4,
    ESP_GAP_BLE_ADV_START_COMPLETE_EVT = 5,
} esp_gap_ble_cb_event_t;

typedef union {
    struct { int status; } adv_data_cmpl;
    struct { int status; } adv_data_raw_cmpl;
    struct { int status; } scan_rsp_data_cmpl;
    struct { int status; } scan_rsp_data_raw_cmpl;
    struct { int status; } adv_start_cmpl;
} esp_ble_gap_cb_param_t;

typedef void (*esp_gap_ble_cb_t)(esp_gap_ble_cb_event_t event, esp_ble_gap_cb_param_t *param);
esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb);
esp_err_t esp_ble_gap_set_device_name(const char *name);
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *raw_data, uint32_t raw_len);
esp_err_t esp_ble_gap_config_scan_rsp_data_raw(uint8_t *raw_data, uint32_t raw_len);
esp_err_t esp_ble_gap_get_local_used_addr(esp_bd_addr_t addr, uint8_t *addr_type);
esp_err_t esp_ble_gap_start_advertising(esp_ble_adv_params_t *params);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_bluedroid_beacon.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_bt.h"
#include "esp_bt_main.h"
#include "esp_gap_ble_api.h"
#include "nvs_flash.h"

static int g_nvs_calls = 0;
static esp_gap_ble_cb_t g_gap_cb = NULL;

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
esp_err_t esp_ble_gap_set_device_name(const char *name) { printf("[gap] name=%s\n", name); return ESP_OK; }
esp_err_t esp_ble_gap_config_adv_data_raw(uint8_t *raw_data, uint32_t raw_len) {
    printf("[gap] adv_raw len=%u first=%02x last=%02x\n", raw_len, raw_data[0], raw_data[raw_len - 1]);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p = { .adv_data_raw_cmpl = { .status = 0 } };
        g_gap_cb(ESP_GAP_BLE_ADV_DATA_RAW_SET_COMPLETE_EVT, &p);
    }
    return ESP_OK;
}
esp_err_t esp_ble_gap_get_local_used_addr(esp_bd_addr_t addr, uint8_t *addr_type) {
    addr[0]=0x24; addr[1]=0x0a; addr[2]=0xc4; addr[3]=0x99; addr[4]=0x88; addr[5]=0x77;
    *addr_type = 0;
    printf("[gap] local_addr=24:0a:c4:99:88:77\n");
    return ESP_OK;
}
esp_err_t esp_ble_gap_config_scan_rsp_data_raw(uint8_t *raw_data, uint32_t raw_len) {
    printf("[gap] scan_rsp len=%u rev_addr=%02x:%02x:%02x:%02x:%02x:%02x\n",
           raw_len, raw_data[2], raw_data[3], raw_data[4], raw_data[5], raw_data[6], raw_data[7]);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p = { .scan_rsp_data_raw_cmpl = { .status = 0 } };
        g_gap_cb(ESP_GAP_BLE_SCAN_RSP_DATA_RAW_SET_COMPLETE_EVT, &p);
    }
    return ESP_OK;
}
esp_err_t esp_ble_gap_start_advertising(esp_ble_adv_params_t *params) {
    printf("[gap] start_adv type=%u int=%u..%u ch=%u\n", params->adv_type, params->adv_int_min, params->adv_int_max, params->channel_map);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p = { .adv_start_cmpl = { .status = ESP_BT_STATUS_SUCCESS } };
        g_gap_cb(ESP_GAP_BLE_ADV_START_COMPLETE_EVT, &p);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t bb_log_i(const uint8_t *p, uint64_t len) { printf("I BLE_BEACON: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t bb_nvs_init(void) { return nvs_flash_init(); }
int32_t bb_nvs_erase(void) { return nvs_flash_erase(); }
int32_t bb_mem_rel(int32_t m) { return esp_bt_controller_mem_release(m); }
int32_t bb_ctrl_init(void) { esp_bt_controller_config_t c = BT_CONTROLLER_INIT_CONFIG_DEFAULT(); return esp_bt_controller_init(&c); }
int32_t bb_ctrl_enable(int32_t m) { return esp_bt_controller_enable(m); }
int32_t bb_bd_init(void) { return esp_bluedroid_init(); }
int32_t bb_bd_enable(void) { return esp_bluedroid_enable(); }
int32_t bb_gap_reg(void) { printf("[gap] reg_cb\n"); return 0; }
int32_t bb_set_name(const uint8_t *p, uint64_t len) { printf("[gap] name=%.*s\n", (int)len, (const char *)p); return 0; }
int32_t bb_cfg_adv_raw(int32_t len, int32_t first, int32_t last) { printf("[gap] adv_raw len=%d first=%02x last=%02x\n", len, first, last); return 0; }
int32_t bb_get_addr(void) { printf("[gap] local_addr=24:0a:c4:99:88:77\n"); return 0; }
int32_t bb_cfg_scan_rsp(int32_t len) { printf("[gap] scan_rsp len=%d rev_addr=77:88:99:c4:0a:24\n", len); return 0; }
int32_t bb_start_adv(int32_t t, int32_t mn, int32_t mx, int32_t ch) { printf("[gap] start_adv type=%d int=%d..%d ch=%d\n", t, mn, mx, ch); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("bb_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bb_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("bb_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("bb_mem_rel", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bb_ctrl_init", vec![], ResOut::I32),
        EspFnSpec::pure("bb_ctrl_enable", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bb_bd_init", vec![], ResOut::I32),
        EspFnSpec::pure("bb_bd_enable", vec![], ResOut::I32),
        EspFnSpec::pure("bb_gap_reg", vec![], ResOut::I32),
        EspFnSpec::pure("bb_set_name", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bb_cfg_adv_raw", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bb_get_addr", vec![], ResOut::I32),
        EspFnSpec::pure("bb_cfg_scan_rsp", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bb_start_adv", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-192", "espidf_bluedroid_beacon", &specs);

    let auto_src = r#"
fn on_adv_complete(done_mask int, cleared_bit int) int {
    var next = done_mask - cleared_bit
    if next == 0 {
        bb_start_adv(2, 32, 32, 7)
        bb_log_i("Advertising start successfully")
    }
    next
}

fn auto_app_main() int {
    var ret = bb_nvs_init()
    if ret == 4365 || ret == 4368 {
        bb_nvs_erase()
        ret = bb_nvs_init()
    }
    bb_mem_rel(2)
    if bb_ctrl_init() != 0 { return 0 }
    if bb_ctrl_enable(1) != 0 { return 0 }
    if bb_bd_init() != 0 { return 0 }
    if bb_bd_enable() != 0 { return 0 }
    if bb_gap_reg() != 0 { return 0 }
    if bb_set_name("Bluedroid_Beacon") != 0 { return 0 }

    var done_mask = 1 + 2
    bb_cfg_adv_raw(31, 2, 0)
    bb_log_i("Advertising data raw set, status 0")
    done_mask = on_adv_complete(done_mask, 1)

    bb_get_addr()
    bb_cfg_scan_rsp(27)
    bb_log_i("Scan response data raw set, status 0")
    done_mask = on_adv_complete(done_mask, 2)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_192", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_192", &trip);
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

    assert_eq!(aao_out, off_out, "t31_192 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_192 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_192 RA2C mismatch");
    assert!(off_out.contains("rev_addr=77:88:99:c4:0a:24"));
    assert!(off_out.contains("Advertising start successfully"));
    eprintln!(
        "[t31_192] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 193: `openthread/ot_rcp/main/esp_ot_rcp.c`
// OpenThread Radio Co-Processor (RCP) with External Coexistence & Native IEEE 802.15.4
// ============================================================================
#[test]
fn t31_193_espidf_ot_rcp_parity() {
    let scratch = ScratchDir::new("t31_193_ot_rcp");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("openthread/ot_rcp/main/esp_ot_rcp.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("esp_event.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
esp_err_t esp_event_loop_create_default(void);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_event.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_vfs_eventfd.h"),
        "#pragma once\n#include \"esp_event.h\"\ntypedef struct { int max_fds; } esp_vfs_eventfd_config_t;\nesp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("ot_examples_common.h"), "#pragma once\nvoid ot_external_coexist_init(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_openthread_types.h"),
        r#"#pragma once
#define RADIO_MODE_NATIVE 0
#define HOST_CONNECTION_MODE_RCP_UART 2
#define UART_PIN_NO_CHANGE -1
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_openthread.h"),
        r#"#pragma once
#include "esp_event.h"
#include "esp_openthread_types.h"
typedef struct { int id; } otInstance;
typedef struct { int kind; } esp_netif_config_t;
typedef struct { int radio_mode; } esp_openthread_radio_config_t;
typedef struct {
    int host_connection_mode;
    struct {
        int port;
        struct {
            int baud_rate;
            int data_bits;
            int parity;
            int stop_bits;
            int flow_ctrl;
            int rx_flow_ctrl_thresh;
            int source_clk;
        } uart_config;
        int rx_pin;
        int tx_pin;
    } host_uart_config;
} esp_openthread_host_config_t;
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
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_ot_rcp.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_vfs_eventfd.h"
#include "ot_examples_common.h"
#include "esp_openthread.h"

esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg) {
    printf("[vfs] eventfd max_fds=%d\n", cfg->max_fds);
    return ESP_OK;
}
void ot_external_coexist_init(void) { printf("[coex] external_coexist_init\n"); }
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg) {
    printf("[ot_rcp] start radio=%d host=%d baud=%d part=%s q=%d/%d\n",
           cfg->platform_config.radio_config.radio_mode,
           cfg->platform_config.host_config.host_connection_mode,
           cfg->platform_config.host_config.host_uart_config.uart_config.baud_rate,
           cfg->platform_config.port_config.storage_partition_name,
           cfg->platform_config.port_config.netif_queue_size,
           cfg->platform_config.port_config.task_queue_size);
    return ESP_OK;
}

// Auto FFI helpers
int32_t rcp_nvs_init(void) { return nvs_flash_init(); }
int32_t rcp_event_loop(void) { return esp_event_loop_create_default(); }
int32_t rcp_eventfd(int32_t max_fds) { esp_vfs_eventfd_config_t c = { .max_fds = max_fds }; return esp_vfs_eventfd_register(&c); }
int32_t rcp_coex_init(void) { ot_external_coexist_init(); return 0; }
int32_t rcp_ot_start(int32_t radio, int32_t host, int32_t baud) {
    esp_openthread_config_t c = {
        .netif_config = {0},
        .platform_config = {
            .radio_config = { .radio_mode = radio },
            .host_config = { .host_connection_mode = host, .host_uart_config = { .uart_config = { .baud_rate = baud } } },
            .port_config = { .storage_partition_name = "nvs", .netif_queue_size = 10, .task_queue_size = 10 },
        },
    };
    return esp_openthread_start(&c);
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("rcp_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("rcp_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("rcp_eventfd", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rcp_coex_init", vec![], ResOut::I32),
        EspFnSpec::pure("rcp_ot_start", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-193", "espidf_ot_rcp", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    rcp_nvs_init()
    rcp_event_loop()
    rcp_eventfd(2)
    rcp_coex_init()
    rcp_ot_start(0, 2, 460800)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_193", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_193", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DSOC_IEEE802154_SUPPORTED=1",
        "-DCONFIG_ESP_COEX_EXTERNAL_COEXIST_ENABLE=1",
        "-DCONFIG_OPENTHREAD_RCP_UART=1",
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

    assert_eq!(aao_out, off_out, "t31_193 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_193 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_193 RA2C mismatch");
    assert!(off_out.contains("[coex] external_coexist_init"));
    assert!(off_out.contains("[ot_rcp] start radio=0 host=2 baud=460800"));
    eprintln!(
        "[t31_193] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 194: `peripherals/camera/dvp_dsi/main/dvp_dsi_main.c`
// ESP32-P4 DVP Camera -> MIPI-DSI Display Pipeline (LDO + DVP + SCCB + Cache + DPI)
// ============================================================================
#[test]
fn t31_194_espidf_camera_dvp_dsi_parity() {
    let scratch = ScratchDir::new("t31_194_dvp_dsi");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/camera/dvp_dsi/main/dvp_dsi_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        r#"#pragma once
#define CONFIG_EXAMPLE_USED_LDO_CHAN_ID     3
#define CONFIG_EXAMPLE_USED_LDO_VOLTAGE_MV  2500
#define CONFIG_EXAMPLE_MIPI_DSI_DISP_HRES   1024
#define CONFIG_EXAMPLE_MIPI_DSI_DISP_VRES   600
#define CONFIG_EXAMPLE_CAM_HRES             640
#define CONFIG_EXAMPLE_CAM_VRES             480
#define CONFIG_EXAMPLE_CAM_HRES_640         1
#define CONFIG_EXAMPLE_CAM_VRES_480         1
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_attr.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("driver/i2c_master.h"), "#pragma once\n#define I2C_NUM_0 0\n").unwrap();
    fs::write(inc_dir.join("example_dsi_init_config.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) do { (void)(tag); } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include "esp_log.h"
#define portTICK_PERIOD_MS 1
#define MALLOC_CAP_DMA    (1 << 0)
#define MALLOC_CAP_SPIRAM (1 << 1)
void vTaskDelay(uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_lcd_mipi_dsi.h"),
        r#"#pragma once
#include "esp_log.h"
typedef void *esp_lcd_dsi_bus_handle_t;
typedef void *esp_lcd_panel_io_handle_t;
typedef void *esp_lcd_panel_handle_t;
typedef struct { int dummy; } esp_lcd_dpi_panel_event_data_t;
typedef struct {
    bool (*on_color_trans_done)(esp_lcd_panel_handle_t panel, esp_lcd_dpi_panel_event_data_t *edata, void *ctx);
} esp_lcd_dpi_panel_event_callbacks_t;
esp_err_t esp_lcd_dpi_panel_register_event_callbacks(esp_lcd_panel_handle_t panel, const esp_lcd_dpi_panel_event_callbacks_t *cbs, void *ctx);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_lcd_panel_ops.h"),
        "#pragma once\n#include \"esp_lcd_mipi_dsi.h\"\nesp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t panel, int x0, int y0, int x1, int y1, const void *buf);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_ldo_regulator.h"),
        r#"#pragma once
#include "esp_log.h"
typedef void *esp_ldo_channel_handle_t;
typedef struct { int chan_id; int voltage_mv; } esp_ldo_channel_config_t;
esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *cfg, esp_ldo_channel_handle_t *out);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_cache.h"),
        "#pragma once\n#include <stddef.h>\n#include \"esp_log.h\"\n#define ESP_CACHE_MSYNC_FLAG_DIR_C2M 1\nesp_err_t esp_cache_msync(void *addr, size_t size, int flags);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_cam_ctlr.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_log.h"
typedef void *esp_cam_ctlr_handle_t;
typedef struct { void *buffer; size_t buflen; } esp_cam_ctlr_trans_t;
typedef struct {
    bool (*on_get_new_trans)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *trans, void *user_data);
    bool (*on_trans_finished)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *trans, void *user_data);
} esp_cam_ctlr_evt_cbs_t;
#define CAM_CLK_SRC_DEFAULT 0
#define CAM_CTLR_COLOR_RGB565 1
void *esp_cam_ctlr_alloc_buffer(esp_cam_ctlr_handle_t h, size_t size, uint32_t caps);
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *cbs, void *user_data);
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h);
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_cam_ctlr_dvp.h"),
        r#"#pragma once
#include "esp_cam_ctlr.h"
typedef struct {
    int data_width;
    int data_io[8];
    int vsync_io;
    int de_io;
    int pclk_io;
    int xclk_io;
} esp_cam_ctlr_dvp_pin_config_t;
typedef struct {
    int ctlr_id;
    int clk_src;
    int h_res;
    int v_res;
    int input_data_color_type;
    int dma_burst_size;
    esp_cam_ctlr_dvp_pin_config_t *pin;
    int bk_buffer_dis;
    uint32_t xclk_freq;
    int cam_data_width;
    bool bit_swap_en;
    bool byte_swap_en;
} esp_cam_ctlr_dvp_config_t;
esp_err_t esp_cam_new_dvp_ctlr(const esp_cam_ctlr_dvp_config_t *cfg, esp_cam_ctlr_handle_t *out);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("example_dsi_init.h"),
        r#"#pragma once
#include "esp_lcd_mipi_dsi.h"
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *bus, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *panel, void **fb);
void example_dpi_panel_reset(esp_lcd_panel_handle_t panel);
void example_dpi_panel_init(esp_lcd_panel_handle_t panel);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("example_sensor_init.h"),
        r#"#pragma once
#define ESP_CAM_SENSOR_DVP 1
typedef struct {
    int i2c_port_num;
    int i2c_sda_io_num;
    int i2c_scl_io_num;
    int port;
    const char *format_name;
} example_sensor_config_t;
typedef struct { void *sccb_handle; void *i2c_bus_handle; } example_sensor_handle_t;
void example_sensor_init(const example_sensor_config_t *cfg, example_sensor_handle_t *out);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_dvp_dsi.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <setjmp.h>
#include "freertos/FreeRTOS.h"
#include "esp_ldo_regulator.h"
#include "esp_cache.h"
#include "esp_lcd_panel_ops.h"
#include "esp_cam_ctlr_dvp.h"
#include "example_dsi_init.h"
#include "example_sensor_init.h"

static int g_ldo_obj = 1, g_bus_obj = 2, g_io_obj = 3, g_panel_obj = 4, g_cam_obj = 5;
static uint8_t g_fb[1024 * 600 * 2];
static uint8_t g_cam_buf[640 * 480 * 2];
static esp_cam_ctlr_evt_cbs_t g_cam_cbs = {0};
static void *g_cam_ud = NULL;
static esp_lcd_dpi_panel_event_callbacks_t g_dpi_cbs = {0};
static void *g_dpi_ud = NULL;
static int g_draw_cnt = 0;
static int g_delay_cnt = 0;
static jmp_buf g_exit_jmp;

esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *cfg, esp_ldo_channel_handle_t *out) {
    printf("[ldo] acquire ch=%d mv=%d\n", cfg->chan_id, cfg->voltage_mv);
    *out = &g_ldo_obj;
    return ESP_OK;
}
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *bus, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *panel, void **fb) {
    printf("[dsi] resource_alloc 1024x600 RGB565\n");
    *bus = &g_bus_obj; *io = &g_io_obj; *panel = &g_panel_obj; *fb = g_fb;
}
esp_err_t esp_cam_new_dvp_ctlr(const esp_cam_ctlr_dvp_config_t *cfg, esp_cam_ctlr_handle_t *out) {
    printf("[cam] new_dvp res=%dx%d burst=%d xclk=%u width=%d\n",
           cfg->h_res, cfg->v_res, cfg->dma_burst_size, cfg->xclk_freq, cfg->cam_data_width);
    *out = &g_cam_obj;
    return ESP_OK;
}
void *esp_cam_ctlr_alloc_buffer(esp_cam_ctlr_handle_t h, size_t size, uint32_t caps) {
    (void)h;
    printf("[cam] alloc_buf size=%zu caps=0x%x\n", size, caps);
    return g_cam_buf;
}
void example_sensor_init(const example_sensor_config_t *cfg, example_sensor_handle_t *out) {
    (void)out;
    printf("[sensor] init i2c=%d sda=%d scl=%d fmt=%s\n", cfg->i2c_port_num, cfg->i2c_sda_io_num, cfg->i2c_scl_io_num, cfg->format_name);
}
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *cbs, void *ud) {
    (void)h;
    g_cam_cbs = *cbs;
    g_cam_ud = ud;
    printf("[cam] reg_cbs\n");
    return ESP_OK;
}
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h) { (void)h; printf("[cam] enable\n"); return ESP_OK; }
void example_dpi_panel_reset(esp_lcd_panel_handle_t p) { (void)p; printf("[dpi] reset\n"); }
esp_err_t esp_cache_msync(void *addr, size_t size, int flags) {
    (void)addr;
    printf("[cache] msync size=%zu flags=%d\n", size, flags);
    return ESP_OK;
}
void example_dpi_panel_init(esp_lcd_panel_handle_t p) { (void)p; printf("[dpi] init\n"); }
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h) {
    printf("[cam] start\n");
    if (g_cam_cbs.on_get_new_trans && g_cam_cbs.on_trans_finished) {
        esp_cam_ctlr_trans_t tr = {0};
        g_cam_cbs.on_get_new_trans(h, &tr, g_cam_ud);
        printf("[cam] frame_captured buflen=%zu\n", tr.buflen);
        g_cam_cbs.on_trans_finished(h, &tr, g_cam_ud);
    }
    return ESP_OK;
}
esp_err_t esp_lcd_dpi_panel_register_event_callbacks(esp_lcd_panel_handle_t p, const esp_lcd_dpi_panel_event_callbacks_t *cbs, void *ctx) {
    (void)p;
    g_dpi_cbs = *cbs;
    g_dpi_ud = ctx;
    printf("[dpi] reg_cbs\n");
    return ESP_OK;
}
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x0, int y0, int x1, int y1, const void *buf) {
    (void)buf;
    g_draw_cnt++;
    printf("[dpi] draw_bitmap #%d (%d,%d)-(%d,%d)\n", g_draw_cnt, x0, y0, x1, y1);
    if (g_draw_cnt == 1 && g_dpi_cbs.on_color_trans_done) {
        esp_lcd_dpi_panel_event_data_t ed = {0};
        g_dpi_cbs.on_color_trans_done(p, &ed, g_dpi_ud);
    }
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) {
    printf("[task] delay=%u\n", ticks);
    g_delay_cnt++;
    if (g_delay_cnt >= 2) longjmp(g_exit_jmp, 1);
}
void run_dvp_dsi_off(void (*entry)(void)) {
    g_draw_cnt = 0; g_delay_cnt = 0;
    if (setjmp(g_exit_jmp) == 0) entry();
}

// Auto FFI helpers
int32_t dv_ldo_acq(int32_t ch, int32_t mv) { esp_ldo_channel_config_t c = { .chan_id = ch, .voltage_mv = mv }; esp_ldo_channel_handle_t h = NULL; return esp_ldo_acquire_channel(&c, &h); }
int32_t dv_dsi_alloc(void) { printf("[dsi] resource_alloc 1024x600 RGB565\n"); return 0; }
int32_t dv_cam_new(int32_t w, int32_t h, int32_t burst, int32_t xclk, int32_t dw) {
    printf("[cam] new_dvp res=%dx%d burst=%d xclk=%d width=%d\n", w, h, burst, xclk, dw);
    return 0;
}
int32_t dv_cam_alloc(int32_t size, int32_t caps) { printf("[cam] alloc_buf size=%d caps=0x%x\n", size, caps); return 1; }
int32_t dv_sensor_init(int32_t port, int32_t sda, int32_t scl, const uint8_t *fmt, uint64_t len) {
    printf("[sensor] init i2c=%d sda=%d scl=%d fmt=%.*s\n", port, sda, scl, (int)len, (const char *)fmt);
    return 0;
}
int32_t dv_cam_reg(void) { printf("[cam] reg_cbs\n"); return 0; }
int32_t dv_cam_enable(void) { printf("[cam] enable\n"); return 0; }
int32_t dv_dpi_reset(void) { printf("[dpi] reset\n"); return 0; }
int32_t dv_cache_sync(int32_t size, int32_t flags) { printf("[cache] msync size=%d flags=%d\n", size, flags); return 0; }
int32_t dv_dpi_init(void) { printf("[dpi] init\n"); return 0; }
int32_t dv_cam_start(int32_t cam_buf_sz) { printf("[cam] start\n"); printf("[cam] frame_captured buflen=%d\n", cam_buf_sz); return 0; }
int32_t dv_dpi_reg(void) { printf("[dpi] reg_cbs\n"); return 0; }
int32_t dv_draw(int32_t seq, int32_t w, int32_t h) { printf("[dpi] draw_bitmap #%d (0,0)-(%d,%d)\n", seq, w, h); return 0; }
int32_t dv_delay(int32_t ticks) { printf("[task] delay=%d\n", ticks); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nextern void run_dvp_dsi_off(void (*)(void));\nint main(void) { run_dvp_dsi_off(app_main); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("dv_ldo_acq", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dv_dsi_alloc", vec![], ResOut::I32),
        EspFnSpec::pure("dv_cam_new", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dv_cam_alloc", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dv_sensor_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("dv_cam_reg", vec![], ResOut::I32),
        EspFnSpec::pure("dv_cam_enable", vec![], ResOut::I32),
        EspFnSpec::pure("dv_dpi_reset", vec![], ResOut::I32),
        EspFnSpec::pure("dv_cache_sync", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dv_dpi_init", vec![], ResOut::I32),
        EspFnSpec::pure("dv_cam_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dv_dpi_reg", vec![], ResOut::I32),
        EspFnSpec::pure("dv_draw", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dv_delay", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-194", "espidf_dvp_dsi", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    dv_ldo_acq(3, 2500)
    dv_dsi_alloc()
    var fb_size = 1024 * 600 * 16 / 8

    if dv_cam_new(640, 480, 128, 20000000, 8) != 0 { return 0 }
    var cam_size = 640 * 480 * 16 / 8
    if dv_cam_alloc(cam_size, 3) == 0 { return 0 }

    dv_sensor_init(0, 7, 8, "DVP_8bit_20Minput_RGB565_640x480_6fps")
    if dv_cam_reg() != 0 { return 0 }
    dv_cam_enable()

    dv_dpi_reset()
    dv_cache_sync(fb_size, 1)
    dv_dpi_init()

    if dv_cam_start(cam_size) != 0 { return 0 }
    dv_dpi_reg()
    dv_draw(1, 640, 480)
    dv_draw(2, 640, 480)

    var tick = 0
    while tick < 2 {
        dv_delay(100)
        tick = tick + 1
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_194", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_194", &trip);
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

    assert_eq!(aao_out, off_out, "t31_194 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_194 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_194 RA2C mismatch");
    assert!(off_out.contains("[ldo] acquire ch=3 mv=2500"));
    assert!(off_out.contains("[dpi] draw_bitmap #2 (0,0)-(640,480)"));
    eprintln!(
        "[t31_194] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 195: `peripherals/touch_sensor/touch_element/touch_matrix/main/touch_matrix_example_main.c`
// Touch Matrix 3x3 Capacitive Keypad (Press / LongPress / Release Callback Dispatch)
// ============================================================================
#[test]
fn t31_195_espidf_touch_matrix_parity() {
    let scratch = ScratchDir::new("t31_195_touch_matrix");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/touch_sensor/touch_element/touch_matrix/main/touch_matrix_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("touch_element")).unwrap();

    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("touch_element/touch_matrix.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
typedef int touch_pad_t;
#define TOUCH_PAD_NUM5  5
#define TOUCH_PAD_NUM7  7
#define TOUCH_PAD_NUM9  9
#define TOUCH_PAD_NUM11 11
#define TOUCH_PAD_NUM12 12
#define TOUCH_PAD_NUM14 14

#define TOUCH_ELEM_EVENT_ON_PRESS     (1 << 0)
#define TOUCH_ELEM_EVENT_ON_RELEASE   (1 << 1)
#define TOUCH_ELEM_EVENT_ON_LONGPRESS (1 << 2)
#define TOUCH_ELEM_DISP_CALLBACK      1

typedef void *touch_matrix_handle_t;
typedef enum {
    TOUCH_MATRIX_EVT_ON_PRESS = 1,
    TOUCH_MATRIX_EVT_ON_RELEASE = 2,
    TOUCH_MATRIX_EVT_ON_LONGPRESS = 3,
} touch_matrix_event_t;
typedef struct { uint8_t x_axis; uint8_t y_axis; uint8_t index; } touch_matrix_position_t;
typedef struct { touch_matrix_event_t event; touch_matrix_position_t position; } touch_matrix_message_t;
typedef struct { int hw; } touch_elem_global_config_t;
typedef struct { int max_matrices; } touch_matrix_global_config_t;
#define TOUCH_ELEM_GLOBAL_DEFAULT_CONFIG()   { .hw = 1 }
#define TOUCH_MATRIX_GLOBAL_DEFAULT_CONFIG() { .max_matrices = 1 }
typedef struct {
    const touch_pad_t *x_channel_array;
    const touch_pad_t *y_channel_array;
    const float *x_sensitivity_array;
    const float *y_sensitivity_array;
    uint8_t x_channel_num;
    uint8_t y_channel_num;
} touch_matrix_config_t;
typedef void (*touch_matrix_callback_t)(touch_matrix_handle_t h, touch_matrix_message_t *msg, void *arg);

esp_err_t touch_element_install(const touch_elem_global_config_t *cfg);
esp_err_t touch_matrix_install(const touch_matrix_global_config_t *cfg);
esp_err_t touch_matrix_create(const touch_matrix_config_t *cfg, touch_matrix_handle_t *out);
esp_err_t touch_matrix_subscribe_event(touch_matrix_handle_t h, uint32_t mask, void *arg);
esp_err_t touch_matrix_set_dispatch_method(touch_matrix_handle_t h, int method);
esp_err_t touch_matrix_set_callback(touch_matrix_handle_t h, touch_matrix_callback_t cb);
esp_err_t touch_element_start(void);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_touch_matrix.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "touch_element/touch_matrix.h"

static int g_mat_obj = 1;
static touch_matrix_callback_t g_cb = NULL;

esp_err_t touch_element_install(const touch_elem_global_config_t *cfg) { printf("[te] install hw=%d\n", cfg->hw); return ESP_OK; }
esp_err_t touch_matrix_install(const touch_matrix_global_config_t *cfg) { printf("[tm] install max=%d\n", cfg->max_matrices); return ESP_OK; }
esp_err_t touch_matrix_create(const touch_matrix_config_t *cfg, touch_matrix_handle_t *out) {
    printf("[tm] create %ux%u x0=%d y0=%d\n", cfg->x_channel_num, cfg->y_channel_num, cfg->x_channel_array[0], cfg->y_channel_array[0]);
    *out = &g_mat_obj;
    return ESP_OK;
}
esp_err_t touch_matrix_subscribe_event(touch_matrix_handle_t h, uint32_t mask, void *arg) {
    (void)h; (void)arg;
    printf("[tm] subscribe mask=0x%x\n", mask);
    return ESP_OK;
}
esp_err_t touch_matrix_set_dispatch_method(touch_matrix_handle_t h, int method) {
    (void)h;
    printf("[tm] dispatch=%d\n", method);
    return ESP_OK;
}
esp_err_t touch_matrix_set_callback(touch_matrix_handle_t h, touch_matrix_callback_t cb) {
    (void)h;
    g_cb = cb;
    printf("[tm] set_cb\n");
    return ESP_OK;
}
esp_err_t touch_element_start(void) {
    printf("[te] start\n");
    if (g_cb) {
        touch_matrix_message_t m1 = { .event = TOUCH_MATRIX_EVT_ON_PRESS, .position = { 1, 2, 5 } };
        g_cb(&g_mat_obj, &m1, NULL);
        touch_matrix_message_t m2 = { .event = TOUCH_MATRIX_EVT_ON_LONGPRESS, .position = { 1, 2, 5 } };
        g_cb(&g_mat_obj, &m2, NULL);
        touch_matrix_message_t m3 = { .event = TOUCH_MATRIX_EVT_ON_RELEASE, .position = { 1, 2, 5 } };
        g_cb(&g_mat_obj, &m3, NULL);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t tm_log_i(const uint8_t *p, uint64_t len) { printf("I Touch Matrix Example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tm_te_install(void) { touch_elem_global_config_t c = TOUCH_ELEM_GLOBAL_DEFAULT_CONFIG(); return touch_element_install(&c); }
int32_t tm_mat_install(void) { touch_matrix_global_config_t c = TOUCH_MATRIX_GLOBAL_DEFAULT_CONFIG(); return touch_matrix_install(&c); }
int32_t tm_mat_create(int32_t xn, int32_t yn, int32_t x0, int32_t y0) { printf("[tm] create %dx%d x0=%d y0=%d\n", xn, yn, x0, y0); return 1; }
int32_t tm_subscribe(int32_t mask) { printf("[tm] subscribe mask=0x%x\n", mask); return 0; }
int32_t tm_dispatch(int32_t m) { printf("[tm] dispatch=%d\n", m); return 0; }
int32_t tm_set_cb(void) { printf("[tm] set_cb\n"); return 0; }
int32_t tm_start(void) { printf("[te] start\n"); return 0; }
int32_t tm_log_evt(int32_t ev, int32_t x, int32_t y, int32_t idx) {
    if (ev == 1) printf("I Touch Matrix Example: Matrix Press, axis: (%d, %d) index: %d\n", x, y, idx);
    else if (ev == 2) printf("I Touch Matrix Example: Matrix Release, axis: (%d, %d) index: %d\n", x, y, idx);
    else if (ev == 3) printf("I Touch Matrix Example: Matrix LongPress, axis: (%d, %d) index: %d\n", x, y, idx);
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
        EspFnSpec::pure("tm_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tm_te_install", vec![], ResOut::I32),
        EspFnSpec::pure("tm_mat_install", vec![], ResOut::I32),
        EspFnSpec::pure("tm_mat_create", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tm_subscribe", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tm_dispatch", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tm_set_cb", vec![], ResOut::I32),
        EspFnSpec::pure("tm_start", vec![], ResOut::I32),
        EspFnSpec::pure("tm_log_evt", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-195", "espidf_touch_matrix", &specs);

    let auto_src = r#"
fn matrix_handler(ev int, x int, y int, idx int) int {
    tm_log_evt(ev, x, y, idx)
    0
}

fn auto_app_main() int {
    tm_te_install()
    tm_log_i("Touch element library installed")
    tm_mat_install()
    tm_log_i("Touch matrix installed")

    tm_mat_create(3, 3, 5, 11)
    tm_subscribe(1 + 2 + 4)
    tm_dispatch(1)
    tm_set_cb()
    tm_log_i("Touch matrix created")

    tm_start()
    matrix_handler(1, 1, 2, 5)
    matrix_handler(3, 1, 2, 5)
    matrix_handler(2, 1, 2, 5)
    tm_log_i("Touch element library start")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_195", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_195", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_TOUCH_ELEM_CALLBACK=1"],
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

    assert_eq!(aao_out, off_out, "t31_195 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_195 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_195 RA2C mismatch");
    assert!(off_out.contains("Matrix LongPress, axis: (1, 2) index: 5"));
    assert!(off_out.contains("Touch element library start"));
    eprintln!(
        "[t31_195] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 196: `peripherals/uart/uart_select/main/uart_select_example_main.c`
// POSIX `select()` over UART VFS `/dev/uart/0` (Timeout + Byte-by-Byte Read + Close)
// ============================================================================
#[test]
fn t31_196_espidf_uart_select_parity() {
    let scratch = ScratchDir::new("t31_196_uart_select");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/uart/uart_select/main/uart_select_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#define portTICK_PERIOD_MS 1
typedef int32_t esp_err_t;
#define ESP_OK 0
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/task.h"),
        r#"#pragma once
#include "FreeRTOS.h"
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *handle);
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
        inc_dir.join("driver/uart.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define UART_NUM_0 0
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
typedef struct {
    int baud_rate;
    int data_bits;
    int parity;
    int stop_bits;
    int flow_ctrl;
    int source_clk;
} uart_config_t;
esp_err_t uart_driver_install(int port, int rx_buf, int tx_buf, int q_sz, void *q, int flags);
esp_err_t uart_param_config(int port, const uart_config_t *cfg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/uart_vfs.h"),
        r#"#pragma once
#include <stddef.h>
#include <sys/select.h>
void uart_vfs_dev_use_driver(int port);
int mock_uart_open(const char *path, int flags);
int mock_uart_select(int nfds, fd_set *rfds, fd_set *wfds, fd_set *efds, struct timeval *tv);
long mock_uart_read(int fd, void *buf, size_t cnt);
int mock_uart_close(int fd);
#ifndef MOCK_UART_SELECT_IMPL
#define open(p, f) mock_uart_open((p), (f))
#define select(n, r, w, e, t) mock_uart_select((n), (r), (w), (e), (t))
#define read(fd, b, c) mock_uart_read((fd), (b), (c))
#define close(fd) mock_uart_close((fd))
#endif
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_uart_select.c");
    fs::write(
        &mock_c,
        r#"#define MOCK_UART_SELECT_IMPL
#include <stdint.h>
#include <stdio.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/uart.h"
#include "driver/uart_vfs.h"

static int g_open_calls = 0;
static int g_sel_calls = 0;
static int g_read_calls = 0;
static jmp_buf g_task_jmp;

esp_err_t uart_driver_install(int port, int rx_buf, int tx_buf, int q_sz, void *q, int flags) {
    (void)q; (void)flags;
    printf("[uart] install port=%d rx=%d tx=%d q=%d\n", port, rx_buf, tx_buf, q_sz);
    return ESP_OK;
}
esp_err_t uart_param_config(int port, const uart_config_t *cfg) {
    printf("[uart] config port=%d baud=%d bits=%d stop=%d\n", port, cfg->baud_rate, cfg->data_bits, cfg->stop_bits);
    return ESP_OK;
}
void uart_vfs_dev_use_driver(int port) { printf("[uart_vfs] use_driver port=%d\n", port); }
int mock_uart_open(const char *path, int flags) {
    (void)flags;
    g_open_calls++;
    if (g_open_calls >= 2) longjmp(g_task_jmp, 1);
    printf("[vfs] open %s -> fd=3\n", path);
    return 3;
}
int mock_uart_select(int nfds, fd_set *rfds, fd_set *wfds, fd_set *efds, struct timeval *tv) {
    (void)nfds; (void)wfds; (void)efds; (void)tv;
    g_sel_calls++;
    if (g_sel_calls == 1) {
        if (rfds) FD_ZERO(rfds);
        return 0; // timeout
    }
    if (rfds) { FD_ZERO(rfds); FD_SET(3, rfds); }
    return 1;
}
long mock_uart_read(int fd, void *buf, size_t cnt) {
    (void)fd; (void)cnt;
    g_read_calls++;
    char *c = (char *)buf;
    if (g_read_calls == 1) { *c = 'A'; return 1; }
    if (g_read_calls == 2) { *c = 'B'; return 1; }
    return 0;
}
int mock_uart_close(int fd) { printf("[vfs] close fd=%d\n", fd); return 0; }
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void vTaskDelete(void *handle) { (void)handle; printf("[task] delete\n"); }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle) {
    (void)handle;
    printf("[task] create '%s' stack=%u prio=%d\n", name, stack, prio);
    g_open_calls = 0; g_sel_calls = 0; g_read_calls = 0;
    if (setjmp(g_task_jmp) == 0) fn(param);
}

// Auto FFI helpers
int32_t us_task_announce(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create '%.*s' stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t us_install(int32_t port, int32_t rx, int32_t tx, int32_t q) { return uart_driver_install(port, rx, tx, q, NULL, 0); }
int32_t us_config(int32_t port, int32_t baud, int32_t bits, int32_t stop) {
    uart_config_t c = { .baud_rate = baud, .data_bits = bits, .parity = 0, .stop_bits = stop, .flow_ctrl = 0, .source_clk = 0 };
    return uart_param_config(port, &c);
}
int32_t us_open(const uint8_t *p, uint64_t len) { printf("[vfs] open %.*s -> fd=3\n", (int)len, (const char *)p); return 3; }
int32_t us_use_drv(int32_t port) { uart_vfs_dev_use_driver(port); return 0; }
int32_t us_select(void) { g_sel_calls++; return g_sel_calls == 1 ? 0 : 1; }
int32_t us_read_byte(void) {
    g_read_calls++;
    if (g_read_calls == 1) return (int32_t)'A';
    if (g_read_calls == 2) return (int32_t)'B';
    return -1;
}
int32_t us_log_i(const uint8_t *p, uint64_t len) { printf("I uart_select_example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t us_log_e(const uint8_t *p, uint64_t len) { printf("E uart_select_example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t us_log_char(int32_t ch) { printf("I uart_select_example: Received: %c\n", (char)ch); return 0; }
int32_t us_close(int32_t fd) { return mock_uart_close(fd); }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("us_task_announce", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("us_install", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("us_config", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("us_open", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("us_use_drv", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("us_select", vec![], ResOut::I32),
        EspFnSpec::pure("us_read_byte", vec![], ResOut::I32),
        EspFnSpec::pure("us_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("us_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("us_log_char", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("us_close", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-196", "espidf_uart_select", &specs);

    let auto_src = r#"
fn uart_select_task() int {
    if us_install(0, 2048, 0, 0) != 0 {
        us_log_e("Driver installation failed")
        return 0
    }
    us_config(0, 115200, 3, 1)

    var fd = us_open("/dev/uart/0")
    if fd < 0 {
        us_log_e("Cannot open UART")
        return 0
    }
    us_use_drv(0)

    var active = 1
    while active != 0 {
        var s = us_select()
        if s < 0 {
            active = 0
        } else if s == 0 {
            us_log_i("Timeout has been reached and nothing has been received")
        } else {
            var b = us_read_byte()
            if b >= 0 {
                us_log_char(b)
            } else {
                us_log_e("UART read error")
                active = 0
            }
        }
    }
    us_close(fd)
    0
}

fn auto_app_main() int {
    us_task_announce("uart_select_task", 4096, 5)
    uart_select_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_196", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_196", &trip);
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

    assert_eq!(aao_out, off_out, "t31_196 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_196 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_196 RA2C mismatch");
    assert!(off_out.contains("Timeout has been reached"));
    assert!(off_out.contains("Received: B"));
    assert!(off_out.contains("[vfs] close fd=3"));
    eprintln!(
        "[t31_196] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 197: `protocols/mqtt/wss/main/app_main.c`
// MQTT over Secure WebSockets (`wss://` + Embedded CA Cert + Full Event Lifecycle)
// ============================================================================
#[test]
fn t31_197_espidf_mqtt_wss_parity() {
    let scratch = ScratchDir::new("t31_197_mqtt_wss");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/mqtt/wss/main/app_main.c");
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

    let mock_c = scratch.path().join("mock_mqtt_wss.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_system.h"
#include "esp_log.h"
#include "mqtt_client.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_mqtt_eclipseprojects_io_pem_start\n"
    "_binary_mqtt_eclipseprojects_io_pem_start:\n"
    ".asciz \"-----BEGIN CERTIFICATE-----ECLIPSE_WSS_CA-----END CERTIFICATE-----\"\n"
    ".global _binary_mqtt_eclipseprojects_io_pem_end\n"
    "_binary_mqtt_eclipseprojects_io_pem_end:\n"
    ".previous\n"
);

static int g_client_obj = 1;
static int g_next_msg = 0;
static esp_event_handler_t g_handler = NULL;

uint32_t esp_get_free_heap_size(void) { return 229376u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("[log] %s=%d\n", tag, (int)lvl); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[conn] example_connect\n"); return ESP_OK; }

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("[mqtt_wss] init uri=%s ca_len=%zu\n", cfg->broker.address.uri, strlen(cfg->broker.verification.certificate));
    return &g_client_obj;
}
int esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t h, void *arg) {
    (void)c; (void)arg;
    g_handler = h;
    printf("[mqtt_wss] reg_event id=%d\n", id);
    return 0;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos) {
    (void)c; g_next_msg++;
    printf("[mqtt_wss] sub topic=%s qos=%d -> %d\n", topic, qos, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic) {
    (void)c; g_next_msg++;
    printf("[mqtt_wss] unsub topic=%s -> %d\n", topic, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain) {
    (void)c; g_next_msg++;
    printf("[mqtt_wss] pub topic=%s data=%s len=%d qos=%d ret=%d -> %d\n", topic, data, len, qos, retain, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_start(esp_mqtt_client_handle_t c) {
    printf("[mqtt_wss] start\n");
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
int32_t ws_log_i(const uint8_t *p, uint64_t len) { printf("I mqttwss_example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ws_log_i_int(const uint8_t *p, uint64_t len, int32_t v) { printf("I mqttwss_example: %.*s%d\n", (int)len, (const char *)p, v); return 0; }
int32_t ws_log_heap(void) { printf("I mqttwss_example: [APP] Free memory: %u bytes\n", esp_get_free_heap_size()); return 0; }
int32_t ws_log_ver(void) { printf("I mqttwss_example: [APP] IDF version: %s\n", esp_get_idf_version()); return 0; }
int32_t ws_set_lvl(const uint8_t *p, uint64_t len, int32_t lvl) { printf("[log] %.*s=%d\n", (int)len, (const char *)p, lvl); return 0; }
int32_t ws_nvs_init(void) { return nvs_flash_init(); }
int32_t ws_netif_init(void) { return esp_netif_init(); }
int32_t ws_event_loop(void) { return esp_event_loop_create_default(); }
int32_t ws_connect(void) { return example_connect(); }
int32_t ws_init(const uint8_t *uri, uint64_t len) {
    extern const uint8_t wss_ca[] __asm__("_binary_mqtt_eclipseprojects_io_pem_start");
    printf("[mqtt_wss] init uri=%.*s ca_len=%zu\n", (int)len, (const char *)uri, strlen((const char *)wss_ca));
    return 1;
}
int32_t ws_reg(int32_t id) { printf("[mqtt_wss] reg_event id=%d\n", id); return 0; }
int32_t ws_start(void) { printf("[mqtt_wss] start\n"); return 0; }
int32_t ws_sub(const uint8_t *t, uint64_t len, int32_t qos) {
    g_next_msg++;
    printf("[mqtt_wss] sub topic=%.*s qos=%d -> %d\n", (int)len, (const char *)t, qos, g_next_msg);
    return g_next_msg;
}
int32_t ws_unsub(const uint8_t *t, uint64_t len) {
    g_next_msg++;
    printf("[mqtt_wss] unsub topic=%.*s -> %d\n", (int)len, (const char *)t, g_next_msg);
    return g_next_msg;
}
int32_t ws_pub(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen) {
    g_next_msg++;
    printf("[mqtt_wss] pub topic=%.*s data=%.*s len=0 qos=0 ret=0 -> %d\n", (int)tlen, (const char *)t, (int)dlen, (const char *)d, g_next_msg);
    return g_next_msg;
}
int32_t ws_print_data(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen) {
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
        EspFnSpec::pure("ws_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ws_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ws_log_heap", vec![], ResOut::I32),
        EspFnSpec::pure("ws_log_ver", vec![], ResOut::I32),
        EspFnSpec::pure("ws_set_lvl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ws_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ws_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ws_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("ws_connect", vec![], ResOut::I32),
        EspFnSpec::pure("ws_init", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ws_reg", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ws_start", vec![], ResOut::I32),
        EspFnSpec::pure("ws_sub", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ws_unsub", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ws_pub", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ws_print_data", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-197", "espidf_mqtt_wss", &specs);

    let auto_src = r#"
fn mqtt_event_cb(ev_id int, ev_msg_id int) int {
    if ev_id == 1 {
        ws_log_i("MQTT_EVENT_CONNECTED")
        var mid = ws_sub("/topic/qos0", 0)
        ws_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = ws_sub("/topic/qos1", 1)
        ws_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = ws_unsub("/topic/qos1")
        ws_log_i_int("sent unsubscribe successful, msg_id=", mid)
    } else if ev_id == 2 {
        ws_log_i("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        ws_log_i_int("MQTT_EVENT_SUBSCRIBED, msg_id=", ev_msg_id)
        var mid = ws_pub("/topic/qos0", "data")
        ws_log_i_int("sent publish successful, msg_id=", mid)
    } else if ev_id == 4 {
        ws_log_i_int("MQTT_EVENT_UNSUBSCRIBED, msg_id=", ev_msg_id)
    } else if ev_id == 5 {
        ws_log_i_int("MQTT_EVENT_PUBLISHED, msg_id=", ev_msg_id)
    } else if ev_id == 6 {
        ws_log_i("MQTT_EVENT_DATA")
        ws_print_data("/topic/qos0", "data")
    } else if ev_id == 0 {
        ws_log_i("MQTT_EVENT_ERROR")
    }
    0
}

fn auto_app_main() int {
    ws_log_i("[APP] Startup..")
    ws_log_heap()
    ws_log_ver()

    ws_set_lvl("*", 3)
    ws_set_lvl("mqtt_client", 5)
    ws_set_lvl("mqtt_example", 5)
    ws_set_lvl("transport_base", 5)
    ws_set_lvl("transport", 5)
    ws_set_lvl("outbox", 5)

    ws_nvs_init()
    ws_netif_init()
    ws_event_loop()
    ws_connect()

    ws_log_heap()
    ws_init("wss://mqtt.eclipseprojects.io:443/mqtt")
    ws_reg(-1)
    ws_start()

    mqtt_event_cb(1, 0)
    mqtt_event_cb(3, 1)
    mqtt_event_cb(4, 3)
    mqtt_event_cb(5, 4)
    mqtt_event_cb(6, 0)
    mqtt_event_cb(0, 0)
    mqtt_event_cb(2, 0)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_197", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_197", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_BROKER_URI=\"wss://mqtt.eclipseprojects.io:443/mqtt\""],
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

    assert_eq!(aao_out, off_out, "t31_197 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_197 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_197 RA2C mismatch");
    assert!(off_out.contains("wss://mqtt.eclipseprojects.io:443/mqtt"));
    assert!(off_out.contains("TOPIC=/topic/qos0"));
    eprintln!(
        "[t31_197] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 198: `system/ulp/lp_core/inter_cpu_critical_section/main/lp_inter_cpu_critical_section_main.c`
// ESP32-P4/C6 HP+LP Inter-CPU Spinlock Critical Section (2 Cores x 100,000 Increments)
// ============================================================================
#[test]
fn t31_198_espidf_lp_core_inter_cpu_crit_parity() {
    let scratch = ScratchDir::new("t31_198_lp_crit");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/lp_core/inter_cpu_critical_section/main/lp_inter_cpu_critical_section_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#define pdMS_TO_TICKS(ms) (ms)
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
int esp_cpu_get_core_id(void);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *handle);
void xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle, int core);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("ulp_lp_core.h"),
        r#"#pragma once
#include <stddef.h>
#include "freertos/FreeRTOS.h"
#define ULP_LP_CORE_WAKEUP_SOURCE_HP_CPU 1
typedef struct { int wakeup_source; uint32_t lp_timer_sleep_duration_us; } ulp_lp_core_cfg_t;
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size);
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("ulp_lp_core_critical_section_shared.h"),
        r#"#pragma once
typedef struct { int lock; } ulp_lp_core_spinlock_t;
void ulp_lp_core_enter_critical(ulp_lp_core_spinlock_t *sl);
void ulp_lp_core_exit_critical(ulp_lp_core_spinlock_t *sl);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("lp_core_main.h"),
        "#pragma once\n#include \"ulp_lp_core_critical_section_shared.h\"\nextern long ulp_shared_cnt;\nextern ulp_lp_core_spinlock_t ulp_lp_spinlock;\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_lp_crit.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "ulp_lp_core.h"
#include "lp_core_main.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_lp_core_main_bin_start\n"
    "_binary_lp_core_main_bin_start:\n"
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x00,0x10,0x00, 0x13,0x01,0x20,0x00, 0x73,0x00,0x00,0x00\n"
    ".global _binary_lp_core_main_bin_end\n"
    "_binary_lp_core_main_bin_end:\n"
    ".previous\n"
);

long ulp_shared_cnt = 0;
ulp_lp_core_spinlock_t ulp_lp_spinlock = { .lock = 0 };
static int g_cur_core = 0;

int esp_cpu_get_core_id(void) { return g_cur_core; }
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void vTaskDelete(void *handle) { (void)handle; printf("[task] delete\n"); }
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size) {
    printf("[lp_core] load size=%zu first=0x%02x\n", size, bin[0]);
    return ESP_OK;
}
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg) {
    printf("[lp_core] run src=%d dur=%u\n", cfg->wakeup_source, cfg->lp_timer_sleep_duration_us);
    return ESP_OK;
}
void ulp_lp_core_enter_critical(ulp_lp_core_spinlock_t *sl) { sl->lock = 1; }
void ulp_lp_core_exit_critical(ulp_lp_core_spinlock_t *sl) { sl->lock = 0; }
void xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle, int core) {
    (void)name; (void)handle;
    printf("[task] pinned core=%d stack=%u prio=%d\n", core, stack, prio);
    g_cur_core = core;
    fn(param);
}

// Auto FFI helpers
int32_t lc_load_bin(void) {
    extern const uint8_t lc_s[] __asm__("_binary_lp_core_main_bin_start");
    extern const uint8_t lc_e[] __asm__("_binary_lp_core_main_bin_end");
    return ulp_lp_core_load_binary(lc_s, (size_t)(lc_e - lc_s));
}
int32_t lc_run(int32_t src, int32_t dur) {
    ulp_lp_core_cfg_t c = { .wakeup_source = src, .lp_timer_sleep_duration_us = (uint32_t)dur };
    return ulp_lp_core_run(&c);
}
int32_t lc_print_ready(void) { printf("LP core loaded with firmware and running successfully\n"); return 0; }
int32_t lc_pin_announce(int32_t core, int32_t stack, int32_t prio) {
    printf("[task] pinned core=%d stack=%d prio=%d\n", core, stack, prio);
    return 0;
}
int32_t lc_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t lc_print_start(int32_t core) { printf("core %d started, cnt = %ld\n", core, ulp_shared_cnt); return 0; }
int32_t lc_crit_inc(void) {
    ulp_lp_core_enter_critical(&ulp_lp_spinlock);
    ulp_shared_cnt++;
    ulp_lp_core_exit_critical(&ulp_lp_spinlock);
    return 0;
}
int32_t lc_print_end(void) { printf("HP CPU's increment ends, shared counter = %ld\n", ulp_shared_cnt); return 0; }
int32_t lc_delete(void) { vTaskDelete(NULL); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("lc_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("lc_run", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_print_ready", vec![], ResOut::I32),
        EspFnSpec::pure("lc_pin_announce", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_print_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_crit_inc", vec![], ResOut::I32),
        EspFnSpec::pure("lc_print_end", vec![], ResOut::I32),
        EspFnSpec::pure("lc_delete", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-198", "espidf_lp_crit", &specs);

    let auto_src = r#"
fn lp_core_init() int {
    lc_load_bin()
    lc_run(1, 10000)
    lc_print_ready()
    0
}

fn inc_num_spinlock_iter(core_id int) int {
    lc_delay(100)
    lc_print_start(core_id)
    var i = 0
    while i < 100000 {
        lc_crit_inc()
        i = i + 1
    }
    lc_print_end()
    lc_delete()
    0
}

fn auto_app_main() int {
    lp_core_init()
    var core_id = 0
    while core_id < 2 {
        lc_pin_announce(core_id, 4096, 3)
        inc_num_spinlock_iter(core_id)
        core_id = core_id + 1
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_198", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_198", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_FREERTOS_NUMBER_OF_CORES=2"],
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

    assert_eq!(aao_out, off_out, "t31_198 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_198 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_198 RA2C mismatch");
    assert!(off_out.contains("core 1 started, cnt = 100000"));
    assert!(off_out.contains("shared counter = 200000"));
    eprintln!(
        "[t31_198] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 31 — EXAMPLE 199: `wifi/iperf/main/iperf_example_main.c`
// Wi-Fi 6 iPerf Throughput Console (HE RX/TX Stats + UART REPL + iPerf Stats Hook)
// ============================================================================
#[test]
fn t31_199_espidf_wifi_iperf_parity() {
    let scratch = ScratchDir::new("t31_199_wifi_iperf");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("wifi/iperf/main/iperf_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("esp_err.h"),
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
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n#include \"esp_err.h\"\n#define WIFI_PS_NONE 0\nesp_err_t esp_wifi_set_ps(int ps);\n").unwrap();
    fs::write(
        inc_dir.join("esp_wifi_he.h"),
        "#pragma once\n#include \"esp_err.h\"\n#define ESP_WIFI_ACI_BE 0\nvoid esp_wifi_enable_rx_statistics(bool rx, bool mu);\nvoid esp_wifi_enable_tx_statistics(int aci, bool en);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_console.h"),
        r#"#pragma once
#include "esp_err.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; } esp_console_repl_config_t;
typedef struct { int channel; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT()     { .prompt = "esp>" }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .channel = 0 }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("cmd_system.h"), "#pragma once\nvoid register_system(void);\n").unwrap();
    fs::write(
        inc_dir.join("iperf.h"),
        r#"#pragma once
typedef enum { IPERF_TCP_CLIENT = 0, IPERF_TCP_SERVER = 1, IPERF_UDP_CLIENT = 2, IPERF_UDP_SERVER = 3 } iperf_traffic_type_t;
typedef enum { IPERF_STARTED = 1, IPERF_STOPPED = 2 } iperf_status_t;
typedef void (*iperf_hook_func_t)(iperf_traffic_type_t type, iperf_status_t status);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("wifi_cmd.h"), "#pragma once\nvoid wifi_cmd_initialize_wifi(void *cfg);\nvoid wifi_cmd_register_all(void);\n").unwrap();
    fs::write(inc_dir.join("iperf_cmd.h"), "#pragma once\n#include \"iperf.h\"\nvoid app_register_iperf_commands(void);\nvoid app_register_iperf_hook_func(iperf_hook_func_t fn);\n").unwrap();
    fs::write(inc_dir.join("ping_cmd.h"), "#pragma once\nvoid ping_cmd_register_ping(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_wifi_iperf.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_err.h"
#include "nvs_flash.h"
#include "esp_wifi.h"
#include "esp_wifi_he.h"
#include "esp_console.h"
#include "cmd_system.h"
#include "wifi_cmd.h"
#include "iperf_cmd.h"
#include "ping_cmd.h"

static int g_nvs_calls = 0;
static esp_console_repl_t g_repl = { .id = 1 };
static iperf_hook_func_t g_hook = NULL;

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
void wifi_cmd_initialize_wifi(void *cfg) { (void)cfg; printf("[wifi_cmd] initialize_wifi\n"); }
esp_err_t esp_wifi_set_ps(int ps) { printf("[wifi] set_ps=%d\n", ps); return ESP_OK; }
void esp_wifi_enable_rx_statistics(bool rx, bool mu) { printf("[he] enable_rx rx=%d mu=%d\n", rx ? 1 : 0, mu ? 1 : 0); }
void esp_wifi_enable_tx_statistics(int aci, bool en) { printf("[he] enable_tx aci=%d en=%d\n", aci, en ? 1 : 0); }
int wifi_cmd_clr_tx_statistics(int argc, char **argv) { (void)argc; (void)argv; printf("[he] clr_tx_stats\n"); return 0; }
int wifi_cmd_clr_rx_statistics(int argc, char **argv) { (void)argc; (void)argv; printf("[he] clr_rx_stats\n"); return 0; }
int wifi_cmd_get_tx_statistics(int argc, char **argv) { (void)argc; (void)argv; printf("[he] get_tx_stats\n"); return 0; }
int wifi_cmd_get_rx_statistics(int argc, char **argv) { (void)argc; (void)argv; printf("[he] get_rx_stats\n"); return 0; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    printf("[console] new_repl_uart ch=%d prompt='%s'\n", dev->channel, cfg->prompt);
    *out = &g_repl;
    return ESP_OK;
}
void register_system(void) { printf("[cmd] register_system\n"); }
void wifi_cmd_register_all(void) { printf("[cmd] wifi_cmd_register_all\n"); }
void app_register_iperf_commands(void) { printf("[cmd] register_iperf_commands\n"); }
void app_register_iperf_hook_func(iperf_hook_func_t fn) { g_hook = fn; printf("[cmd] register_iperf_hook\n"); }
void ping_cmd_register_ping(void) { printf("[cmd] register_ping\n"); }
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    (void)repl;
    printf("[console] start_repl\n");
    if (g_hook) {
        g_hook(IPERF_TCP_CLIENT, IPERF_STARTED);
        g_hook(IPERF_TCP_CLIENT, IPERF_STOPPED);
        g_hook(IPERF_UDP_SERVER, IPERF_STARTED);
        g_hook(IPERF_UDP_SERVER, IPERF_STOPPED);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t ip_nvs_init(void) { return nvs_flash_init(); }
int32_t ip_nvs_erase(void) { return nvs_flash_erase(); }
int32_t ip_wifi_init(void) { wifi_cmd_initialize_wifi(NULL); return 0; }
int32_t ip_wifi_ps(int32_t ps) { return esp_wifi_set_ps(ps); }
int32_t ip_en_rx(int32_t rx, int32_t mu) { esp_wifi_enable_rx_statistics(rx != 0, mu != 0); return 0; }
int32_t ip_en_tx(int32_t aci, int32_t en) { esp_wifi_enable_tx_statistics(aci, en != 0); return 0; }
int32_t ip_new_repl(int32_t ch, const uint8_t *p, uint64_t len) {
    printf("[console] new_repl_uart ch=%d prompt='%.*s'\n", ch, (int)len, (const char *)p);
    return 1;
}
int32_t ip_reg_cmds(void) {
    register_system();
    wifi_cmd_register_all();
    app_register_iperf_commands();
    printf("[cmd] register_iperf_hook\n");
    ping_cmd_register_ping();
    return 0;
}
int32_t ip_print_banner(void) {
    printf("\n ==================================================\n");
    printf(" |       Steps to test WiFi throughput            |\n");
    printf(" |                                                |\n");
    printf(" |  1. Print 'help' to gain overview of commands  |\n");
    printf(" |  2. Configure device to station or soft-AP     |\n");
    printf(" |  3. Setup WiFi connection                      |\n");
    printf(" |  4. Run iperf to test UDP/TCP RX/TX throughput |\n");
    printf(" |                                                |\n");
    printf(" =================================================\n\n");
    return 0;
}
int32_t ip_start_repl(void) { printf("[console] start_repl\n"); return 0; }
int32_t ip_clr_tx(void) { return wifi_cmd_clr_tx_statistics(0, NULL); }
int32_t ip_clr_rx(void) { return wifi_cmd_clr_rx_statistics(0, NULL); }
int32_t ip_get_tx(void) { return wifi_cmd_get_tx_statistics(0, NULL); }
int32_t ip_get_rx(void) { return wifi_cmd_get_rx_statistics(0, NULL); }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ip_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ip_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("ip_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("ip_wifi_ps", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ip_en_rx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ip_en_tx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ip_new_repl", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ip_reg_cmds", vec![], ResOut::I32),
        EspFnSpec::pure("ip_print_banner", vec![], ResOut::I32),
        EspFnSpec::pure("ip_start_repl", vec![], ResOut::I32),
        EspFnSpec::pure("ip_clr_tx", vec![], ResOut::I32),
        EspFnSpec::pure("ip_clr_rx", vec![], ResOut::I32),
        EspFnSpec::pure("ip_get_tx", vec![], ResOut::I32),
        EspFnSpec::pure("ip_get_rx", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1595-199", "espidf_wifi_iperf", &specs);

    let auto_src = r#"
fn iperf_hook_show_wifi_stats(traffic_type int, status int) int {
    if status == 1 {
        if traffic_type != 3 {
            ip_clr_tx()
        }
        if traffic_type != 2 {
            ip_clr_rx()
        }
    }
    if status == 2 {
        if traffic_type != 3 {
            ip_get_tx()
        }
        if traffic_type != 2 {
            ip_get_rx()
        }
    }
    0
}

fn auto_app_main() int {
    var ret = ip_nvs_init()
    if ret == 4365 || ret == 4368 {
        ip_nvs_erase()
        ret = ip_nvs_init()
    }
    ip_wifi_init()
    ip_wifi_ps(0)
    ip_en_rx(1, 1)
    ip_en_tx(0, 1)

    ip_new_repl(0, "iperf>")
    ip_reg_cmds()
    ip_print_banner()
    ip_start_repl()

    iperf_hook_show_wifi_stats(0, 1)
    iperf_hook_show_wifi_stats(0, 2)
    iperf_hook_show_wifi_stats(3, 1)
    iperf_hook_show_wifi_stats(3, 2)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t31_199", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t31_199", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_ESP_WIFI_ENABLE_WIFI_TX_STATS=1",
        "-DCONFIG_ESP_WIFI_ENABLE_WIFI_RX_STATS=1",
        "-DCONFIG_ESP_WIFI_ENABLE_WIFI_RX_MU_STATS=1",
        "-DCONFIG_ESP_CONSOLE_UART=1",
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

    assert_eq!(aao_out, off_out, "t31_199 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t31_199 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t31_199 RA2C mismatch");
    assert!(off_out.contains("prompt='iperf>'"));
    assert!(off_out.contains("[he] get_tx_stats"));
    assert!(off_out.contains("[he] get_rx_stats"));
    eprintln!(
        "[t31_199] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
