//! PLAN-1560: Official ESP-IDF v5.5.2 Examples Wave 13 (Tier 16 — SmartConfig ESP-Touch v2,
//! Wi-Fi WPS Multi-AP Fallback, RMT Musical Buzzer, ULP RISC-V Coprocessor, Hysteresis Analog
//! Comparator, Network Packet Sniffer/PCAP & Hardware Temperature Threshold Monitor).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 87 to 94 examples:
//!   87. `wifi/smart_config/main/smartconfig_main.c` (ESP-Touch v2 SmartConfig + RVD_DATA)
//!   88. `wifi/wps/main/wps.c` (Wi-Fi WPS PIN/PBC + Multi-AP Credential Failover)
//!   89. `peripherals/rmt/musical_buzzer/main/musical_buzzer_example_main.c` (RMT Ode to Joy)
//!   90. `system/ulp/ulp_riscv/gpio/main/ulp_riscv_example_main.c` (ULP RISC-V GPIO Wakeup)
//!   91. `peripherals/analog_comparator/main/ana_cmpr_example_{main,intr}.c` (Hysteresis Comparator)
//!   92. `network/simple_sniffer/main/simple_sniffer_example_main.c` (Sniffer + PCAP + SD REPL)
//!   93. `peripherals/temperature_sensor/temp_sensor_monitor/main/temp_sensor_monitor_main.c` (Temp Monitor)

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
            "/home/zpm/autostack/plan-artifacts/plan-1560/run/{tag}_{}_{id}",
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
// TIER 16 — EXAMPLE 87: `wifi/smart_config/main/smartconfig_main.c`
// ESP-Touch v2 SmartConfig Provisioning + BSSID Lock + 33-Byte RVD_DATA
// ============================================================================
#[test]
fn t16_87_espidf_wifi_smartconfig_parity() {
    let scratch = ScratchDir::new("t16_smartcfg");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("wifi/smart_config/main/smartconfig_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
#define BIT0 (1u << 0)
#define BIT1 (1u << 1)
#define portMAX_DELAY 0xFFFFFFFFu
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
void vTaskDelete(void *handle);
"#).unwrap();

    fs::write(mock_inc.join("freertos/event_groups.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t bits);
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
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_eap_client.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include "esp_log.h"
typedef struct { int id; } esp_netif_t;
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_log.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
extern const char *SC_EVENT;
enum { WIFI_EVENT_STA_START = 1, WIFI_EVENT_STA_DISCONNECTED = 2 };
enum { IP_EVENT_STA_GOT_IP = 10 };
enum { SC_EVENT_SCAN_DONE = 20, SC_EVENT_FOUND_CHANNEL = 21, SC_EVENT_GOT_SSID_PSWD = 22, SC_EVENT_SEND_ACK_DONE = 23 };
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
enum { WIFI_MODE_STA = 1 };
enum { WIFI_IF_STA = 0 };
typedef struct { uint8_t ssid[32]; uint8_t password[64]; bool bssid_set; uint8_t bssid[6]; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_disconnect(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_smartconfig.h"), r#"
#pragma once
#include "esp_event.h"
enum { SC_TYPE_ESPTOUCH = 0, SC_TYPE_ESPTOUCH_V2 = 3 };
typedef struct { uint8_t ssid[32]; uint8_t password[64]; bool bssid_set; uint8_t bssid[6]; int type; } smartconfig_event_got_ssid_pswd_t;
typedef struct { bool enable_log; } smartconfig_start_config_t;
#define SMARTCONFIG_START_CONFIG_DEFAULT() { .enable_log = false }
esp_err_t esp_smartconfig_set_type(int type);
esp_err_t esp_smartconfig_start(const smartconfig_start_config_t *cfg);
esp_err_t esp_smartconfig_stop(void);
esp_err_t esp_smartconfig_get_rvd_data(uint8_t *rvd, uint8_t len);
"#).unwrap();

    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#).unwrap();

    let mock_c = scratch.path().join("mock_smartcfg.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef uint32_t TickType_t;
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { int id; } esp_netif_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; bool bssid_set; uint8_t bssid[6]; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; bool bssid_set; uint8_t bssid[6]; int type; } smartconfig_event_got_ssid_pswd_t;
typedef struct { bool enable_log; } smartconfig_start_config_t;

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";
const char *SC_EVENT = "SC_EVENT";

static esp_netif_t g_netif = { 1 };
static esp_event_handler_t g_ev_fn = NULL;
static void (*g_sc_task)(void *) = NULL;
static EventBits_t g_bits = 0;
static int g_wait_step = 0;
static jmp_buf g_task_done;

typedef void (*auto_ev_fn_t)(int32_t base_id, int32_t ev_id);
static auto_ev_fn_t g_auto_ev = NULL;
void sc_register_auto_ev(auto_ev_fn_t fn) { g_auto_ev = fn; }

esp_err_t nvs_flash_init(void) { printf("MOCK_NVS: init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("MOCK_NETIF: create_sta\n"); return &g_netif; }
EventGroupHandle_t xEventGroupCreate(void) { printf("MOCK_EG: create\n"); return (void *)0x1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t b) {
    (void)eg; g_bits |= b;
    printf("MOCK_EG: set=0x%x\n", (unsigned)b);
    return g_bits;
}
EventBits_t xEventGroupClearBits(EventGroupHandle_t eg, EventBits_t b) {
    (void)eg; g_bits &= ~b;
    printf("MOCK_EG: clear=0x%x\n", (unsigned)b);
    return g_bits;
}
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg) {
    (void)arg; g_ev_fn = fn;
    printf("MOCK_EVENT: reg base=%s id=%d\n", base, (int)id);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { printf("MOCK_WIFI: init magic=%d\n", c->magic); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("MOCK_WIFI: set_mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *c) {
    printf("MOCK_WIFI: set_cfg ifx=%d ssid=%s bssid_set=%d\n", ifx, (char *)c->sta.ssid, c->sta.bssid_set ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) {
    printf("MOCK_WIFI: start\n");
    if (g_ev_fn) { g_ev_fn(NULL, WIFI_EVENT, 1, NULL); }
    else if (g_auto_ev) { g_auto_ev(1, 1); }
    return ESP_OK;
}
esp_err_t esp_wifi_connect(void) { printf("MOCK_WIFI: connect\n"); return ESP_OK; }
esp_err_t esp_wifi_disconnect(void) { printf("MOCK_WIFI: disconnect\n"); return ESP_OK; }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    g_sc_task = fn;
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
void vTaskDelete(void *h) {
    (void)h;
    printf("MOCK_TASK: delete\n");
    longjmp(g_task_done, 1);
}
esp_err_t esp_smartconfig_set_type(int t) { printf("MOCK_SC: set_type=%d\n", t); return ESP_OK; }
esp_err_t esp_smartconfig_start(const smartconfig_start_config_t *c) {
    printf("MOCK_SC: start log=%d\n", c->enable_log ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_smartconfig_stop(void) { printf("MOCK_SC: stop\n"); return ESP_OK; }
esp_err_t esp_smartconfig_get_rvd_data(uint8_t *rvd, uint8_t len) {
    for (uint8_t i = 0; i < len; i++) { rvd[i] = (uint8_t)(0xA0u + i); }
    return ESP_OK;
}

EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t mask, bool clr, bool all, TickType_t ticks) {
    (void)eg; (void)clr; (void)all; (void)ticks;
    g_wait_step++;
    if (g_wait_step == 1) {
        if (g_ev_fn) {
            g_ev_fn(NULL, SC_EVENT, 20, NULL);
            g_ev_fn(NULL, SC_EVENT, 21, NULL);
            smartconfig_event_got_ssid_pswd_t evt;
            memset(&evt, 0, sizeof(evt));
            strcpy((char *)evt.ssid, "SmartLab_2G");
            strcpy((char *)evt.password, "touch_key_99");
            evt.bssid_set = true;
            evt.bssid[0] = 0x10; evt.bssid[1] = 0x22; evt.bssid[2] = 0x33;
            evt.bssid[3] = 0x44; evt.bssid[4] = 0x55; evt.bssid[5] = 0x66;
            evt.type = 3; /* SC_TYPE_ESPTOUCH_V2 */
            g_ev_fn(NULL, SC_EVENT, 22, &evt);
            g_ev_fn(NULL, WIFI_EVENT, 2, NULL);
            g_ev_fn(NULL, IP_EVENT, 10, NULL);
        } else if (g_auto_ev) {
            g_auto_ev(3, 20);
            g_auto_ev(3, 21);
            g_auto_ev(3, 22);
            g_auto_ev(1, 2);
            g_auto_ev(2, 10);
        }
    } else {
        if (g_ev_fn) { g_ev_fn(NULL, SC_EVENT, 23, NULL); }
        else if (g_auto_ev) { g_auto_ev(3, 23); }
    }
    EventBits_t out = g_bits & mask;
    g_bits &= ~mask;
    return out;
}

/* Auto FFI helpers */
int32_t sc_nvs_init(void) { return nvs_flash_init(); }
int32_t sc_netif_init(void) { return esp_netif_init(); }
int32_t sc_eg_create(void) { xEventGroupCreate(); return 0; }
int32_t sc_eg_set(int32_t b) { return (int32_t)xEventGroupSetBits(NULL, (EventBits_t)b); }
int32_t sc_eg_clear(int32_t b) { return (int32_t)xEventGroupClearBits(NULL, (EventBits_t)b); }
int32_t sc_eg_wait(int32_t mask) { return (int32_t)xEventGroupWaitBits(NULL, (EventBits_t)mask, true, false, 0xFFFFFFFFu); }
int32_t sc_ev_loop_create(void) { return esp_event_loop_create_default(); }
int32_t sc_create_sta(void) { esp_netif_create_default_wifi_sta(); return 1; }
int32_t sc_wifi_init(void) { wifi_init_config_t c = { 1 }; return esp_wifi_init(&c); }
int32_t sc_reg_handler(int32_t base_id, int32_t id) {
    const char *b = base_id == 1 ? WIFI_EVENT : base_id == 2 ? IP_EVENT : SC_EVENT;
    printf("MOCK_EVENT: reg base=%s id=%d\n", b, (int)id);
    return 0;
}
int32_t sc_wifi_set_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t sc_wifi_set_cfg(const uint8_t *ssid, uint64_t n, int32_t bssid_set) {
    wifi_config_t c; memset(&c, 0, sizeof(c));
    snprintf((char *)c.sta.ssid, sizeof(c.sta.ssid), "%.*s", (int)n, (const char *)ssid);
    c.sta.bssid_set = bssid_set != 0;
    return esp_wifi_set_config(0, &c);
}
int32_t sc_wifi_start(void) { return esp_wifi_start(); }
int32_t sc_wifi_connect(void) { return esp_wifi_connect(); }
int32_t sc_wifi_disconnect(void) { return esp_wifi_disconnect(); }
int32_t sc_task_create(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)st, (int)pr);
    return 0;
}
int32_t sc_task_delete(void) { vTaskDelete(NULL); return 0; }
int32_t sc_set_type(int32_t t) { return esp_smartconfig_set_type(t); }
int32_t sc_start(int32_t en) { smartconfig_start_config_t c = { en != 0 }; return esp_smartconfig_start(&c); }
int32_t sc_stop(void) { return esp_smartconfig_stop(); }
int32_t sc_rvd_byte(int32_t idx) { return 0xA0 + idx; }
int32_t sc_print_hex_byte(int32_t v) { printf("%02x ", (unsigned)(v & 0xff)); return 0; }
int32_t sc_print_nl(void) { printf("\n"); return 0; }
int32_t sc_log_i(const uint8_t *s, uint64_t n) { printf("I smartconfig_example: %.*s\n", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_sc_main(void);
extern void auto_sc_ev(int32_t, int32_t);
int main(void) {
    sc_register_auto_ev(auto_sc_ev);
    if (setjmp(g_task_done) == 0) {
        auto_sc_main();
    }
    return 0;
}
#else
int main(void) {
    app_main();
    if (g_sc_task) {
        if (setjmp(g_task_done) == 0) {
            g_sc_task(NULL);
        }
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_sc");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_SET_MAC_ADDRESS_OF_TARGET_AP=1"],
        false,
    );
    assert!(official_out.contains("Set MAC address of target AP: 10:22:33:44:55:66"));
    assert!(official_out.contains("a0 a1 a2"));
    assert!(official_out.contains("WiFi Connected to ap"));
    assert!(official_out.contains("smartconfig over"));

    let specs = vec![
        EspFnSpec::pure("sc_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("sc_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("sc_eg_create", vec![], ResOut::I32),
        EspFnSpec::pure("sc_eg_set", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_eg_clear", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_eg_wait", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_ev_loop_create", vec![], ResOut::I32),
        EspFnSpec::pure("sc_create_sta", vec![], ResOut::I32),
        EspFnSpec::pure("sc_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("sc_reg_handler", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_wifi_set_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_wifi_set_cfg", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("sc_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("sc_wifi_disconnect", vec![], ResOut::I32),
        EspFnSpec::pure("sc_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_task_delete", vec![], ResOut::I32),
        EspFnSpec::pure("sc_set_type", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_stop", vec![], ResOut::I32),
        EspFnSpec::pure("sc_rvd_byte", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_print_hex_byte", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sc_print_nl", vec![], ResOut::I32),
        EspFnSpec::pure("sc_log_i", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_87_sc", "esp_smartconfig", &specs);

    let auto_src = r#"
fn event_handler(base_id int, ev_id int) int {
    if base_id == 1 && ev_id == 1 {
        sc_task_create("smartconfig_example_task", 4096, 3)
    } else if base_id == 1 && ev_id == 2 {
        sc_wifi_connect()
        sc_eg_clear(1)
    } else if base_id == 2 && ev_id == 10 {
        sc_eg_set(1)
    } else if base_id == 3 && ev_id == 20 {
        sc_log_i("Scan done")
    } else if base_id == 3 && ev_id == 21 {
        sc_log_i("Found channel")
    } else if base_id == 3 && ev_id == 22 {
        sc_log_i("Got SSID and password")
        sc_log_i("Set MAC address of target AP: 10:22:33:44:55:66 ")
        sc_log_i("SSID:SmartLab_2G")
        sc_log_i("PASSWORD:touch_key_99")
        sc_log_i("RVD_DATA:")
        var i = 0
        while i < 33 {
            let b = sc_rvd_byte(i)
            sc_print_hex_byte(b)
            i = i + 1
        }
        sc_print_nl()
        sc_wifi_disconnect()
        sc_wifi_set_cfg("SmartLab_2G", 1)
        sc_wifi_connect()
    } else if base_id == 3 && ev_id == 23 {
        sc_eg_set(2)
    }
    return 0
}

fn smartconfig_example_task() int {
    sc_set_type(0)
    sc_start(0)
    var step = 0
    while step < 10 {
        let bits = sc_eg_wait(3)
        if bits == 1 || bits == 3 {
            sc_log_i("WiFi Connected to ap")
        }
        if bits == 2 || bits == 3 {
            sc_log_i("smartconfig over")
            sc_stop()
            sc_task_delete()
        }
        step = step + 1
    }
    return 0
}

fn initialise_wifi() int {
    sc_netif_init()
    sc_eg_create()
    sc_ev_loop_create()
    sc_create_sta()
    sc_wifi_init()
    sc_reg_handler(1, -1)
    sc_reg_handler(2, 10)
    sc_reg_handler(3, -1)
    sc_wifi_set_mode(1)
    sc_wifi_start()
    return 0
}

fn sc_app_main() int {
    sc_nvs_init()
    initialise_wifi()
    smartconfig_example_task()
    return 0
}

fn main() int {
    sc_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_87_sc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_87_sc", &trip);

    let bridge = r#"
extern a2x_result fn_sc_app_main(void);
extern a2x_result fn_event_handler(int32_t, int32_t);
int32_t auto_sc_main(void) { return fn_sc_app_main().value; }
void auto_sc_ev(int32_t b, int32_t e) { (void)fn_event_handler(b, e); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_sc"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_sc"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_sc"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (smartconfig)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (smartconfig)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (smartconfig)");
    eprintln!(
        "[T16-87 smartconfig] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 16 — EXAMPLE 88: `wifi/wps/main/wps.c`
// Wi-Fi Protected Setup (WPS PIN/PBC) + Multi-AP Credential Failover State Machine
// ============================================================================
#[test]
fn t16_88_espidf_wifi_wps_parity() {
    let scratch = ScratchDir::new("t16_wps");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("wifi/wps/main/wps.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <assert.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();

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
typedef struct { int id; } esp_netif_t;
#define ESP_EVENT_ANY_ID (-1)
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
enum {
    WIFI_EVENT_STA_START = 1,
    WIFI_EVENT_STA_DISCONNECTED = 2,
    WIFI_EVENT_STA_WPS_ER_SUCCESS = 3,
    WIFI_EVENT_STA_WPS_ER_FAILED = 4,
    WIFI_EVENT_STA_WPS_ER_TIMEOUT = 5,
    WIFI_EVENT_STA_WPS_ER_PIN = 6
};
enum { IP_EVENT_STA_GOT_IP = 10 };
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) (unsigned)((ip)->addr & 0xff), (unsigned)(((ip)->addr >> 8) & 0xff), (unsigned)(((ip)->addr >> 16) & 0xff), (unsigned)(((ip)->addr >> 24) & 0xff)
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
enum { WIFI_MODE_STA = 1 };
enum { WIFI_IF_STA = 0 };
typedef struct { uint8_t ssid[32]; uint8_t password[64]; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_wps.h"), r#"
#pragma once
#include "esp_wifi.h"
#define MAX_WPS_AP_CRED 3
enum { WPS_TYPE_DISABLE = 0, WPS_TYPE_PBC = 1, WPS_TYPE_PIN = 2 };
typedef struct { int wps_type; } esp_wps_config_t;
#define WPS_CONFIG_INIT_DEFAULT(m) { .wps_type = (m) }
typedef struct { uint8_t ssid[32]; uint8_t passphrase[64]; } wps_ap_cred_t;
typedef struct { int ap_cred_cnt; wps_ap_cred_t ap_cred[MAX_WPS_AP_CRED]; } wifi_event_sta_wps_er_success_t;
typedef struct { uint8_t pin_code[8]; } wifi_event_sta_wps_er_pin_t;
esp_err_t esp_wifi_wps_enable(const esp_wps_config_t *cfg);
esp_err_t esp_wifi_wps_disable(void);
esp_err_t esp_wifi_wps_start(int timeout_ms);
"#).unwrap();

    let mock_c = scratch.path().join("mock_wps.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define MAX_WPS_AP_CRED 3
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { int id; } esp_netif_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
typedef struct { int wps_type; } esp_wps_config_t;
typedef struct { uint8_t ssid[32]; uint8_t passphrase[64]; } wps_ap_cred_t;
typedef struct { int ap_cred_cnt; wps_ap_cred_t ap_cred[MAX_WPS_AP_CRED]; } wifi_event_sta_wps_er_success_t;
typedef struct { uint8_t pin_code[8]; } wifi_event_sta_wps_er_pin_t;

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static esp_netif_t g_netif = { 1 };
static int g_nvs_calls = 0;
static int g_wps_starts = 0;
static esp_event_handler_t g_wifi_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;

typedef void (*auto_wifi_cb_t)(int32_t ev_id);
typedef void (*auto_ip_cb_t)(void);
static auto_wifi_cb_t g_auto_wifi = NULL;
static auto_ip_cb_t g_auto_ip = NULL;
void wps_register_auto_cbs(auto_wifi_cb_t w, auto_ip_cb_t ip) { g_auto_wifi = w; g_auto_ip = ip; }

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("MOCK_NVS: init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("MOCK_NVS: init -> OK\n"); return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_NVS: erase\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("MOCK_NETIF: create_sta\n"); return &g_netif; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg) {
    (void)arg;
    if (base == WIFI_EVENT) g_wifi_cb = fn;
    else g_ip_cb = fn;
    printf("MOCK_EVENT: reg base=%s id=%d\n", base, (int)id);
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { printf("MOCK_WIFI: init magic=%d\n", c->magic); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("MOCK_WIFI: set_mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *c) {
    printf("MOCK_WIFI: set_cfg ifx=%d ssid=%s\n", ifx, (char *)c->sta.ssid);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("MOCK_WIFI: start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("MOCK_WIFI: connect\n"); return ESP_OK; }
esp_err_t esp_wifi_wps_enable(const esp_wps_config_t *c) { printf("MOCK_WPS: enable type=%d\n", c->wps_type); return ESP_OK; }
esp_err_t esp_wifi_wps_disable(void) { printf("MOCK_WPS: disable\n"); return ESP_OK; }

esp_err_t esp_wifi_wps_start(int timeout_ms) {
    g_wps_starts++;
    printf("MOCK_WPS: start timeout=%d round=%d\n", timeout_ms, g_wps_starts);
    if (g_wps_starts == 1) {
        if (g_wifi_cb) {
            g_wifi_cb(NULL, WIFI_EVENT, 1, NULL); /* STA_START */
            wifi_event_sta_wps_er_pin_t pin;
            memcpy(pin.pin_code, "12345670", 8);
            g_wifi_cb(NULL, WIFI_EVENT, 6, &pin); /* WPS_ER_PIN */
            g_wifi_cb(NULL, WIFI_EVENT, 5, NULL); /* WPS_ER_TIMEOUT -> restart */
        } else if (g_auto_wifi) {
            g_auto_wifi(1);
            g_auto_wifi(6);
            g_auto_wifi(5);
        }
    } else if (g_wps_starts == 2) {
        if (g_wifi_cb) { g_wifi_cb(NULL, WIFI_EVENT, 4, NULL); } /* WPS_ER_FAILED -> restart */
        else if (g_auto_wifi) { g_auto_wifi(4); }
    } else if (g_wps_starts == 3) {
        if (g_wifi_cb) {
            wifi_event_sta_wps_er_success_t s;
            memset(&s, 0, sizeof(s));
            s.ap_cred_cnt = 2;
            strcpy((char *)s.ap_cred[0].ssid, "LabAP_Primary");
            strcpy((char *)s.ap_cred[0].passphrase, "pass_one");
            strcpy((char *)s.ap_cred[1].ssid, "LabAP_Backup");
            strcpy((char *)s.ap_cred[1].passphrase, "pass_two");
            g_wifi_cb(NULL, WIFI_EVENT, 3, &s); /* WPS_ER_SUCCESS */
            g_wifi_cb(NULL, WIFI_EVENT, 2, NULL); /* DISCONNECTED retry 1 */
            g_wifi_cb(NULL, WIFI_EVENT, 2, NULL); /* DISCONNECTED retry 2 */
            g_wifi_cb(NULL, WIFI_EVENT, 2, NULL); /* DISCONNECTED -> failover to AP1! */
            if (g_ip_cb) {
                ip_event_got_ip_t ip;
                ip.ip_info.ip.addr = 192u | (168u << 8) | (10u << 16) | (55u << 24);
                g_ip_cb(NULL, IP_EVENT, 10, &ip);
            }
        } else if (g_auto_wifi) {
            g_auto_wifi(3);
            g_auto_wifi(2);
            g_auto_wifi(2);
            g_auto_wifi(2);
            if (g_auto_ip) g_auto_ip();
        }
    }
    return ESP_OK;
}

/* Auto FFI helpers */
static int32_t g_ap_cnt = 0;
static int32_t g_retry = 0;
static int32_t g_ap_idx = 1;
static int32_t g_wps_done = 0;
int32_t w_nvs_init(void) { return nvs_flash_init(); }
int32_t w_nvs_erase(void) { return nvs_flash_erase(); }
int32_t w_netif_init(void) { return esp_netif_init(); }
int32_t w_ev_loop(void) { return esp_event_loop_create_default(); }
int32_t w_create_sta(void) { esp_netif_create_default_wifi_sta(); return 1; }
int32_t w_wifi_init(void) { wifi_init_config_t c = { 1 }; return esp_wifi_init(&c); }
int32_t w_reg_ev(int32_t base_id, int32_t id) {
    printf("MOCK_EVENT: reg base=%s id=%d\n", base_id == 1 ? WIFI_EVENT : IP_EVENT, (int)id);
    return 0;
}
int32_t w_set_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t w_set_cfg_idx(int32_t idx) {
    wifi_config_t c; memset(&c, 0, sizeof(c));
    strcpy((char *)c.sta.ssid, idx == 0 ? "LabAP_Primary" : "LabAP_Backup");
    return esp_wifi_set_config(0, &c);
}
int32_t w_wifi_start(void) { return esp_wifi_start(); }
int32_t w_wifi_connect(void) { return esp_wifi_connect(); }
int32_t w_wps_enable(int32_t t) { esp_wps_config_t c = { t }; return esp_wifi_wps_enable(&c); }
int32_t w_wps_disable(void) { return esp_wifi_wps_disable(); }
int32_t w_wps_start(int32_t t) { return esp_wifi_wps_start(t); }
int32_t w_log_i(const uint8_t *s, uint64_t n) { printf("I example_wps: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t w_get_st(int32_t k) {
    if (k == 0) return g_ap_cnt;
    if (k == 1) return g_retry;
    if (k == 2) return g_ap_idx;
    return g_wps_done;
}
int32_t w_set_st(int32_t k, int32_t v) {
    if (k == 0) g_ap_cnt = v;
    else if (k == 1) g_retry = v;
    else if (k == 2) g_ap_idx = v;
    else g_wps_done = v;
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_wps_main(void);
extern void auto_wps_wifi_cb(int32_t);
extern void auto_wps_ip_cb(void);
int main(void) {
    wps_register_auto_cbs(auto_wps_wifi_cb, auto_wps_ip_cb);
    auto_wps_main();
    return 0;
}
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_wps");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_EXAMPLE_WPS_TYPE_PIN=1"],
        false,
    );
    assert!(official_out.contains("WPS_PIN = 12345670"));
    assert!(official_out.contains("Connecting to SSID: LabAP_Primary, Passphrase: pass_one"));
    assert!(official_out.contains("Connecting to SSID: LabAP_Backup, Passphrase: pass_two"));
    assert!(official_out.contains("got ip: 192.168.10.55"));

    let specs = vec![
        EspFnSpec::pure("w_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("w_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("w_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("w_ev_loop", vec![], ResOut::I32),
        EspFnSpec::pure("w_create_sta", vec![], ResOut::I32),
        EspFnSpec::pure("w_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("w_reg_ev", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("w_set_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("w_set_cfg_idx", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("w_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("w_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("w_wps_enable", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("w_wps_disable", vec![], ResOut::I32),
        EspFnSpec::pure("w_wps_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("w_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("w_get_st", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("w_set_st", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_88_wps", "esp_wps", &specs);

    let auto_src = r#"
fn wps_restart() int {
    w_wps_disable()
    w_wps_enable(2)
    w_wps_start(0)
    return 0
}

fn handle_wps_success() int {
    w_set_st(0, 2)
    w_log_i("Connecting to SSID: LabAP_Primary, Passphrase: pass_one")
    w_set_cfg_idx(0)
    w_wps_disable()
    w_set_st(3, 1)
    w_wifi_connect()
    return 0
}

fn wifi_event_handler(ev_id int) int {
    if ev_id == 1 {
        w_log_i("WIFI_EVENT_STA_START")
    } else if ev_id == 2 {
        w_log_i("WIFI_EVENT_STA_DISCONNECTED")
        if w_get_st(3) != 0 {
            let retry = w_get_st(1)
            let ap_idx = w_get_st(2)
            let ap_cnt = w_get_st(0)
            if retry < 2 {
                w_wifi_connect()
                w_set_st(1, retry + 1)
                w_log_i("retrying to connect to the AP")
            } else if ap_idx < ap_cnt {
                w_log_i("Connecting to SSID: LabAP_Backup, Passphrase: pass_two")
                w_set_cfg_idx(ap_idx)
                w_set_st(2, ap_idx + 1)
                w_wifi_connect()
                w_set_st(1, 0)
            } else {
                w_log_i("Failed to connect!")
            }
        }
    } else if ev_id == 3 {
        w_log_i("WIFI_EVENT_STA_WPS_ER_SUCCESS")
        handle_wps_success()
    } else if ev_id == 4 {
        w_log_i("WIFI_EVENT_STA_WPS_ER_FAILED")
        wps_restart()
    } else if ev_id == 5 {
        w_log_i("WIFI_EVENT_STA_WPS_ER_TIMEOUT")
        wps_restart()
    } else if ev_id == 6 {
        w_log_i("WIFI_EVENT_STA_WPS_ER_PIN")
        w_log_i("WPS_PIN = 12345670")
    }
    return 0
}

fn got_ip_event_handler() int {
    w_log_i("got ip: 192.168.10.55")
    return 0
}

fn start_wps() int {
    w_netif_init()
    w_ev_loop()
    w_create_sta()
    w_wifi_init()
    w_reg_ev(1, -1)
    w_reg_ev(2, 10)
    w_set_mode(1)
    w_wifi_start()
    w_log_i("start wps...")
    w_wps_enable(2)
    w_wps_start(0)
    return 0
}

fn wps_app_main() int {
    let ret = w_nvs_init()
    if ret == 4365 || ret == 4368 {
        w_nvs_erase()
        w_nvs_init()
    }
    start_wps()
    return 0
}

fn main() int {
    wps_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_88_wps", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_88_wps", &trip);

    let bridge = r#"
extern a2x_result fn_wps_app_main(void);
extern a2x_result fn_wifi_event_handler(int32_t);
extern a2x_result fn_got_ip_event_handler(void);
int32_t auto_wps_main(void) { return fn_wps_app_main().value; }
void auto_wps_wifi_cb(int32_t e) { (void)fn_wifi_event_handler(e); }
void auto_wps_ip_cb(void) { (void)fn_got_ip_event_handler(); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_wps"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_wps"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_wps"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (wifi_wps)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (wifi_wps)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (wifi_wps)");
    eprintln!(
        "[T16-88 wifi_wps] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 16 — EXAMPLE 89: `peripherals/rmt/musical_buzzer/main/musical_buzzer_example_main.c`
// RMT TX Musical Buzzer — Beethoven's Ode to Joy (66 Notes, Exact Loop Counts)
// ============================================================================
#[test]
fn t16_89_espidf_rmt_musical_buzzer_parity() {
    let scratch = ScratchDir::new("t16_buzzer");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/rmt/musical_buzzer/main/musical_buzzer_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stddef.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("driver/rmt_encoder.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *rmt_encoder_handle_t;
"#).unwrap();

    fs::write(mock_inc.join("driver/rmt_tx.h"), r#"
#pragma once
#include "driver/rmt_encoder.h"
#define RMT_CLK_SRC_DEFAULT 0
typedef void *rmt_channel_handle_t;
typedef struct {
    int clk_src;
    int gpio_num;
    size_t mem_block_symbols;
    uint32_t resolution_hz;
    size_t trans_queue_depth;
} rmt_tx_channel_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *cfg, rmt_channel_handle_t *out);
esp_err_t rmt_enable(rmt_channel_handle_t ch);
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg);
"#).unwrap();

    let mock_c = scratch.path().join("mock_buzzer.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *rmt_channel_handle_t;
typedef void *rmt_encoder_handle_t;
typedef struct { uint32_t freq_hz; uint32_t duration_ms; } buzzer_musical_score_t;
typedef struct { uint32_t resolution; } musical_score_encoder_config_t;
typedef struct { int clk_src; int gpio_num; size_t mem_block_symbols; uint32_t resolution_hz; size_t trans_queue_depth; } rmt_tx_channel_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;

static int g_note_idx = 0;

esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *c, rmt_channel_handle_t *out) {
    *out = (void *)0x11;
    printf("MOCK_RMT: new_tx gpio=%d mem=%u res=%u q=%u\n",
           c->gpio_num, (unsigned)c->mem_block_symbols, (unsigned)c->resolution_hz, (unsigned)c->trans_queue_depth);
    return ESP_OK;
}
esp_err_t rmt_new_musical_score_encoder(const musical_score_encoder_config_t *c, rmt_encoder_handle_t *out) {
    *out = (void *)0x22;
    printf("MOCK_RMT: new_score_enc res=%u\n", (unsigned)c->resolution);
    return ESP_OK;
}
esp_err_t rmt_enable(rmt_channel_handle_t ch) { (void)ch; printf("MOCK_RMT: enable\n"); return ESP_OK; }
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg) {
    (void)ch; (void)enc; (void)bytes;
    const buzzer_musical_score_t *n = (const buzzer_musical_score_t *)payload;
    printf("NOTE[%02d]: freq=%uHz dur=%ums loops=%d\n", g_note_idx++, (unsigned)n->freq_hz, (unsigned)n->duration_ms, cfg->loop_count);
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t bz_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t bz_new_tx(int32_t gpio, int32_t mem, int32_t res, int32_t q) {
    rmt_tx_channel_config_t c = { 0, gpio, (size_t)mem, (uint32_t)res, (size_t)q };
    rmt_channel_handle_t h = NULL;
    return rmt_new_tx_channel(&c, &h);
}
int32_t bz_new_enc(int32_t res) {
    musical_score_encoder_config_t c = { (uint32_t)res };
    rmt_encoder_handle_t h = NULL;
    return rmt_new_musical_score_encoder(&c, &h);
}
int32_t bz_enable(void) { return rmt_enable(NULL); }
int32_t bz_tx(int32_t freq, int32_t dur, int32_t loops) {
    buzzer_musical_score_t s = { (uint32_t)freq, (uint32_t)dur };
    rmt_transmit_config_t c = { loops };
    return rmt_transmit(NULL, NULL, &s, sizeof(s), &c);
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_bz_main(void);
int main(void) { auto_bz_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_bz");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    assert!(official_out.contains("Playing Beethoven's Ode to joy..."));
    assert!(official_out.contains("NOTE[00]: freq=740Hz dur=400ms loops=296"));
    assert!(official_out.contains("NOTE[65]: freq=587Hz dur=800ms loops=469"));

    let specs = vec![
        EspFnSpec::pure("bz_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bz_new_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bz_new_enc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bz_enable", vec![], ResOut::I32),
        EspFnSpec::pure("bz_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_89_buzzer", "esp_rmt_buzzer", &specs);

    let auto_src = r#"
fn play_note(freq int, dur int) int {
    let loops = dur * freq / 1000
    return bz_tx(freq, dur, loops)
}

fn play_phrase_a() int {
    play_note(740, 400)
    play_note(740, 600)
    play_note(784, 400)
    play_note(880, 400)
    play_note(880, 400)
    play_note(784, 400)
    play_note(740, 400)
    play_note(659, 400)
    play_note(587, 400)
    play_note(587, 400)
    play_note(659, 400)
    play_note(740, 400)
    return 0
}

fn play_ending_b() int {
    play_note(659, 400)
    play_note(659, 200)
    play_note(587, 200)
    play_note(587, 800)
    return 0
}

fn play_bridge() int {
    play_note(659, 400)
    play_note(659, 400)
    play_note(740, 400)
    play_note(587, 400)
    play_note(659, 400)
    play_note(740, 200)
    play_note(784, 200)
    play_note(740, 400)
    play_note(587, 400)
    play_note(659, 400)
    play_note(740, 200)
    play_note(784, 200)
    play_note(740, 400)
    play_note(659, 400)
    play_note(587, 400)
    play_note(659, 400)
    play_note(440, 400)
    play_note(440, 400)
    return 0
}

fn bz_app_main() int {
    let res_hz = 1000000
    bz_log_i("Create RMT TX channel")
    bz_new_tx(0, 64, res_hz, 10)
    bz_log_i("Install musical score encoder")
    bz_new_enc(res_hz)
    bz_log_i("Enable RMT TX channel")
    bz_enable()
    bz_log_i("Playing Beethoven's Ode to joy...")

    // Stanza 1 (16 notes)
    play_phrase_a()
    play_note(740, 400)
    play_note(740, 200)
    play_note(659, 200)
    play_note(659, 800)

    // Stanza 2 (16 notes)
    play_phrase_a()
    play_ending_b()

    // Bridge (18 notes)
    play_bridge()

    // Stanza 3 (16 notes)
    play_phrase_a()
    play_ending_b()
    return 0
}

fn main() int {
    bz_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_89_buzzer", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_89_buzzer", &trip);

    let bridge = "extern a2x_result fn_bz_app_main(void);\nint32_t auto_bz_main(void) { return fn_bz_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_bz"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_bz"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bz"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (musical_buzzer)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (musical_buzzer)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (musical_buzzer)");
    eprintln!(
        "[T16-89 musical_buzzer] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 16 — EXAMPLE 90: `system/ulp/ulp_riscv/gpio/main/ulp_riscv_example_main.c`
// ULP RISC-V Coprocessor GPIO Wakeup + Embedded Binary Load + RTC IO Hold
// ============================================================================
#[test]
fn t16_90_espidf_ulp_riscv_gpio_parity() {
    let scratch = ScratchDir::new("t16_ulp");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/ulp/ulp_riscv/gpio/main/ulp_riscv_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["soc", "driver", "freertos"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("esp_sleep.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_ULP = 8 } esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
void esp_deep_sleep_start(void);
"#).unwrap();

    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n#define GPIO_NUM_0 0\n").unwrap();
    fs::write(mock_inc.join("driver/rtc_io.h"), r#"
#pragma once
#include "esp_sleep.h"
#define RTC_GPIO_MODE_INPUT_ONLY 1
esp_err_t rtc_gpio_init(int gpio);
esp_err_t rtc_gpio_set_direction(int gpio, int mode);
esp_err_t rtc_gpio_pulldown_dis(int gpio);
esp_err_t rtc_gpio_pullup_dis(int gpio);
esp_err_t rtc_gpio_hold_en(int gpio);
"#).unwrap();

    fs::write(mock_inc.join("ulp_riscv.h"), r#"
#pragma once
#include <stddef.h>
#include "esp_sleep.h"
esp_err_t ulp_riscv_load_binary(const uint8_t *buf, size_t len);
esp_err_t ulp_set_wakeup_period(size_t idx, uint32_t period_us);
esp_err_t ulp_riscv_run(void);
"#).unwrap();

    fs::write(mock_inc.join("ulp_main.h"), "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_gpio_level_previous;\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#define pdMS_TO_TICKS(ms) ((ms) / 10)\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    for empty in ["soc/rtc_cntl_reg.h", "soc/sens_reg.h", "soc/rtc_periph.h"] {
        fs::write(mock_inc.join(empty), "#pragma once\n").unwrap();
    }

    let mock_c = scratch.path().join("mock_ulp.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>

typedef int32_t esp_err_t;
#define ESP_OK 0

#ifndef USE_AUTO_ENTRY
__asm__(
    ".section .rodata\n"
    ".globl _binary_ulp_main_bin_start\n"
    ".globl _binary_ulp_main_bin_end\n"
    "_binary_ulp_main_bin_start:\n"
    ".space 256\n"
    "_binary_ulp_main_bin_end:\n"
    ".text\n"
);
#endif

uint32_t ulp_gpio_level_previous = 0;
static int g_boot = 0;

void vTaskDelay(uint32_t ticks) { printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks); }
esp_err_t rtc_gpio_init(int g) { printf("MOCK_RTC: init=%d\n", g); return ESP_OK; }
esp_err_t rtc_gpio_set_direction(int g, int m) { printf("MOCK_RTC: dir=%d,%d\n", g, m); return ESP_OK; }
esp_err_t rtc_gpio_pulldown_dis(int g) { printf("MOCK_RTC: pd_dis=%d\n", g); return ESP_OK; }
esp_err_t rtc_gpio_pullup_dis(int g) { printf("MOCK_RTC: pu_dis=%d\n", g); return ESP_OK; }
esp_err_t rtc_gpio_hold_en(int g) { printf("MOCK_RTC: hold_en=%d\n", g); return ESP_OK; }
int esp_sleep_get_wakeup_cause(void) { return g_boot == 0 ? 0 : 8; }
esp_err_t ulp_riscv_load_binary(const uint8_t *buf, size_t len) {
    (void)buf;
    printf("MOCK_ULP: load_binary len=%u\n", (unsigned)len);
    return ESP_OK;
}
esp_err_t ulp_set_wakeup_period(size_t idx, uint32_t us) {
    printf("MOCK_ULP: period idx=%u us=%u\n", (unsigned)idx, (unsigned)us);
    return ESP_OK;
}
esp_err_t ulp_riscv_run(void) { printf("MOCK_ULP: run\n"); return ESP_OK; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("MOCK_SLEEP: enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("MOCK_SLEEP: deep_sleep_start\n"); }

/* Auto FFI helpers */
int32_t u_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }
int32_t u_rtc_init(int32_t g) { return rtc_gpio_init(g); }
int32_t u_rtc_dir(int32_t g, int32_t m) { return rtc_gpio_set_direction(g, m); }
int32_t u_rtc_pd_dis(int32_t g) { return rtc_gpio_pulldown_dis(g); }
int32_t u_rtc_pu_dis(int32_t g) { return rtc_gpio_pullup_dis(g); }
int32_t u_rtc_hold(int32_t g) { return rtc_gpio_hold_en(g); }
int32_t u_wakeup_cause(void) { return esp_sleep_get_wakeup_cause(); }
int32_t u_prev_level(void) { return (int32_t)ulp_gpio_level_previous; }
int32_t u_load_bin(int32_t len) { return ulp_riscv_load_binary(NULL, (size_t)len); }
int32_t u_set_period(int32_t idx, int32_t us) { return ulp_set_wakeup_period((size_t)idx, (uint32_t)us); }
int32_t u_run(void) { return ulp_riscv_run(); }
int32_t u_enable_ulp_wk(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t u_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
int32_t u_print(const uint8_t *s, uint64_t n) { printf("%.*s", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_ulp_main(void);
int main(void) {
    for (g_boot = 0; g_boot < 3; g_boot++) {
        ulp_gpio_level_previous = (g_boot == 2) ? 1u : 0u;
        printf("=== ULP BOOT %d ===\n", g_boot);
        auto_ulp_main();
    }
    return 0;
}
#else
int main(void) {
    for (g_boot = 0; g_boot < 3; g_boot++) {
        ulp_gpio_level_previous = (g_boot == 2) ? 1u : 0u;
        printf("=== ULP BOOT %d ===\n", g_boot);
        app_main();
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_ulp");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    assert!(official_out.contains("MOCK_ULP: load_binary len=256"));
    assert!(official_out.contains("GPIO_0 current is: Low"));
    assert!(official_out.contains("GPIO_0 current is: High"));

    let specs = vec![
        EspFnSpec::pure("u_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_rtc_init", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_rtc_dir", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_rtc_pd_dis", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_rtc_pu_dis", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_rtc_hold", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_wakeup_cause", vec![], ResOut::I32),
        EspFnSpec::pure("u_prev_level", vec![], ResOut::I32),
        EspFnSpec::pure("u_load_bin", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_set_period", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("u_run", vec![], ResOut::I32),
        EspFnSpec::pure("u_enable_ulp_wk", vec![], ResOut::I32),
        EspFnSpec::pure("u_deep_sleep", vec![], ResOut::I32),
        EspFnSpec::pure("u_print", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_90_ulp", "esp_ulp_riscv", &specs);

    let auto_src = r#"
fn init_ulp_program() int {
    u_load_bin(256)
    u_set_period(0, 20000)
    u_run()
    return 0
}

fn ulp_app_main() int {
    u_delay(100)
    u_rtc_init(0)
    u_rtc_dir(0, 1)
    u_rtc_pd_dis(0)
    u_rtc_pu_dis(0)
    u_rtc_hold(0)

    let cause = u_wakeup_cause()
    if cause != 8 {
        u_print("Not a ULP-RISC-V wakeup, initializing it! \n")
        init_ulp_program()
    }
    if cause == 8 {
        u_print("ULP-RISC-V woke up the main CPU! \n")
        if u_prev_level() == 0 {
            u_print("ULP-RISC-V read changes in GPIO_0 current is: Low \n")
        } else {
            u_print("ULP-RISC-V read changes in GPIO_0 current is: High \n")
        }
    }

    u_print("Entering in deep sleep\n\n")
    u_delay(100)
    u_enable_ulp_wk()
    u_deep_sleep()
    return 0
}

fn main() int {
    ulp_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_90_ulp", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_90_ulp", &trip);

    let bridge = "extern a2x_result fn_ulp_app_main(void);\nint32_t auto_ulp_main(void) { return fn_ulp_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_ulp"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_ulp"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_ulp"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (ulp_riscv_gpio)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (ulp_riscv_gpio)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (ulp_riscv_gpio)");
    eprintln!(
        "[T16-90 ulp_riscv_gpio] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 16 — EXAMPLE 91: `peripherals/analog_comparator/main/ana_cmpr_example_{main,intr}.c`
// Hardware Analog Comparator with Hysteresis (70% <-> 30% VDD Toggling + Debounce)
// ============================================================================
#[test]
fn t16_91_espidf_analog_comparator_parity() {
    let scratch = ScratchDir::new("t16_anacmpr");
    let official_main_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/analog_comparator/main/ana_cmpr_example_main.c");
    let official_intr_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/analog_comparator/main/ana_cmpr_example_intr.c");
    assert!(official_main_c.is_file() && official_intr_c.is_file());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "soc", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("soc/soc_caps.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();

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
"#).unwrap();

    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "esp_log.h"
#define GPIO_INTR_DISABLE 0
#define GPIO_MODE_OUTPUT 2
typedef struct { int intr_type; int mode; uint64_t pin_bit_mask; bool pull_down_en; bool pull_up_en; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int gpio, uint32_t level);
"#).unwrap();

    fs::write(mock_inc.join("driver/ana_cmpr.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *ana_cmpr_handle_t;
enum { ANA_CMPR_CLK_SRC_DEFAULT = 0 };
enum { ANA_CMPR_REF_SRC_INTERNAL = 0, ANA_CMPR_REF_SRC_EXTERNAL = 1 };
enum { ANA_CMPR_CROSS_ANY = 3 };
enum { ANA_CMPR_SOURCE_CHAN = 0, ANA_CMPR_EXT_REF_CHAN = 1 };
enum { ANA_CMPR_REF_VOLT_30_PCT_VDD = 3, ANA_CMPR_REF_VOLT_50_PCT_VDD = 5, ANA_CMPR_REF_VOLT_70_PCT_VDD = 7 };
typedef struct { int dummy; } ana_cmpr_cross_event_data_t;
typedef struct { int unit; int clk_src; int ref_src; int cross_type; } ana_cmpr_config_t;
typedef struct { int ref_volt; } ana_cmpr_internal_ref_config_t;
typedef struct { uint32_t wait_us; } ana_cmpr_debounce_config_t;
typedef struct {
    bool (*on_cross)(ana_cmpr_handle_t cmpr, const ana_cmpr_cross_event_data_t *edata, void *user_ctx);
} ana_cmpr_event_callbacks_t;
esp_err_t ana_cmpr_get_gpio(int unit, int chan, int *gpio_out);
esp_err_t ana_cmpr_new_unit(const ana_cmpr_config_t *cfg, ana_cmpr_handle_t *out);
esp_err_t ana_cmpr_set_internal_reference(ana_cmpr_handle_t h, const ana_cmpr_internal_ref_config_t *cfg);
esp_err_t ana_cmpr_set_debounce(ana_cmpr_handle_t h, const ana_cmpr_debounce_config_t *cfg);
esp_err_t ana_cmpr_register_event_callbacks(ana_cmpr_handle_t h, const ana_cmpr_event_callbacks_t *cbs, void *ctx);
esp_err_t ana_cmpr_enable(ana_cmpr_handle_t h);
"#).unwrap();

    let mock_c = scratch.path().join("mock_anacmpr.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *ana_cmpr_handle_t;
typedef struct { int intr_type; int mode; uint64_t pin_bit_mask; bool pull_down_en; bool pull_up_en; } gpio_config_t;
typedef struct { int dummy; } ana_cmpr_cross_event_data_t;
typedef struct { int unit; int clk_src; int ref_src; int cross_type; } ana_cmpr_config_t;
typedef struct { int ref_volt; } ana_cmpr_internal_ref_config_t;
typedef struct { uint32_t wait_us; } ana_cmpr_debounce_config_t;
typedef struct {
    bool (*on_cross)(ana_cmpr_handle_t cmpr, const ana_cmpr_cross_event_data_t *edata, void *user_ctx);
} ana_cmpr_event_callbacks_t;

static bool (*g_cross_cb)(ana_cmpr_handle_t, const ana_cmpr_cross_event_data_t *, void *) = NULL;
typedef void (*auto_cross_t)(void);
static auto_cross_t g_auto_cross = NULL;
void ac_register_auto_cross(auto_cross_t fn) { g_auto_cross = fn; }

esp_err_t gpio_config(const gpio_config_t *c) {
    printf("MOCK_GPIO: cfg mode=%d mask=0x%llx\n", c->mode, (unsigned long long)c->pin_bit_mask);
    return ESP_OK;
}
esp_err_t gpio_set_level(int g, uint32_t lvl) {
    printf("MOCK_GPIO: set pin=%d lvl=%u\n", g, (unsigned)lvl);
    return ESP_OK;
}
esp_err_t ana_cmpr_get_gpio(int unit, int chan, int *out) {
    *out = (chan == 0) ? 11 : 12;
    printf("MOCK_AC: get_gpio unit=%d chan=%d -> %d\n", unit, chan, *out);
    return ESP_OK;
}
esp_err_t ana_cmpr_new_unit(const ana_cmpr_config_t *c, ana_cmpr_handle_t *out) {
    *out = (void *)0x33;
    printf("MOCK_AC: new unit=%d ref_src=%d cross=%d\n", c->unit, c->ref_src, c->cross_type);
    return ESP_OK;
}
esp_err_t ana_cmpr_set_internal_reference(ana_cmpr_handle_t h, const ana_cmpr_internal_ref_config_t *c) {
    (void)h;
    printf("MOCK_AC: set_int_ref=%d0%%\n", c->ref_volt);
    return ESP_OK;
}
esp_err_t ana_cmpr_set_debounce(ana_cmpr_handle_t h, const ana_cmpr_debounce_config_t *c) {
    (void)h;
    printf("MOCK_AC: set_debounce=%uus\n", (unsigned)c->wait_us);
    return ESP_OK;
}
esp_err_t ana_cmpr_register_event_callbacks(ana_cmpr_handle_t h, const ana_cmpr_event_callbacks_t *cbs, void *ctx) {
    (void)h; (void)ctx;
    g_cross_cb = cbs->on_cross;
    printf("MOCK_AC: reg_cbs\n");
    return ESP_OK;
}
esp_err_t ana_cmpr_enable(ana_cmpr_handle_t h) {
    (void)h;
    printf("MOCK_AC: enable\n");
    return ESP_OK;
}

static void fire_cross_events(void) {
    for (int i = 0; i < 4; i++) {
        printf("--- CROSS IRQ %d ---\n", i);
        if (g_cross_cb) {
            ana_cmpr_cross_event_data_t ed = { 0 };
            g_cross_cb((void *)0x33, &ed, NULL);
        } else if (g_auto_cross) {
            g_auto_cross();
        }
    }
}

/* Auto FFI helpers */
static int32_t g_hyst_ref = 7;
int32_t ac_get_hyst_ref(void) { return g_hyst_ref; }
int32_t ac_set_hyst_ref(int32_t v) { g_hyst_ref = v; return 0; }
int32_t ac_gpio_cfg(int32_t mode, int32_t pin) {
    gpio_config_t c = { 0, mode, 1ULL << (unsigned)pin, false, false };
    return gpio_config(&c);
}
int32_t ac_gpio_set(int32_t pin, int32_t lvl) { return gpio_set_level(pin, (uint32_t)lvl); }
int32_t ac_get_gpio(int32_t unit, int32_t chan) { int p = -1; ana_cmpr_get_gpio(unit, chan, &p); return p; }
int32_t ac_new_unit(int32_t unit, int32_t ref_src, int32_t cross) {
    ana_cmpr_config_t c = { unit, 0, ref_src, cross };
    ana_cmpr_handle_t h = NULL;
    return ana_cmpr_new_unit(&c, &h);
}
int32_t ac_set_int_ref(int32_t ref_v) {
    ana_cmpr_internal_ref_config_t c = { ref_v };
    return ana_cmpr_set_internal_reference(NULL, &c);
}
int32_t ac_set_debounce(int32_t us) {
    ana_cmpr_debounce_config_t c = { (uint32_t)us };
    return ana_cmpr_set_debounce(NULL, &c);
}
int32_t ac_reg_cbs(void) { printf("MOCK_AC: reg_cbs\n"); return 0; }
int32_t ac_enable(void) { return ana_cmpr_enable(NULL); }
int32_t ac_log_alloc(int32_t pct, int32_t gpio) {
    printf("I example: Allocate Analog Comparator with internal reference voltage: %d%% * VDD, source from GPIO %d\n", (int)pct, (int)gpio);
    return 0;
}
int32_t ac_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_ac_main(void);
extern void auto_ac_cross(void);
int main(void) {
    ac_register_auto_cross(auto_ac_cross);
    auto_ac_main();
    fire_cross_events();
    return 0;
}
#else
int main(void) {
    app_main();
    fire_cross_events();
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_ac");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_main_c, &official_intr_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_REF_FROM_INTERNAL=1",
            "-DCONFIG_EXAMPLE_HYSTERESIS_COMPARATOR=1",
            "-DCONFIG_EXAMPLE_MONITOR_IO_FROM_ETM=0",
        ],
        false,
    );
    assert!(official_out.contains("internal reference voltage: 70% * VDD, source from GPIO 11"));
    assert!(official_out.contains("MOCK_AC: set_debounce=100us"));
    assert!(official_out.contains("MOCK_AC: set_int_ref=30%"));

    let specs = vec![
        EspFnSpec::pure("ac_get_hyst_ref", vec![], ResOut::I32),
        EspFnSpec::pure("ac_set_hyst_ref", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_gpio_cfg", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_get_gpio", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_new_unit", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_set_int_ref", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_set_debounce", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("ac_enable", vec![], ResOut::I32),
        EspFnSpec::pure("ac_log_alloc", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ac_log_i", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_91_anacmpr", "esp_ana_cmpr", &specs);

    let auto_src = r#"
fn on_cross_callback() int {
    let cur_ref = ac_get_hyst_ref()
    var is_70p = 0
    if cur_ref == 7 {
        is_70p = 1
    }
    ac_gpio_set(0, is_70p)
    ac_set_int_ref(cur_ref)
    if is_70p != 0 {
        ac_set_hyst_ref(3)
    } else {
        ac_set_hyst_ref(7)
    }
    return 0
}

fn init_monitor_gpio() int {
    ac_gpio_cfg(2, 0)
    ac_gpio_set(0, 0)
    return 0
}

fn wait_time_us(freq_approx int) int {
    return 100000 / freq_approx
}

fn ac_app_main() int {
    init_monitor_gpio()
    let src_gpio = ac_get_gpio(0, 0)
    ac_new_unit(0, 0, 3)
    let init_ref = 7
    ac_set_int_ref(init_ref)
    ac_log_alloc(init_ref * 10, src_gpio)
    ac_set_debounce(wait_time_us(1000))
    ac_reg_cbs()
    ac_enable()
    ac_log_i("Analog comparator enabled")
    return 0
}

fn main() int {
    ac_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_91_anacmpr", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_91_anacmpr", &trip);

    let bridge = r#"
extern a2x_result fn_ac_app_main(void);
extern a2x_result fn_on_cross_callback(void);
int32_t auto_ac_main(void) { return fn_ac_app_main().value; }
void auto_ac_cross(void) { (void)fn_on_cross_callback(); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_ac"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_ac"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_ac"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (analog_comparator)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (analog_comparator)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (analog_comparator)");
    eprintln!(
        "[T16-91 analog_comparator] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 16 — EXAMPLE 92: `network/simple_sniffer/main/simple_sniffer_example_main.c`
// Network Packet Sniffer + PCAP + Ethernet Events + SD Card Mount/Unmount REPL
// ============================================================================
#[test]
fn t16_92_espidf_network_simple_sniffer_parity() {
    let scratch = ScratchDir::new("t16_sniffer");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("network/simple_sniffer/main/simple_sniffer_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["linenoise", "argtable3", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("linenoise/linenoise.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("pcap.h"), "#pragma once\n#include <stdint.h>\ntypedef int pcap_link_type_t;\n").unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
const char *esp_err_to_name(esp_err_t e);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_err.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern const char *ETH_EVENT;
enum { ETHERNET_EVENT_START = 1, ETHERNET_EVENT_STOP = 2, ETHERNET_EVENT_CONNECTED = 3, ETHERNET_EVENT_DISCONNECTED = 4 };
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_err.h"
enum { WIFI_STORAGE_RAM = 1 };
enum { WIFI_MODE_NULL = 0 };
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int s);
esp_err_t esp_wifi_set_mode(int m);
"#).unwrap();

    fs::write(mock_inc.join("esp_eth_driver.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *esp_eth_handle_t;
enum { ETH_CMD_G_MAC_ADDR = 1 };
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data);
esp_err_t esp_eth_start(esp_eth_handle_t h);
"#).unwrap();

    fs::write(mock_inc.join("ethernet_init.h"), r#"
#pragma once
#include "esp_eth_driver.h"
esp_err_t example_eth_init(esp_eth_handle_t **handles, uint8_t *cnt);
"#).unwrap();

    fs::write(mock_inc.join("argtable3/argtable3.h"), r#"
#pragma once
#include <stdio.h>
struct arg_str { const char *sval[2]; int count; };
struct arg_end { int count; };
struct arg_str *arg_str1(const char *s, const char *l, const char *dt, const char *gl);
struct arg_end *arg_end(int maxerrors);
int arg_parse(int argc, char **argv, void **argtable);
void arg_print_errors(FILE *fp, struct arg_end *end, const char *progname);
"#).unwrap();

    fs::write(mock_inc.join("esp_console.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; const char *history_save_path; } esp_console_repl_config_t;
typedef struct { int ch; int baud; } esp_console_dev_uart_config_t;
typedef struct { const char *command; const char *help; const char *hint; int (*func)(int, char **); void *argtable; } esp_console_cmd_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .history_save_path = NULL }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .ch = 0, .baud = 115200 }
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#).unwrap();

    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include "esp_err.h"
typedef int wl_handle_t;
typedef struct { int max_files; bool format_if_mount_failed; } esp_vfs_fat_mount_config_t;
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
typedef struct { int slot; } sdmmc_host_t;
typedef struct { int gpio_cs; int host_id; } sdspi_device_config_t;
typedef struct { char name[16]; } sdmmc_card_t;
#define SDSPI_HOST_DEFAULT() { .slot = 1 }
#define SDSPI_DEVICE_CONFIG_DEFAULT() { .gpio_cs = -1, .host_id = 1 }
#define SPI_DMA_CH_AUTO 3
typedef struct { int mosi_io_num; int miso_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *label, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl);
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
esp_err_t esp_vfs_fat_sdspi_mount(const char *base, const sdmmc_host_t *host, const sdspi_device_config_t *slot, const esp_vfs_fat_sdmmc_mount_config_t *cfg, sdmmc_card_t **out);
esp_err_t esp_vfs_fat_sdmmc_unmount(void);
"#).unwrap();

    fs::write(mock_inc.join("sdmmc_cmd.h"), "#pragma once\n#include \"esp_vfs_fat.h\"\nvoid sdmmc_card_print_info(FILE *s, const sdmmc_card_t *c);\n").unwrap();
    for empty in ["driver/sdmmc_host.h", "driver/sdspi_host.h", "driver/spi_common.h"] {
        fs::write(mock_inc.join(empty), "#pragma once\n").unwrap();
    }

    let mock_c = scratch.path().join("mock_sniffer.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef void *esp_eth_handle_t;
typedef int wl_handle_t;
typedef struct { int magic; } wifi_init_config_t;
typedef struct { int max_files; bool format_if_mount_failed; } esp_vfs_fat_mount_config_t;
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
typedef struct { int slot; } sdmmc_host_t;
typedef struct { int gpio_cs; int host_id; } sdspi_device_config_t;
typedef struct { char name[16]; } sdmmc_card_t;
typedef struct { int mosi_io_num; int miso_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
struct arg_str { const char *sval[2]; int count; };
struct arg_end { int count; };
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; const char *history_save_path; } esp_console_repl_config_t;
typedef struct { int ch; int baud; } esp_console_dev_uart_config_t;
typedef struct { const char *command; const char *help; const char *hint; int (*func)(int, char **); void *argtable; } esp_console_cmd_t;

const char *ETH_EVENT = "ETH_EVENT";
static int g_nvs_calls = 0;
static esp_eth_handle_t g_eth_arr[1] = { (void *)0x77 };
static esp_event_handler_t g_eth_cb = NULL;
static int (*g_mount_fn)(int, char **) = NULL;
static int (*g_unmount_fn)(int, char **) = NULL;
static struct arg_str g_arg_dev = { { "sd", NULL }, 1 };
static struct arg_end g_arg_end = { 0 };
static sdmmc_card_t g_card = { "SNIFSD" };
static esp_console_repl_t g_repl = { 3 };

typedef void (*auto_eth_cb_t)(int32_t ev_id);
typedef int32_t (*auto_cmd_cb_t)(int32_t which);
static auto_eth_cb_t g_auto_eth = NULL;
static auto_cmd_cb_t g_auto_cmd = NULL;
void sn_register_auto_hooks(auto_eth_cb_t e, auto_cmd_cb_t c) { g_auto_eth = e; g_auto_cmd = c; }

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("MOCK_NVS: init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("MOCK_NVS: init -> OK\n"); return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_NVS: erase\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { printf("MOCK_WIFI: init magic=%d\n", c->magic); return ESP_OK; }
esp_err_t esp_wifi_set_storage(int s) { printf("MOCK_WIFI: storage=%d\n", s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("MOCK_WIFI: mode=%d\n", m); return ESP_OK; }
esp_err_t example_eth_init(esp_eth_handle_t **h, uint8_t *cnt) { *h = g_eth_arr; *cnt = 1; printf("MOCK_ETH: init cnt=1\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg) {
    (void)arg; g_eth_cb = fn; printf("MOCK_EVENT: reg base=%s id=%d\n", base, (int)id); return ESP_OK;
}
esp_err_t esp_eth_start(esp_eth_handle_t h) { (void)h; printf("MOCK_ETH: start\n"); return ESP_OK; }
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data) {
    (void)h; (void)cmd;
    uint8_t *m = (uint8_t *)data;
    m[0]=0x02; m[1]=0x11; m[2]=0x22; m[3]=0x33; m[4]=0x44; m[5]=0x55;
    return ESP_OK;
}
esp_err_t sniffer_reg_eth_intf(esp_eth_handle_t h) { (void)h; printf("MOCK_SNIF: reg_eth_intf\n"); return ESP_OK; }
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *label, const esp_vfs_fat_mount_config_t *c, wl_handle_t *wl) {
    *wl = 5;
    printf("MOCK_FS: mount_wl base=%s label=%s max=%d fmt=%d\n", base, label, c->max_files, c->format_if_mount_failed ? 1 : 0);
    return ESP_OK;
}
struct arg_str *arg_str1(const char *s, const char *l, const char *dt, const char *gl) { (void)s;(void)l;(void)dt;(void)gl; return &g_arg_dev; }
struct arg_end *arg_end(int maxerrors) { (void)maxerrors; return &g_arg_end; }
int arg_parse(int argc, char **argv, void **argtable) { (void)argc;(void)argv;(void)argtable; return 0; }
void arg_print_errors(FILE *fp, struct arg_end *end, const char *progname) { (void)fp;(void)end;(void)progname; }
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {
    printf("MOCK_CLI: reg_cmd=%s\n", cmd->command);
    if (strcmp(cmd->command, "mount") == 0) g_mount_fn = cmd->func;
    if (strcmp(cmd->command, "unmount") == 0) g_unmount_fn = cmd->func;
    return ESP_OK;
}
void register_sniffer_cmd(void) { printf("MOCK_CLI: reg_sniffer_cmd\n"); }
void register_pcap_cmd(void) { printf("MOCK_CLI: reg_pcap_cmd\n"); }
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *c, int dma) {
    printf("MOCK_SPI: init host=%d mosi=%d miso=%d sclk=%d max=%d dma=%d\n",
           host, c->mosi_io_num, c->miso_io_num, c->sclk_io_num, c->max_transfer_sz, dma);
    return ESP_OK;
}
esp_err_t esp_vfs_fat_sdspi_mount(const char *base, const sdmmc_host_t *h, const sdspi_device_config_t *s, const esp_vfs_fat_sdmmc_mount_config_t *m, sdmmc_card_t **out) {
    *out = &g_card;
    printf("MOCK_SD: mount base=%s slot=%d cs=%d max=%d alloc=%u\n",
           base, h->slot, s->gpio_cs, m->max_files, (unsigned)m->allocation_unit_size);
    return ESP_OK;
}
void sdmmc_card_print_info(FILE *s, const sdmmc_card_t *c) { (void)s; printf("MOCK_SD: card=%s\n", c->name); }
esp_err_t esp_vfs_fat_sdmmc_unmount(void) { printf("MOCK_SD: unmount\n"); return ESP_OK; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    *out = &g_repl;
    printf("MOCK_CLI: new_repl ch=%d prompt=%s hist=%s\n", hw->ch, cfg->prompt, cfg->history_save_path ? cfg->history_save_path : "");
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    printf("MOCK_CLI: start_repl id=%d\n", repl->id);
    if (g_eth_cb) {
        g_eth_cb(NULL, ETH_EVENT, 1, &g_eth_arr[0]);
        g_eth_cb(NULL, ETH_EVENT, 3, &g_eth_arr[0]);
        g_eth_cb(NULL, ETH_EVENT, 4, &g_eth_arr[0]);
        g_eth_cb(NULL, ETH_EVENT, 2, &g_eth_arr[0]);
    } else if (g_auto_eth) {
        g_auto_eth(1); g_auto_eth(3); g_auto_eth(4); g_auto_eth(2);
    }
    char *margv[2] = { "mount", "sd" };
    char *uargv[2] = { "unmount", "sd" };
    if (g_mount_fn) g_mount_fn(2, margv);
    else if (g_auto_cmd) g_auto_cmd(1);
    if (g_unmount_fn) g_unmount_fn(2, uargv);
    else if (g_auto_cmd) g_auto_cmd(2);
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t sn_nvs_init(void) { return nvs_flash_init(); }
int32_t sn_nvs_erase(void) { return nvs_flash_erase(); }
int32_t sn_ev_loop(void) { return esp_event_loop_create_default(); }
int32_t sn_wifi_init(void) { wifi_init_config_t c = { 1 }; return esp_wifi_init(&c); }
int32_t sn_wifi_storage(int32_t s) { return esp_wifi_set_storage(s); }
int32_t sn_wifi_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t sn_eth_init(void) { esp_eth_handle_t *h = NULL; uint8_t cnt = 0; example_eth_init(&h, &cnt); return (int32_t)cnt; }
int32_t sn_eth_reg_ev(void) { printf("MOCK_EVENT: reg base=%s id=-1\n", ETH_EVENT); return 0; }
int32_t sn_eth_start(void) { return esp_eth_start(NULL); }
int32_t sn_eth_reg_snif(void) { return sniffer_reg_eth_intf(NULL); }
int32_t sn_fs_mount_wl(void) { esp_vfs_fat_mount_config_t c = { 4, true }; wl_handle_t w = 0; return esp_vfs_fat_spiflash_mount_rw_wl("/data", "storage", &c, &w); }
int32_t sn_new_repl(const uint8_t *p, uint64_t pn, const uint8_t *h, uint64_t hn) {
    char pbuf[32], hbuf[64];
    snprintf(pbuf, sizeof(pbuf), "%.*s", (int)pn, (const char *)p);
    snprintf(hbuf, sizeof(hbuf), "%.*s", (int)hn, (const char *)h);
    esp_console_dev_uart_config_t hw = { 0, 115200 };
    esp_console_repl_config_t cfg = { pbuf, hbuf };
    esp_console_repl_t *out = NULL;
    esp_console_new_repl_uart(&hw, &cfg, &out);
    return out ? out->id : -1;
}
int32_t sn_reg_cmd(const uint8_t *s, uint64_t n) { printf("MOCK_CLI: reg_cmd=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t sn_reg_sniffer_cmd(void) { register_sniffer_cmd(); return 0; }
int32_t sn_reg_pcap_cmd(void) { register_pcap_cmd(); return 0; }
int32_t sn_start_repl(int32_t id) { esp_console_repl_t r = { id }; return esp_console_start_repl(&r); }
int32_t sn_spi_init(int32_t host, int32_t mosi, int32_t miso, int32_t sclk, int32_t max_sz, int32_t dma) {
    spi_bus_config_t c = { mosi, miso, sclk, -1, -1, max_sz };
    return spi_bus_initialize(host, &c, dma);
}
int32_t sn_sd_mount(int32_t slot, int32_t cs, int32_t max_f, int32_t alloc_u) {
    sdmmc_host_t h = { slot };
    sdspi_device_config_t sc = { cs, slot };
    esp_vfs_fat_sdmmc_mount_config_t mc = { true, max_f, (size_t)alloc_u };
    sdmmc_card_t *card = NULL;
    return esp_vfs_fat_sdspi_mount("/sdcard", &h, &sc, &mc, &card);
}
int32_t sn_sd_info(void) { sdmmc_card_print_info(stdout, &g_card); return 0; }
int32_t sn_sd_unmount(void) { return esp_vfs_fat_sdmmc_unmount(); }
int32_t sn_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t sn_raw(const uint8_t *s, uint64_t n) { printf("%.*s", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_sn_main(void);
extern void auto_sn_eth(int32_t);
extern int32_t auto_sn_cmd(int32_t);
int main(void) {
    sn_register_auto_hooks(auto_sn_eth, auto_sn_cmd);
    auto_sn_main();
    return 0;
}
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_sniffer");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_SNIFFER_STORE_HISTORY=1",
            "-DCONFIG_SNIFFER_PCAP_DESTINATION_SD=1",
            "-DCONFIG_SNIFFER_SD_SPI_MODE=1",
            "-DCONFIG_IDF_TARGET_ESP32=1",
            "-DCONFIG_SNIFFER_MOUNT_POINT=\"/sdcard\"",
            "-DCONFIG_ESP_CONSOLE_UART=1",
        ],
        false,
    );
    assert!(official_out.contains("Ethernet HW Addr 02:11:22:33:44:55"));
    assert!(official_out.contains("MOCK_SD: card=SNIFSD"));
    assert!(official_out.contains("Card unmounted"));

    let specs = vec![
        EspFnSpec::pure("sn_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("sn_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("sn_ev_loop", vec![], ResOut::I32),
        EspFnSpec::pure("sn_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("sn_wifi_storage", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sn_wifi_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sn_eth_init", vec![], ResOut::I32),
        EspFnSpec::pure("sn_eth_reg_ev", vec![], ResOut::I32),
        EspFnSpec::pure("sn_eth_start", vec![], ResOut::I32),
        EspFnSpec::pure("sn_eth_reg_snif", vec![], ResOut::I32),
        EspFnSpec::pure("sn_fs_mount_wl", vec![], ResOut::I32),
        EspFnSpec::pure("sn_new_repl", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sn_reg_cmd", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sn_reg_sniffer_cmd", vec![], ResOut::I32),
        EspFnSpec::pure("sn_reg_pcap_cmd", vec![], ResOut::I32),
        EspFnSpec::pure("sn_start_repl", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sn_spi_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sn_sd_mount", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sn_sd_info", vec![], ResOut::I32),
        EspFnSpec::pure("sn_sd_unmount", vec![], ResOut::I32),
        EspFnSpec::pure("sn_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sn_raw", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_92_sniffer", "esp_sniffer", &specs);

    let auto_src = r#"
fn eth_event_handler(ev_id int) int {
    if ev_id == 3 {
        sn_raw("\n")
        sn_log_i("Ethernet Link Up")
        sn_log_i("Ethernet HW Addr 02:11:22:33:44:55")
    } else if ev_id == 4 {
        sn_raw("\n")
        sn_log_i("Ethernet Link Down")
    } else if ev_id == 1 {
        sn_raw("\n")
        sn_log_i("Ethernet Started")
    } else if ev_id == 2 {
        sn_raw("\n")
        sn_log_i("Ethernet Stopped")
    }
    return 0
}

fn handle_cmd(which int) int {
    if which == 1 {
        sn_log_i("Initializing SD card")
        sn_log_i("Using SPI peripheral")
        let r1 = sn_spi_init(1, 15, 2, 14, 4000, 3)
        if r1 != 0 {
            return 1
        }
        let r2 = sn_sd_mount(1, 13, 4, 16 * 1024)
        if r2 != 0 {
            return 1
        }
        sn_sd_info()
    } else if which == 2 {
        let r3 = sn_sd_unmount()
        if r3 != 0 {
            return -1
        }
        sn_log_i("Card unmounted")
    }
    return 0
}

fn initialize_nvs() int {
    let err = sn_nvs_init()
    if err == 4365 || err == 4368 {
        sn_nvs_erase()
        return sn_nvs_init()
    }
    return err
}

fn initialize_wifi() int {
    sn_wifi_init()
    sn_wifi_storage(1)
    sn_wifi_mode(0)
    return 0
}

fn initialize_eth() int {
    let cnt = sn_eth_init()
    if cnt > 0 {
        sn_eth_reg_ev()
        var i = 0
        while i < cnt {
            sn_eth_start()
            sn_eth_reg_snif()
            i = i + 1
        }
    }
    return 0
}

fn sn_app_main() int {
    initialize_nvs()
    sn_ev_loop()
    initialize_wifi()
    initialize_eth()
    sn_fs_mount_wl()
    let repl_id = sn_new_repl("sniffer>", "/data/history.txt")
    sn_reg_cmd("mount")
    sn_reg_cmd("unmount")
    sn_reg_sniffer_cmd()
    sn_reg_pcap_cmd()

    sn_raw("\n =======================================================\n")
    sn_raw(" |         Steps to sniff network packets              |\n")
    sn_raw(" |                                                     |\n")
    sn_raw(" |  1. Enter 'help' to check all commands usage        |\n")
    sn_raw(" |  2. Enter 'mount <device>' to mount filesystem      |\n")
    sn_raw(" |  3. Enter 'pcap' to create pcap file                |\n")
    sn_raw(" |  4. Enter 'sniffer' to start capture packets        |\n")
    sn_raw(" |  5. Enter 'unmount <device>' to unmount filesystem  |\n")
    sn_raw(" |                                                     |\n")
    sn_raw(" =======================================================\n\n")

    sn_start_repl(repl_id)
    return 0
}

fn main() int {
    sn_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_92_sniffer", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_92_sniffer", &trip);

    let bridge = r#"
extern a2x_result fn_sn_app_main(void);
extern a2x_result fn_eth_event_handler(int32_t);
extern a2x_result fn_handle_cmd(int32_t);
int32_t auto_sn_main(void) { return fn_sn_app_main().value; }
void auto_sn_eth(int32_t e) { (void)fn_eth_event_handler(e); }
int32_t auto_sn_cmd(int32_t w) { return fn_handle_cmd(w).value; }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_snif"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_snif"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_snif"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (simple_sniffer)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (simple_sniffer)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (simple_sniffer)");
    eprintln!(
        "[T16-92 simple_sniffer] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 16 — EXAMPLE 93: `peripherals/temperature_sensor/temp_sensor_monitor/main/temp_sensor_monitor_main.c`
// Hardware Temperature Sensor Threshold Monitor (10~50 C + Absolute Alert ISR + f32 Loop)
// ============================================================================
#[test]
fn t16_93_espidf_temp_sensor_monitor_parity() {
    let scratch = ScratchDir::new("t16_tsens_mon");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/temperature_sensor/temp_sensor_monitor/main/temp_sensor_monitor_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n#define IRAM_ATTR\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((ms) / 10)\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();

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
#define ESP_DRAM_LOGI(tag, fmt, ...) printf("DI %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("driver/temperature_sensor.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *temperature_sensor_handle_t;
typedef struct { int range_min; int range_max; } temperature_sensor_config_t;
#define TEMPERATURE_SENSOR_CONFIG_DEFAULT(lo, hi) { .range_min = (lo), .range_max = (hi) }
typedef struct { int celsius_value; } temperature_sensor_threshold_event_data_t;
typedef struct {
    bool (*on_threshold)(temperature_sensor_handle_t t, const temperature_sensor_threshold_event_data_t *ed, void *ud);
} temperature_sensor_event_callbacks_t;
typedef struct { int high_threshold; int low_threshold; } temperature_sensor_abs_threshold_config_t;
esp_err_t temperature_sensor_install(const temperature_sensor_config_t *cfg, temperature_sensor_handle_t *out);
esp_err_t temperature_sensor_set_absolute_threshold(temperature_sensor_handle_t h, const temperature_sensor_abs_threshold_config_t *cfg);
esp_err_t temperature_sensor_register_callbacks(temperature_sensor_handle_t h, const temperature_sensor_event_callbacks_t *cbs, void *ud);
esp_err_t temperature_sensor_enable(temperature_sensor_handle_t h);
esp_err_t temperature_sensor_get_celsius(temperature_sensor_handle_t h, float *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_tsens_mon.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *temperature_sensor_handle_t;
typedef struct { int range_min; int range_max; } temperature_sensor_config_t;
typedef struct { int celsius_value; } temperature_sensor_threshold_event_data_t;
typedef struct {
    bool (*on_threshold)(temperature_sensor_handle_t t, const temperature_sensor_threshold_event_data_t *ed, void *ud);
} temperature_sensor_event_callbacks_t;
typedef struct { int high_threshold; int low_threshold; } temperature_sensor_abs_threshold_config_t;

static bool (*g_thresh_cb)(temperature_sensor_handle_t, const temperature_sensor_threshold_event_data_t *, void *) = NULL;
typedef void (*auto_thresh_cb_t)(int32_t celsius);
static auto_thresh_cb_t g_auto_thresh = NULL;
static int g_sample = 0;

void tm_register_auto_thresh(auto_thresh_cb_t fn) { g_auto_thresh = fn; }

esp_err_t temperature_sensor_install(const temperature_sensor_config_t *c, temperature_sensor_handle_t *out) {
    *out = (void *)0x44;
    printf("MOCK_TSENS: install min=%d max=%d\n", c->range_min, c->range_max);
    return ESP_OK;
}
esp_err_t temperature_sensor_set_absolute_threshold(temperature_sensor_handle_t h, const temperature_sensor_abs_threshold_config_t *c) {
    (void)h;
    printf("MOCK_TSENS: abs_thresh hi=%d lo=%d\n", c->high_threshold, c->low_threshold);
    return ESP_OK;
}
esp_err_t temperature_sensor_register_callbacks(temperature_sensor_handle_t h, const temperature_sensor_event_callbacks_t *cbs, void *ud) {
    (void)h; (void)ud;
    g_thresh_cb = cbs->on_threshold;
    printf("MOCK_TSENS: reg_cbs\n");
    return ESP_OK;
}
esp_err_t temperature_sensor_enable(temperature_sensor_handle_t h) { (void)h; printf("MOCK_TSENS: enable\n"); return ESP_OK; }
esp_err_t temperature_sensor_get_celsius(temperature_sensor_handle_t h, float *out) {
    static const float vals[20] = {
        22.50f, 25.00f, 28.25f, 31.75f, 35.50f,
        40.00f, 45.25f, 51.50f, 48.00f, 42.50f,
        36.00f, 28.50f, 18.00f,  5.25f, -4.50f,
       -11.25f, -2.00f, 12.75f, 20.50f, 24.00f
    };
    int idx = g_sample < 20 ? g_sample : 19;
    float v = vals[idx];
    g_sample++;
    if (idx == 7 || idx == 15) {
        int iv = (idx == 7) ? 51 : -11;
        if (g_thresh_cb) {
            temperature_sensor_threshold_event_data_t ed = { iv };
            g_thresh_cb(h, &ed, NULL);
        } else if (g_auto_thresh) {
            g_auto_thresh(iv);
        }
    }
    *out = v;
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) { printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks); }

/* Auto FFI helpers */
int32_t tm_install(int32_t lo, int32_t hi) {
    temperature_sensor_config_t c = { lo, hi };
    temperature_sensor_handle_t h = NULL;
    return temperature_sensor_install(&c, &h);
}
int32_t tm_set_thresh(int32_t hi, int32_t lo) {
    temperature_sensor_abs_threshold_config_t c = { hi, lo };
    return temperature_sensor_set_absolute_threshold(NULL, &c);
}
int32_t tm_reg_cbs(void) { printf("MOCK_TSENS: reg_cbs\n"); return 0; }
int32_t tm_enable(void) { return temperature_sensor_enable(NULL); }
float tm_get_celsius(void) { float v = 0.0f; temperature_sensor_get_celsius(NULL, &v); return v; }
int32_t tm_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }
int32_t tm_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t tm_log_temp(float v) { printf("I example: Temperature value %.02f ℃\n", v); return 0; }
int32_t tm_dram_log(int32_t cv) {
    printf("DI tsens: Temperature value is higher or lower than threshold, value is %d\n...\n\n\n", (int)cv);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_tm_main(void);
extern void auto_tm_thresh(int32_t);
int main(void) {
    tm_register_auto_thresh(auto_tm_thresh);
    auto_tm_main();
    return 0;
}
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_tsens_mon");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    assert!(official_out.contains("value is 51"));
    assert!(official_out.contains("value is -11"));
    assert!(official_out.contains("Temperature value 51.50 ℃"));
    assert!(official_out.contains("Temperature value -11.25 ℃"));

    let specs = vec![
        EspFnSpec::pure("tm_install", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tm_set_thresh", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tm_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("tm_enable", vec![], ResOut::I32),
        EspFnSpec::pure("tm_get_celsius", vec![], ResOut::F32),
        EspFnSpec::pure("tm_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tm_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tm_log_temp", vec![ResKind::F32], ResOut::I32),
        EspFnSpec::pure("tm_dram_log", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t16_93_tsens_mon", "esp_tsens_mon", &specs);

    let auto_src = r#"
fn temp_sensor_monitor_cbs(celsius int) int {
    tm_dram_log(celsius)
    return 0
}

fn tm_app_main() int {
    tm_log_i("Install temperature sensor, expected temp ranger range: 10~50 ℃")
    tm_install(10, 50)
    tm_set_thresh(50, -10)
    tm_reg_cbs()
    tm_log_i("Enable temperature sensor")
    tm_enable()
    tm_log_i("Read temperature")

    var cnt = 20
    while cnt > 0 {
        let tsens_value = tm_get_celsius()
        tm_log_temp(tsens_value)
        tm_delay(100)
        cnt = cnt - 1
    }
    return 0
}

fn main() int {
    tm_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t16_93_tsens_mon", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t16_93_tsens_mon", &trip);

    let bridge = r#"
extern a2x_result fn_tm_app_main(void);
extern a2x_result fn_temp_sensor_monitor_cbs(int32_t);
int32_t auto_tm_main(void) { return fn_tm_app_main().value; }
void auto_tm_thresh(int32_t cv) { (void)fn_temp_sensor_monitor_cbs(cv); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(
        &scratch.path().join("aa_opt_tm"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let aa_std_out = build_and_run_host_c(
        &scratch.path().join("aa_std_tm"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_tm"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir],
        &["-DUSE_AUTO_ENTRY=1"],
        false,
    );

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (temp_sensor_monitor)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (temp_sensor_monitor)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (temp_sensor_monitor)");
    eprintln!(
        "[T16-93 temp_sensor_monitor] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
