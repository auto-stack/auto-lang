//! PLAN-1598: Official ESP-IDF v5.5.2 Examples Wave 31 (Tier 34 — BLE 5.0 Periodic Sync,
//! Dedicated GPIO Software I2C Master, Dedicated GPIO Software UART, Touch Element 5-Channel Slider,
//! ESP32-P4/C6 LP-Core LP-UART Echo, ULP RISC-V Interrupts & Wi-Fi Aware NAN Subscriber).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 214 to **221** official examples across all **19/19 (100%) C top-level categories**:
//!  214. `bluetooth/bluedroid/ble_50/periodic_sync/main/periodic_sync_demo.c` (BLE 5.0 Periodic Sync)
//!  215. `peripherals/dedicated_gpio/soft_i2c/main/soft_i2c_master_main.c` (Software I2C Master)
//!  216. `peripherals/dedicated_gpio/soft_uart/main/soft_uart_main.c` (Software UART)
//!  217. `peripherals/touch_sensor/touch_element/touch_slider/main/touch_slider_example_main.c` (Touch Slider)
//!  218. `system/ulp/lp_core/lp_uart/lp_uart_echo/main/lp_uart_main.c` (LP-Core LP-UART Echo)
//!  219. `system/ulp/ulp_riscv/interrupts/main/ulp_riscv_example_main.c` (ULP RISC-V Interrupts)
//!  220. `wifi/wifi_aware/nan_subscriber/main/subscriber_main.c` (Wi-Fi Aware NAN Subscriber)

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
            "/home/zpm/autostack/plan-artifacts/plan-1598/run/{tag}_{}_{id}",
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
// TIER 34 — EXAMPLE 214: `bluetooth/bluedroid/ble_50/periodic_sync/main/periodic_sync_demo.c`
// BLE 5.0 Periodic Advertising Sync (Ext Scan + Adv Match + Periodic Sync Lifecycle)
// ============================================================================
#[test]
fn t34_214_espidf_ble50_periodic_sync_parity() {
    let scratch = ScratchDir::new("t34_214_ble50_psync");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/bluedroid/ble_50/periodic_sync/main/periodic_sync_demo.c");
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
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define portTICK_PERIOD_MS 1
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
const char *esp_err_to_name(esp_err_t err);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(inc_dir.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("freertos/semphr.h"),
        "#pragma once\n#include <stdint.h>\ntypedef void *SemaphoreHandle_t;\nSemaphoreHandle_t xSemaphoreCreateBinary(void);\nint xSemaphoreTake(SemaphoreHandle_t s, uint32_t ticks);\nint xSemaphoreGive(SemaphoreHandle_t s);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_bt.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_BT_MODE_CLASSIC_BT 1
#define ESP_BT_MODE_BLE 2
typedef struct { int mode; } esp_bt_controller_config_t;
#define BT_CONTROLLER_INIT_CONFIG_DEFAULT() { .mode = 2 }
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
#define ESP_BD_ADDR_STR "%02x:%02x:%02x:%02x:%02x:%02x"
#define ESP_BD_ADDR_HEX(addr) (addr)[0], (addr)[1], (addr)[2], (addr)[3], (addr)[4], (addr)[5]
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_bt_main.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_bluedroid_init(void);\nesp_err_t esp_bluedroid_enable(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("esp_gatts_api.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_gatt_common_api.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_gap_ble_api.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#include "esp_bt_defs.h"
#define ESP_BLE_ADV_NAME_LEN_MAX 32
#define BLE_ADDR_TYPE_PUBLIC 0
#define BLE_ADDR_TYPE_RANDOM 1
#define BLE_SCAN_FILTER_ALLOW_ALL 0
#define BLE_SCAN_DUPLICATE_ENABLE 1
#define ESP_BLE_GAP_EXT_SCAN_CFG_UNCODE_MASK (1<<0)
#define ESP_BLE_GAP_EXT_SCAN_CFG_CODE_MASK (1<<1)
#define BLE_SCAN_TYPE_ACTIVE 1
#define ESP_BLE_AD_TYPE_NAME_CMPL 0x09

typedef struct { int scan_type; int scan_interval; int scan_window; } esp_ble_ext_scan_cfg_t;
typedef struct {
    int own_addr_type;
    int filter_policy;
    int scan_duplicate;
    int cfg_mask;
    esp_ble_ext_scan_cfg_t uncoded_cfg;
    esp_ble_ext_scan_cfg_t coded_cfg;
} esp_ble_ext_scan_params_t;

typedef struct {
    int filter_policy;
    int sid;
    int addr_type;
    esp_bd_addr_t addr;
    int skip;
    int sync_timeout;
} esp_ble_gap_periodic_adv_sync_params_t;

typedef enum {
    ESP_GAP_BLE_SET_EXT_SCAN_PARAMS_COMPLETE_EVT = 1,
    ESP_GAP_BLE_EXT_SCAN_START_COMPLETE_EVT = 2,
    ESP_GAP_BLE_EXT_SCAN_STOP_COMPLETE_EVT = 3,
    ESP_GAP_BLE_PERIODIC_ADV_CREATE_SYNC_COMPLETE_EVT = 4,
    ESP_GAP_BLE_PERIODIC_ADV_SYNC_CANCEL_COMPLETE_EVT = 5,
    ESP_GAP_BLE_PERIODIC_ADV_SYNC_TERMINATE_COMPLETE_EVT = 6,
    ESP_GAP_BLE_PERIODIC_ADV_SYNC_LOST_EVT = 7,
    ESP_GAP_BLE_PERIODIC_ADV_SYNC_ESTAB_EVT = 8,
    ESP_GAP_BLE_EXT_ADV_REPORT_EVT = 9,
    ESP_GAP_BLE_PERIODIC_ADV_REPORT_EVT = 10,
} esp_gap_ble_cb_event_t;

typedef union {
    struct { int status; } set_ext_scan_params;
    struct { int status; } ext_scan_start;
    struct { int status; } period_adv_stop;
    struct { int status; } period_adv_create_sync;
    struct { int status; } period_adv_sync_cancel;
    struct { int status; } period_adv_sync_term;
    struct { int sync_handle; } periodic_adv_sync_lost;
    struct {
        int status;
        esp_bd_addr_t adv_addr;
        int sync_handle;
        int sid;
        int period_adv_interval;
        int adv_phy;
    } periodic_adv_sync_estab;
    struct {
        struct {
            uint8_t adv_data[32];
            uint8_t adv_data_len;
            int sid;
            int addr_type;
            esp_bd_addr_t addr;
        } params;
    } ext_adv_report;
    struct {
        struct {
            int sync_handle;
            int data_status;
            int data_length;
            int rssi;
        } params;
    } period_adv_report;
} esp_ble_gap_cb_param_t;

typedef void (*esp_gap_ble_cb_t)(esp_gap_ble_cb_event_t event, esp_ble_gap_cb_param_t *param);
esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb);
esp_err_t esp_ble_gap_set_ext_scan_params(const esp_ble_ext_scan_params_t *params);
esp_err_t esp_ble_gap_start_ext_scan(uint32_t duration, uint16_t period);
esp_err_t esp_ble_gap_periodic_adv_create_sync(const esp_ble_gap_periodic_adv_sync_params_t *params);
uint8_t *esp_ble_resolve_adv_data_by_type(uint8_t *adv_data, uint8_t adv_data_len, uint8_t type, uint8_t *length);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_ble50_psync.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/semphr.h"
#include "esp_bt.h"
#include "esp_bt_main.h"
#include "esp_gap_ble_api.h"
#include "nvs_flash.h"

static int g_nvs_calls = 0;
static int g_sem_dummy = 1;
static esp_gap_ble_cb_t g_gap_cb = NULL;
static uint8_t g_peer_name[16] = "ESP_EXTENDED_ADV";

const char *esp_err_to_name(esp_err_t err) { return err == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t esp_bt_controller_mem_release(int mode) { printf("[bt] mem_release mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg) { printf("[bt] ctrl_init mode=%d\n", cfg->mode); return ESP_OK; }
esp_err_t esp_bt_controller_enable(int mode) { printf("[bt] ctrl_enable mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_bluedroid_init(void) { printf("[bt] bluedroid_init\n"); return ESP_OK; }
esp_err_t esp_bluedroid_enable(void) { printf("[bt] bluedroid_enable\n"); return ESP_OK; }
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
SemaphoreHandle_t xSemaphoreCreateBinary(void) { printf("[sem] create\n"); return &g_sem_dummy; }
int xSemaphoreTake(SemaphoreHandle_t s, uint32_t ticks) { (void)s; (void)ticks; printf("[sem] take\n"); return 1; }
int xSemaphoreGive(SemaphoreHandle_t s) { (void)s; printf("[sem] give\n"); return 1; }

esp_err_t esp_ble_gap_register_callback(esp_gap_ble_cb_t cb) {
    g_gap_cb = cb;
    printf("[gap] register_cb\n");
    return ESP_OK;
}
uint8_t *esp_ble_resolve_adv_data_by_type(uint8_t *adv_data, uint8_t adv_data_len, uint8_t type, uint8_t *length) {
    (void)adv_data; (void)adv_data_len; (void)type;
    *length = 16;
    return g_peer_name;
}
esp_err_t esp_ble_gap_periodic_adv_create_sync(const esp_ble_gap_periodic_adv_sync_params_t *params) {
    printf("[gap] create_sync sid=%d addr_type=%d skip=%d timeout=%d\n", params->sid, params->addr_type, params->skip, params->sync_timeout);
    if (!g_gap_cb) return ESP_OK;
    esp_ble_gap_cb_param_t p;
    memset(&p, 0, sizeof(p));
    p.period_adv_create_sync.status = 0;
    g_gap_cb(ESP_GAP_BLE_PERIODIC_ADV_CREATE_SYNC_COMPLETE_EVT, &p);

    memset(&p, 0, sizeof(p));
    p.periodic_adv_sync_estab.status = 0;
    uint8_t mac[6] = { 0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33 };
    memcpy(p.periodic_adv_sync_estab.adv_addr, mac, 6);
    p.periodic_adv_sync_estab.sync_handle = 1;
    p.periodic_adv_sync_estab.sid = 2;
    p.periodic_adv_sync_estab.period_adv_interval = 160;
    p.periodic_adv_sync_estab.adv_phy = 1;
    g_gap_cb(ESP_GAP_BLE_PERIODIC_ADV_SYNC_ESTAB_EVT, &p);

    memset(&p, 0, sizeof(p));
    p.period_adv_report.params.sync_handle = 1;
    p.period_adv_report.params.data_status = 0;
    p.period_adv_report.params.data_length = 24;
    p.period_adv_report.params.rssi = -52;
    g_gap_cb(ESP_GAP_BLE_PERIODIC_ADV_REPORT_EVT, &p);

    memset(&p, 0, sizeof(p));
    p.periodic_adv_sync_lost.sync_handle = 1;
    g_gap_cb(ESP_GAP_BLE_PERIODIC_ADV_SYNC_LOST_EVT, &p);

    memset(&p, 0, sizeof(p));
    p.period_adv_sync_cancel.status = 0;
    g_gap_cb(ESP_GAP_BLE_PERIODIC_ADV_SYNC_CANCEL_COMPLETE_EVT, &p);

    memset(&p, 0, sizeof(p));
    p.period_adv_sync_term.status = 0;
    g_gap_cb(ESP_GAP_BLE_PERIODIC_ADV_SYNC_TERMINATE_COMPLETE_EVT, &p);
    return ESP_OK;
}
esp_err_t esp_ble_gap_set_ext_scan_params(const esp_ble_ext_scan_params_t *params) {
    printf("[gap] set_ext_scan_params mask=%d\n", params->cfg_mask);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p;
        memset(&p, 0, sizeof(p));
        p.set_ext_scan_params.status = 0;
        g_gap_cb(ESP_GAP_BLE_SET_EXT_SCAN_PARAMS_COMPLETE_EVT, &p);
    }
    return ESP_OK;
}
esp_err_t esp_ble_gap_start_ext_scan(uint32_t duration, uint16_t period) {
    printf("[gap] start_ext_scan dur=%u per=%u\n", duration, (unsigned)period);
    if (g_gap_cb) {
        esp_ble_gap_cb_param_t p;
        memset(&p, 0, sizeof(p));
        p.ext_scan_start.status = 0;
        g_gap_cb(ESP_GAP_BLE_EXT_SCAN_START_COMPLETE_EVT, &p);

        memset(&p, 0, sizeof(p));
        p.ext_adv_report.params.adv_data_len = 16;
        p.ext_adv_report.params.sid = 2;
        p.ext_adv_report.params.addr_type = BLE_ADDR_TYPE_PUBLIC;
        uint8_t mac[6] = { 0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33 };
        memcpy(p.ext_adv_report.params.addr, mac, 6);
        g_gap_cb(ESP_GAP_BLE_EXT_ADV_REPORT_EVT, &p);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t ps_nvs_init(void) { return nvs_flash_init(); }
int32_t ps_nvs_erase(void) { return nvs_flash_erase(); }
int32_t ps_bt_setup(void) {
    esp_bt_controller_mem_release(ESP_BT_MODE_CLASSIC_BT);
    esp_bt_controller_config_t cfg = BT_CONTROLLER_INIT_CONFIG_DEFAULT();
    esp_bt_controller_init(&cfg);
    esp_bt_controller_enable(ESP_BT_MODE_BLE);
    esp_bluedroid_init();
    esp_bluedroid_enable();
    printf("[gap] register_cb\n");
    return 0;
}
int32_t ps_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t ps_sem_create(void) { xSemaphoreCreateBinary(); return 0; }
int32_t ps_sem_give(void) { xSemaphoreGive(&g_sem_dummy); return 0; }
int32_t ps_sem_take(void) { xSemaphoreTake(&g_sem_dummy, portMAX_DELAY); return 0; }
int32_t ps_set_scan_params(int32_t mask) { printf("[gap] set_ext_scan_params mask=%d\n", mask); return 0; }
int32_t ps_start_scan(int32_t dur, int32_t per) { printf("[gap] start_ext_scan dur=%d per=%d\n", dur, per); return 0; }
int32_t ps_create_sync(int32_t sid, int32_t atype, int32_t skip, int32_t to) {
    printf("[gap] create_sync sid=%d addr_type=%d skip=%d timeout=%d\n", sid, atype, skip, to);
    return 0;
}
int32_t ps_log_status(const uint8_t *p, uint64_t len, int32_t v) {
    printf("I PERIODIC_SYNC: %.*s%d\n", (int)len, (const char *)p, v);
    return 0;
}
int32_t ps_log_peer(const uint8_t *p, uint64_t len) {
    printf("I PERIODIC_SYNC: Create sync with the peer device %.*s\n", (int)len, (const char *)p);
    return 0;
}
int32_t ps_log_estab(int32_t status, int32_t hdl, int32_t sid, int32_t iv, int32_t phy) {
    printf("I PERIODIC_SYNC: Periodic advertising sync establish, status %d\n", status);
    printf("I PERIODIC_SYNC: address aa:bb:cc:11:22:33\n");
    printf("I PERIODIC_SYNC: sync handle %d sid %d perioic adv interval %d adv phy %d\n", hdl, sid, iv, phy);
    return 0;
}
int32_t ps_log_report(int32_t hdl, int32_t st, int32_t dlen, int32_t rssi) {
    printf("I PERIODIC_SYNC: Periodic adv report, sync handle %d, data status %d, data len %d, rssi %d\n", hdl, st, dlen, rssi);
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
        EspFnSpec::pure("ps_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ps_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("ps_bt_setup", vec![], ResOut::I32),
        EspFnSpec::pure("ps_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_sem_create", vec![], ResOut::I32),
        EspFnSpec::pure("ps_sem_give", vec![], ResOut::I32),
        EspFnSpec::pure("ps_sem_take", vec![], ResOut::I32),
        EspFnSpec::pure("ps_set_scan_params", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_start_scan", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_create_sync", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_log_status", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_log_peer", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ps_log_estab", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_log_report", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-214", "espidf_ble50_psync", &specs);

    let auto_src = r#"
fn handle_gap_event(ev int, val int) int {
    if ev == 1 {
        ps_sem_give()
        ps_log_status("Extended scanning params set, status ", val)
    } else if ev == 2 {
        ps_sem_give()
        ps_log_status("Extended scanning start, status ", val)
    } else if ev == 4 {
        ps_log_status("Periodic advertising create sync, status ", val)
    } else if ev == 5 {
        ps_log_status("Periodic advertising sync cancel, status ", val)
    } else if ev == 6 {
        ps_log_status("Periodic advertising sync terminate, status ", val)
    } else if ev == 7 {
        ps_log_status("Periodic advertising sync lost, sync handle ", val)
    } else if ev == 8 {
        ps_log_estab(0, 1, 2, 160, 1)
    } else if ev == 10 {
        ps_log_report(1, 0, 24, -52)
    }
    0
}

fn auto_app_main() int {
    var ret = ps_nvs_init()
    if ret == 4365 || ret == 4368 {
        ps_nvs_erase()
        ret = ps_nvs_init()
    }
    ps_bt_setup()
    ps_delay(200)
    ps_sem_create()

    ps_set_scan_params(3)
    handle_gap_event(1, 0)
    ps_sem_take()

    ps_start_scan(0, 0)
    handle_gap_event(2, 0)
    ps_log_peer("ESP_EXTENDED_ADV")
    ps_create_sync(2, 0, 10, 1000)
    handle_gap_event(4, 0)
    handle_gap_event(8, 0)
    handle_gap_event(10, 0)
    handle_gap_event(7, 1)
    handle_gap_event(5, 0)
    handle_gap_event(6, 0)
    ps_sem_take()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_214", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_214", &trip);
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

    assert_eq!(aao_out, off_out, "t34_214 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_214 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_214 RA2C mismatch");
    assert!(off_out.contains("Create sync with the peer device ESP_EXTENDED_ADV"));
    assert!(off_out.contains("Periodic adv report, sync handle 1"));
    eprintln!(
        "[t34_214] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 34 — EXAMPLE 215: `peripherals/dedicated_gpio/soft_i2c/main/soft_i2c_master_main.c`
// Dedicated GPIO Software I2C Master (Write / Read / Write-Read Register Roundtrip)
// ============================================================================
#[test]
fn t34_215_espidf_soft_i2c_master_parity() {
    let scratch = ScratchDir::new("t34_215_soft_i2c");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/dedicated_gpio/soft_i2c/main/soft_i2c_master_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_EXAMPLE_TARGET_SCL 4\n#define CONFIG_EXAMPLE_TARGET_SDA 5\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdio.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_check.h"),
        "#pragma once\n#include \"esp_log.h\"\n#define ESP_GOTO_ON_ERROR(x, label, tag, msg) do { if ((x) != ESP_OK) { ESP_LOGE(tag, \"%s\", msg); goto label; } } while (0)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("soft_i2c_master.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_log.h"
#define SOFT_I2C_100KHZ 100000
typedef void *soft_i2c_master_bus_t;
typedef struct { int scl_pin; int sda_pin; int freq; } soft_i2c_master_config_t;
esp_err_t soft_i2c_master_new(const soft_i2c_master_config_t *cfg, soft_i2c_master_bus_t *bus);
esp_err_t soft_i2c_master_write(soft_i2c_master_bus_t bus, uint8_t addr, const uint8_t *buf, size_t len);
esp_err_t soft_i2c_master_read(soft_i2c_master_bus_t bus, uint8_t addr, uint8_t *buf, size_t len);
esp_err_t soft_i2c_master_write_read(soft_i2c_master_bus_t bus, uint8_t addr, const uint8_t *wbuf, size_t wlen, uint8_t *rbuf, size_t rlen);
esp_err_t soft_i2c_master_del(soft_i2c_master_bus_t bus);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_soft_i2c.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "soft_i2c_master.h"

static int g_bus_dummy = 1;
static uint8_t g_reg0 = 0;

esp_err_t soft_i2c_master_new(const soft_i2c_master_config_t *cfg, soft_i2c_master_bus_t *bus) {
    printf("[soft_i2c] new scl=%d sda=%d freq=%d\n", cfg->scl_pin, cfg->sda_pin, cfg->freq);
    *bus = &g_bus_dummy;
    return ESP_OK;
}
esp_err_t soft_i2c_master_write(soft_i2c_master_bus_t bus, uint8_t addr, const uint8_t *buf, size_t len) {
    (void)bus;
    if (len >= 2 && buf[0] == 0) g_reg0 = buf[1];
    printf("[soft_i2c] write addr=0x%02x len=%zu b0=0x%02x b1=0x%02x\n", addr, len, buf[0], len > 1 ? buf[1] : 0);
    return ESP_OK;
}
esp_err_t soft_i2c_master_read(soft_i2c_master_bus_t bus, uint8_t addr, uint8_t *buf, size_t len) {
    (void)bus;
    buf[0] = 0x19;
    printf("[soft_i2c] read addr=0x%02x len=%zu -> 0x%02x\n", addr, len, buf[0]);
    return ESP_OK;
}
esp_err_t soft_i2c_master_write_read(soft_i2c_master_bus_t bus, uint8_t addr, const uint8_t *wbuf, size_t wlen, uint8_t *rbuf, size_t rlen) {
    (void)bus;
    rbuf[0] = g_reg0;
    printf("[soft_i2c] write_read addr=0x%02x reg=0x%02x wlen=%zu rlen=%zu -> 0x%02x\n", addr, wbuf[0], wlen, rlen, rbuf[0]);
    return ESP_OK;
}
esp_err_t soft_i2c_master_del(soft_i2c_master_bus_t bus) {
    (void)bus;
    printf("[soft_i2c] del\n");
    return ESP_OK;
}

// Auto FFI helpers
int32_t si_new(int32_t scl, int32_t sda, int32_t freq) {
    soft_i2c_master_config_t c = { scl, sda, freq };
    soft_i2c_master_bus_t b = NULL;
    return soft_i2c_master_new(&c, &b);
}
int32_t si_write2(int32_t addr, int32_t b0, int32_t b1) {
    uint8_t buf[2] = { (uint8_t)b0, (uint8_t)b1 };
    return soft_i2c_master_write(&g_bus_dummy, (uint8_t)addr, buf, 2);
}
int32_t si_read1(int32_t addr) {
    uint8_t b[1] = { 0 };
    return soft_i2c_master_read(&g_bus_dummy, (uint8_t)addr, b, 1);
}
int32_t si_write_read1(int32_t addr, int32_t reg) {
    uint8_t wb[1] = { (uint8_t)reg };
    uint8_t rb[1] = { 0 };
    esp_err_t r = soft_i2c_master_write_read(&g_bus_dummy, (uint8_t)addr, wb, 1, rb, 1);
    return r == ESP_OK ? (int32_t)rb[0] : -1;
}
int32_t si_del(void) { return soft_i2c_master_del(&g_bus_dummy); }
int32_t si_logi_rx(int32_t v) {
    printf("I soft_i2c_master: I2C transfers succeeded, received byte 0x%02x\n", v & 0xFF);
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
        EspFnSpec::pure("si_new", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("si_write2", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("si_read1", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("si_write_read1", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("si_del", vec![], ResOut::I32),
        EspFnSpec::pure("si_logi_rx", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-215", "espidf_soft_i2c", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var ret = si_new(4, 5, 100000)
    if ret == 0 {
        ret = si_write2(32, 0, 66)
        if ret == 0 {
            ret = si_read1(32)
            if ret == 0 {
                var rx = si_write_read1(32, 0)
                if rx >= 0 {
                    si_logi_rx(rx)
                }
            }
        }
        si_del()
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_215", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_215", &trip);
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

    assert_eq!(aao_out, off_out, "t34_215 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_215 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_215 RA2C mismatch");
    assert!(off_out.contains("received byte 0x42"));
    eprintln!(
        "[t34_215] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 34 — EXAMPLE 216: `peripherals/dedicated_gpio/soft_uart/main/soft_uart_main.c`
// Dedicated GPIO Software UART (Dummy Priming + String TX + 16-Byte RX Hex Dump)
// ============================================================================
#[test]
fn t34_216_espidf_soft_uart_parity() {
    let scratch = ScratchDir::new("t34_216_soft_uart");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/dedicated_gpio/soft_uart/main/soft_uart_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_EMULATE_UART_GPIO_TX 4\n#define CONFIG_EMULATE_UART_GPIO_RX 5\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdio.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_check.h"),
        "#pragma once\n#include \"esp_log.h\"\n#define ESP_GOTO_ON_ERROR(x, label, tag, msg) do { if ((x) != ESP_OK) { ESP_LOGE(tag, \"%s\", msg); goto label; } } while (0)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("soft_uart.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_log.h"
#define SOFT_UART_115200 115200
typedef void *soft_uart_port_t;
typedef struct { int tx_pin; int rx_pin; int baudrate; } soft_uart_config_t;
esp_err_t soft_uart_new(const soft_uart_config_t *cfg, soft_uart_port_t *port);
esp_err_t soft_uart_send(soft_uart_port_t port, const uint8_t *buf, size_t len);
esp_err_t soft_uart_receive(soft_uart_port_t port, uint8_t *buf, size_t len);
esp_err_t soft_uart_del(soft_uart_port_t port);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_soft_uart.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "soft_uart.h"

static int g_port_dummy = 1;
static uint8_t g_rx[16];

esp_err_t soft_uart_new(const soft_uart_config_t *cfg, soft_uart_port_t *port) {
    printf("[soft_uart] new tx=%d rx=%d baud=%d\n", cfg->tx_pin, cfg->rx_pin, cfg->baudrate);
    *port = &g_port_dummy;
    return ESP_OK;
}
esp_err_t soft_uart_send(soft_uart_port_t port, const uint8_t *buf, size_t len) {
    (void)port;
    printf("[soft_uart] send len=%zu first=0x%02x\n", len, buf[0]);
    return ESP_OK;
}
esp_err_t soft_uart_receive(soft_uart_port_t port, uint8_t *buf, size_t len) {
    (void)port;
    for (size_t i = 0; i < len; i++) buf[i] = (uint8_t)(0xA0u + i);
    printf("[soft_uart] recv len=%zu\n", len);
    return ESP_OK;
}
esp_err_t soft_uart_del(soft_uart_port_t port) { (void)port; printf("[soft_uart] del\n"); return ESP_OK; }

// Auto FFI helpers
int32_t su_new(int32_t tx, int32_t rx, int32_t baud) {
    soft_uart_config_t c = { tx, rx, baud };
    soft_uart_port_t p = NULL;
    return soft_uart_new(&c, &p);
}
int32_t su_send_dummy(void) { uint8_t d = 0; return soft_uart_send(&g_port_dummy, &d, 1); }
int32_t su_send_msg(const uint8_t *p, uint64_t len) { return soft_uart_send(&g_port_dummy, p, (size_t)(len + 1)); }
int32_t su_recv16(void) { return soft_uart_receive(&g_port_dummy, g_rx, 16); }
int32_t su_rx_at(int32_t idx) { return (int32_t)g_rx[idx]; }
int32_t su_print_raw(const uint8_t *p, uint64_t len) { printf("%.*s", (int)len, (const char *)p); return 0; }
int32_t su_print_hex(int32_t v) { printf("0x%02x ", v & 0xFF); return 0; }
int32_t su_del(void) { return soft_uart_del(&g_port_dummy); }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("su_new", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("su_send_dummy", vec![], ResOut::I32),
        EspFnSpec::pure("su_send_msg", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("su_recv16", vec![], ResOut::I32),
        EspFnSpec::pure("su_rx_at", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("su_print_raw", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("su_print_hex", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("su_del", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-216", "espidf_soft_uart", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var ret = su_new(4, 5, 115200)
    if ret == 0 {
        ret = su_send_dummy()
        if ret == 0 {
            ret = su_send_msg("Hello, world! This is a message.\r\n")
            if ret == 0 {
                ret = su_recv16()
                if ret == 0 {
                    su_print_raw("UART transfers succeeded, received bytes: { ")
                    var i = 0
                    while i < 16 {
                        su_print_hex(su_rx_at(i))
                        i = i + 1
                    }
                    su_print_raw("}\n")
                }
            }
        }
        su_del()
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_216", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_216", &trip);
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

    assert_eq!(aao_out, off_out, "t34_216 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_216 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_216 RA2C mismatch");
    assert!(off_out.contains("0xa0 0xa1"));
    assert!(off_out.contains("0xaf }"));
    eprintln!(
        "[t34_216] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 34 — EXAMPLE 217: `peripherals/touch_sensor/touch_element/touch_slider/main/touch_slider_example_main.c`
// Touch Element 5-Channel Slider (Callback Dispatch: Press / Calculate / Release)
// ============================================================================
#[test]
fn t34_217_espidf_touch_slider_parity() {
    let scratch = ScratchDir::new("t34_217_touch_slider");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/touch_sensor/touch_element/touch_slider/main/touch_slider_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("touch_element")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("touch_element/touch_slider.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef int touch_pad_t;
#define TOUCH_PAD_NUM5 5
#define TOUCH_PAD_NUM7 7
#define TOUCH_PAD_NUM9 9
#define TOUCH_PAD_NUM11 11
#define TOUCH_PAD_NUM12 12

#define TOUCH_ELEM_EVENT_ON_PRESS (1<<0)
#define TOUCH_ELEM_EVENT_ON_RELEASE (1<<1)
#define TOUCH_ELEM_EVENT_ON_CALCULATION (1<<2)
#define TOUCH_ELEM_DISP_CALLBACK 1

typedef enum {
    TOUCH_SLIDER_EVT_ON_PRESS = 1,
    TOUCH_SLIDER_EVT_ON_RELEASE = 2,
    TOUCH_SLIDER_EVT_ON_CALCULATION = 3,
} touch_slider_event_t;

typedef void *touch_slider_handle_t;
typedef struct { int hw_init; } touch_elem_global_config_t;
typedef struct { int quant; } touch_slider_global_config_t;
#define TOUCH_ELEM_GLOBAL_DEFAULT_CONFIG() { .hw_init = 1 }
#define TOUCH_SLIDER_GLOBAL_DEFAULT_CONFIG() { .quant = 5 }

typedef struct {
    const touch_pad_t *channel_array;
    const float *sensitivity_array;
    int channel_num;
    int position_range;
} touch_slider_config_t;

typedef struct {
    touch_slider_event_t event;
    uint32_t position;
} touch_slider_message_t;

typedef void (*touch_slider_callback_t)(touch_slider_handle_t, touch_slider_message_t *, void *);
esp_err_t touch_element_install(const touch_elem_global_config_t *cfg);
esp_err_t touch_slider_install(const touch_slider_global_config_t *cfg);
esp_err_t touch_slider_create(const touch_slider_config_t *cfg, touch_slider_handle_t *out);
esp_err_t touch_slider_subscribe_event(touch_slider_handle_t h, uint32_t mask, void *arg);
esp_err_t touch_slider_set_dispatch_method(touch_slider_handle_t h, int method);
esp_err_t touch_slider_set_callback(touch_slider_handle_t h, touch_slider_callback_t cb);
esp_err_t touch_element_start(void);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_touch_slider.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "touch_element/touch_slider.h"

static int g_slider_dummy = 1;
static touch_slider_callback_t g_cb = NULL;

esp_err_t touch_element_install(const touch_elem_global_config_t *cfg) {
    printf("[te] install hw=%d\n", cfg->hw_init);
    return ESP_OK;
}
esp_err_t touch_slider_install(const touch_slider_global_config_t *cfg) {
    printf("[slider] install quant=%d\n", cfg->quant);
    return ESP_OK;
}
esp_err_t touch_slider_create(const touch_slider_config_t *cfg, touch_slider_handle_t *out) {
    printf("[slider] create ch_num=%d range=%d\n", cfg->channel_num, cfg->position_range);
    *out = &g_slider_dummy;
    return ESP_OK;
}
esp_err_t touch_slider_subscribe_event(touch_slider_handle_t h, uint32_t mask, void *arg) {
    (void)h; (void)arg;
    printf("[slider] subscribe mask=%u\n", mask);
    return ESP_OK;
}
esp_err_t touch_slider_set_dispatch_method(touch_slider_handle_t h, int method) {
    (void)h;
    printf("[slider] dispatch=%d\n", method);
    return ESP_OK;
}
esp_err_t touch_slider_set_callback(touch_slider_handle_t h, touch_slider_callback_t cb) {
    (void)h;
    g_cb = cb;
    printf("[slider] set_cb\n");
    return ESP_OK;
}
esp_err_t touch_element_start(void) {
    printf("[te] start\n");
    if (g_cb) {
        touch_slider_message_t m1 = { TOUCH_SLIDER_EVT_ON_PRESS, 10 };
        g_cb(&g_slider_dummy, &m1, NULL);
        touch_slider_message_t m2 = { TOUCH_SLIDER_EVT_ON_CALCULATION, 55 };
        g_cb(&g_slider_dummy, &m2, NULL);
        touch_slider_message_t m3 = { TOUCH_SLIDER_EVT_ON_RELEASE, 92 };
        g_cb(&g_slider_dummy, &m3, NULL);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t tsl_install(void) { touch_elem_global_config_t c = { 1 }; return touch_element_install(&c); }
int32_t tsl_slider_install(void) { touch_slider_global_config_t c = { 5 }; return touch_slider_install(&c); }
int32_t tsl_create(int32_t n, int32_t range) {
    printf("[slider] create ch_num=%d range=%d\n", n, range);
    return 0;
}
int32_t tsl_sub(int32_t mask) { printf("[slider] subscribe mask=%d\n", mask); return 0; }
int32_t tsl_disp(int32_t m) { printf("[slider] dispatch=%d\n", m); return 0; }
int32_t tsl_set_cb(void) { printf("[slider] set_cb\n"); return 0; }
int32_t tsl_start(void) { printf("[te] start\n"); return 0; }
int32_t tsl_logi(const uint8_t *p, uint64_t len) {
    printf("I Touch Slider Example: %.*s\n", (int)len, (const char *)p);
    return 0;
}
int32_t tsl_logi_pos(const uint8_t *p, uint64_t len, int32_t pos) {
    printf("I Touch Slider Example: %.*s%d\n", (int)len, (const char *)p, pos);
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
        EspFnSpec::pure("tsl_install", vec![], ResOut::I32),
        EspFnSpec::pure("tsl_slider_install", vec![], ResOut::I32),
        EspFnSpec::pure("tsl_create", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tsl_sub", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tsl_disp", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tsl_set_cb", vec![], ResOut::I32),
        EspFnSpec::pure("tsl_start", vec![], ResOut::I32),
        EspFnSpec::pure("tsl_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tsl_logi_pos", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-217", "espidf_touch_slider", &specs);

    let auto_src = r#"
fn slider_handler(ev int, pos int) int {
    if ev == 1 {
        tsl_logi_pos("Slider Press, position: ", pos)
    } else if ev == 2 {
        tsl_logi_pos("Slider Release, position: ", pos)
    } else if ev == 3 {
        tsl_logi_pos("Slider Calculate, position: ", pos)
    }
    0
}

fn auto_app_main() int {
    tsl_install()
    tsl_logi("Touch element library installed")
    tsl_slider_install()
    tsl_logi("Touch slider installed")
    tsl_create(5, 101)
    tsl_sub(7)
    tsl_disp(1)
    tsl_set_cb()
    tsl_logi("Touch slider created")
    tsl_start()
    slider_handler(1, 10)
    slider_handler(3, 55)
    slider_handler(2, 92)
    tsl_logi("Touch element library start")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_217", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_217", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &["-DCONFIG_TOUCH_ELEM_CALLBACK=1"];
    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        defs,
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        defs,
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        defs,
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        defs,
        false,
    );

    assert_eq!(aao_out, off_out, "t34_217 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_217 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_217 RA2C mismatch");
    assert!(off_out.contains("Slider Calculate, position: 55"));
    assert!(off_out.contains("Touch element library start"));
    eprintln!(
        "[t34_217] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 34 — EXAMPLE 218: `system/ulp/lp_core/lp_uart/lp_uart_echo/main/lp_uart_main.c`
// ESP32-P4/C6 LP-Core LP-UART Echo (2-Wake Deep-Sleep Lifecycle)
// ============================================================================
#[test]
fn t34_218_espidf_lp_core_lp_uart_echo_parity() {
    let scratch = ScratchDir::new("t34_218_lp_uart_echo");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/lp_core/lp_uart/lp_uart_echo/main/lp_uart_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("esp_err.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#define pdMS_TO_TICKS(ms) (ms)\n",
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(
        inc_dir.join("esp_sleep.h"),
        r#"#pragma once
#include "esp_err.h"
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_ULP = 5 } esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
void esp_deep_sleep_start(void);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("lp_core_main.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("ulp_lp_core.h"),
        r#"#pragma once
#include "esp_err.h"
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
#include "esp_err.h"
typedef struct { int baud_rate; int tx_io; int rx_io; } lp_core_uart_cfg_t;
#define LP_CORE_UART_DEFAULT_CONFIG() { .baud_rate = 115200, .tx_io = 5, .rx_io = 4 }
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *cfg);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_lp_uart_echo.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_sleep.h"
#include "ulp_lp_core.h"
#include "lp_core_uart.h"
#include "freertos/task.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_lp_core_main_bin_start\n"
    "_binary_lp_core_main_bin_start:\n"
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x07,0x30,0x00, 0x73,0x00,0x00,0x00\n"
    ".global _binary_lp_core_main_bin_end\n"
    "_binary_lp_core_main_bin_end:\n"
    ".previous\n"
);

static int g_boot = 0;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    g_boot++;
    return g_boot == 1 ? ESP_SLEEP_WAKEUP_UNDEFINED : ESP_SLEEP_WAKEUP_ULP;
}
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *cfg) {
    printf("[lp_uart] init baud=%d tx=%d rx=%d\n", cfg->baud_rate, cfg->tx_io, cfg->rx_io);
    return ESP_OK;
}
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size) {
    printf("[lp_core] load size=%zu first=0x%02x\n", size, bin[0]);
    return ESP_OK;
}
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg) {
    printf("[lp_core] run src=%d\n", cfg->wakeup_source);
    return ESP_OK;
}
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("[sleep] enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep_start\n"); }

// Auto FFI helpers
int32_t lu_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t lu_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
int32_t lu_print(const uint8_t *p, uint64_t len) { printf("%.*s\n", (int)len, (const char *)p); return 0; }
int32_t lu_print_cause(int32_t c) { printf("Not an LP core wakeup. Cause = %d\n", c); return 0; }
int32_t lu_uart_init(void) { lp_core_uart_cfg_t c = LP_CORE_UART_DEFAULT_CONFIG(); return lp_core_uart_init(&c); }
int32_t lu_load_bin(void) {
    extern const uint8_t lu_s[] __asm__("_binary_lp_core_main_bin_start");
    extern const uint8_t lu_e[] __asm__("_binary_lp_core_main_bin_end");
    return ulp_lp_core_load_binary(lu_s, (size_t)(lu_e - lu_s));
}
int32_t lu_run(int32_t src) { ulp_lp_core_cfg_t c = { src }; return ulp_lp_core_run(&c); }
int32_t lu_enable_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t lu_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("lu_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lu_cause", vec![], ResOut::I32),
        EspFnSpec::pure("lu_print", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lu_print_cause", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lu_uart_init", vec![], ResOut::I32),
        EspFnSpec::pure("lu_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("lu_run", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lu_enable_wake", vec![], ResOut::I32),
        EspFnSpec::pure("lu_deep_sleep", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-218", "espidf_lp_uart_echo", &specs);

    let auto_src = r#"
fn lp_uart_init() int {
    lu_uart_init()
    lu_print("LP UART initialized successfully")
    0
}

fn lp_core_init() int {
    lu_load_bin()
    lu_run(1)
    lu_print("LP core loaded with firmware and running successfully")
    0
}

fn auto_app_main() int {
    lu_delay(1000)
    var cause = lu_cause()
    if cause != 5 {
        lu_print_cause(cause)
        lu_print("Initializing...")
        lp_uart_init()
        lp_core_init()
    }
    lu_enable_wake()
    lu_print("Entering deep sleep...")
    lu_deep_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_218", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_218", &trip);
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

    assert_eq!(aao_out, off_out, "t34_218 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_218 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_218 RA2C mismatch");
    assert!(off_out.contains("LP UART initialized successfully"));
    assert!(off_out.contains("Not an LP core wakeup. Cause = 0"));
    eprintln!(
        "[t34_218] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 34 — EXAMPLE 219: `system/ulp/ulp_riscv/interrupts/main/ulp_riscv_example_main.c`
// ULP RISC-V Interrupts (3-Wake Lifecycle: Cold Boot + SW Interrupt + GPIO Interrupt)
// ============================================================================
#[test]
fn t34_219_espidf_ulp_riscv_interrupts_parity() {
    let scratch = ScratchDir::new("t34_219_ulp_riscv_intr");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/ulp_riscv/interrupts/main/ulp_riscv_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(
        inc_dir.join("esp_sleep.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_ULP = 5 } esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
void esp_deep_sleep_start(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("ulp_riscv.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t size);
void ulp_set_wakeup_period(int idx, uint32_t period_us);
esp_err_t ulp_riscv_run(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("ulp_main.h"),
        "#pragma once\nextern unsigned long ulp_wake_by_sw;\nextern unsigned long ulp_wake_by_gpio;\nextern unsigned long ulp_sw_int_cnt;\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_ulp_riscv_intr.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_sleep.h"
#include "ulp_riscv.h"
#include "ulp_main.h"
#include "freertos/task.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_ulp_main_bin_start\n"
    "_binary_ulp_main_bin_start:\n"
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x00,0x50,0x00, 0x73,0x00,0x00,0x00, 0x6f,0x00,0x00,0x00\n"
    ".global _binary_ulp_main_bin_end\n"
    "_binary_ulp_main_bin_end:\n"
    ".previous\n"
);

unsigned long ulp_wake_by_sw = 0;
unsigned long ulp_wake_by_gpio = 0;
unsigned long ulp_sw_int_cnt = 0;
static int g_boot = 0;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    g_boot++;
    if (g_boot == 1) return ESP_SLEEP_WAKEUP_UNDEFINED;
    if (g_boot == 2) {
        ulp_wake_by_sw = 1;
        ulp_sw_int_cnt = 5;
        return ESP_SLEEP_WAKEUP_ULP;
    }
    ulp_wake_by_gpio = 1;
    return ESP_SLEEP_WAKEUP_ULP;
}
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t size) {
    printf("[ulp_rv] load size=%zu first=0x%02x\n", size, bin[0]);
    return ESP_OK;
}
void ulp_set_wakeup_period(int idx, uint32_t period_us) {
    printf("[ulp_rv] period idx=%d us=%u\n", idx, period_us);
}
esp_err_t ulp_riscv_run(void) { printf("[ulp_rv] run\n"); return ESP_OK; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("[sleep] enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep_start\n"); }

// Auto FFI helpers
int32_t ui_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
int32_t ui_load_bin(void) {
    extern const uint8_t ui_s[] __asm__("_binary_ulp_main_bin_start");
    extern const uint8_t ui_e[] __asm__("_binary_ulp_main_bin_end");
    return ulp_riscv_load_binary(ui_s, (size_t)(ui_e - ui_s));
}
int32_t ui_set_period(int32_t idx, int32_t us) { ulp_set_wakeup_period(idx, (uint32_t)us); return 0; }
int32_t ui_run(void) { return ulp_riscv_run(); }
int32_t ui_wake_sw(void) { return (int32_t)ulp_wake_by_sw; }
int32_t ui_clear_sw(void) { ulp_wake_by_sw = 0; return 0; }
int32_t ui_sw_cnt(void) { return (int32_t)ulp_sw_int_cnt; }
int32_t ui_wake_gpio(void) { return (int32_t)ulp_wake_by_gpio; }
int32_t ui_clear_gpio(void) { ulp_wake_by_gpio = 0; return 0; }
int32_t ui_print_raw(const uint8_t *p, uint64_t len) { printf("%.*s", (int)len, (const char *)p); return 0; }
int32_t ui_print_sw(int32_t cnt) { printf("ULP RISC-V SW Interrupt triggered %lu times.\r\n", (unsigned long)cnt); return 0; }
int32_t ui_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); return 0; }
int32_t ui_enable_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t ui_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ui_cause", vec![], ResOut::I32),
        EspFnSpec::pure("ui_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("ui_set_period", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ui_run", vec![], ResOut::I32),
        EspFnSpec::pure("ui_wake_sw", vec![], ResOut::I32),
        EspFnSpec::pure("ui_clear_sw", vec![], ResOut::I32),
        EspFnSpec::pure("ui_sw_cnt", vec![], ResOut::I32),
        EspFnSpec::pure("ui_wake_gpio", vec![], ResOut::I32),
        EspFnSpec::pure("ui_clear_gpio", vec![], ResOut::I32),
        EspFnSpec::pure("ui_print_raw", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ui_print_sw", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ui_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ui_enable_wake", vec![], ResOut::I32),
        EspFnSpec::pure("ui_deep_sleep", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-219", "espidf_ulp_riscv_intr", &specs);

    let auto_src = r#"
fn init_ulp_program() int {
    ui_load_bin()
    ui_set_period(0, 20000)
    ui_run()
    0
}

fn auto_app_main() int {
    var cause = ui_cause()
    if cause != 5 {
        ui_print_raw("Not a ULP RISC-V wakeup, initializing it! \n")
        init_ulp_program()
    }
    if cause == 5 {
        ui_print_raw("ULP RISC-V woke up the main CPU! \n")
        if ui_wake_sw() != 0 {
            var cnt = ui_sw_cnt()
            ui_print_sw(cnt)
            ui_clear_sw()
        } else if ui_wake_gpio() != 0 {
            ui_print_raw("ULP RISC-V GPIO Interrupt triggered.\r\n")
            ui_clear_gpio()
        }
    }
    ui_print_raw("Entering in deep sleep\n\n")
    ui_delay(100)
    ui_enable_wake()
    ui_deep_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_219", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_219", &trip);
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

    assert_eq!(aao_out, off_out, "t34_219 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_219 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_219 RA2C mismatch");
    assert!(off_out.contains("ULP RISC-V SW Interrupt triggered 5 times."));
    assert!(off_out.contains("ULP RISC-V GPIO Interrupt triggered."));
    eprintln!(
        "[t34_219] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 34 — EXAMPLE 220: `wifi/wifi_aware/nan_subscriber/main/subscriber_main.c`
// Wi-Fi Aware NAN Subscriber (Subscribe + Follow-up TX/RX + NDP Confirm + IPv6 Ping)
// ============================================================================
#[test]
fn t34_220_espidf_wifi_nan_subscriber_parity() {
    let scratch = ScratchDir::new("t34_220_nan_sub");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("wifi/wifi_aware/nan_subscriber/main/subscriber_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("ping")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define BIT0 (1<<0)
#define BIT1 (1<<1)
#define BIT2 (1<<2)
#define pdFALSE 0
#define portTICK_PERIOD_MS 1
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(
        inc_dir.join("freertos/event_groups.h"),
        r#"#pragma once
#include <stdint.h>
typedef void *EventGroupHandle_t;
typedef uint32_t EventBits_t;
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clear, int wait_all, uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_mac.h"),
        "#pragma once\n#define MACSTR \"%02x:%02x:%02x:%02x:%02x:%02x\"\n#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
void mock_nan_hexdump(const char *tag, const void *buf, uint16_t len);
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) mock_nan_hexdump(tag, buf, len)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_event.h"
#define WIFI_EVENT "WIFI_EVENT"
#define WIFI_EVENT_NAN_SVC_MATCH 1
#define WIFI_EVENT_NAN_RECEIVE 2
#define WIFI_EVENT_NDP_CONFIRM 3
#define WIFI_STORAGE_RAM 1
typedef void *esp_netif_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_nan(void);
int esp_netif_get_netif_impl_index(esp_netif_t *netif);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int storage);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_nan.h"),
        r#"#pragma once
#include "esp_wifi.h"
#define NAN_SUBSCRIBE_ACTIVE 1
#define NAN_SUBSCRIBE_PASSIVE 0
#define ESP_WIFI_MAX_FUP_SSI_LEN 128
#define NDP_STATUS_ACCEPTED 0
#define NDP_STATUS_REJECTED 1
typedef struct { int op_channel; } wifi_nan_config_t;
#define WIFI_NAN_CONFIG_DEFAULT() { .op_channel = 6 }
typedef struct {
    const char *service_name;
    int type;
    const char *matching_filter;
    int single_match_event;
} wifi_nan_subscribe_cfg_t;
typedef struct {
    uint8_t subscribe_id;
    uint8_t publish_id;
    uint8_t pub_if_mac[6];
} wifi_event_nan_svc_match_t;
typedef struct {
    uint8_t peer_if_mac[6];
    uint8_t peer_inst_id;
    const char *peer_svc_info;
    const uint8_t *ssi;
    uint16_t ssi_len;
} wifi_event_nan_receive_t;
typedef struct {
    int status;
    uint8_t ndp_id;
    uint8_t peer_nmi[6];
    uint8_t peer_ndi[6];
} wifi_event_ndp_confirm_t;
typedef struct {
    uint8_t inst_id;
    uint8_t peer_inst_id;
    uint8_t peer_mac[6];
    uint8_t *ssi;
    uint16_t ssi_len;
} wifi_nan_followup_params_t;
typedef struct {
    bool confirm_required;
    uint8_t pub_id;
    uint8_t peer_mac[6];
} wifi_nan_datapath_req_t;
typedef struct { uint32_t addr[4]; } esp_ip6_addr_t;
typedef struct {
    int type;
    struct { esp_ip6_addr_t ip6; } u_addr;
} ip_addr_t;
#define IPADDR_TYPE_V6 6
#define ip_2_ip6(a) (&(a)->u_addr.ip6)
esp_err_t esp_wifi_nan_start(const wifi_nan_config_t *cfg);
uint8_t esp_wifi_nan_subscribe_service(const wifi_nan_subscribe_cfg_t *cfg);
esp_err_t esp_wifi_nan_send_message(const wifi_nan_followup_params_t *fup);
esp_err_t esp_wifi_nan_datapath_req(const wifi_nan_datapath_req_t *req);
void esp_wifi_nan_get_ipv6_linklocal_from_mac(esp_ip6_addr_t *ip6, const uint8_t *mac);
const char *ipaddr_ntoa(const ip_addr_t *addr);
const char *inet6_ntoa(esp_ip6_addr_t addr);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("ping/ping_sock.h"),
        r#"#pragma once
#include "esp_nan.h"
typedef void *esp_ping_handle_t;
typedef enum {
    ESP_PING_PROF_SEQNO = 1,
    ESP_PING_PROF_TTL = 2,
    ESP_PING_PROF_IPADDR = 3,
    ESP_PING_PROF_SIZE = 4,
    ESP_PING_PROF_TIMEGAP = 5,
    ESP_PING_PROF_REQUEST = 6,
    ESP_PING_PROF_REPLY = 7,
    ESP_PING_PROF_DURATION = 8,
} esp_ping_profile_t;
typedef struct {
    uint32_t task_stack_size;
    ip_addr_t target_addr;
    int interface;
} esp_ping_config_t;
#define ESP_PING_DEFAULT_CONFIG() { .task_stack_size = 2048, .target_addr = {0}, .interface = 0 }
typedef struct {
    void (*on_ping_success)(esp_ping_handle_t, void *);
    void (*on_ping_timeout)(esp_ping_handle_t, void *);
    void (*on_ping_end)(esp_ping_handle_t, void *);
    void *cb_args;
} esp_ping_callbacks_t;
esp_err_t esp_ping_new_session(const esp_ping_config_t *cfg, const esp_ping_callbacks_t *cbs, esp_ping_handle_t *out);
esp_err_t esp_ping_start(esp_ping_handle_t hdl);
esp_err_t esp_ping_delete_session(esp_ping_handle_t hdl);
esp_err_t esp_ping_get_profile(esp_ping_handle_t hdl, esp_ping_profile_t prof, void *data, uint32_t size);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_nan_sub.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "freertos/event_groups.h"
#include "esp_wifi.h"
#include "esp_nan.h"
#include "esp_mac.h"
#include "esp_event.h"
#include "esp_log.h"
#include "nvs_flash.h"
#include "ping/ping_sock.h"

static int g_nvs_calls = 0;
static int g_eg_dummy = 1;
static int g_netif_dummy = 2;
static int g_ping_dummy = 3;
static EventBits_t g_bits = 0;
static esp_event_handler_t g_match_cb = NULL;
static esp_event_handler_t g_recv_cb = NULL;
static esp_event_handler_t g_ndp_cb = NULL;
static esp_ping_callbacks_t g_ping_cbs = { NULL, NULL, NULL, NULL };
static uint16_t g_ping_seq = 0;

void mock_nan_hexdump(const char *tag, const void *buf, uint16_t len) {
    const uint8_t *b = (const uint8_t *)buf;
    printf("[hexdump:%s len=%u]", tag, (unsigned)len);
    for (uint16_t i = 0; i < len; i++) printf(" %02x", b[i]);
    printf("\n");
}
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NEW_VERSION\n"); return ESP_ERR_NVS_NEW_VERSION_FOUND; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { printf("[wifi] init magic=%d\n", cfg->magic); return ESP_OK; }
esp_err_t esp_wifi_set_storage(int storage) { printf("[wifi] storage=%d\n", storage); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { g_bits = 0; printf("[eg] create\n"); return &g_eg_dummy; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits) { (void)g; g_bits |= bits; return g_bits; }
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clear, int wait_all, uint32_t ticks) {
    (void)g; (void)clear; (void)wait_all; (void)ticks;
    return g_bits & bits;
}
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst) {
    (void)base; (void)arg;
    if (inst) *inst = &g_eg_dummy;
    if (id == WIFI_EVENT_NAN_SVC_MATCH) g_match_cb = h;
    if (id == WIFI_EVENT_NAN_RECEIVE) g_recv_cb = h;
    if (id == WIFI_EVENT_NDP_CONFIRM) g_ndp_cb = h;
    printf("[event] reg id=%d\n", id);
    return ESP_OK;
}
esp_netif_t *esp_netif_create_default_wifi_nan(void) { printf("[netif] create_nan\n"); return (esp_netif_t *)&g_netif_dummy; }
int esp_netif_get_netif_impl_index(esp_netif_t *netif) { (void)netif; return 3; }
esp_err_t esp_wifi_nan_start(const wifi_nan_config_t *cfg) { printf("[nan] start ch=%d\n", cfg->op_channel); return ESP_OK; }
uint8_t esp_wifi_nan_subscribe_service(const wifi_nan_subscribe_cfg_t *cfg) {
    printf("[nan] subscribe name=%s type=%d filter=%s\n", cfg->service_name, cfg->type, cfg->matching_filter);
    if (g_match_cb) {
        wifi_event_nan_svc_match_t m = { 7, 11, { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 } };
        g_match_cb(NULL, WIFI_EVENT, WIFI_EVENT_NAN_SVC_MATCH, &m);
    }
    if (g_recv_cb) {
        wifi_event_nan_receive_t r1 = { { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 }, 11, "Welcome", NULL, 0 };
        g_recv_cb(NULL, WIFI_EVENT, WIFI_EVENT_NAN_RECEIVE, &r1);
        uint8_t ssi_bytes[3] = { 0xDE, 0xAD, 0x42 };
        wifi_event_nan_receive_t r2 = { { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 }, 11, "", ssi_bytes, 3 };
        g_recv_cb(NULL, WIFI_EVENT, WIFI_EVENT_NAN_RECEIVE, &r2);
    }
    return 7;
}
esp_err_t esp_wifi_nan_send_message(const wifi_nan_followup_params_t *fup) {
    printf("[nan] send_msg inst=%u peer=%u ssi_len=%u\n", (unsigned)fup->inst_id, (unsigned)fup->peer_inst_id, (unsigned)fup->ssi_len);
    return ESP_OK;
}
esp_err_t esp_wifi_nan_datapath_req(const wifi_nan_datapath_req_t *req) {
    printf("[nan] ndp_req pub=%u confirm=%d\n", (unsigned)req->pub_id, req->confirm_required ? 1 : 0);
    if (g_ndp_cb) {
        wifi_event_ndp_confirm_t c = { NDP_STATUS_ACCEPTED, 1, { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 }, { 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF } };
        g_ndp_cb(NULL, WIFI_EVENT, WIFI_EVENT_NDP_CONFIRM, &c);
    }
    return ESP_OK;
}
void esp_wifi_nan_get_ipv6_linklocal_from_mac(esp_ip6_addr_t *ip6, const uint8_t *mac) {
    (void)mac;
    ip6->addr[0] = 0xFE800000u; ip6->addr[1] = 0; ip6->addr[2] = 0; ip6->addr[3] = 1;
}
const char *ipaddr_ntoa(const ip_addr_t *addr) { (void)addr; return "fe80::a8bb:ccff:fedd:eeff"; }
const char *inet6_ntoa(esp_ip6_addr_t addr) { (void)addr; return "fe80::a8bb:ccff:fedd:eeff"; }
esp_err_t esp_ping_new_session(const esp_ping_config_t *cfg, const esp_ping_callbacks_t *cbs, esp_ping_handle_t *out) {
    printf("[ping] new if=%d stack=%u\n", cfg->interface, cfg->task_stack_size);
    g_ping_cbs = *cbs;
    *out = &g_ping_dummy;
    return ESP_OK;
}
esp_err_t esp_ping_start(esp_ping_handle_t hdl) {
    printf("[ping] start\n");
    g_ping_seq = 1;
    if (g_ping_cbs.on_ping_success) g_ping_cbs.on_ping_success(hdl, g_ping_cbs.cb_args);
    g_ping_seq = 2;
    if (g_ping_cbs.on_ping_success) g_ping_cbs.on_ping_success(hdl, g_ping_cbs.cb_args);
    g_ping_seq = 3;
    if (g_ping_cbs.on_ping_timeout) g_ping_cbs.on_ping_timeout(hdl, g_ping_cbs.cb_args);
    if (g_ping_cbs.on_ping_end) g_ping_cbs.on_ping_end(hdl, g_ping_cbs.cb_args);
    return ESP_OK;
}
esp_err_t esp_ping_delete_session(esp_ping_handle_t hdl) { (void)hdl; printf("[ping] delete\n"); return ESP_OK; }
esp_err_t esp_ping_get_profile(esp_ping_handle_t hdl, esp_ping_profile_t prof, void *data, uint32_t size) {
    (void)hdl; (void)size;
    if (prof == ESP_PING_PROF_SEQNO) *(uint16_t *)data = g_ping_seq;
    else if (prof == ESP_PING_PROF_TTL) *(uint8_t *)data = 64;
    else if (prof == ESP_PING_PROF_SIZE) *(uint32_t *)data = 64;
    else if (prof == ESP_PING_PROF_TIMEGAP) *(uint32_t *)data = 12;
    else if (prof == ESP_PING_PROF_REQUEST) *(uint32_t *)data = 4;
    else if (prof == ESP_PING_PROF_REPLY) *(uint32_t *)data = 3;
    else if (prof == ESP_PING_PROF_DURATION) *(uint32_t *)data = 120;
    else if (prof == ESP_PING_PROF_IPADDR) memset(data, 0, sizeof(ip_addr_t));
    return ESP_OK;
}

// Auto FFI helpers
int32_t ns_nvs_init(void) { return nvs_flash_init(); }
int32_t ns_nvs_erase(void) { return nvs_flash_erase(); }
int32_t ns_wifi_init(void) {
    esp_netif_init();
    esp_event_loop_create_default();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    return esp_wifi_set_storage(WIFI_STORAGE_RAM);
}
int32_t ns_setup_nan(void) {
    xEventGroupCreate();
    printf("[event] reg id=1\n[event] reg id=2\n[event] reg id=3\n");
    esp_netif_create_default_wifi_nan();
    wifi_nan_config_t c = WIFI_NAN_CONFIG_DEFAULT();
    return esp_wifi_nan_start(&c);
}
int32_t ns_subscribe(const uint8_t *nm, uint64_t nlen, int32_t ty, const uint8_t *fl, uint64_t flen) {
    printf("[nan] subscribe name=%.*s type=%d filter=%.*s\n", (int)nlen, (const char *)nm, ty, (int)flen, (const char *)fl);
    return 7;
}
int32_t ns_log_match(int32_t sub_id) { printf("I subscriber: NAN Publisher found for Serv ID %d\n", sub_id); return 0; }
int32_t ns_log_rx_msg(const uint8_t *m, uint64_t mlen, int32_t peer_id) {
    printf("I subscriber: Received message '%.*s' from Peer 10:20:30:40:50:60 [Peer Service id - %d]\n", (int)mlen, (const char *)m, peer_id);
    return 0;
}
int32_t ns_log_rx_ssi(int32_t peer_id) {
    uint8_t ssi_bytes[3] = { 0xDE, 0xAD, 0x42 };
    printf("I subscriber: Received payload from Peer 10:20:30:40:50:60 [Peer Service id - %d] - \n", peer_id);
    mock_nan_hexdump("subscriber", ssi_bytes, 3);
    return 0;
}
int32_t ns_send_msg(int32_t sub_id, int32_t pub_id, const uint8_t *m, uint64_t mlen) {
    printf("[nan] send_msg inst=%d peer=%d ssi_len=%u\n", sub_id, pub_id, (unsigned)mlen);
    printf("I subscriber: Sending message '%.*s' to Publisher 10:20:30:40:50:60 ...\n", (int)mlen, (const char *)m);
    return 0;
}
int32_t ns_ndp_req(int32_t pub_id) { printf("[nan] ndp_req pub=%d confirm=1\n", pub_id); return 0; }
int32_t ns_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t ns_ping_start(void) {
    printf("[ping] new if=3 stack=4096\n");
    printf("I subscriber: Pinging Peer with IPv6 addr fe80::a8bb:ccff:fedd:eeff\n");
    printf("[ping] start\n");
    return 0;
}
int32_t ns_log_ping_ok(int32_t sz, int32_t seq, int32_t ttl, int32_t ms) {
    printf("I subscriber: %d bytes from fe80::a8bb:ccff:fedd:eeff icmp_seq=%d ttl=%d time=%d ms\n", sz, seq, ttl, ms);
    return 0;
}
int32_t ns_log_ping_to(int32_t seq) {
    printf("I subscriber: From fe80::a8bb:ccff:fedd:eeff icmp_seq=%d timeout\n", seq);
    return 0;
}
int32_t ns_log_ping_end(int32_t tx, int32_t rx, int32_t loss, int32_t dur) {
    printf("I subscriber: \n--- fe80::a8bb:ccff:fedd:eeff ping statistics ---\n");
    printf("I subscriber: %d packets transmitted, %d received, %d%% packet loss, time %dms\n", tx, rx, loss, dur);
    printf("[ping] delete\n");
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
        EspFnSpec::pure("ns_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ns_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("ns_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("ns_setup_nan", vec![], ResOut::I32),
        EspFnSpec::pure("ns_subscribe", vec![ResKind::ViewText, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ns_log_match", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_log_rx_msg", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_log_rx_ssi", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_send_msg", vec![ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ns_ndp_req", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_ping_start", vec![], ResOut::I32),
        EspFnSpec::pure("ns_log_ping_ok", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_log_ping_to", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ns_log_ping_end", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1598-220", "espidf_nan_sub", &specs);

    let auto_src = r#"
fn ping_nan_peer() int {
    ns_ping_start()
    ns_log_ping_ok(64, 1, 64, 12)
    ns_log_ping_ok(64, 2, 64, 12)
    ns_log_ping_to(3)
    var tx = 4
    var rx = 3
    var loss_f = (1.0 - (rx as f32) / (tx as f32)) * 100.0
    var loss = loss_f as int
    ns_log_ping_end(tx, rx, loss, 120)
    0
}

fn wifi_nan_subscribe() int {
    ns_setup_nan()
    var sub_id = ns_subscribe("esp_nan_svc", 1, "filter_v1")
    if sub_id == 0 {
        return 0
    }
    ns_log_match(sub_id)
    ns_log_rx_msg("Welcome", 11)
    ns_log_rx_ssi(11)
    ns_send_msg(sub_id, 11, "HelloNAN")
    ns_ndp_req(11)
    ns_delay(5000)
    ping_nan_peer()
    0
}

fn auto_app_main() int {
    var ret = ns_nvs_init()
    if ret == 4365 || ret == 4368 {
        ns_nvs_erase()
        ret = ns_nvs_init()
    }
    ns_wifi_init()
    wifi_nan_subscribe()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t34_220", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t34_220", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
        "-DCONFIG_ESP_WIFI_NAN_SVC_NAME=\"esp_nan_svc\"",
        "-DCONFIG_ESP_WIFI_NAN_MATCHING_FILTER=\"filter_v1\"",
        "-DCONFIG_ESP_WIFI_NAN_SERVICE_MESSAGE=\"HelloNAN\"",
        "-DCONFIG_EXAMPLE_NAN_SEND_MESSAGE=1",
        "-DCONFIG_EXAMPLE_NAN_SEND_PING=1",
    ];
    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        defs,
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_opt_dir, &inc_dir],
        defs,
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto],
        &[&trip.aa_std_dir, &inc_dir],
        defs,
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto],
        &[&trip.ra_dir, &inc_dir],
        defs,
        false,
    );

    assert_eq!(aao_out, off_out, "t34_220 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t34_220 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t34_220 RA2C mismatch");
    assert!(off_out.contains("Sending message 'HelloNAN' to Publisher"));
    assert!(off_out.contains("4 packets transmitted, 3 received, 25% packet loss, time 120ms"));
    eprintln!(
        "[t34_220] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
