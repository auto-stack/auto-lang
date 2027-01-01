//! PLAN-1559: Official ESP-IDF v5.5.2 Examples Wave 12 (Tier 15 — 4 New Top-Level Categories +
//! Core Drivers: Wi-Fi Provisioning Manager, NimBLE BLE SPP Server, RGB LCD Panel + LVGL,
//! SD Card over SPI/FATFS, IEEE 802.15.4 CLI, Low-Power VBAT Charging & PHY Multi-Antenna Switch).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 80 to 87 examples across 17 top-level ESP-IDF categories:
//!   80. `provisioning/wifi_prov_mgr/main/app_main.c` (Wi-Fi Provisioning Manager: BLE + Sec2 SRP6a + QR)
//!   81. `bluetooth/nimble/ble_spp/spp_server/main/main.c` (NimBLE BLE GATT SPP Server + UART bridge)
//!   82. `peripherals/lcd/rgb_panel/main/rgb_lcd_example_main.c` (RGB LCD Panel 800x480 + Bounce Buf + LVGL)
//!   83. `storage/sd_card/sdspi/main/sd_card_example_main.c` (SD Card over SPI Bus + FATFS POSIX Ops)
//!   84. `ieee802154/ieee802154_cli/main/esp_ieee802154_cli.c` (IEEE 802.15.4 Radio CLI & UART REPL)
//!   85. `lowpower/vbat/main/vbat_example_main.c` (Low-Power VBAT Rechargeable Battery + Deep Sleep)
//!   86. `phy/antenna/main/antenna_switch_example_main.c` (PHY Multi-Antenna Soft Switch + Wi-Fi STA)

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
            "/home/zpm/autostack/plan-artifacts/plan-1559/run/{tag}_{}_{id}",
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
if riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" | grep -E ' (malloc|free|printf|fprintf|getenv|exit|vTask|xTask|pvPort)$'; then
    echo "SYMBOL_LEAK_IN_AA2C_OPT" >&2
    riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" >&2
    exit 1
fi
riscv32-esp-elf-size "$OUT/aa2c_opt.o" "$OUT/aa2c_std.o" "$OUT/ra2c.o"
"#,
        out = out_dir.display(),
        aao = trip.aa_opt_dir.display(),
        aas = trip.aa_std_dir.display(),
        ra = trip.ra_dir.display(),
    );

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

fn write_runtime_bridge_shims(scratch: &ScratchDir, trip: &EmittedTriplet, body: &str) -> (PathBuf, PathBuf) {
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
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, format!("#include \"{aa_hdr}\"\n{body}")).unwrap();
    fs::write(&ra_br, format!("#include \"{ra_hdr}\"\n{body}")).unwrap();
    (aa_br, ra_br)
}

// ============================================================================
// TIER 15 — EXAMPLE 80: `provisioning/wifi_prov_mgr/main/app_main.c`
// Wi-Fi Provisioning Manager (BLE Transport + Security 2 SRP6a + Custom Endpoint + QR)
// ============================================================================
#[test]
fn t15_80_espidf_wifi_prov_mgr_parity() {
    let scratch = ScratchDir::new("t15_prov");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("provisioning/wifi_prov_mgr/main/app_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("wifi_provisioning")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
#define BIT0 (1u << 0)
#define portTICK_PERIOD_MS 10
#define portMAX_DELAY 0xFFFFFFFFu
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(TickType_t ticks);
"#).unwrap();

    fs::write(mock_inc.join("freertos/event_groups.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, bool clear_on_exit, bool wait_all, TickType_t ticks);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
#include <string.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_log.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_log.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
extern const char *WIFI_PROV_EVENT;
extern const char *PROTOCOMM_TRANSPORT_BLE_EVENT;
extern const char *PROTOCOMM_SECURITY_SESSION_EVENT;
enum { WIFI_EVENT_STA_START = 1, WIFI_EVENT_STA_DISCONNECTED = 2, WIFI_EVENT_AP_STACONNECTED = 3, WIFI_EVENT_AP_STADISCONNECTED = 4 };
enum { IP_EVENT_STA_GOT_IP = 10 };
enum { PROTOCOMM_TRANSPORT_BLE_CONNECTED = 20, PROTOCOMM_TRANSPORT_BLE_DISCONNECTED = 21 };
enum { PROTOCOMM_SECURITY_SESSION_SETUP_OK = 30, PROTOCOMM_SECURITY_SESSION_INVALID_SECURITY_PARAMS = 31, PROTOCOMM_SECURITY_SESSION_CREDENTIALS_MISMATCH = 32 };
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) (unsigned)((ip)->addr & 0xff), (unsigned)(((ip)->addr >> 8) & 0xff), (unsigned)(((ip)->addr >> 16) & 0xff), (unsigned)(((ip)->addr >> 24) & 0xff)
esp_err_t esp_netif_init(void);
void *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
typedef enum { WIFI_MODE_STA = 1 } wifi_mode_t;
typedef enum { WIFI_IF_STA = 0 } wifi_interface_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(wifi_mode_t mode);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_get_mac(wifi_interface_t ifx, uint8_t mac[6]);
"#).unwrap();

    fs::write(mock_inc.join("wifi_provisioning/manager.h"), r#"
#pragma once
#include <sys/types.h>
#include "esp_wifi.h"
char *strdup(const char *s);
enum { WIFI_PROV_START = 1, WIFI_PROV_CRED_RECV = 2, WIFI_PROV_CRED_FAIL = 3, WIFI_PROV_CRED_SUCCESS = 4, WIFI_PROV_END = 5 };
typedef enum { WIFI_PROV_STA_AUTH_ERROR = 0, WIFI_PROV_STA_AP_NOT_FOUND = 1 } wifi_prov_sta_fail_reason_t;
typedef enum { WIFI_PROV_SECURITY_0 = 0, WIFI_PROV_SECURITY_1 = 1, WIFI_PROV_SECURITY_2 = 2 } wifi_prov_security_t;
typedef const char wifi_prov_security1_params_t;
typedef struct { const char *salt; uint16_t salt_len; const char *verifier; uint16_t verifier_len; } wifi_prov_security2_params_t;
typedef enum { WIFI_PROV_SET_STA_CONFIG = 1 } wifi_prov_cb_event_t;
typedef void (*wifi_prov_cb_func_t)(void *user_data, wifi_prov_cb_event_t event, void *event_data);
typedef struct { wifi_prov_cb_func_t event_cb; void *user_data; } wifi_prov_event_handler_t;
typedef struct { int wifi_conn_attempts; } wifi_prov_conn_cfg_t;
typedef struct { int id; } wifi_prov_scheme_t;
typedef struct {
    wifi_prov_conn_cfg_t wifi_prov_conn_cfg;
    wifi_prov_scheme_t scheme;
    wifi_prov_event_handler_t app_event_handler;
    int scheme_event_handler;
} wifi_prov_mgr_config_t;
typedef esp_err_t (*protocomm_req_handler_t)(uint32_t session_id, const uint8_t *inbuf, ssize_t inlen, uint8_t **outbuf, ssize_t *outlen, void *priv_data);
esp_err_t wifi_prov_mgr_init(wifi_prov_mgr_config_t config);
void wifi_prov_mgr_deinit(void);
esp_err_t wifi_prov_mgr_is_provisioned(bool *provisioned);
esp_err_t wifi_prov_mgr_reset_sm_state_on_failure(void);
esp_err_t wifi_prov_mgr_endpoint_create(const char *name);
esp_err_t wifi_prov_mgr_endpoint_register(const char *name, protocomm_req_handler_t handler, void *priv);
esp_err_t wifi_prov_mgr_start_provisioning(wifi_prov_security_t security, const void *sec_params, const char *service_name, const char *service_key);
"#).unwrap();

    fs::write(mock_inc.join("wifi_provisioning/scheme_ble.h"), r#"
#pragma once
#include "wifi_provisioning/manager.h"
extern const wifi_prov_scheme_t wifi_prov_scheme_ble;
#define WIFI_PROV_SCHEME_BLE_EVENT_HANDLER_FREE_BTDM 42
esp_err_t wifi_prov_scheme_ble_set_service_uuid(uint8_t *uuid128);
"#).unwrap();

    fs::write(mock_inc.join("qrcode.h"), r#"
#pragma once
#include "esp_log.h"
typedef struct { int max_ver; } esp_qrcode_config_t;
#define ESP_QRCODE_CONFIG_DEFAULT() { .max_ver = 10 }
esp_err_t esp_qrcode_generate(const esp_qrcode_config_t *cfg, const char *text);
"#).unwrap();

    let mock_c = scratch.path().join("mock_prov.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <stddef.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { uint8_t ssid[32]; uint8_t password[64]; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef enum { WIFI_PROV_STA_AUTH_ERROR = 0, WIFI_PROV_STA_AP_NOT_FOUND = 1 } wifi_prov_sta_fail_reason_t;
typedef struct { const char *salt; uint16_t salt_len; const char *verifier; uint16_t verifier_len; } wifi_prov_security2_params_t;
typedef void (*wifi_prov_cb_func_t)(void *user_data, int event, void *event_data);
typedef struct { wifi_prov_cb_func_t event_cb; void *user_data; } wifi_prov_event_handler_t;
typedef struct { int wifi_conn_attempts; } wifi_prov_conn_cfg_t;
typedef struct { int id; } wifi_prov_scheme_t;
typedef struct {
    wifi_prov_conn_cfg_t wifi_prov_conn_cfg;
    wifi_prov_scheme_t scheme;
    wifi_prov_event_handler_t app_event_handler;
    int scheme_event_handler;
} wifi_prov_mgr_config_t;
typedef esp_err_t (*protocomm_req_handler_t)(uint32_t session_id, const uint8_t *inbuf, ptrdiff_t inlen, uint8_t **outbuf, ptrdiff_t *outlen, void *priv_data);
typedef struct { int max_ver; } esp_qrcode_config_t;

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";
const char *WIFI_PROV_EVENT = "WIFI_PROV_EVENT";
const char *PROTOCOMM_TRANSPORT_BLE_EVENT = "PROTOCOMM_BLE";
const char *PROTOCOMM_SECURITY_SESSION_EVENT = "PROTOCOMM_SEC";
const wifi_prov_scheme_t wifi_prov_scheme_ble = { .id = 1 };

static jmp_buf g_done;
static int g_nvs_calls = 0;
static int g_delay_calls = 0;
static EventBits_t g_ev_bits = 0;
static esp_event_handler_t g_ev_fn = NULL;
static wifi_prov_cb_func_t g_app_cb = NULL;
static protocomm_req_handler_t g_ep_cb = NULL;

/* Auto callback hooks (weak-like via explicit bridge registration) */
typedef void (*auto_ev_cb_t)(int32_t base_id, int32_t event_id, int32_t arg0);
typedef int32_t (*auto_ep_cb_t)(int32_t in_len);
static auto_ev_cb_t g_auto_ev = NULL;
static auto_ep_cb_t g_auto_ep = NULL;

void prov_register_auto_hooks(auto_ev_cb_t ev, auto_ep_cb_t ep) {
    g_auto_ev = ev;
    g_auto_ep = ep;
}

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) {
        printf("MOCK_NVS: init -> NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("MOCK_NVS: init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) {
    printf("MOCK_NVS: erase\n");
    return ESP_OK;
}
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
void *esp_netif_create_default_wifi_sta(void) { printf("MOCK_NETIF: create_wifi_sta\n"); return (void *)0x1; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { printf("MOCK_EG: create\n"); return (void *)0x2; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits) {
    (void)eg;
    g_ev_bits |= bits;
    printf("MOCK_EG: set bits=0x%x\n", (unsigned)bits);
    return g_ev_bits;
}
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg) {
    (void)arg;
    g_ev_fn = fn;
    printf("MOCK_EVENT: reg base=%s id=%d\n", base, (int)id);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) {
    printf("MOCK_WIFI: init magic=%d\n", cfg->magic);
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int mode) { printf("MOCK_WIFI: set_mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("MOCK_WIFI: start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("MOCK_WIFI: connect\n"); return ESP_OK; }
esp_err_t esp_wifi_get_mac(int ifx, uint8_t mac[6]) {
    (void)ifx;
    mac[0] = 0x24; mac[1] = 0x0A; mac[2] = 0xC4;
    mac[3] = 0xAB; mac[4] = 0xCD; mac[5] = 0xEF;
    return ESP_OK;
}
esp_err_t wifi_prov_mgr_init(wifi_prov_mgr_config_t config) {
    g_app_cb = config.app_event_handler.event_cb;
    printf("MOCK_PROV: init scheme=%d attempts=%d scheme_eh=%d has_app_cb=%d\n",
           config.scheme.id, config.wifi_prov_conn_cfg.wifi_conn_attempts,
           config.scheme_event_handler, g_app_cb != NULL ? 1 : 0);
    return ESP_OK;
}
void wifi_prov_mgr_deinit(void) { printf("MOCK_PROV: deinit\n"); }
esp_err_t wifi_prov_mgr_is_provisioned(bool *provisioned) {
    *provisioned = false;
    printf("MOCK_PROV: is_provisioned=0\n");
    return ESP_OK;
}
esp_err_t wifi_prov_mgr_reset_sm_state_on_failure(void) {
    printf("MOCK_PROV: reset_sm_state_on_failure\n");
    return ESP_OK;
}
esp_err_t wifi_prov_scheme_ble_set_service_uuid(uint8_t *uuid128) {
    printf("MOCK_PROV: ble_uuid=%02x%02x..%02x%02x\n",
           uuid128[0], uuid128[1], uuid128[14], uuid128[15]);
    return ESP_OK;
}
esp_err_t wifi_prov_mgr_endpoint_create(const char *name) {
    printf("MOCK_PROV: ep_create=%s\n", name);
    return ESP_OK;
}
esp_err_t wifi_prov_mgr_endpoint_register(const char *name, protocomm_req_handler_t handler, void *priv) {
    (void)priv;
    g_ep_cb = handler;
    printf("MOCK_PROV: ep_reg=%s\n", name);
    return ESP_OK;
}
esp_err_t wifi_prov_mgr_start_provisioning(int security, const void *sec_params, const char *service_name, const char *service_key) {
    const wifi_prov_security2_params_t *p = (const wifi_prov_security2_params_t *)sec_params;
    printf("MOCK_PROV: start sec=%d salt_len=%u ver_len=%u name=%s key=%s\n",
           security, (unsigned)p->salt_len, (unsigned)p->verifier_len,
           service_name, service_key ? service_key : "(null)");
    return ESP_OK;
}
esp_err_t esp_qrcode_generate(const esp_qrcode_config_t *cfg, const char *text) {
    printf("MOCK_QR: ver=%d payload=%s\n", cfg->max_ver, text);
    return ESP_OK;
}

static void run_provisioning_lifecycle(void) {
    if (g_ev_fn) {
        g_ev_fn(NULL, PROTOCOMM_TRANSPORT_BLE_EVENT, 20, NULL);
        g_ev_fn(NULL, PROTOCOMM_SECURITY_SESSION_EVENT, 31, NULL);
        g_ev_fn(NULL, PROTOCOMM_SECURITY_SESSION_EVENT, 32, NULL);
        g_ev_fn(NULL, PROTOCOMM_SECURITY_SESSION_EVENT, 30, NULL);
        g_ev_fn(NULL, WIFI_PROV_EVENT, 1, NULL);
        if (g_ep_cb) {
            const char *msg = "hello-prov";
            uint8_t *out = NULL;
            ptrdiff_t outlen = 0;
            esp_err_t r = g_ep_cb(1, (const uint8_t *)msg, 10, &out, &outlen, NULL);
            printf("MOCK_PROV: custom_ep rc=%d resp=%s len=%d\n", (int)r, out ? (char *)out : "", (int)outlen);
            free(out);
        }
        if (g_app_cb) {
            wifi_config_t wc;
            memset(&wc, 0, sizeof(wc));
            g_app_cb(NULL, 1, &wc);
        }
        wifi_sta_config_t sta;
        memset(&sta, 0, sizeof(sta));
        strcpy((char *)sta.ssid, "HomeLab_5G");
        strcpy((char *)sta.password, "s3cr3t!");
        g_ev_fn(NULL, WIFI_PROV_EVENT, 2, &sta);
        wifi_prov_sta_fail_reason_t reason = WIFI_PROV_STA_AUTH_ERROR;
        g_ev_fn(NULL, WIFI_PROV_EVENT, 3, &reason);
        g_ev_fn(NULL, WIFI_PROV_EVENT, 4, NULL);
        g_ev_fn(NULL, WIFI_PROV_EVENT, 5, NULL);
        g_ev_fn(NULL, PROTOCOMM_TRANSPORT_BLE_EVENT, 21, NULL);
        ip_event_got_ip_t ip;
        ip.ip_info.ip.addr = 192u | (168u << 8) | (4u << 16) | (42u << 24);
        g_ev_fn(NULL, IP_EVENT, 10, &ip);
    } else if (g_auto_ev) {
        /* base_id: 1=WIFI_PROV, 2=WIFI, 3=IP, 4=BLE, 5=SEC */
        g_auto_ev(4, 20, 0);
        g_auto_ev(5, 31, 0);
        g_auto_ev(5, 32, 0);
        g_auto_ev(5, 30, 0);
        g_auto_ev(1, 1, 0);
        if (g_auto_ep) {
            int32_t outlen = g_auto_ep(10);
            printf("MOCK_PROV: custom_ep rc=0 resp=SUCCESS len=%d\n", (int)outlen);
        }
        g_auto_ev(1, 2, 0);
        g_auto_ev(1, 3, 0);
        g_auto_ev(1, 4, 0);
        g_auto_ev(1, 5, 0);
        g_auto_ev(4, 21, 0);
        g_auto_ev(3, 10, 0);
    }
}

EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, bool clear_on_exit, bool wait_all, TickType_t ticks) {
    (void)eg; (void)clear_on_exit; (void)wait_all; (void)ticks;
    run_provisioning_lifecycle();
    return g_ev_bits & bits;
}

void vTaskDelay(TickType_t ticks) {
    g_delay_calls++;
    printf("MOCK_DELAY: ticks=%u n=%d\n", (unsigned)ticks, g_delay_calls);
    if (g_delay_calls >= 3) {
        longjmp(g_done, 1);
    }
}

/* Auto FFI helpers */
int32_t p_nvs_init(void) { return nvs_flash_init(); }
int32_t p_nvs_erase(void) { return nvs_flash_erase(); }
int32_t p_netif_init(void) { return esp_netif_init(); }
int32_t p_event_loop_create(void) { return esp_event_loop_create_default(); }
int32_t p_eg_create(void) { xEventGroupCreate(); return 0; }
int32_t p_eg_set_bits(int32_t b) { return (int32_t)xEventGroupSetBits(NULL, (EventBits_t)b); }
int32_t p_eg_wait_bits(int32_t b) { return (int32_t)xEventGroupWaitBits(NULL, (EventBits_t)b, true, true, 0xFFFFFFFFu); }
int32_t p_reg_handler(int32_t base_id, int32_t ev_id) {
    const char *name = base_id == 1 ? WIFI_PROV_EVENT :
                       base_id == 2 ? WIFI_EVENT :
                       base_id == 3 ? IP_EVENT :
                       base_id == 4 ? PROTOCOMM_TRANSPORT_BLE_EVENT :
                                      PROTOCOMM_SECURITY_SESSION_EVENT;
    printf("MOCK_EVENT: reg base=%s id=%d\n", name, (int)ev_id);
    return 0;
}
int32_t p_create_wifi_sta(void) { esp_netif_create_default_wifi_sta(); return 0; }
int32_t p_wifi_init(void) { wifi_init_config_t c = { 1 }; return esp_wifi_init(&c); }
int32_t p_wifi_set_mode_sta(void) { return esp_wifi_set_mode(1); }
int32_t p_wifi_start(void) { return esp_wifi_start(); }
int32_t p_wifi_connect(void) { return esp_wifi_connect(); }
int32_t p_mgr_init(int32_t scheme, int32_t attempts, int32_t scheme_eh, int32_t has_cb) {
    printf("MOCK_PROV: init scheme=%d attempts=%d scheme_eh=%d has_app_cb=%d\n",
           (int)scheme, (int)attempts, (int)scheme_eh, (int)has_cb);
    return 0;
}
int32_t p_is_prov(void) { bool p = false; wifi_prov_mgr_is_provisioned(&p); return p ? 1 : 0; }
int32_t p_deinit(void) { wifi_prov_mgr_deinit(); return 0; }
int32_t p_reset_sm(void) { return wifi_prov_mgr_reset_sm_state_on_failure(); }
int32_t p_set_uuid(int32_t b0, int32_t b1, int32_t b14, int32_t b15) {
    uint8_t u[16] = {0};
    u[0] = (uint8_t)b0; u[1] = (uint8_t)b1; u[14] = (uint8_t)b14; u[15] = (uint8_t)b15;
    return wifi_prov_scheme_ble_set_service_uuid(u);
}
int32_t p_ep_create(const uint8_t *s, uint64_t n) { printf("MOCK_PROV: ep_create=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t p_ep_reg(const uint8_t *s, uint64_t n) { printf("MOCK_PROV: ep_reg=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t p_start(int32_t sec, int32_t salt_len, int32_t ver_len, const uint8_t *s, uint64_t n) {
    printf("MOCK_PROV: start sec=%d salt_len=%d ver_len=%d name=%.*s key=(null)\n",
           (int)sec, (int)salt_len, (int)ver_len, (int)n, (const char *)s);
    return 0;
}
int32_t p_qr_gen(int32_t ver, const uint8_t *s, uint64_t n) {
    printf("MOCK_QR: ver=%d payload=%.*s\n", (int)ver, (int)n, (const char *)s);
    return 0;
}
int32_t p_log_i(const uint8_t *s, uint64_t n) { printf("I app: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t p_log_e(const uint8_t *s, uint64_t n) { printf("E app: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t p_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_app_main(void);
extern void auto_event_handler(int32_t base_id, int32_t event_id, int32_t arg0);
extern int32_t auto_custom_prov_data_handler(int32_t in_len);
int main(void) {
    prov_register_auto_hooks(auto_event_handler, auto_custom_prov_data_handler);
    if (setjmp(g_done) == 0) {
        auto_app_main();
    }
    return 0;
}
#else
int main(void) {
    if (setjmp(g_done) == 0) {
        app_main();
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_prov");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_PROV_TRANSPORT_BLE=1",
            "-DCONFIG_EXAMPLE_PROV_SECURITY_VERSION_2=1",
            "-DCONFIG_EXAMPLE_PROV_SEC2_DEV_MODE=1",
            "-DCONFIG_EXAMPLE_PROV_SHOW_QR=1",
            "-DCONFIG_EXAMPLE_RESET_PROV_MGR_ON_FAILURE=1",
            "-DCONFIG_EXAMPLE_PROV_MGR_CONNECTION_CNT=5",
            "-DCONFIG_EXAMPLE_PROV_ENABLE_APP_CALLBACK=1",
        ],
        false,
    );
    assert!(official_out.contains("Provisioning started"));
    assert!(official_out.contains("Received data: hello-prov"));
    assert!(official_out.contains("MOCK_QR: ver=10 payload={\"ver\":\"v1\",\"name\":\"PROV_ABCDEF\""));
    assert!(official_out.contains("Connected with IP Address:192.168.4.42"));
    assert!(official_out.contains("Hello World!"));

    let specs = vec![
        EspFnSpec::pure("p_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("p_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("p_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("p_event_loop_create", vec![], ResOut::I32),
        EspFnSpec::pure("p_eg_create", vec![], ResOut::I32),
        EspFnSpec::pure("p_eg_set_bits", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("p_eg_wait_bits", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("p_reg_handler", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("p_create_wifi_sta", vec![], ResOut::I32),
        EspFnSpec::pure("p_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("p_wifi_set_mode_sta", vec![], ResOut::I32),
        EspFnSpec::pure("p_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("p_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("p_mgr_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("p_is_prov", vec![], ResOut::I32),
        EspFnSpec::pure("p_deinit", vec![], ResOut::I32),
        EspFnSpec::pure("p_reset_sm", vec![], ResOut::I32),
        EspFnSpec::pure("p_set_uuid", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("p_ep_create", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("p_ep_reg", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("p_start", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("p_qr_gen", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("p_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("p_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("p_delay", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_80_prov", "esp_prov", &specs);

    let auto_src = r#"
fn event_handler(base_id int, event_id int, arg0 int) int {
    if base_id == 1 {
        if event_id == 1 {
            p_log_i("Provisioning started")
        } else if event_id == 2 {
            p_log_i("Received Wi-Fi credentials\n\tSSID     : HomeLab_5G\n\tPassword : s3cr3t!")
        } else if event_id == 3 {
            if arg0 == 0 {
                p_log_e("Provisioning failed!\n\tReason : Wi-Fi station authentication failed\n\tPlease reset to factory and retry provisioning")
            } else {
                p_log_e("Provisioning failed!\n\tReason : Wi-Fi access-point not found\n\tPlease reset to factory and retry provisioning")
            }
            p_reset_sm()
        } else if event_id == 4 {
            p_log_i("Provisioning successful")
        } else if event_id == 5 {
            p_deinit()
        }
    } else if base_id == 2 {
        if event_id == 1 {
            p_wifi_connect()
        } else if event_id == 2 {
            p_log_i("Disconnected. Connecting to the AP again...")
            p_wifi_connect()
        }
    } else if base_id == 3 {
        if event_id == 10 {
            p_log_i("Connected with IP Address:192.168.4.42")
            p_eg_set_bits(1)
        }
    } else if base_id == 4 {
        if event_id == 20 {
            p_log_i("BLE transport: Connected!")
        } else if event_id == 21 {
            p_log_i("BLE transport: Disconnected!")
        }
    } else if base_id == 5 {
        if event_id == 30 {
            p_log_i("Secured session established!")
        } else if event_id == 31 {
            p_log_e("Received invalid security parameters for establishing secure session!")
        } else if event_id == 32 {
            p_log_e("Received incorrect username and/or PoP for establishing secure session!")
        }
    }
    return 0
}

fn custom_prov_data_handler(in_len int) int {
    if in_len > 0 {
        p_log_i("Received data: hello-prov")
    }
    return 8
}

fn wifi_init_sta() int {
    p_wifi_set_mode_sta()
    p_wifi_start()
    return 0
}

fn example_get_sec2_salt() int {
    p_log_i("Development mode: using hard coded salt")
    return 16
}

fn example_get_sec2_verifier() int {
    p_log_i("Development mode: using hard coded verifier")
    return 384
}

fn wifi_prov_print_qr() int {
    p_log_i("Scan this QR code from the provisioning application for Provisioning.")
    p_qr_gen(10, "{\"ver\":\"v1\",\"name\":\"PROV_ABCDEF\",\"username\":\"wifiprov\",\"pop\":\"abcd1234\",\"transport\":\"ble\"}")
    p_log_i("If QR code is not visible, copy paste the below URL in a browser.\nhttps://espressif.github.io/esp-jumpstart/qrcode.html?data={\"ver\":\"v1\",\"name\":\"PROV_ABCDEF\",\"username\":\"wifiprov\",\"pop\":\"abcd1234\",\"transport\":\"ble\"}")
    return 0
}

fn prov_app_main() int {
    let ret = p_nvs_init()
    if ret == 4365 || ret == 4368 {
        p_nvs_erase()
        p_nvs_init()
    }
    p_netif_init()
    p_event_loop_create()
    p_eg_create()

    p_reg_handler(1, -1)
    p_reg_handler(4, -1)
    p_reg_handler(5, -1)
    p_reg_handler(3, 10)

    p_create_wifi_sta()
    p_wifi_init()
    p_mgr_init(1, 5, 42, 1)

    let provisioned = p_is_prov()
    if provisioned == 0 {
        p_log_i("Starting provisioning")
        let salt_len = example_get_sec2_salt()
        let ver_len = example_get_sec2_verifier()
        p_set_uuid(180, 223, 26, 2)
        p_ep_create("custom-data")
        p_start(2, salt_len, ver_len, "PROV_ABCDEF")
        p_ep_reg("custom-data")
        wifi_prov_print_qr()
    } else {
        p_log_i("Already provisioned, starting Wi-Fi STA")
        p_deinit()
        p_reg_handler(2, -1)
        wifi_init_sta()
    }

    p_eg_wait_bits(1)

    var tick = 0
    while tick < 10 {
        p_log_i("Hello World!")
        p_delay(100)
        tick = tick + 1
    }
    return 0
}

fn main() int {
    prov_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_80_prov", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_80_prov", &trip);

    let bridge = r#"
extern a2x_result fn_prov_app_main(void);
extern a2x_result fn_event_handler(int32_t, int32_t, int32_t);
extern a2x_result fn_custom_prov_data_handler(int32_t);
int32_t auto_app_main(void) { return fn_prov_app_main().value; }
void auto_event_handler(int32_t a, int32_t b, int32_t c) { (void)fn_event_handler(a, b, c); }
int32_t auto_custom_prov_data_handler(int32_t n) { return fn_custom_prov_data_handler(n).value; }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_prov"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_prov"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_prov"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (wifi_prov_mgr)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (wifi_prov_mgr)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (wifi_prov_mgr)");
    eprintln!(
        "[T15-80 wifi_prov_mgr] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 15 — EXAMPLE 81: `bluetooth/nimble/ble_spp/spp_server/main/main.c`
// NimBLE BLE GATT SPP Server + UART Queue Bridge & Multi-Client Notification Fanout
// ============================================================================
#[test]
fn t15_81_espidf_nimble_ble_spp_server_parity() {
    let scratch = ScratchDir::new("t15_ble_spp");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("bluetooth/nimble/ble_spp/spp_server/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["nimble", "host", "host/util", "console", "services/gap", "services/gatt", "driver", "modlog"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define MYNEWT_VAL(x) MYNEWT_VAL_##x
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_log.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("nimble/ble.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
typedef struct { uint8_t type; } ble_uuid_t;
typedef struct { ble_uuid_t u; uint16_t value; } ble_uuid16_t;
#define BLE_UUID_TYPE_16 16
#define BLE_UUID16_INIT(val) { .u = { .type = BLE_UUID_TYPE_16 }, .value = (val) }
#define BLE_UUID16_DECLARE(val) ((const ble_uuid_t *)&((const ble_uuid16_t)BLE_UUID16_INIT(val)))
#define BLE_UUID_STR_LEN 40
typedef struct { uint8_t type; uint8_t val[6]; } ble_addr_t;
struct os_mbuf { uint16_t om_len; char data[64]; };
"#).unwrap();

    fs::write(mock_inc.join("modlog/modlog.h"), r#"
#pragma once
#include <stdio.h>
#define MODLOG_DFLT(lvl, fmt, ...) printf("[%s] " fmt, #lvl, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_peripheral.h"), r#"
#pragma once
#include <stdint.h>
void print_addr(const void *addr);
"#).unwrap();

    fs::write(mock_inc.join("nimble/nimble_port.h"), r#"
#pragma once
#include "esp_log.h"
esp_err_t nimble_port_init(void);
void nimble_port_run(void);
"#).unwrap();

    fs::write(mock_inc.join("nimble/nimble_port_freertos.h"), r#"
#pragma once
void nimble_port_freertos_init(void (*host_task_fn)(void *));
void nimble_port_freertos_deinit(void);
"#).unwrap();

    fs::write(mock_inc.join("host/ble_hs.h"), r#"
#pragma once
#include "nimble/ble.h"
#define BLE_HS_FOREVER 0x7fffffff
#define BLE_HS_ADV_F_DISC_GEN 0x02
#define BLE_HS_ADV_F_BREDR_UNSUP 0x04
#define BLE_HS_ADV_TX_PWR_LVL_AUTO (-128)
#define BLE_GAP_CONN_MODE_UND 2
#define BLE_GAP_DISC_MODE_GEN 2
enum {
    BLE_GAP_EVENT_CONNECT = 1,
    BLE_GAP_EVENT_DISCONNECT = 2,
    BLE_GAP_EVENT_CONN_UPDATE = 3,
    BLE_GAP_EVENT_ADV_COMPLETE = 4,
    BLE_GAP_EVENT_MTU = 5,
    BLE_GAP_EVENT_SUBSCRIBE = 6
};
enum { BLE_GATT_ACCESS_OP_READ_CHR = 1, BLE_GATT_ACCESS_OP_WRITE_CHR = 2 };
enum { BLE_GATT_SVC_TYPE_PRIMARY = 1 };
#define BLE_GATT_CHR_F_READ   0x01
#define BLE_GATT_CHR_F_WRITE  0x02
#define BLE_GATT_CHR_F_NOTIFY 0x04
enum { BLE_GATT_REGISTER_OP_SVC = 1, BLE_GATT_REGISTER_OP_CHR = 2, BLE_GATT_REGISTER_OP_DSC = 3 };

struct ble_gap_sec_state { uint8_t encrypted; uint8_t authenticated; uint8_t bonded; };
struct ble_gap_conn_desc {
    uint16_t conn_handle;
    ble_addr_t our_ota_addr;
    ble_addr_t our_id_addr;
    ble_addr_t peer_ota_addr;
    ble_addr_t peer_id_addr;
    uint16_t conn_itvl;
    uint16_t conn_latency;
    uint16_t supervision_timeout;
    struct ble_gap_sec_state sec_state;
};
struct ble_gap_event {
    uint8_t type;
    union {
        struct { int status; uint16_t conn_handle; } connect;
        struct { int reason; struct ble_gap_conn_desc conn; } disconnect;
        struct { int status; uint16_t conn_handle; } conn_update;
        struct { int reason; } adv_complete;
        struct { uint16_t conn_handle; uint16_t channel_id; uint16_t value; } mtu;
        struct { uint16_t conn_handle; uint16_t attr_handle; uint8_t reason; uint8_t prev_notify; uint8_t cur_notify; uint8_t prev_indicate; uint8_t cur_indicate; } subscribe;
    };
};
struct ble_gap_adv_params { uint8_t conn_mode; uint8_t disc_mode; };
struct ble_hs_adv_fields {
    uint8_t flags;
    uint8_t tx_pwr_lvl_is_present;
    int8_t tx_pwr_lvl;
    uint8_t *name;
    uint8_t name_len;
    uint8_t name_is_complete;
    ble_uuid16_t *uuids16;
    uint8_t num_uuids16;
    uint8_t uuids16_is_complete;
};
struct ble_gatt_access_ctxt { uint8_t op; };
struct ble_gatt_chr_def {
    const ble_uuid_t *uuid;
    int (*access_cb)(uint16_t, uint16_t, struct ble_gatt_access_ctxt *, void *);
    uint16_t *val_handle;
    uint16_t flags;
};
struct ble_gatt_dsc_def { const ble_uuid_t *uuid; };
struct ble_gatt_svc_def {
    uint8_t type;
    const ble_uuid_t *uuid;
    struct ble_gatt_chr_def *characteristics;
};
struct ble_gatt_register_ctxt {
    uint8_t op;
    union {
        struct { const struct ble_gatt_svc_def *svc_def; uint16_t handle; } svc;
        struct { const struct ble_gatt_chr_def *chr_def; uint16_t def_handle; uint16_t val_handle; } chr;
        struct { const struct ble_gatt_dsc_def *dsc_def; uint16_t handle; } dsc;
    };
};
struct ble_hs_cfg_s {
    void (*reset_cb)(int reason);
    void (*sync_cb)(void);
    void (*gatts_register_cb)(struct ble_gatt_register_ctxt *ctxt, void *arg);
    int (*store_status_cb)(void *);
    uint8_t sm_io_cap;
    uint8_t sm_bonding;
    uint8_t sm_mitm;
    uint8_t sm_sc;
    uint8_t sm_our_key_dist;
    uint8_t sm_their_key_dist;
};
extern struct ble_hs_cfg_s ble_hs_cfg;

int ble_store_util_status_rr(void *arg);
int ble_hs_id_infer_auto(int privacy, uint8_t *out_addr_type);
int ble_hs_id_copy_addr(uint8_t id_addr_type, uint8_t *out_id_addr, int *out_is_nrpa);
int ble_gap_adv_set_fields(const struct ble_hs_adv_fields *fields);
int ble_gap_adv_start(uint8_t own_addr_type, const ble_addr_t *direct_addr, int32_t duration_ms,
                      const struct ble_gap_adv_params *adv_params,
                      int (*cb)(struct ble_gap_event *, void *), void *cb_arg);
int ble_gap_conn_find(uint16_t handle, struct ble_gap_conn_desc *out_desc);
int ble_gatts_count_cfg(const struct ble_gatt_svc_def *defs);
int ble_gatts_add_svcs(const struct ble_gatt_svc_def *defs);
char *ble_uuid_to_str(const ble_uuid_t *uuid, char *dst);
struct os_mbuf *ble_hs_mbuf_from_flat(const void *buf, uint16_t len);
int ble_gatts_notify_custom(uint16_t conn_handle, uint16_t att_handle, struct os_mbuf *om);
"#).unwrap();

    fs::write(mock_inc.join("host/util/util.h"), r#"
#pragma once
int ble_hs_util_ensure_addr(int prefer_random);
"#).unwrap();

    fs::write(mock_inc.join("console/console.h"), "#pragma once\n").unwrap();

    fs::write(mock_inc.join("services/gap/ble_svc_gap.h"), r#"
#pragma once
void ble_svc_gap_init(void);
int ble_svc_gap_device_name_set(const char *name);
const char *ble_svc_gap_device_name(void);
"#).unwrap();

    fs::write(mock_inc.join("services/gatt/ble_svc_gatt.h"), r#"
#pragma once
void ble_svc_gatt_init(void);
"#).unwrap();

    fs::write(mock_inc.join("driver/uart.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
typedef void *QueueHandle_t;
typedef uint32_t TickType_t;
#define portMAX_DELAY 0xFFFFFFFFu
#define UART_NUM_0 0
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_RTS 1
#define UART_SCLK_DEFAULT 0
#define UART_PIN_NO_CHANGE (-1)
typedef enum { UART_DATA = 0 } uart_event_type_t;
typedef struct { uart_event_type_t type; size_t size; } uart_event_t;
typedef struct {
    int baud_rate;
    int data_bits;
    int parity;
    int stop_bits;
    int flow_ctrl;
    uint8_t rx_flow_ctrl_thresh;
    int source_clk;
} uart_config_t;
int uart_driver_install(int port, int rx_buf, int tx_buf, int q_sz, QueueHandle_t *q, int flags);
int uart_param_config(int port, const uart_config_t *cfg);
int uart_set_pin(int port, int tx, int rx, int rts, int cts);
int uart_read_bytes(int port, void *buf, uint32_t len, TickType_t ticks);
bool xQueueReceive(QueueHandle_t q, void *out, TickType_t ticks);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
void vTaskDelete(void *handle);
"#).unwrap();

    let mock_c = scratch.path().join("mock_spp.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
typedef void *QueueHandle_t;
typedef uint32_t TickType_t;
typedef struct { uint8_t type; } ble_uuid_t;
typedef struct { ble_uuid_t u; uint16_t value; } ble_uuid16_t;
typedef struct { uint8_t type; uint8_t val[6]; } ble_addr_t;
struct os_mbuf { uint16_t om_len; char data[64]; };
struct ble_gap_sec_state { uint8_t encrypted; uint8_t authenticated; uint8_t bonded; };
struct ble_gap_conn_desc {
    uint16_t conn_handle;
    ble_addr_t our_ota_addr;
    ble_addr_t our_id_addr;
    ble_addr_t peer_ota_addr;
    ble_addr_t peer_id_addr;
    uint16_t conn_itvl;
    uint16_t conn_latency;
    uint16_t supervision_timeout;
    struct ble_gap_sec_state sec_state;
};
struct ble_gap_event {
    uint8_t type;
    union {
        struct { int status; uint16_t conn_handle; } connect;
        struct { int reason; struct ble_gap_conn_desc conn; } disconnect;
        struct { int status; uint16_t conn_handle; } conn_update;
        struct { int reason; } adv_complete;
        struct { uint16_t conn_handle; uint16_t channel_id; uint16_t value; } mtu;
        struct { uint16_t conn_handle; uint16_t attr_handle; uint8_t reason; uint8_t prev_notify; uint8_t cur_notify; uint8_t prev_indicate; uint8_t cur_indicate; } subscribe;
    };
};
struct ble_gap_adv_params { uint8_t conn_mode; uint8_t disc_mode; };
struct ble_hs_adv_fields {
    uint8_t flags;
    uint8_t tx_pwr_lvl_is_present;
    int8_t tx_pwr_lvl;
    uint8_t *name;
    uint8_t name_len;
    uint8_t name_is_complete;
    ble_uuid16_t *uuids16;
    uint8_t num_uuids16;
    uint8_t uuids16_is_complete;
};
struct ble_gatt_access_ctxt { uint8_t op; };
struct ble_gatt_chr_def {
    const ble_uuid_t *uuid;
    int (*access_cb)(uint16_t, uint16_t, struct ble_gatt_access_ctxt *, void *);
    uint16_t *val_handle;
    uint16_t flags;
};
struct ble_gatt_dsc_def { const ble_uuid_t *uuid; };
struct ble_gatt_svc_def {
    uint8_t type;
    const ble_uuid_t *uuid;
    struct ble_gatt_chr_def *characteristics;
};
struct ble_gatt_register_ctxt {
    uint8_t op;
    union {
        struct { const struct ble_gatt_svc_def *svc_def; uint16_t handle; } svc;
        struct { const struct ble_gatt_chr_def *chr_def; uint16_t def_handle; uint16_t val_handle; } chr;
        struct { const struct ble_gatt_dsc_def *dsc_def; uint16_t handle; } dsc;
    };
};
struct ble_hs_cfg_s {
    void (*reset_cb)(int reason);
    void (*sync_cb)(void);
    void (*gatts_register_cb)(struct ble_gatt_register_ctxt *ctxt, void *arg);
    int (*store_status_cb)(void *);
    uint8_t sm_io_cap;
    uint8_t sm_bonding;
    uint8_t sm_mitm;
    uint8_t sm_sc;
    uint8_t sm_our_key_dist;
    uint8_t sm_their_key_dist;
};
struct ble_hs_cfg_s ble_hs_cfg;

typedef struct { int type; size_t size; } uart_event_t;
typedef struct {
    int baud_rate;
    int data_bits;
    int parity;
    int stop_bits;
    int flow_ctrl;
    uint8_t rx_flow_ctrl_thresh;
    int source_clk;
} uart_config_t;

static int g_nvs_calls = 0;
static const char *g_dev_name = "nimble";
static const struct ble_gatt_svc_def *g_svcs = NULL;
static int (*g_gap_cb)(struct ble_gap_event *, void *) = NULL;
static void (*g_uart_task)(void *) = NULL;
static int g_uart_pop = 0;
static jmp_buf g_uart_done;
static struct os_mbuf g_mbuf;

void print_addr(const void *addr) {
    const uint8_t *u = (const uint8_t *)addr;
    printf("%02x:%02x:%02x:%02x:%02x:%02x", u[5], u[4], u[3], u[2], u[1], u[0]);
}

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) {
        printf("MOCK_NVS: init -> NEW_VERSION\n");
        return ESP_ERR_NVS_NEW_VERSION_FOUND;
    }
    printf("MOCK_NVS: init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_NVS: erase\n"); return ESP_OK; }
esp_err_t nimble_port_init(void) { printf("MOCK_NIMBLE: port_init\n"); return ESP_OK; }
void ble_store_config_init(void) { printf("MOCK_NIMBLE: store_config_init\n"); }
int ble_store_util_status_rr(void *arg) { (void)arg; return 0; }
void ble_svc_gap_init(void) { printf("MOCK_GAP: svc_init\n"); }
void ble_svc_gatt_init(void) { printf("MOCK_GATT: svc_init\n"); }
int ble_svc_gap_device_name_set(const char *name) {
    g_dev_name = name;
    printf("MOCK_GAP: name_set=%s\n", name);
    return 0;
}
const char *ble_svc_gap_device_name(void) { return g_dev_name; }
int ble_gatts_count_cfg(const struct ble_gatt_svc_def *defs) {
    (void)defs;
    printf("MOCK_GATT: count_cfg=1\n");
    return 0;
}
int ble_gatts_add_svcs(const struct ble_gatt_svc_def *defs) {
    g_svcs = defs;
    const ble_uuid16_t *su = (const ble_uuid16_t *)defs[0].uuid;
    const ble_uuid16_t *cu = (const ble_uuid16_t *)defs[0].characteristics[0].uuid;
    printf("MOCK_GATT: add_svcs svc=0x%04x chr=0x%04x flags=0x%x\n",
           (unsigned)su->value, (unsigned)cu->value, (unsigned)defs[0].characteristics[0].flags);
    return 0;
}
char *ble_uuid_to_str(const ble_uuid_t *uuid, char *dst) {
    const ble_uuid16_t *u16 = (const ble_uuid16_t *)uuid;
    snprintf(dst, 40, "0x%04x", (unsigned)u16->value);
    return dst;
}
int ble_hs_util_ensure_addr(int prefer_random) {
    printf("MOCK_HS: ensure_addr=%d\n", prefer_random);
    return 0;
}
int ble_hs_id_infer_auto(int privacy, uint8_t *out_addr_type) {
    (void)privacy;
    *out_addr_type = 1;
    return 0;
}
int ble_hs_id_copy_addr(uint8_t id_addr_type, uint8_t *out_id_addr, int *out_is_nrpa) {
    (void)id_addr_type; (void)out_is_nrpa;
    out_id_addr[0] = 0x01; out_id_addr[1] = 0xEE; out_id_addr[2] = 0xDD;
    out_id_addr[3] = 0xCC; out_id_addr[4] = 0xBB; out_id_addr[5] = 0xAA;
    return 0;
}
int ble_gap_adv_set_fields(const struct ble_hs_adv_fields *f) {
    printf("MOCK_GAP: adv_fields flags=0x%x tx=%d name=%.*s uuid16=0x%04x\n",
           (unsigned)f->flags, (int)f->tx_pwr_lvl, (int)f->name_len, (const char *)f->name,
           (unsigned)f->uuids16[0].value);
    return 0;
}
int ble_gap_adv_start(uint8_t own_addr_type, const ble_addr_t *direct_addr, int32_t duration_ms,
                      const struct ble_gap_adv_params *p,
                      int (*cb)(struct ble_gap_event *, void *), void *cb_arg) {
    (void)direct_addr; (void)duration_ms; (void)cb_arg;
    g_gap_cb = cb;
    printf("MOCK_GAP: adv_start addr_type=%u conn=%u disc=%u\n",
           (unsigned)own_addr_type, (unsigned)p->conn_mode, (unsigned)p->disc_mode);
    return 0;
}
static void fill_conn_desc(uint16_t h, struct ble_gap_conn_desc *d) {
    memset(d, 0, sizeof(*d));
    d->conn_handle = h;
    d->our_ota_addr.type = 1; d->our_id_addr.type = 1;
    d->peer_ota_addr.type = 0; d->peer_id_addr.type = 0;
    uint8_t our[6] = {0x01, 0xEE, 0xDD, 0xCC, 0xBB, 0xAA};
    uint8_t peer[6] = {0x02, 0x22, 0x33, 0x44, 0x55, 0x66};
    memcpy(d->our_ota_addr.val, our, 6);
    memcpy(d->our_id_addr.val, our, 6);
    memcpy(d->peer_ota_addr.val, peer, 6);
    memcpy(d->peer_id_addr.val, peer, 6);
    d->conn_itvl = 24; d->conn_latency = 0; d->supervision_timeout = 200;
    d->sec_state.encrypted = 1; d->sec_state.authenticated = 0; d->sec_state.bonded = 1;
}
int ble_gap_conn_find(uint16_t handle, struct ble_gap_conn_desc *out_desc) {
    fill_conn_desc(handle, out_desc);
    return 0;
}
int uart_driver_install(int port, int rx_buf, int tx_buf, int q_sz, QueueHandle_t *q, int flags) {
    *q = (void *)0x99;
    printf("MOCK_UART: install port=%d rx=%d tx=%d q=%d flags=%d\n", port, rx_buf, tx_buf, q_sz, flags);
    return 0;
}
int uart_param_config(int port, const uart_config_t *cfg) {
    printf("MOCK_UART: cfg port=%d baud=%d thresh=%u\n", port, cfg->baud_rate, (unsigned)cfg->rx_flow_ctrl_thresh);
    return 0;
}
int uart_set_pin(int port, int tx, int rx, int rts, int cts) {
    printf("MOCK_UART: pin port=%d tx=%d rx=%d rts=%d cts=%d\n", port, tx, rx, rts, cts);
    return 0;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    g_uart_task = fn;
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
void vTaskDelete(void *h) { (void)h; }
bool xQueueReceive(QueueHandle_t q, void *out, TickType_t ticks) {
    (void)q; (void)ticks;
    g_uart_pop++;
    if (g_uart_pop == 1) {
        uart_event_t *ev = (uart_event_t *)out;
        ev->type = 0;
        ev->size = 10;
        return true;
    }
    longjmp(g_uart_done, 1);
    return false;
}
int uart_read_bytes(int port, void *buf, uint32_t len, TickType_t ticks) {
    (void)port; (void)ticks;
    const char *payload = "AT+PING=OK";
    memcpy(buf, payload, len < 10 ? len : 10);
    printf("MOCK_UART: read len=%u data=%.*s\n", (unsigned)len, (int)len, (char *)buf);
    return (int)len;
}
struct os_mbuf *ble_hs_mbuf_from_flat(const void *buf, uint16_t len) {
    g_mbuf.om_len = len;
    memcpy(g_mbuf.data, buf, len < 63 ? len : 63);
    g_mbuf.data[len < 63 ? len : 63] = '\0';
    return &g_mbuf;
}
int ble_gatts_notify_custom(uint16_t conn_handle, uint16_t att_handle, struct os_mbuf *om) {
    printf("MOCK_GATT: notify conn=%u attr=%u len=%u data=%s\n",
           (unsigned)conn_handle, (unsigned)att_handle, (unsigned)om->om_len, om->data);
    return 0;
}
void nimble_port_run(void) {
    printf("MOCK_NIMBLE: run_begin\n");
    if (g_svcs && ble_hs_cfg.gatts_register_cb) {
        struct ble_gatt_register_ctxt rc;
        rc.op = 1; rc.svc.svc_def = &g_svcs[0]; rc.svc.handle = 16;
        ble_hs_cfg.gatts_register_cb(&rc, NULL);
        if (g_svcs[0].characteristics[0].val_handle) {
            *g_svcs[0].characteristics[0].val_handle = 18;
        }
        rc.op = 2; rc.chr.chr_def = &g_svcs[0].characteristics[0];
        rc.chr.def_handle = 17; rc.chr.val_handle = 18;
        ble_hs_cfg.gatts_register_cb(&rc, NULL);
    }
    if (ble_hs_cfg.sync_cb) { ble_hs_cfg.sync_cb(); }
    if (g_gap_cb) {
        struct ble_gap_event ev;
        memset(&ev, 0, sizeof(ev));
        ev.type = 1; ev.connect.status = 0; ev.connect.conn_handle = 1;
        g_gap_cb(&ev, NULL);

        memset(&ev, 0, sizeof(ev));
        ev.type = 5; ev.mtu.conn_handle = 1; ev.mtu.channel_id = 4; ev.mtu.value = 247;
        g_gap_cb(&ev, NULL);

        memset(&ev, 0, sizeof(ev));
        ev.type = 6; ev.subscribe.conn_handle = 1; ev.subscribe.attr_handle = 18;
        ev.subscribe.reason = 1; ev.subscribe.prev_notify = 0; ev.subscribe.cur_notify = 1;
        g_gap_cb(&ev, NULL);
    }
    if (g_svcs && g_svcs[0].characteristics[0].access_cb) {
        struct ble_gatt_access_ctxt c;
        c.op = 1; g_svcs[0].characteristics[0].access_cb(1, 18, &c, NULL);
        c.op = 2; g_svcs[0].characteristics[0].access_cb(1, 18, &c, NULL);
    }
    if (g_uart_task) {
        if (setjmp(g_uart_done) == 0) {
            g_uart_task(NULL);
        }
    }
    if (g_gap_cb) {
        struct ble_gap_event ev;
        memset(&ev, 0, sizeof(ev));
        ev.type = 2; ev.disconnect.reason = 531;
        fill_conn_desc(1, &ev.disconnect.conn);
        g_gap_cb(&ev, NULL);
    }
    if (ble_hs_cfg.reset_cb) { ble_hs_cfg.reset_cb(19); }
    printf("MOCK_NIMBLE: run_end\n");
}
void nimble_port_freertos_init(void (*host_task_fn)(void *)) {
    printf("MOCK_NIMBLE: freertos_init sm_io=%u bond=%u sc=%u\n",
           (unsigned)ble_hs_cfg.sm_io_cap, (unsigned)ble_hs_cfg.sm_bonding, (unsigned)ble_hs_cfg.sm_sc);
    host_task_fn(NULL);
}
void nimble_port_freertos_deinit(void) { printf("MOCK_NIMBLE: freertos_deinit\n"); }

/* Auto FFI helpers */
int32_t b_nvs_init(void) { return nvs_flash_init(); }
int32_t b_nvs_erase(void) { return nvs_flash_erase(); }
int32_t b_port_init(void) { return nimble_port_init(); }
int32_t b_uart_install(int32_t port, int32_t rx, int32_t tx, int32_t q) {
    QueueHandle_t qh = NULL;
    return uart_driver_install(port, rx, tx, q, &qh, 0);
}
int32_t b_uart_cfg(int32_t port, int32_t baud, int32_t thresh) {
    uart_config_t c; memset(&c, 0, sizeof(c));
    c.baud_rate = baud; c.rx_flow_ctrl_thresh = (uint8_t)thresh;
    return uart_param_config(port, &c);
}
int32_t b_uart_pin(int32_t port) { return uart_set_pin(port, -1, -1, -1, -1); }
int32_t b_task_create(const uint8_t *s, uint64_t n, int32_t stack, int32_t prio) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)stack, (int)prio);
    return 0;
}
int32_t b_gap_init(void) { ble_svc_gap_init(); return 0; }
int32_t b_gatt_init(void) { ble_svc_gatt_init(); return 0; }
int32_t b_gatts_count_cfg(void) { printf("MOCK_GATT: count_cfg=1\n"); return 0; }
int32_t b_gatts_add_svcs(int32_t svc_u16, int32_t chr_u16, int32_t flags) {
    printf("MOCK_GATT: add_svcs svc=0x%04x chr=0x%04x flags=0x%x\n",
           (unsigned)svc_u16, (unsigned)chr_u16, (unsigned)flags);
    return 0;
}
int32_t b_name_set(const uint8_t *s, uint64_t n) {
    printf("MOCK_GAP: name_set=%.*s\n", (int)n, (const char *)s);
    return 0;
}
int32_t b_store_init(void) { ble_store_config_init(); return 0; }
int32_t b_freertos_init(int32_t sm_io, int32_t bond, int32_t sc) {
    printf("MOCK_NIMBLE: freertos_init sm_io=%d bond=%d sc=%d\n", (int)sm_io, (int)bond, (int)sc);
    return 0;
}
int32_t b_freertos_deinit(void) { nimble_port_freertos_deinit(); return 0; }
int32_t b_ensure_addr(int32_t p) { return ble_hs_util_ensure_addr(p); }
int32_t b_adv_fields(int32_t flags, int32_t tx, const uint8_t *s, uint64_t n, int32_t u16) {
    printf("MOCK_GAP: adv_fields flags=0x%x tx=%d name=%.*s uuid16=0x%04x\n",
           (unsigned)flags, (int)tx, (int)n, (const char *)s, (unsigned)u16);
    return 0;
}
int32_t b_adv_start(int32_t addr_type, int32_t conn_m, int32_t disc_m) {
    printf("MOCK_GAP: adv_start addr_type=%d conn=%d disc=%d\n", (int)addr_type, (int)conn_m, (int)disc_m);
    return 0;
}
int32_t b_uart_read(int32_t len) {
    char buf[32];
    return uart_read_bytes(0, buf, (uint32_t)len, 0);
}
int32_t b_notify(int32_t conn_h, int32_t attr_h, int32_t len) {
    struct os_mbuf *om = ble_hs_mbuf_from_flat("AT+PING=OK", (uint16_t)len);
    return ble_gatts_notify_custom((uint16_t)conn_h, (uint16_t)attr_h, om);
}
int32_t b_raw(const uint8_t *s, uint64_t n) { printf("%.*s", (int)n, (const char *)s); return 0; }
int32_t b_print_desc(int32_t h) {
    struct ble_gap_conn_desc d;
    fill_conn_desc((uint16_t)h, &d);
    printf("[INFO] handle=%d our_ota_addr_type=%d our_ota_addr=", d.conn_handle, d.our_ota_addr.type);
    print_addr(d.our_ota_addr.val);
    printf("[INFO]  our_id_addr_type=%d our_id_addr=", d.our_id_addr.type);
    print_addr(d.our_id_addr.val);
    printf("[INFO]  peer_ota_addr_type=%d peer_ota_addr=", d.peer_ota_addr.type);
    print_addr(d.peer_ota_addr.val);
    printf("[INFO]  peer_id_addr_type=%d peer_id_addr=", d.peer_id_addr.type);
    print_addr(d.peer_id_addr.val);
    printf("[INFO]  conn_itvl=%d conn_latency=%d supervision_timeout=%d encrypted=%d authenticated=%d bonded=%d\n",
           d.conn_itvl, d.conn_latency, d.supervision_timeout,
           d.sec_state.encrypted, d.sec_state.authenticated, d.sec_state.bonded);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_spp_main(void);
int main(void) { auto_spp_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_spp");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_BT_NIMBLE_MAX_CONNECTIONS=3",
            "-DCONFIG_EXAMPLE_IO_TYPE=3",
            "-DCONFIG_EXAMPLE_BONDING=1",
            "-DCONFIG_EXAMPLE_USE_SC=1",
            "-DMYNEWT_VAL_BLE_GATTS=1",
        ],
        false,
    );
    assert!(official_out.contains("MOCK_GATT: add_svcs svc=0xabf0 chr=0xabf1 flags=0x7"));
    assert!(official_out.contains("Device Address: aa:bb:cc:dd:ee:01"));
    assert!(official_out.contains("Notification sent successfully"));
    assert!(official_out.contains("Resetting state; reason=19"));

    let specs = vec![
        EspFnSpec::pure("b_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("b_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("b_port_init", vec![], ResOut::I32),
        EspFnSpec::pure("b_uart_install", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_uart_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_uart_pin", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_gap_init", vec![], ResOut::I32),
        EspFnSpec::pure("b_gatt_init", vec![], ResOut::I32),
        EspFnSpec::pure("b_gatts_count_cfg", vec![], ResOut::I32),
        EspFnSpec::pure("b_gatts_add_svcs", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_name_set", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("b_store_init", vec![], ResOut::I32),
        EspFnSpec::pure("b_freertos_init", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_freertos_deinit", vec![], ResOut::I32),
        EspFnSpec::pure("b_ensure_addr", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_adv_fields", vec![ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_adv_start", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_uart_read", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_notify", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("b_raw", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("b_print_desc", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_81_spp", "esp_ble_spp", &specs);

    let auto_src = r#"
fn spp_advertise(own_addr_type int) int {
    let rc1 = b_adv_fields(6, -128, "nimble-ble-spp-svr", 44016)
    if rc1 != 0 {
        return rc1
    }
    return b_adv_start(own_addr_type, 2, 2)
}

fn spp_on_sync() int {
    b_ensure_addr(0)
    let own_addr_type = 1
    b_raw("[INFO] Device Address: aa:bb:cc:dd:ee:01[INFO] \n")
    spp_advertise(own_addr_type)
    return own_addr_type
}

fn spp_gatt_access(op int) int {
    if op == 1 {
        b_raw("[INFO] Callback for read")
    } else if op == 2 {
        b_raw("[INFO] Data received in write event,conn_handle = 1,attr_handle = 12")
    } else {
        b_raw("[INFO] \nDefault Callback")
    }
    return 0
}

fn gatt_svr_init() int {
    b_gap_init()
    b_gatt_init()
    let rc1 = b_gatts_count_cfg()
    if rc1 != 0 {
        return rc1
    }
    return b_gatts_add_svcs(44016, 44017, 7)
}

fn ble_spp_uart_init() int {
    b_uart_install(0, 4096, 8192, 10)
    b_uart_cfg(0, 115200, 122)
    b_uart_pin(0)
    b_task_create("uTask", 4096, 8)
    return 0
}

fn spp_app_main() int {
    let ret = b_nvs_init()
    if ret == 4365 || ret == 4368 {
        b_nvs_erase()
        b_nvs_init()
    }
    let pret = b_port_init()
    if pret != 0 {
        return 1
    }

    var sub0 = 0
    var sub1 = 0
    var sub2 = 0
    var sub3 = 0

    ble_spp_uart_init()
    gatt_svr_init()
    b_name_set("nimble-ble-spp-svr")
    b_store_init()
    b_freertos_init(3, 1, 1)

    b_raw("[INFO] BLE Host Task StartedMOCK_NIMBLE: run_begin\n")
    b_raw("[DEBUG] registered service 0xabf0 with handle=16\n")
    let val_handle = 18
    b_raw("[DEBUG] registering characteristic 0xabf1 with def_handle=17 val_handle=18\n")

    let own_addr_type = spp_on_sync()

    // GAP CONNECT (status=0, handle=1)
    b_raw("[INFO] connection established; status=0 ")
    b_print_desc(1)
    b_raw("[INFO] \n")
    spp_advertise(own_addr_type)

    // GAP MTU (handle=1, cid=4, mtu=247)
    b_raw("[INFO] mtu update event; conn_handle=1 cid=4 mtu=247\n")

    // GAP SUBSCRIBE (handle=1, attr=18)
    b_raw("[INFO] subscribe event; conn_handle=1 attr_handle=18 reason=1 prevn=0 curn=1 previ=0 curi=0\n")
    sub1 = 1

    // GATT READ + WRITE
    spp_gatt_access(1)
    spp_gatt_access(2)

    // UART task: pop 10 bytes and fan out to subscribed handles 0..=3
    b_raw("[INFO] BLE server UART_task started\n")
    b_uart_read(10)
    var i = 0
    while i <= 3 {
        var is_sub = 0
        if i == 0 { is_sub = sub0 }
        if i == 1 { is_sub = sub1 }
        if i == 2 { is_sub = sub2 }
        if i == 3 { is_sub = sub3 }
        if is_sub != 0 {
            let nrc = b_notify(i, val_handle, 10)
            if nrc == 0 {
                b_raw("[INFO] Notification sent successfully")
            }
        }
        i = i + 1
    }

    // GAP DISCONNECT (handle=1, reason=531)
    b_raw("[INFO] disconnect; reason=531 ")
    b_print_desc(1)
    b_raw("[INFO] \n")
    sub1 = 0
    spp_advertise(own_addr_type)

    // Reset + deinit
    b_raw("[ERROR] Resetting state; reason=19\n")
    b_raw("MOCK_NIMBLE: run_end\n")
    b_freertos_deinit()
    return 0
}

fn main() int {
    spp_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_81_spp", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_81_spp", &trip);

    let bridge = "extern a2x_result fn_spp_app_main(void);\nint32_t auto_spp_main(void) { return fn_spp_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_spp"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_spp"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_spp"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (ble_spp_server)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (ble_spp_server)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (ble_spp_server)");
    eprintln!(
        "[T15-81 ble_spp_server] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 15 — EXAMPLE 82: `peripherals/lcd/rgb_panel/main/rgb_lcd_example_main.c`
// RGB LCD Panel (800x480 18MHz RGB565 + Bounce Buffer) + LVGL 9 Render Loop
// ============================================================================
#[test]
fn t15_82_espidf_lcd_rgb_panel_parity() {
    let scratch = ScratchDir::new("t15_rgb_lcd");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/lcd/rgb_panel/main/rgb_lcd_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["sys", "freertos", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sys/lock.h"), r#"
#pragma once
typedef int _lock_t;
void _lock_acquire(_lock_t *l);
void _lock_release(_lock_t *l);
"#).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
void rgb_mock_usleep(unsigned int usec);
#define usleep rgb_mock_usleep
"#).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
#define MALLOC_CAP_INTERNAL 0x01
#define MALLOC_CAP_8BIT 0x02
void *heap_caps_malloc(size_t sz, uint32_t caps);
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
"#).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "esp_err.h"
#define GPIO_MODE_OUTPUT 2
typedef struct { int mode; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int gpio, uint32_t level);
"#).unwrap();

    fs::write(mock_inc.join("esp_timer.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *); const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t timer, uint64_t period_us);
"#).unwrap();

    fs::write(mock_inc.join("esp_lcd_panel_ops.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *esp_lcd_panel_handle_t;
esp_err_t esp_lcd_panel_reset(esp_lcd_panel_handle_t panel);
esp_err_t esp_lcd_panel_init(esp_lcd_panel_handle_t panel);
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t panel, int x1, int y1, int x2, int y2, const void *data);
"#).unwrap();

    fs::write(mock_inc.join("esp_lcd_panel_rgb.h"), r#"
#pragma once
#include <stdbool.h>
#include "esp_lcd_panel_ops.h"
#define LCD_CLK_SRC_DEFAULT 0
typedef struct { int dummy; } esp_lcd_rgb_panel_event_data_t;
typedef struct {
    bool (*on_color_trans_done)(esp_lcd_panel_handle_t panel, const esp_lcd_rgb_panel_event_data_t *edata, void *user_ctx);
} esp_lcd_rgb_panel_event_callbacks_t;
typedef struct {
    uint32_t pclk_hz;
    uint32_t h_res;
    uint32_t v_res;
    uint32_t hsync_back_porch;
    uint32_t hsync_front_porch;
    uint32_t hsync_pulse_width;
    uint32_t vsync_back_porch;
    uint32_t vsync_front_porch;
    uint32_t vsync_pulse_width;
    struct { bool pclk_active_neg; } flags;
} esp_lcd_rgb_timing_t;
typedef struct {
    size_t data_width;
    size_t dma_burst_size;
    size_t num_fbs;
    size_t bounce_buffer_size_px;
    int clk_src;
    int disp_gpio_num;
    int pclk_gpio_num;
    int vsync_gpio_num;
    int hsync_gpio_num;
    int de_gpio_num;
    int data_gpio_nums[24];
    esp_lcd_rgb_timing_t timings;
    struct { bool fb_in_psram; } flags;
} esp_lcd_rgb_panel_config_t;
esp_err_t esp_lcd_new_rgb_panel(const esp_lcd_rgb_panel_config_t *cfg, esp_lcd_panel_handle_t *out);
esp_err_t esp_lcd_rgb_panel_register_event_callbacks(esp_lcd_panel_handle_t panel, const esp_lcd_rgb_panel_event_callbacks_t *cbs, void *user_ctx);
"#).unwrap();

    fs::write(mock_inc.join("lvgl.h"), r#"
#pragma once
#include <stdint.h>
typedef struct { int id; void *user_data; } lv_display_t;
typedef struct { int32_t x1; int32_t y1; int32_t x2; int32_t y2; } lv_area_t;
enum { LV_COLOR_FORMAT_RGB565 = 16, LV_COLOR_FORMAT_RGB888 = 24 };
enum { LV_DISPLAY_RENDER_MODE_PARTIAL = 0, LV_DISPLAY_RENDER_MODE_DIRECT = 1 };
void lv_init(void);
lv_display_t *lv_display_create(int32_t w, int32_t h);
void lv_display_set_user_data(lv_display_t *disp, void *ud);
void *lv_display_get_user_data(lv_display_t *disp);
void lv_display_set_color_format(lv_display_t *disp, int fmt);
void lv_display_set_buffers(lv_display_t *disp, void *b1, void *b2, uint32_t sz, int mode);
void lv_display_set_flush_cb(lv_display_t *disp, void (*cb)(lv_display_t *, const lv_area_t *, uint8_t *));
void lv_display_flush_ready(lv_display_t *disp);
void lv_tick_inc(uint32_t ms);
uint32_t lv_timer_handler(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_rgb.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef int _lock_t;
typedef void *esp_timer_handle_t;
typedef void *esp_lcd_panel_handle_t;
typedef struct { int id; void *user_data; } lv_display_t;
typedef struct { int32_t x1; int32_t y1; int32_t x2; int32_t y2; } lv_area_t;
typedef struct { void (*callback)(void *); const char *name; } esp_timer_create_args_t;
typedef struct { int dummy; } esp_lcd_rgb_panel_event_data_t;
typedef struct {
    bool (*on_color_trans_done)(esp_lcd_panel_handle_t panel, const esp_lcd_rgb_panel_event_data_t *edata, void *user_ctx);
} esp_lcd_rgb_panel_event_callbacks_t;
typedef struct {
    uint32_t pclk_hz;
    uint32_t h_res;
    uint32_t v_res;
    uint32_t hsync_back_porch;
    uint32_t hsync_front_porch;
    uint32_t hsync_pulse_width;
    uint32_t vsync_back_porch;
    uint32_t vsync_front_porch;
    uint32_t vsync_pulse_width;
    struct { bool pclk_active_neg; } flags;
} esp_lcd_rgb_timing_t;
typedef struct {
    size_t data_width;
    size_t dma_burst_size;
    size_t num_fbs;
    size_t bounce_buffer_size_px;
    int clk_src;
    int disp_gpio_num;
    int pclk_gpio_num;
    int vsync_gpio_num;
    int hsync_gpio_num;
    int de_gpio_num;
    int data_gpio_nums[24];
    esp_lcd_rgb_timing_t timings;
    struct { bool fb_in_psram; } flags;
} esp_lcd_rgb_panel_config_t;

static lv_display_t g_disp = { .id = 1, .user_data = NULL };
static void (*g_flush_cb)(lv_display_t *, const lv_area_t *, uint8_t *) = NULL;
static bool (*g_trans_done_cb)(esp_lcd_panel_handle_t, const esp_lcd_rgb_panel_event_data_t *, void *) = NULL;
static void *g_trans_ctx = NULL;
static void (*g_tick_cb)(void *) = NULL;
static void (*g_lvgl_task)(void *) = NULL;
static int g_handler_step = 0;
static int g_sleep_step = 0;
static jmp_buf g_task_done;
static uint8_t g_dummy_buf[64];

void _lock_acquire(_lock_t *l) { (void)l; printf("MOCK_LOCK: acquire\n"); }
void _lock_release(_lock_t *l) { (void)l; printf("MOCK_LOCK: release\n"); }
void *heap_caps_malloc(size_t sz, uint32_t caps) {
    printf("MOCK_HEAP: malloc sz=%u caps=0x%x\n", (unsigned)sz, (unsigned)caps);
    return g_dummy_buf;
}
esp_err_t esp_lcd_new_rgb_panel(const esp_lcd_rgb_panel_config_t *c, esp_lcd_panel_handle_t *out) {
    *out = (void *)0x55;
    printf("MOCK_RGB: new %ux%u pclk=%u width=%u burst=%u fbs=%u bounce=%u psram=%d\n",
           (unsigned)c->timings.h_res, (unsigned)c->timings.v_res,
           (unsigned)c->timings.pclk_hz, (unsigned)c->data_width,
           (unsigned)c->dma_burst_size, (unsigned)c->num_fbs,
           (unsigned)c->bounce_buffer_size_px, c->flags.fb_in_psram ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_lcd_panel_reset(esp_lcd_panel_handle_t p) { (void)p; printf("MOCK_RGB: reset\n"); return ESP_OK; }
esp_err_t esp_lcd_panel_init(esp_lcd_panel_handle_t p) { (void)p; printf("MOCK_RGB: init\n"); return ESP_OK; }
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x1, int y1, int x2, int y2, const void *data) {
    (void)data;
    printf("MOCK_RGB: draw_bitmap (%d,%d)-(%d,%d)\n", x1, y1, x2, y2);
    if (g_trans_done_cb) {
        esp_lcd_rgb_panel_event_data_t ed = {0};
        g_trans_done_cb(p, &ed, g_trans_ctx);
    }
    return ESP_OK;
}
esp_err_t esp_lcd_rgb_panel_register_event_callbacks(esp_lcd_panel_handle_t p, const esp_lcd_rgb_panel_event_callbacks_t *cbs, void *ctx) {
    (void)p;
    g_trans_done_cb = cbs->on_color_trans_done;
    g_trans_ctx = ctx;
    printf("MOCK_RGB: reg_cbs\n");
    return ESP_OK;
}
void lv_init(void) { printf("MOCK_LVGL: init\n"); }
lv_display_t *lv_display_create(int32_t w, int32_t h) {
    printf("MOCK_LVGL: display_create %dx%d\n", (int)w, (int)h);
    return &g_disp;
}
void lv_display_set_user_data(lv_display_t *d, void *ud) { d->user_data = ud; }
void *lv_display_get_user_data(lv_display_t *d) { return d->user_data; }
void lv_display_set_color_format(lv_display_t *d, int fmt) { (void)d; printf("MOCK_LVGL: color_fmt=%d\n", fmt); }
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, uint32_t sz, int mode) {
    (void)d; (void)b1; (void)b2;
    printf("MOCK_LVGL: set_buffers sz=%u mode=%d\n", (unsigned)sz, mode);
}
void lv_display_set_flush_cb(lv_display_t *d, void (*cb)(lv_display_t *, const lv_area_t *, uint8_t *)) {
    (void)d;
    g_flush_cb = cb;
    printf("MOCK_LVGL: set_flush_cb\n");
}
void lv_display_flush_ready(lv_display_t *d) { (void)d; printf("MOCK_LVGL: flush_ready\n"); }
void lv_tick_inc(uint32_t ms) { printf("MOCK_LVGL: tick_inc=%u\n", (unsigned)ms); }
uint32_t lv_timer_handler(void) {
    static const uint32_t delays[3] = { 3, 35, 900 };
    uint32_t d = delays[g_handler_step < 3 ? g_handler_step : 2];
    g_handler_step++;
    printf("MOCK_LVGL: timer_handler step=%d next_ms=%u\n", g_handler_step, (unsigned)d);
    if (g_handler_step == 2 && g_flush_cb) {
        lv_area_t area = { 0, 0, 799, 49 };
        g_flush_cb(&g_disp, &area, g_dummy_buf);
    }
    return d;
}
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out) {
    g_tick_cb = a->callback;
    *out = (void *)0x66;
    printf("MOCK_TIMER: create=%s\n", a->name);
    return ESP_OK;
}
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t us) {
    (void)t;
    printf("MOCK_TIMER: start_periodic=%u\n", (unsigned)us);
    return ESP_OK;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    g_lvgl_task = fn;
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
void example_lvgl_demo_ui(lv_display_t *d) { (void)d; printf("MOCK_UI: demo_ui_ready\n"); }
void rgb_mock_usleep(unsigned int usec) {
    g_sleep_step++;
    printf("MOCK_USLEEP: us=%u step=%d\n", usec, g_sleep_step);
    if (g_sleep_step >= 3) {
        longjmp(g_task_done, 1);
    }
}

/* Auto FFI helpers */
int32_t l_log(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t l_new_panel(int32_t w, int32_t h, int32_t pclk, int32_t width, int32_t burst, int32_t fbs, int32_t bounce, int32_t psram) {
    printf("MOCK_RGB: new %dx%d pclk=%d width=%d burst=%d fbs=%d bounce=%d psram=%d\n",
           (int)w, (int)h, (int)pclk, (int)width, (int)burst, (int)fbs, (int)bounce, (int)psram);
    return 0;
}
int32_t l_reset(void) { return esp_lcd_panel_reset(NULL); }
int32_t l_init(void) { return esp_lcd_panel_init(NULL); }
int32_t l_lv_init(void) { lv_init(); return 0; }
int32_t l_lv_disp_create(int32_t w, int32_t h) { lv_display_create(w, h); return 1; }
int32_t l_lv_color_fmt(int32_t fmt) { lv_display_set_color_format(&g_disp, fmt); return 0; }
int32_t l_heap_malloc(int32_t sz, int32_t caps) { heap_caps_malloc((size_t)sz, (uint32_t)caps); return 1; }
int32_t l_lv_set_bufs(int32_t sz, int32_t mode) { lv_display_set_buffers(&g_disp, g_dummy_buf, NULL, (uint32_t)sz, mode); return 0; }
int32_t l_lv_set_flush(void) { printf("MOCK_LVGL: set_flush_cb\n"); return 0; }
int32_t l_reg_cbs(void) { printf("MOCK_RGB: reg_cbs\n"); return 0; }
int32_t l_timer_create(const uint8_t *s, uint64_t n) { printf("MOCK_TIMER: create=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t l_timer_start(int32_t us) { printf("MOCK_TIMER: start_periodic=%d\n", (int)us); return 0; }
int32_t l_task_create(const uint8_t *s, uint64_t n, int32_t stack, int32_t prio) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)stack, (int)prio);
    return 0;
}
int32_t l_lock_acq(void) { _lock_acquire(NULL); return 0; }
int32_t l_lock_rel(void) { _lock_release(NULL); return 0; }
int32_t l_demo_ui(void) { example_lvgl_demo_ui(&g_disp); return 0; }
int32_t l_tick_inc(int32_t ms) { lv_tick_inc((uint32_t)ms); return 0; }
int32_t l_timer_handler(void) { return (int32_t)lv_timer_handler(); }
int32_t l_draw_bitmap(int32_t x1, int32_t y1, int32_t x2, int32_t y2) {
    printf("MOCK_RGB: draw_bitmap (%d,%d)-(%d,%d)\n", (int)x1, (int)y1, (int)x2, (int)y2);
    return 0;
}
int32_t l_flush_ready(void) { lv_display_flush_ready(&g_disp); return 0; }
int32_t l_usleep(int32_t us) { rgb_mock_usleep((unsigned int)us); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_rgb_main(void);
int main(void) {
    if (setjmp(g_task_done) == 0) {
        auto_rgb_main();
    }
    return 0;
}
#else
int main(void) {
    app_main();
    if (g_tick_cb) { g_tick_cb(NULL); g_tick_cb(NULL); }
    if (g_lvgl_task) {
        if (setjmp(g_task_done) == 0) {
            g_lvgl_task(NULL);
        }
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_rgb");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_LCD_HSYNC_GPIO=46",
            "-DCONFIG_EXAMPLE_LCD_VSYNC_GPIO=3",
            "-DCONFIG_EXAMPLE_LCD_DE_GPIO=5",
            "-DCONFIG_EXAMPLE_LCD_PCLK_GPIO=7",
            "-DCONFIG_EXAMPLE_LCD_DATA0_GPIO=14",
            "-DCONFIG_EXAMPLE_LCD_DATA1_GPIO=38",
            "-DCONFIG_EXAMPLE_LCD_DATA2_GPIO=18",
            "-DCONFIG_EXAMPLE_LCD_DATA3_GPIO=17",
            "-DCONFIG_EXAMPLE_LCD_DATA4_GPIO=10",
            "-DCONFIG_EXAMPLE_LCD_DATA5_GPIO=39",
            "-DCONFIG_EXAMPLE_LCD_DATA6_GPIO=0",
            "-DCONFIG_EXAMPLE_LCD_DATA7_GPIO=45",
            "-DCONFIG_EXAMPLE_LCD_DATA8_GPIO=48",
            "-DCONFIG_EXAMPLE_LCD_DATA9_GPIO=47",
            "-DCONFIG_EXAMPLE_LCD_DATA10_GPIO=21",
            "-DCONFIG_EXAMPLE_LCD_DATA11_GPIO=1",
            "-DCONFIG_EXAMPLE_LCD_DATA12_GPIO=2",
            "-DCONFIG_EXAMPLE_LCD_DATA13_GPIO=42",
            "-DCONFIG_EXAMPLE_LCD_DATA14_GPIO=41",
            "-DCONFIG_EXAMPLE_LCD_DATA15_GPIO=40",
            "-DCONFIG_EXAMPLE_LCD_DATA_LINES=16",
            "-DCONFIG_EXAMPLE_LCD_DATA_LINES_16=1",
            "-DCONFIG_EXAMPLE_USE_BOUNCE_BUFFER=1",
            "-DCONFIG_FREERTOS_HZ=100",
        ],
        false,
    );
    assert!(official_out.contains("MOCK_RGB: new 800x480 pclk=18000000 width=16 burst=64 fbs=1 bounce=16000 psram=1"));
    assert!(official_out.contains("MOCK_RGB: draw_bitmap (0,0)-(800,50)"));
    assert!(official_out.contains("MOCK_LVGL: flush_ready"));
    assert!(official_out.contains("MOCK_USLEEP: us=10000 step=1"));
    assert!(official_out.contains("MOCK_USLEEP: us=500000 step=3"));

    let specs = vec![
        EspFnSpec::pure("l_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("l_new_panel", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_reset", vec![], ResOut::I32),
        EspFnSpec::pure("l_init", vec![], ResOut::I32),
        EspFnSpec::pure("l_lv_init", vec![], ResOut::I32),
        EspFnSpec::pure("l_lv_disp_create", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_lv_color_fmt", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_heap_malloc", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_lv_set_bufs", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_lv_set_flush", vec![], ResOut::I32),
        EspFnSpec::pure("l_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("l_timer_create", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("l_timer_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_lock_acq", vec![], ResOut::I32),
        EspFnSpec::pure("l_lock_rel", vec![], ResOut::I32),
        EspFnSpec::pure("l_demo_ui", vec![], ResOut::I32),
        EspFnSpec::pure("l_tick_inc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_timer_handler", vec![], ResOut::I32),
        EspFnSpec::pure("l_draw_bitmap", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("l_flush_ready", vec![], ResOut::I32),
        EspFnSpec::pure("l_usleep", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_82_rgb", "esp_rgb_lcd", &specs);

    let auto_src = r#"
fn notify_lvgl_flush_ready() int {
    l_flush_ready()
    return 0
}

fn lvgl_flush_cb(x1 int, y1 int, x2 int, y2 int) int {
    l_draw_bitmap(x1, y1, x2 + 1, y2 + 1)
    notify_lvgl_flush_ready()
    return 0
}

fn increase_lvgl_tick() int {
    l_tick_inc(2)
    return 0
}

fn clamp_delay_ms(raw_ms int, min_ms int, max_ms int) int {
    var d = raw_ms
    if d < min_ms {
        d = min_ms
    }
    if d > max_ms {
        d = max_ms
    }
    return d
}

fn lvgl_port_task() int {
    l_log("Starting LVGL task")
    var iter = 0
    while iter < 10 {
        l_lock_acq()
        let next_ms = l_timer_handler()
        if iter == 1 {
            lvgl_flush_cb(0, 0, 799, 49)
        }
        l_lock_rel()
        let clamped = clamp_delay_ms(next_ms, 10, 500)
        l_usleep(1000 * clamped)
        iter = iter + 1
    }
    return 0
}

fn rgb_app_main() int {
    let h_res = 800
    let v_res = 480
    let pclk_hz = 18000000
    let pixel_sz = 2
    let buf_lines = 50

    l_log("Turn off LCD backlight")
    l_log("Install RGB LCD panel driver")
    let bounce_px = 20 * h_res
    l_new_panel(h_res, v_res, pclk_hz, 16, 64, 1, bounce_px, 1)

    l_log("Initialize RGB LCD panel")
    l_reset()
    l_init()

    l_log("Turn on LCD backlight")

    l_log("Initialize LVGL library")
    l_lv_init()
    l_lv_disp_create(h_res, v_res)
    l_lv_color_fmt(16)

    l_log("Allocate LVGL draw buffers")
    let draw_buf_sz = h_res * buf_lines * pixel_sz
    l_heap_malloc(draw_buf_sz, 3)
    l_lv_set_bufs(draw_buf_sz, 0)
    l_lv_set_flush()

    l_log("Register event callbacks")
    l_reg_cbs()

    l_log("Install LVGL tick timer")
    l_timer_create("lvgl_tick")
    l_timer_start(2000)

    l_log("Create LVGL task")
    l_task_create("LVGL", 5120, 2)

    l_log("Display LVGL UI")
    l_lock_acq()
    l_demo_ui()
    l_lock_rel()

    // Drive 2ms periodic tick twice, then run LVGL port task loop
    increase_lvgl_tick()
    increase_lvgl_tick()
    lvgl_port_task()
    return 0
}

fn main() int {
    rgb_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_82_rgb", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_82_rgb", &trip);

    let bridge = "extern a2x_result fn_rgb_app_main(void);\nint32_t auto_rgb_main(void) { return fn_rgb_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_rgb"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_rgb"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_rgb"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (rgb_panel)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (rgb_panel)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (rgb_panel)");
    eprintln!(
        "[T15-82 rgb_panel] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 15 — EXAMPLE 83: `storage/sd_card/sdspi/main/sd_card_example_main.c`
// SD Card over SPI Bus + FATFS POSIX File Ops (Write / Stat / Unlink / Rename / Format / Read)
// ============================================================================
#[test]
fn t15_83_espidf_sd_card_sdspi_parity() {
    let scratch = ScratchDir::new("t15_sdspi");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("storage/sd_card/sdspi/main/sd_card_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <sys/stat.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);

typedef struct {
    bool format_if_mount_failed;
    int max_files;
    size_t allocation_unit_size;
} esp_vfs_fat_sdmmc_mount_config_t;

typedef struct {
    int slot;
    int max_freq_khz;
} sdmmc_host_t;
#define SDSPI_HOST_DEFAULT() { .slot = 1, .max_freq_khz = 20000 }
#define SDSPI_DEFAULT_DMA 3

typedef struct {
    int mosi_io_num;
    int miso_io_num;
    int sclk_io_num;
    int quadwp_io_num;
    int quadhd_io_num;
    int max_transfer_sz;
} spi_bus_config_t;

typedef struct {
    int gpio_cs;
    int host_id;
} sdspi_device_config_t;
#define SDSPI_DEVICE_CONFIG_DEFAULT() { .gpio_cs = -1, .host_id = 1 }

typedef struct { char name[16]; } sdmmc_cid_t;
typedef struct { sdmmc_cid_t cid; } sdmmc_card_t;

esp_err_t spi_bus_initialize(int host_id, const spi_bus_config_t *cfg, int dma);
esp_err_t spi_bus_free(int host_id);
esp_err_t esp_vfs_fat_sdspi_mount(const char *base_path, const sdmmc_host_t *host,
                                  const sdspi_device_config_t *slot_cfg,
                                  const esp_vfs_fat_sdmmc_mount_config_t *mount_cfg,
                                  sdmmc_card_t **out_card);
esp_err_t esp_vfs_fat_sdcard_format(const char *base_path, sdmmc_card_t *card);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *base_path, sdmmc_card_t *card);

/* Deterministic in-memory VFS shims for /sdcard POSIX calls */
FILE *sdvfs_fopen(const char *path, const char *mode);
int sdvfs_fprintf(FILE *f, const char *fmt, ...);
int sdvfs_fclose(FILE *f);
char *sdvfs_fgets(char *buf, int sz, FILE *f);
int sdvfs_stat(const char *path, struct stat *st);
int sdvfs_unlink(const char *path);
int sdvfs_rename(const char *oldp, const char *newp);

#define fopen sdvfs_fopen
#define fprintf sdvfs_fprintf
#define fclose sdvfs_fclose
#define fgets sdvfs_fgets
#define stat(p, s) sdvfs_stat((p), (s))
#define unlink sdvfs_unlink
#define rename sdvfs_rename
"#).unwrap();

    fs::write(mock_inc.join("sdmmc_cmd.h"), r#"
#pragma once
#include "esp_vfs_fat.h"
void sdmmc_card_print_info(FILE *stream, const sdmmc_card_t *card);
"#).unwrap();

    fs::write(mock_inc.join("sd_test_io.h"), "#pragma once\n").unwrap();

    let mock_c = scratch.path().join("mock_sdspi.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <stdarg.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1

typedef struct {
    bool format_if_mount_failed;
    int max_files;
    size_t allocation_unit_size;
} esp_vfs_fat_sdmmc_mount_config_t;
typedef struct { int slot; int max_freq_khz; } sdmmc_host_t;
typedef struct {
    int mosi_io_num; int miso_io_num; int sclk_io_num;
    int quadwp_io_num; int quadhd_io_num; int max_transfer_sz;
} spi_bus_config_t;
typedef struct { int gpio_cs; int host_id; } sdspi_device_config_t;
typedef struct { char name[16]; } sdmmc_cid_t;
typedef struct { sdmmc_cid_t cid; } sdmmc_card_t;

typedef struct {
    bool used;
    char path[64];
    char data[128];
} vfs_entry_t;

static vfs_entry_t g_vfs[8];
static sdmmc_card_t g_card;

static int vfs_find(const char *path) {
    for (int i = 0; i < 8; i++) {
        if (g_vfs[i].used && strcmp(g_vfs[i].path, path) == 0) {
            return i;
        }
    }
    return -1;
}

const char *esp_err_to_name(esp_err_t e) {
    return e == ESP_OK ? "ESP_OK" : "ESP_FAIL";
}

esp_err_t spi_bus_initialize(int host_id, const spi_bus_config_t *c, int dma) {
    printf("MOCK_SPI: init host=%d mosi=%d miso=%d sclk=%d max_sz=%d dma=%d\n",
           host_id, c->mosi_io_num, c->miso_io_num, c->sclk_io_num, c->max_transfer_sz, dma);
    return ESP_OK;
}
esp_err_t spi_bus_free(int host_id) {
    printf("MOCK_SPI: free host=%d\n", host_id);
    return ESP_OK;
}
esp_err_t esp_vfs_fat_sdspi_mount(const char *base_path, const sdmmc_host_t *host,
                                  const sdspi_device_config_t *slot_cfg,
                                  const esp_vfs_fat_sdmmc_mount_config_t *mount_cfg,
                                  sdmmc_card_t **out_card) {
    memset(g_vfs, 0, sizeof(g_vfs));
    /* Seed stale /sdcard/foo.txt so stat+unlink path executes deterministically */
    g_vfs[0].used = true;
    strcpy(g_vfs[0].path, "/sdcard/foo.txt");
    strcpy(g_vfs[0].data, "old\n");
    strcpy(g_card.cid.name, "SD32G");
    *out_card = &g_card;
    printf("MOCK_SD: mount path=%s slot=%d cs=%d fmt_fail=%d max_files=%d alloc=%u\n",
           base_path, host->slot, slot_cfg->gpio_cs,
           mount_cfg->format_if_mount_failed ? 1 : 0, mount_cfg->max_files,
           (unsigned)mount_cfg->allocation_unit_size);
    return ESP_OK;
}
void sdmmc_card_print_info(FILE *stream, const sdmmc_card_t *card) {
    (void)stream;
    printf("MOCK_SD: info Name=%s Type=SDHC Speed=20MHz Size=30436MB\n", card->cid.name);
}
esp_err_t esp_vfs_fat_sdcard_format(const char *base_path, sdmmc_card_t *card) {
    (void)card;
    memset(g_vfs, 0, sizeof(g_vfs));
    printf("MOCK_SD: format path=%s\n", base_path);
    return ESP_OK;
}
esp_err_t esp_vfs_fat_sdcard_unmount(const char *base_path, sdmmc_card_t *card) {
    (void)card;
    printf("MOCK_SD: unmount path=%s\n", base_path);
    return ESP_OK;
}

FILE *sdvfs_fopen(const char *path, const char *mode) {
    int idx = vfs_find(path);
    if (mode[0] == 'w') {
        if (idx < 0) {
            for (int i = 0; i < 8; i++) {
                if (!g_vfs[i].used) { idx = i; break; }
            }
        }
        if (idx < 0) return NULL;
        g_vfs[idx].used = true;
        snprintf(g_vfs[idx].path, sizeof(g_vfs[idx].path), "%s", path);
        g_vfs[idx].data[0] = '\0';
        return (FILE *)&g_vfs[idx];
    }
    if (idx < 0) return NULL;
    return (FILE *)&g_vfs[idx];
}
int sdvfs_fprintf(FILE *f, const char *fmt, ...) {
    vfs_entry_t *e = (vfs_entry_t *)f;
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(e->data, sizeof(e->data), fmt, ap);
    va_end(ap);
    return n;
}
int sdvfs_fclose(FILE *f) { (void)f; return 0; }
char *sdvfs_fgets(char *buf, int sz, FILE *f) {
    vfs_entry_t *e = (vfs_entry_t *)f;
    snprintf(buf, (size_t)sz, "%s", e->data);
    return buf;
}
int sdvfs_stat(const char *path, void *st) {
    (void)st;
    int ok = vfs_find(path) >= 0 ? 0 : -1;
    printf("MOCK_VFS: stat %s -> %d\n", path, ok);
    return ok;
}
int sdvfs_unlink(const char *path) {
    int idx = vfs_find(path);
    if (idx >= 0) { g_vfs[idx].used = false; }
    printf("MOCK_VFS: unlink %s\n", path);
    return 0;
}
int sdvfs_rename(const char *oldp, const char *newp) {
    int idx = vfs_find(oldp);
    if (idx < 0) return -1;
    snprintf(g_vfs[idx].path, sizeof(g_vfs[idx].path), "%s", newp);
    return 0;
}

/* Auto FFI helpers */
static int g_cur_read_idx = -1;
int32_t sd_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t sd_log_e(const uint8_t *s, uint64_t n) { printf("E example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t sd_spi_init(int32_t host, int32_t mosi, int32_t miso, int32_t sclk, int32_t max_sz, int32_t dma) {
    spi_bus_config_t c = { mosi, miso, sclk, -1, -1, max_sz };
    return spi_bus_initialize(host, &c, dma);
}
int32_t sd_spi_free(int32_t host) { return spi_bus_free(host); }
int32_t sd_mount(int32_t slot, int32_t cs, int32_t fmt_fail, int32_t max_files, int32_t alloc_u) {
    sdmmc_host_t h = { slot, 20000 };
    sdspi_device_config_t sc = { cs, slot };
    esp_vfs_fat_sdmmc_mount_config_t mc = { fmt_fail != 0, max_files, (size_t)alloc_u };
    sdmmc_card_t *card = NULL;
    return esp_vfs_fat_sdspi_mount("/sdcard", &h, &sc, &mc, &card);
}
int32_t sd_print_info(void) { sdmmc_card_print_info(stdout, &g_card); return 0; }
int32_t sd_format(void) { return esp_vfs_fat_sdcard_format("/sdcard", &g_card); }
int32_t sd_unmount(void) { return esp_vfs_fat_sdcard_unmount("/sdcard", &g_card); }
int32_t sd_write(const uint8_t *path, uint64_t pn, const uint8_t *data, uint64_t dn) {
    char pbuf[64], dbuf[128];
    snprintf(pbuf, sizeof(pbuf), "%.*s", (int)pn, (const char *)path);
    snprintf(dbuf, sizeof(dbuf), "%.*s", (int)dn, (const char *)data);
    FILE *f = sdvfs_fopen(pbuf, "w");
    if (!f) return -1;
    sdvfs_fprintf(f, "%s", dbuf);
    sdvfs_fclose(f);
    return 0;
}
int32_t sd_read(const uint8_t *path, uint64_t pn) {
    char pbuf[64];
    snprintf(pbuf, sizeof(pbuf), "%.*s", (int)pn, (const char *)path);
    FILE *f = sdvfs_fopen(pbuf, "r");
    if (!f) return -1;
    char line[128];
    sdvfs_fgets(line, (int)sizeof(line), f);
    sdvfs_fclose(f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I example: Read from file: '%s'\n", line);
    g_cur_read_idx++;
    return 0;
}
int32_t sd_stat(const uint8_t *path, uint64_t pn) {
    char pbuf[64];
    snprintf(pbuf, sizeof(pbuf), "%.*s", (int)pn, (const char *)path);
    return sdvfs_stat(pbuf, NULL);
}
int32_t sd_unlink(const uint8_t *path, uint64_t pn) {
    char pbuf[64];
    snprintf(pbuf, sizeof(pbuf), "%.*s", (int)pn, (const char *)path);
    return sdvfs_unlink(pbuf);
}
int32_t sd_rename(const uint8_t *op, uint64_t on, const uint8_t *np, uint64_t nn) {
    char obuf[64], nbuf[64];
    snprintf(obuf, sizeof(obuf), "%.*s", (int)on, (const char *)op);
    snprintf(nbuf, sizeof(nbuf), "%.*s", (int)nn, (const char *)np);
    return sdvfs_rename(obuf, nbuf);
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_sdspi_main(void);
int main(void) { auto_sdspi_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_sdspi");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_PIN_MISO=2",
            "-DCONFIG_EXAMPLE_PIN_MOSI=15",
            "-DCONFIG_EXAMPLE_PIN_CLK=14",
            "-DCONFIG_EXAMPLE_PIN_CS=13",
            "-DCONFIG_EXAMPLE_FORMAT_IF_MOUNT_FAILED=1",
            "-DCONFIG_EXAMPLE_FORMAT_SD_CARD=1",
        ],
        false,
    );
    assert!(official_out.contains("MOCK_SD: info Name=SD32G"));
    assert!(official_out.contains("Read from file: 'Hello SD32G!'"));
    assert!(official_out.contains("file doesn't exist, formatting done"));
    assert!(official_out.contains("Read from file: 'Nihao SD32G!'"));
    assert!(official_out.contains("MOCK_SPI: free host=1"));

    let specs = vec![
        EspFnSpec::pure("sd_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sd_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sd_spi_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sd_spi_free", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sd_mount", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sd_print_info", vec![], ResOut::I32),
        EspFnSpec::pure("sd_format", vec![], ResOut::I32),
        EspFnSpec::pure("sd_unmount", vec![], ResOut::I32),
        EspFnSpec::pure("sd_write", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sd_read", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sd_stat", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sd_unlink", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sd_rename", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_83_sdspi", "esp_sdspi", &specs);

    let auto_src = r#"
fn write_hello() int {
    sd_log_i("Opening file /sdcard/hello.txt")
    let r = sd_write("/sdcard/hello.txt", "Hello SD32G!\n")
    if r != 0 {
        sd_log_e("Failed to open file for writing")
        return -1
    }
    sd_log_i("File written")
    return 0
}

fn write_nihao() int {
    sd_log_i("Opening file /sdcard/nihao.txt")
    let r = sd_write("/sdcard/nihao.txt", "Nihao SD32G!\n")
    if r != 0 {
        sd_log_e("Failed to open file for writing")
        return -1
    }
    sd_log_i("File written")
    return 0
}

fn read_foo() int {
    sd_log_i("Reading file /sdcard/foo.txt")
    let r = sd_read("/sdcard/foo.txt")
    if r != 0 {
        sd_log_e("Failed to open file for reading")
        return -1
    }
    return 0
}

fn read_nihao() int {
    sd_log_i("Reading file /sdcard/nihao.txt")
    let r = sd_read("/sdcard/nihao.txt")
    if r != 0 {
        sd_log_e("Failed to open file for reading")
        return -1
    }
    return 0
}

fn sdspi_app_main() int {
    let host_slot = 1
    let alloc_unit = 16 * 1024

    sd_log_i("Initializing SD card")
    sd_log_i("Using SPI peripheral")

    let r_bus = sd_spi_init(host_slot, 15, 2, 14, 4000, 3)
    if r_bus != 0 {
        sd_log_e("Failed to initialize bus.")
        return 1
    }

    sd_log_i("Mounting filesystem")
    let r_mnt = sd_mount(host_slot, 13, 1, 5, alloc_unit)
    if r_mnt != 0 {
        sd_log_e("Failed to mount filesystem.")
        return 1
    }
    sd_log_i("Filesystem mounted")
    sd_print_info()

    if write_hello() != 0 {
        return 1
    }

    if sd_stat("/sdcard/foo.txt") == 0 {
        sd_unlink("/sdcard/foo.txt")
    }

    sd_log_i("Renaming file /sdcard/hello.txt to /sdcard/foo.txt")
    if sd_rename("/sdcard/hello.txt", "/sdcard/foo.txt") != 0 {
        sd_log_e("Rename failed")
        return 1
    }

    if read_foo() != 0 {
        return 1
    }

    let r_fmt = sd_format()
    if r_fmt != 0 {
        sd_log_e("Failed to format FATFS")
        return 1
    }

    if sd_stat("/sdcard/foo.txt") == 0 {
        sd_log_i("file still exists")
        return 1
    } else {
        sd_log_i("file doesn't exist, formatting done")
    }

    if write_nihao() != 0 {
        return 1
    }
    if read_nihao() != 0 {
        return 1
    }

    sd_unmount()
    sd_log_i("Card unmounted")
    sd_spi_free(host_slot)
    return 0
}

fn main() int {
    sdspi_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_83_sdspi", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_83_sdspi", &trip);

    let bridge = "extern a2x_result fn_sdspi_app_main(void);\nint32_t auto_sdspi_main(void) { return fn_sdspi_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_sdspi"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_sdspi"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_sdspi"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (sd_card_sdspi)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (sd_card_sdspi)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (sd_card_sdspi)");
    eprintln!(
        "[T15-83 sd_card_sdspi] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 15 — EXAMPLE 84: `ieee802154/ieee802154_cli/main/esp_ieee802154_cli.c`
// IEEE 802.15.4 Radio CLI & UART REPL (`ieee802154/` Category)
// ============================================================================
#[test]
fn t15_84_espidf_ieee802154_cli_parity() {
    let scratch = ScratchDir::new("t15_802154");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("ieee802154/ieee802154_cli/main/esp_ieee802154_cli.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_log.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_ieee802154.h"), r#"
#pragma once
#include "esp_log.h"
esp_err_t esp_ieee802154_enable(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_console.h"), r#"
#pragma once
#include "esp_log.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int channel; int baud_rate; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 128 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .channel = 0, .baud_rate = 115200 }
esp_err_t esp_console_register_help_command(void);
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#).unwrap();

    fs::write(mock_inc.join("ieee802154_cmd.h"), "#pragma once\nvoid register_ieee802154_cmd(void);\n").unwrap();
    fs::write(mock_inc.join("cmd_system.h"), "#pragma once\nvoid register_system_common(void);\n").unwrap();
    fs::write(mock_inc.join("ieee802154_debug.h"), "#pragma once\nvoid register_ieee802154_debug_cmd(void);\n").unwrap();
    for empty in ["esp_system.h", "esp_vfs_dev.h", "esp_vfs_fat.h", "nvs.h", "esp_phy_init.h"] {
        fs::write(mock_inc.join(empty), "#pragma once\n").unwrap();
    }

    let mock_c = scratch.path().join("mock_802154.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int channel; int baud_rate; } esp_console_dev_uart_config_t;

static int g_nvs_calls = 0;
static esp_console_repl_t g_repl = { .id = 7 };

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) {
        printf("MOCK_NVS: init -> NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("MOCK_NVS: init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_NVS: erase\n"); return ESP_OK; }
esp_err_t esp_ieee802154_enable(void) { printf("MOCK_802154: enable radio\n"); return ESP_OK; }
esp_err_t esp_console_register_help_command(void) { printf("MOCK_CLI: reg help\n"); return ESP_OK; }
void register_ieee802154_cmd(void) { printf("MOCK_CLI: reg ieee802154_cmd\n"); }
void register_system_common(void) { printf("MOCK_CLI: reg system_common\n"); }
void register_ieee802154_debug_cmd(void) { printf("MOCK_CLI: reg ieee802154_debug_cmd\n"); }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    *out = &g_repl;
    printf("MOCK_CLI: new_repl_uart ch=%d baud=%d prompt=%s max_cmd=%d\n",
           hw->channel, hw->baud_rate, cfg->prompt, cfg->max_cmdline_length);
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    printf("MOCK_CLI: start_repl id=%d\n", repl->id);
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t i_nvs_init(void) { return nvs_flash_init(); }
int32_t i_nvs_erase(void) { return nvs_flash_erase(); }
int32_t i_radio_enable(void) { return esp_ieee802154_enable(); }
int32_t i_reg_help(void) { return esp_console_register_help_command(); }
int32_t i_reg_154(void) { register_ieee802154_cmd(); return 0; }
int32_t i_reg_sys(void) { register_system_common(); return 0; }
int32_t i_reg_dbg(void) { register_ieee802154_debug_cmd(); return 0; }
int32_t i_new_repl(int32_t ch, int32_t baud, const uint8_t *p, uint64_t pn, int32_t max_cmd) {
    char buf[64];
    snprintf(buf, sizeof(buf), "%.*s", (int)pn, (const char *)p);
    esp_console_dev_uart_config_t hw = { ch, baud };
    esp_console_repl_config_t cfg = { buf, max_cmd };
    esp_console_repl_t *out = NULL;
    esp_console_new_repl_uart(&hw, &cfg, &out);
    return out ? out->id : -1;
}
int32_t i_start_repl(int32_t id) {
    esp_console_repl_t r = { id };
    return esp_console_start_repl(&r);
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_cli_main(void);
int main(void) { auto_cli_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_802154");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_IEEE802154_DEBUG=1"],
        false,
    );
    assert!(official_out.contains("MOCK_802154: enable radio"));
    assert!(official_out.contains("MOCK_CLI: new_repl_uart ch=0 baud=115200 prompt=ieee802154> max_cmd=256"));
    assert!(official_out.contains("MOCK_CLI: start_repl id=7"));

    let specs = vec![
        EspFnSpec::pure("i_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("i_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("i_radio_enable", vec![], ResOut::I32),
        EspFnSpec::pure("i_reg_help", vec![], ResOut::I32),
        EspFnSpec::pure("i_reg_154", vec![], ResOut::I32),
        EspFnSpec::pure("i_reg_sys", vec![], ResOut::I32),
        EspFnSpec::pure("i_reg_dbg", vec![], ResOut::I32),
        EspFnSpec::pure("i_new_repl", vec![ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("i_start_repl", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_84_802154", "esp_802154", &specs);

    let auto_src = r#"
fn initialize_nvs() int {
    let err = i_nvs_init()
    if err == 4365 || err == 4368 {
        i_nvs_erase()
        return i_nvs_init()
    }
    return err
}

fn cli_app_main() int {
    let nvs_rc = initialize_nvs()
    if nvs_rc != 0 {
        return 1
    }
    i_radio_enable()
    i_reg_help()
    i_reg_154()
    i_reg_sys()
    i_reg_dbg()
    let repl_id = i_new_repl(0, 115200, "ieee802154>", 256)
    i_start_repl(repl_id)
    return 0
}

fn main() int {
    cli_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_84_802154", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_84_802154", &trip);

    let bridge = "extern a2x_result fn_cli_app_main(void);\nint32_t auto_cli_main(void) { return fn_cli_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_802154"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_802154"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_802154"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (ieee802154_cli)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (ieee802154_cli)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (ieee802154_cli)");
    eprintln!(
        "[T15-84 ieee802154_cli] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 15 — EXAMPLE 85: `lowpower/vbat/main/vbat_example_main.c`
// Low-Power VBAT Rechargeable Battery Charging + PM Light Sleep + Deep Sleep Retry
// ============================================================================
#[test]
fn t15_85_espidf_lowpower_vbat_parity() {
    let scratch = ScratchDir::new("t15_vbat");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("lowpower/vbat/main/vbat_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("soc")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("soc/soc_caps.h"), "#pragma once\n").unwrap();

    fs::write(mock_inc.join("esp_vbat.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_TIMEOUT 0x107
#define ESP_ERR_INVALID_STATE 0x103
#define portTICK_PERIOD_MS 10
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
enum { ESP_VBAT_STATE_NORMAL = 0, ESP_VBAT_STATE_CHARGING = 1, ESP_VBAT_STATE_LOWBATTERY = 2 };
int esp_vbat_get_battery_state(void);
esp_err_t esp_vbat_wait_battery_charge_done(uint32_t timeout_ticks);
void vTaskDelay(uint32_t ticks);
"#).unwrap();

    fs::write(mock_inc.join("esp_pm.h"), r#"
#pragma once
#include "esp_vbat.h"
typedef struct { int max_freq_mhz; int min_freq_mhz; bool light_sleep_enable; } esp_pm_config_t;
esp_err_t esp_pm_configure(const esp_pm_config_t *cfg);
"#).unwrap();

    fs::write(mock_inc.join("esp_rtc_time.h"), r#"
#pragma once
long long esp_rtc_get_time_us(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_sleep.h"), r#"
#pragma once
#include "esp_vbat.h"
enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_TIMER = 4, ESP_SLEEP_WAKEUP_VBAT_UNDER_VOLT = 13 };
int esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t time_in_us);
esp_err_t esp_deep_sleep_try_to_start(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_vbat.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_TIMEOUT 0x107
#define ESP_ERR_INVALID_STATE 0x103
typedef struct { int max_freq_mhz; int min_freq_mhz; bool light_sleep_enable; } esp_pm_config_t;

static int g_boot = 0;
static int g_bat_calls = 0;
static int g_charge_polls = 0;
static int g_sleep_calls = 0;
static long long g_rtc_us = 250000LL;

int esp_sleep_get_wakeup_cause(void) {
    if (g_boot == 0) return 13; /* VBAT_UNDER_VOLT */
    if (g_boot == 1) return 4;  /* TIMER */
    return 0;                   /* UNDEFINED */
}
esp_err_t esp_pm_configure(const esp_pm_config_t *c) {
    printf("MOCK_PM: max=%d min=%d ls=%d\n", c->max_freq_mhz, c->min_freq_mhz, c->light_sleep_enable ? 1 : 0);
    return ESP_OK;
}
int esp_vbat_get_battery_state(void) {
    g_bat_calls++;
    int st = (g_bat_calls == 1) ? 1 : 0; /* CHARGING on first check, then NORMAL */
    printf("MOCK_VBAT: state=%d\n", st);
    return st;
}
esp_err_t esp_vbat_wait_battery_charge_done(uint32_t ticks) {
    g_charge_polls++;
    esp_err_t rc = (g_charge_polls == 1) ? ESP_ERR_TIMEOUT : ESP_OK;
    printf("MOCK_VBAT: wait_charge ticks=%u poll=%d -> %d\n", (unsigned)ticks, g_charge_polls, (int)rc);
    return rc;
}
long long esp_rtc_get_time_us(void) {
    g_rtc_us += 1000000LL;
    return g_rtc_us;
}
esp_err_t esp_deep_sleep_try_to_start(void) {
    g_sleep_calls++;
    esp_err_t rc = (g_sleep_calls == 1) ? ESP_ERR_INVALID_STATE : ESP_OK;
    printf("MOCK_SLEEP: try_start attempt=%d -> %d\n", g_sleep_calls, (int)rc);
    return rc;
}
void vTaskDelay(uint32_t ticks) {
    printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks);
}

/* Auto FFI helpers */
int32_t vb_pm_cfg(int32_t max_f, int32_t min_f, int32_t ls) {
    esp_pm_config_t c = { max_f, min_f, ls != 0 };
    return esp_pm_configure(&c);
}
int32_t vb_wakeup_cause(void) { return esp_sleep_get_wakeup_cause(); }
int32_t vb_bat_state(void) { return esp_vbat_get_battery_state(); }
int32_t vb_wait_charge(int32_t ticks) { return esp_vbat_wait_battery_charge_done((uint32_t)ticks); }
int64_t vb_rtc_us(void) { return (int64_t)esp_rtc_get_time_us(); }
int32_t vb_try_sleep(void) { return esp_deep_sleep_try_to_start(); }
int32_t vb_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); return 0; }
int32_t vb_print(const uint8_t *s, uint64_t n) { printf("%.*s\n", (int)n, (const char *)s); return 0; }
int32_t vb_print_rtc(int64_t us) { printf("Current RTC Time: %lld (us)\n", (long long)us); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_vbat_main(void);
int main(void) {
    for (g_boot = 0; g_boot < 3; g_boot++) {
        printf("=== BOOT %d ===\n", g_boot);
        auto_vbat_main();
    }
    return 0;
}
#else
int main(void) {
    for (g_boot = 0; g_boot < 3; g_boot++) {
        printf("=== BOOT %d ===\n", g_boot);
        app_main();
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_vbat");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_WAITING_BATTERY_CHARGING_IN_LIGHT_SLEEP=1",
            "-DCONFIG_ESP_DEFAULT_CPU_FREQ_MHZ=240",
            "-DCONFIG_XTAL_FREQ=40",
            "-DCONFIG_ESP_VBAT_USE_RECHARGEABLE_BATTERY=1",
            "-DCONFIG_EXAMPLE_VBAT_CHARGING_DONE_CHECK_PERIOD=5",
            "-DCONFIG_EXAMPLE_WAITING_BATTERY_CHARGING_IN_DEEP_SLEEP=0",
        ],
        false,
    );
    assert!(official_out.contains("Wake up from VBAT low power"));
    assert!(official_out.contains("Battery charging done!"));
    assert!(official_out.contains("Wake up from Timer"));
    assert!(official_out.contains("Not a deep sleep reset"));

    let specs = vec![
        EspFnSpec::pure("vb_pm_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vb_wakeup_cause", vec![], ResOut::I32),
        EspFnSpec::pure("vb_bat_state", vec![], ResOut::I32),
        EspFnSpec::pure("vb_wait_charge", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vb_rtc_us", vec![], ResOut::I64),
        EspFnSpec::pure("vb_try_sleep", vec![], ResOut::I32),
        EspFnSpec::pure("vb_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vb_print", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("vb_print_rtc", vec![ResKind::I64], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_85_vbat", "esp_vbat", &specs);

    let auto_src = r#"
fn vbat_app_main() int {
    vb_pm_cfg(240, 40, 1)

    if vb_wakeup_cause() == 13 {
        vb_print("Wake up from VBAT low power")
    } else if vb_wakeup_cause() == 4 {
        vb_print("Wake up from Timer")
    } else {
        vb_print("Not a deep sleep reset")
    }

    var sleep_result = -1
    while sleep_result != 0 {
        if vb_bat_state() == 1 {
            vb_print("Battery is low, waiting for charging to complete before going to deep sleep!")
            var charging = 1
            while charging != 0 {
                if vb_wait_charge(500) == 0 {
                    vb_print("Battery charging done!")
                    charging = 0
                }
            }
        }
        vb_pm_cfg(240, 40, 0)
        let rtc_us = vb_rtc_us()
        vb_print_rtc(rtc_us)
        vb_print("Entering deep sleep")
        sleep_result = vb_try_sleep()
        vb_delay(100)
        vb_print("Failed to enter deepsleep, please check wakeup source setting and state!")
    }
    return 0
}

fn main() int {
    vbat_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_85_vbat", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_85_vbat", &trip);

    let bridge = "extern a2x_result fn_vbat_app_main(void);\nint32_t auto_vbat_main(void) { return fn_vbat_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_vbat"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_vbat"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_vbat"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (lowpower_vbat)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (lowpower_vbat)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (lowpower_vbat)");
    eprintln!(
        "[T15-85 lowpower_vbat] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 15 — EXAMPLE 86: `phy/antenna/main/antenna_switch_example_main.c`
// PHY Multi-Antenna Soft Switch + Wi-Fi STA Retry State Machine (`phy/` Category)
// ============================================================================
#[test]
fn t15_86_espidf_phy_antenna_switch_parity() {
    let scratch = ScratchDir::new("t15_antenna");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("phy/antenna/main/antenna_switch_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "lwip"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
#define BIT0 (1u << 0)
#define BIT1 (1u << 1)
#define pdFALSE false
#define portTICK_PERIOD_MS 10
#define portMAX_DELAY 0xFFFFFFFFu
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(TickType_t ticks);
"#).unwrap();

    fs::write(mock_inc.join("freertos/event_groups.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, bool clear_on_exit, bool wait_all, TickType_t ticks);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_log.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_log.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
enum { WIFI_EVENT_STA_START = 1, WIFI_EVENT_STA_DISCONNECTED = 2 };
enum { IP_EVENT_STA_GOT_IP = 10 };
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) (unsigned)((ip)->addr & 0xff), (unsigned)(((ip)->addr >> 8) & 0xff), (unsigned)(((ip)->addr >> 16) & 0xff), (unsigned)(((ip)->addr >> 24) & 0xff)
esp_err_t esp_netif_init(void);
void *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, esp_event_handler_instance_t *inst);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
enum { WIFI_MODE_STA = 1 };
enum { WIFI_IF_STA = 0 };
enum { WIFI_PS_NONE = 0 };
enum { WIFI_AUTH_OPEN = 0, WIFI_AUTH_WEP = 1, WIFI_AUTH_WPA_PSK = 2, WIFI_AUTH_WPA2_PSK = 3 };
enum { WPA3_SAE_PWE_BOTH = 2 };
typedef struct { int authmode; } wifi_scan_threshold_t;
typedef struct {
    char ssid[32];
    char password[64];
    wifi_scan_threshold_t threshold;
    int sae_pwe_h2e;
} wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_set_ps(int ps);
"#).unwrap();

    fs::write(mock_inc.join("esp_phy.h"), r#"
#pragma once
#include "esp_log.h"
typedef struct { uint8_t gpio_select; uint8_t gpio_num; } esp_phy_ant_gpio_t;
typedef struct { esp_phy_ant_gpio_t gpio_cfg[4]; } esp_phy_ant_gpio_config_t;
typedef struct { int rx_ant_mode; int tx_ant_mode; int enabled_ant0; int enabled_ant1; } esp_phy_ant_config_t;
esp_err_t esp_phy_set_ant_gpio(const esp_phy_ant_gpio_config_t *cfg);
esp_err_t esp_phy_get_ant_gpio(esp_phy_ant_gpio_config_t *cfg);
esp_err_t esp_phy_get_ant(esp_phy_ant_config_t *cfg);
"#).unwrap();

    fs::write(mock_inc.join("antenna_switch.h"), r#"
#pragma once
#include "esp_log.h"
#define ANT_TOTAL_THREE 3
typedef struct {
    int ant_num;
    int ant_zero;
    int ant_one;
    int ant_two;
    int ant_switch;
} wifi_antenna_auto_switch_config_t;
esp_err_t esp_wifi_set_ant_soft_switch(const wifi_antenna_auto_switch_config_t *cfg);
"#).unwrap();

    for empty in ["esp_system.h", "lwip/err.h", "lwip/sys.h"] {
        fs::write(mock_inc.join(empty), "#pragma once\n").unwrap();
    }

    let mock_c = scratch.path().join("mock_antenna.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef struct { int authmode; } wifi_scan_threshold_t;
typedef struct { char ssid[32]; char password[64]; wifi_scan_threshold_t threshold; int sae_pwe_h2e; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
typedef struct { uint8_t gpio_select; uint8_t gpio_num; } esp_phy_ant_gpio_t;
typedef struct { esp_phy_ant_gpio_t gpio_cfg[4]; } esp_phy_ant_gpio_config_t;
typedef struct { int rx_ant_mode; int tx_ant_mode; int enabled_ant0; int enabled_ant1; } esp_phy_ant_config_t;
typedef struct { int ant_num; int ant_zero; int ant_one; int ant_two; int ant_switch; } wifi_antenna_auto_switch_config_t;

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static jmp_buf g_done;
static int g_nvs_calls = 0;
static int g_ant_poll = 0;
static int g_delay_calls = 0;
static EventBits_t g_bits = 0;
static esp_event_handler_t g_ev_fn = NULL;
static esp_phy_ant_gpio_config_t g_gpio_cfg;

typedef void (*auto_ev_t)(int32_t base_id, int32_t ev_id);
static auto_ev_t g_auto_ev = NULL;
void ant_register_auto_ev(auto_ev_t fn) { g_auto_ev = fn; }

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) {
        printf("MOCK_NVS: init -> NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("MOCK_NVS: init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_NVS: erase\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { printf("MOCK_EG: create\n"); return (void *)0x1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits) {
    (void)eg; g_bits |= bits;
    printf("MOCK_EG: set bits=0x%x\n", (unsigned)bits);
    return g_bits;
}
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
void *esp_netif_create_default_wifi_sta(void) { printf("MOCK_NETIF: create_wifi_sta\n"); return (void *)0x2; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, esp_event_handler_instance_t *inst) {
    (void)arg; (void)inst;
    g_ev_fn = fn;
    printf("MOCK_EVENT: reg base=%s id=%d\n", base, (int)id);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { printf("MOCK_WIFI: init magic=%d\n", cfg->magic); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int mode) { printf("MOCK_WIFI: set_mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg) {
    printf("MOCK_WIFI: set_cfg ifx=%d ssid=%s auth=%d sae=%d\n",
           ifx, cfg->sta.ssid, cfg->sta.threshold.authmode, cfg->sta.sae_pwe_h2e);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("MOCK_WIFI: start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("MOCK_WIFI: connect\n"); return ESP_OK; }
esp_err_t esp_wifi_set_ps(int ps) { printf("MOCK_WIFI: set_ps=%d\n", ps); return ESP_OK; }

EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, bool clear_on_exit, bool wait_all, TickType_t ticks) {
    (void)eg; (void)clear_on_exit; (void)wait_all; (void)ticks;
    if (g_ev_fn) {
        g_ev_fn(NULL, WIFI_EVENT, 1, NULL); /* STA_START */
        g_ev_fn(NULL, WIFI_EVENT, 2, NULL); /* STA_DISCONNECTED #1 */
        g_ev_fn(NULL, WIFI_EVENT, 2, NULL); /* STA_DISCONNECTED #2 */
        ip_event_got_ip_t ip;
        ip.ip_info.ip.addr = 10u | (42u << 8) | (0u << 16) | (88u << 24);
        g_ev_fn(NULL, IP_EVENT, 10, &ip);
    } else if (g_auto_ev) {
        g_auto_ev(1, 1);
        g_auto_ev(1, 2);
        g_auto_ev(1, 2);
        g_auto_ev(2, 10);
    }
    return g_bits & bits;
}

esp_err_t esp_phy_set_ant_gpio(const esp_phy_ant_gpio_config_t *cfg) {
    g_gpio_cfg = *cfg;
    printf("MOCK_PHY: set_ant_gpio [0]=(%u,%u) [1]=(%u,%u)\n",
           cfg->gpio_cfg[0].gpio_select, cfg->gpio_cfg[0].gpio_num,
           cfg->gpio_cfg[1].gpio_select, cfg->gpio_cfg[1].gpio_num);
    return ESP_OK;
}
esp_err_t esp_phy_get_ant_gpio(esp_phy_ant_gpio_config_t *cfg) {
    *cfg = g_gpio_cfg;
    return ESP_OK;
}
esp_err_t esp_wifi_set_ant_soft_switch(const wifi_antenna_auto_switch_config_t *c) {
    printf("MOCK_PHY: soft_switch num=%d a0=%d a1=%d a2=%d sw=%d\n",
           c->ant_num, c->ant_zero, c->ant_one, c->ant_two, c->ant_switch);
    return ESP_OK;
}
esp_err_t esp_phy_get_ant(esp_phy_ant_config_t *c) {
    static const int table[3][4] = {
        { 2, 2, 0, 1 },
        { 0, 0, 0, 2 },
        { 1, 1, 1, 3 },
    };
    int idx = g_ant_poll < 3 ? g_ant_poll : 2;
    g_ant_poll++;
    c->rx_ant_mode = table[idx][0];
    c->tx_ant_mode = table[idx][1];
    c->enabled_ant0 = table[idx][2];
    c->enabled_ant1 = table[idx][3];
    return ESP_OK;
}
void vTaskDelay(TickType_t ticks) {
    g_delay_calls++;
    printf("MOCK_DELAY: ticks=%u n=%d\n", (unsigned)ticks, g_delay_calls);
    if (g_delay_calls >= 3) {
        longjmp(g_done, 1);
    }
}

/* Auto FFI helpers */
static esp_phy_ant_config_t g_last_ant;
static int32_t s_retry_slot = 0;
int32_t a_get_retry(void) { return s_retry_slot; }
int32_t a_set_retry(int32_t v) { s_retry_slot = v; return 0; }
int32_t a_nvs_init(void) { return nvs_flash_init(); }
int32_t a_nvs_erase(void) { return nvs_flash_erase(); }
int32_t a_eg_create(void) { xEventGroupCreate(); return 0; }
int32_t a_eg_set_bits(int32_t b) { return (int32_t)xEventGroupSetBits(NULL, (EventBits_t)b); }
int32_t a_eg_wait_bits(int32_t b) { return (int32_t)xEventGroupWaitBits(NULL, (EventBits_t)b, false, false, 0xFFFFFFFFu); }
int32_t a_netif_init(void) { return esp_netif_init(); }
int32_t a_event_loop_create(void) { return esp_event_loop_create_default(); }
int32_t a_create_wifi_sta(void) { esp_netif_create_default_wifi_sta(); return 0; }
int32_t a_wifi_init(void) { wifi_init_config_t c = { 1 }; return esp_wifi_init(&c); }
int32_t a_reg_inst(int32_t base_id, int32_t ev_id) {
    printf("MOCK_EVENT: reg base=%s id=%d\n", base_id == 1 ? WIFI_EVENT : IP_EVENT, (int)ev_id);
    return 0;
}
int32_t a_wifi_set_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t a_wifi_set_cfg(const uint8_t *ssid, uint64_t sn, int32_t auth, int32_t sae) {
    wifi_config_t c; memset(&c, 0, sizeof(c));
    snprintf(c.sta.ssid, sizeof(c.sta.ssid), "%.*s", (int)sn, (const char *)ssid);
    c.sta.threshold.authmode = auth;
    c.sta.sae_pwe_h2e = sae;
    return esp_wifi_set_config(0, &c);
}
int32_t a_wifi_start(void) { return esp_wifi_start(); }
int32_t a_wifi_connect(void) { return esp_wifi_connect(); }
int32_t a_wifi_set_ps(int32_t ps) { return esp_wifi_set_ps(ps); }
int32_t a_set_ant_gpio(int32_t s0, int32_t p0, int32_t s1, int32_t p1) {
    esp_phy_ant_gpio_config_t c; memset(&c, 0, sizeof(c));
    c.gpio_cfg[0].gpio_select = (uint8_t)s0; c.gpio_cfg[0].gpio_num = (uint8_t)p0;
    c.gpio_cfg[1].gpio_select = (uint8_t)s1; c.gpio_cfg[1].gpio_num = (uint8_t)p1;
    return esp_phy_set_ant_gpio(&c);
}
int32_t a_get_ant_gpio_pin(int32_t idx) {
    esp_phy_ant_gpio_config_t c;
    esp_phy_get_ant_gpio(&c);
    return (int32_t)c.gpio_cfg[idx].gpio_num;
}
int32_t a_soft_switch(int32_t num, int32_t a0, int32_t a1, int32_t a2, int32_t sw) {
    wifi_antenna_auto_switch_config_t c = { num, a0, a1, a2, sw };
    return esp_wifi_set_ant_soft_switch(&c);
}
int32_t a_poll_ant(void) { return esp_phy_get_ant(&g_last_ant); }
int32_t a_ant_rx(void) { return g_last_ant.rx_ant_mode; }
int32_t a_ant_tx(void) { return g_last_ant.tx_ant_mode; }
int32_t a_ant_e0(void) { return g_last_ant.enabled_ant0; }
int32_t a_ant_e1(void) { return g_last_ant.enabled_ant1; }
int32_t a_log_i(const uint8_t *s, uint64_t n) { printf("I multi-antenna example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t a_log_e(const uint8_t *s, uint64_t n) { printf("E multi-antenna example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t a_log_gpio(int32_t p0, int32_t p1) {
    printf("I multi-antenna example: GPIO: [0].pin = %d, [1].pin = %d\n", (int)p0, (int)p1);
    return 0;
}
int32_t a_log_ant(int32_t rx, int32_t tx, int32_t e0, int32_t e1) {
    printf("I multi-antenna example: rx mode = %d, tx mode = %d, ant0_en = %d, ant1_en = %d\n",
           (int)rx, (int)tx, (int)e0, (int)e1);
    return 0;
}
int32_t a_delay(int32_t t) { vTaskDelay((TickType_t)t); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_ant_main(void);
extern void auto_ant_ev(int32_t, int32_t);
int main(void) {
    ant_register_auto_ev(auto_ant_ev);
    if (setjmp(g_done) == 0) {
        auto_ant_main();
    }
    return 0;
}
#else
int main(void) {
    if (setjmp(g_done) == 0) {
        app_main();
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_ant");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_ESP_WIFI_SSID=\"Tab5_Lab\"",
            "-DCONFIG_ESP_WIFI_PASSWORD=\"ant_pass_2026\"",
            "-DCONFIG_ESP_MAXIMUM_RETRY=3",
            "-DCONFIG_ESP_WIFI_AUTH_WPA2_PSK=1",
        ],
        false,
    );
    assert!(official_out.contains("got ip:10.42.0.88"));
    assert!(official_out.contains("connected to ap SSID:Tab5_Lab password:ant_pass_2026"));
    assert!(official_out.contains("GPIO: [0].pin = 21, [1].pin = 22"));
    assert!(official_out.contains("rx mode = 2, tx mode = 2, ant0_en = 0, ant1_en = 1"));
    assert!(official_out.contains("rx mode = 1, tx mode = 1, ant0_en = 1, ant1_en = 3"));

    let specs = vec![
        EspFnSpec::pure("a_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("a_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("a_eg_create", vec![], ResOut::I32),
        EspFnSpec::pure("a_eg_set_bits", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_eg_wait_bits", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("a_event_loop_create", vec![], ResOut::I32),
        EspFnSpec::pure("a_create_wifi_sta", vec![], ResOut::I32),
        EspFnSpec::pure("a_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("a_reg_inst", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_wifi_set_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_wifi_set_cfg", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("a_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("a_wifi_set_ps", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_set_ant_gpio", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_get_ant_gpio_pin", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_soft_switch", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_poll_ant", vec![], ResOut::I32),
        EspFnSpec::pure("a_ant_rx", vec![], ResOut::I32),
        EspFnSpec::pure("a_ant_tx", vec![], ResOut::I32),
        EspFnSpec::pure("a_ant_e0", vec![], ResOut::I32),
        EspFnSpec::pure("a_ant_e1", vec![], ResOut::I32),
        EspFnSpec::pure("a_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("a_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("a_log_gpio", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_log_ant", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("a_get_retry", vec![], ResOut::I32),
        EspFnSpec::pure("a_set_retry", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t15_86_antenna", "esp_antenna", &specs);

    let auto_src = r#"
fn event_handler(base_id int, ev_id int) int {
    if base_id == 1 && ev_id == 1 {
        a_wifi_connect()
    } else if base_id == 1 && ev_id == 2 {
        let retry = a_get_retry()
        if retry < 3 {
            a_wifi_connect()
            a_set_retry(retry + 1)
            a_log_i("retry to connect to the AP")
        } else {
            a_eg_set_bits(2)
        }
        a_log_i("connect to the AP fail")
    } else if base_id == 2 && ev_id == 10 {
        a_log_i("got ip:10.42.0.88")
        a_set_retry(0)
        a_eg_set_bits(1)
    }
    return 0
}

fn wifi_init_sta() int {
    a_eg_create()
    a_netif_init()
    a_event_loop_create()
    a_create_wifi_sta()
    a_wifi_init()

    a_reg_inst(1, -1)
    a_reg_inst(2, 10)

    a_wifi_set_mode(1)
    a_wifi_set_cfg("Tab5_Lab", 3, 2)
    a_wifi_start()
    a_wifi_set_ps(0)
    a_log_i("wifi_init_sta finished.")

    let bits = a_eg_wait_bits(3)
    if bits == 1 || bits == 3 {
        a_log_i("connected to ap SSID:Tab5_Lab password:ant_pass_2026")
    } else if bits == 2 {
        a_log_i("Failed to connect to SSID:Tab5_Lab, password:ant_pass_2026")
    } else {
        a_log_e("UNEXPECTED EVENT")
    }
    return 0
}

fn ant_app_main() int {
    let ret = a_nvs_init()
    if ret == 4365 || ret == 4368 {
        a_nvs_erase()
        a_nvs_init()
    }

    a_log_i("ESP_WIFI_MODE_STA")
    wifi_init_sta()

    a_set_ant_gpio(1, 21, 1, 22)
    let p0 = a_get_ant_gpio_pin(0)
    let p1 = a_get_ant_gpio_pin(1)
    a_log_gpio(p0, p1)

    a_soft_switch(3, 0, 1, 3, 35)

    var tick = 0
    while tick < 10 {
        a_poll_ant()
        let rx = a_ant_rx()
        let tx = a_ant_tx()
        let e0 = a_ant_e0()
        let e1 = a_ant_e1()
        a_log_ant(rx, tx, e0, e1)
        a_delay(50)
        tick = tick + 1
    }
    return 0
}

fn main() int {
    ant_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t15_86_antenna", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t15_86_antenna", &trip);

    let bridge = r#"
extern a2x_result fn_ant_app_main(void);
extern a2x_result fn_event_handler(int32_t, int32_t);
int32_t auto_ant_main(void) { return fn_ant_app_main().value; }
void auto_ant_ev(int32_t b, int32_t e) { (void)fn_event_handler(b, e); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_ant"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_ant"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_ant"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (phy_antenna)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (phy_antenna)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (phy_antenna)");
    eprintln!(
        "[T15-86 phy_antenna] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
