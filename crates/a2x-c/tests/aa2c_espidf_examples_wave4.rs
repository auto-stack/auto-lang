//! PLAN-1551: Official ESP-IDF v5.5.2 Examples Wave 4 (Tier 7 — BLE NimBLE, SNTP/Sleep,
//! TCP Sockets, SPIFFS VFS, PCNT Rotary Encoder, HTTPS OTA & USB-Serial-JTAG Console REPL).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 24 to 31 examples:
//!   24. `bluetooth/nimble/blehr/main/main.c` (NimBLE BLE Heart Rate GAP/GATT sensor)
//!   25. `protocols/sntp/main/sntp_example_main.c` (LwIP SNTP + RTC boot count + TZ + smooth sync + deep sleep)
//!   26. `protocols/sockets/tcp_client/main/tcp_client_v4.c` (IPv4 POSIX TCP socket client + reconnect recovery)
//!   27. `storage/spiffs/main/spiffs_example_main.c` (SPIFFS VFS mount + partition self-check/format + POSIX I/O)
//!   28. `peripherals/pcnt/rotary_encoder/main/rotary_encoder_example_main.c` (Quadrature PCNT + watch-point ISR queue)
//!   29. `system/ota/simple_ota_example/main/simple_ota_example.c` (HTTPS OTA + SHA-256 partition digests + HTTP FSM)
//!   30. `system/console/basic/main/console_example_main.c` (ESP32-P4 USB-Serial-JTAG Console REPL + FATFS history)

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
            "/home/zpm/autostack/plan-artifacts/plan-1551/run/{tag}_{}_{id}",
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
    cmd.args(["-std=c11", "-O2", "-Wall"]);
    if strict {
        cmd.arg("-Werror");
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
    cmd.arg("-lm").arg("-o").arg(exe);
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
// TIER 7 — EXAMPLE 24: `bluetooth/nimble/blehr/main/main.c`
// NimBLE BLE Heart Rate Sensor (Tab5 ESP32-C6 match): NVS recovery, GAP/GATT
// advertising, connect/fail/MTU/subscribe/disconnect/adv_complete & 90..159 wrap
// ============================================================================
#[test]
fn t7_24_espidf_nimble_blehr_parity() {
    let scratch = ScratchDir::new("t7_nimble_blehr");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("bluetooth/nimble/blehr/main/main.c");
    let official_inc = Path::new(ESPIDF_EXAMPLES).join("bluetooth/nimble/blehr/main");
    assert!(official_c.is_file(), "official blehr main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    for sub in ["freertos", "nimble", "host/util", "console", "services/gap", "modlog"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NVS_NO_FREE_PAGES 0x1100
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1101
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(71); } while (0)
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOSConfig.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <assert.h>
#define pdTRUE 1
#define pdPASS 1
#define portTICK_PERIOD_MS 10
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
typedef int32_t TimerHandle_t;
typedef int32_t BaseType_t;
typedef void (*TimerCallbackFunction_t)(TimerHandle_t);
TimerHandle_t xTimerCreate(const char *name, uint32_t period, int reload, void *id, TimerCallbackFunction_t cb);
BaseType_t xTimerStop(TimerHandle_t h, uint32_t ticks);
BaseType_t xTimerReset(TimerHandle_t h, uint32_t ticks);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("nimble/ble.h"),
        r#"#pragma once
#include <stdint.h>
#define MYNEWT_VAL(x) MYNEWT_VAL_##x
#define MYNEWT_VAL_BLE_GATTS 1
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("modlog/modlog.h"),
        r#"#pragma once
#include <stdio.h>
#define INFO 0
#define ERROR 1
#define MODLOG_DFLT(lvl, f, ...) printf((lvl == ERROR ? "E " f : "I " f), ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("nimble/nimble_port.h"),
        r#"#pragma once
#include "nvs_flash.h"
esp_err_t nimble_port_init(void);
void nimble_port_run(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("nimble/nimble_port_freertos.h"),
        r#"#pragma once
void nimble_port_freertos_init(void (*host_task)(void *));
void nimble_port_freertos_deinit(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("host/ble_hs.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#define BLE_HS_ADV_F_DISC_GEN 0x02
#define BLE_HS_ADV_F_BREDR_UNSUP 0x04
#define BLE_HS_ADV_TX_PWR_LVL_AUTO (-128)
#define BLE_GAP_CONN_MODE_UND 2
#define BLE_GAP_DISC_MODE_GEN 2
#define BLE_HS_FOREVER 0x7fffffff
#define BLE_GAP_EVENT_CONNECT 0
#define BLE_GAP_EVENT_DISCONNECT 1
#define BLE_GAP_EVENT_ADV_COMPLETE 9
#define BLE_GAP_EVENT_SUBSCRIBE 12
#define BLE_GAP_EVENT_MTU 13
struct os_mbuf { uint8_t b0; uint8_t b1; uint16_t len; };
struct ble_hs_adv_fields {
    uint8_t flags;
    int tx_pwr_lvl_is_present;
    int8_t tx_pwr_lvl;
    uint8_t *name;
    uint8_t name_len;
    int name_is_complete;
};
struct ble_gap_adv_params {
    uint8_t conn_mode;
    uint8_t disc_mode;
};
struct ble_gap_event {
    uint8_t type;
    union {
        struct { int status; uint16_t conn_handle; } connect;
        struct { int reason; } disconnect;
        struct { uint16_t attr_handle; uint8_t cur_notify; } subscribe;
        struct { uint16_t conn_handle; uint16_t value; } mtu;
    };
};
typedef int ble_gap_event_fn(struct ble_gap_event *event, void *arg);
struct ble_hs_cfg {
    void (*sync_cb)(void);
    void (*reset_cb)(int reason);
};
extern struct ble_hs_cfg ble_hs_cfg;
int ble_gap_adv_set_fields(const struct ble_hs_adv_fields *fields);
int ble_gap_adv_start(uint8_t own_addr_type, const void *direct_addr, int32_t duration_ms,
                      const struct ble_gap_adv_params *adv_params, ble_gap_event_fn *cb, void *cb_arg);
struct os_mbuf *ble_hs_mbuf_from_flat(const void *buf, uint16_t len);
int ble_gatts_notify_custom(uint16_t conn_handle, uint16_t attr_handle, struct os_mbuf *om);
int ble_hs_id_infer_auto(int privacy, uint8_t *out_addr_type);
int ble_hs_id_copy_addr(uint8_t id_addr_type, uint8_t *out_id_addr, int *out_is_nrpa);
"#,
    ).unwrap();
    fs::write(mock_inc.join("host/util/util.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("console/console.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("services/gap/ble_svc_gap.h"),
        "#pragma once\nint ble_svc_gap_device_name_set(const char *name);\n",
    ).unwrap();

    // Auto port implementing the complete NimBLE BLE Heart Rate Sensor state machine!
    let auto_src = r#"
fn blehr_advertise(addr_type int) int {
    let rc_fields = ble_adv_set_fields_default(6, 1, -128, "blehr_sensor_1.0", 16, 1)
    if rc_fields != 0 {
        ble_log_adv_fields_err(rc_fields)
        return rc_fields
    }
    let rc_start = ble_adv_start_und_gen(addr_type, 2, 2)
    if rc_start != 0 {
        ble_log_adv_start_err(rc_start)
        return rc_start
    }
    return 0
}

fn blehr_tx_stop(timer int) int {
    ble_timer_stop(timer, 100)
    return 0
}

fn blehr_tx_reset(timer int) int {
    let ok = ble_timer_reset(timer, 100)
    var rc = 1
    if ok == 1 {
        rc = 0
    }
    ble_assert_zero(rc)
    return 0
}

fn blehr_run_host_loop(timer int) int {
    var notify_state = 0
    var conn_handle = 0
    var heartrate = 90
    var addr_type = 0
    let hrs_handle = ble_hrs_hrm_handle()

    ble_log_host_started()

    var running = 1
    while running != 0 {
        let ev = ble_next_event_kind()
        if ev == 0 {
            running = 0
        } else if ev == 1 {
            // on_sync
            let rc_id = ble_id_infer_auto(0)
            ble_assert_zero(rc_id)
            addr_type = ble_last_addr_type()
            ble_id_copy_and_print_addr(addr_type)
            blehr_advertise(addr_type)
        } else if ev == 2 {
            // BLE_GAP_EVENT_CONNECT
            let status = ble_ev_arg0()
            let ch = ble_ev_arg1()
            ble_log_connect(status)
            if status != 0 {
                blehr_advertise(addr_type)
            }
            conn_handle = ch
        } else if ev == 3 {
            // BLE_GAP_EVENT_DISCONNECT
            let reason = ble_ev_arg0()
            ble_log_disconnect(reason)
            blehr_advertise(addr_type)
        } else if ev == 4 {
            // BLE_GAP_EVENT_ADV_COMPLETE
            ble_log_adv_complete()
            blehr_advertise(addr_type)
        } else if ev == 5 {
            // BLE_GAP_EVENT_SUBSCRIBE
            let attr_h = ble_ev_arg0()
            let cur_notify = ble_ev_arg1()
            ble_log_subscribe(cur_notify, hrs_handle)
            if attr_h == hrs_handle {
                notify_state = cur_notify
                blehr_tx_reset(timer)
            } else {
                notify_state = cur_notify
                blehr_tx_stop(timer)
            }
            ble_log_subscribe_conn(conn_handle)
        } else if ev == 6 {
            // BLE_GAP_EVENT_MTU
            let ch = ble_ev_arg0()
            let mtu = ble_ev_arg1()
            ble_log_mtu(ch, mtu)
        } else if ev == 7 {
            // Timer tick: blehr_tx_hrate
            if notify_state == 0 {
                blehr_tx_stop(timer)
                heartrate = 90
            } else {
                let hr_val = heartrate
                heartrate = heartrate + 1
                if heartrate == 160 {
                    heartrate = 90
                }
                let rc_ntf = ble_notify_hrm(conn_handle, hrs_handle, 6, hr_val)
                ble_assert_zero(rc_ntf)
                blehr_tx_reset(timer)
            }
        } else if ev == 8 {
            // on_reset
            let reason = ble_ev_arg0()
            ble_log_reset(reason)
        }
    }
    ble_freertos_deinit()
    return 0
}

fn blehr_app_main() int {
    var ret = ble_nvs_init()
    if ret == 4352 || ret == 4353 {
        let _ = ble_nvs_erase()
        ret = ble_nvs_init()
    }
    ble_check_ok(ret)

    let nret = ble_nimble_init()
    if nret != 0 {
        ble_log_nimble_init_err(nret)
        return nret
    }

    let timer = ble_timer_create("blehr_tx_timer", 1000, 1)
    let rc_gatt = ble_gatt_svr_init()
    ble_assert_zero(rc_gatt)
    let rc_name = ble_gap_set_name("blehr_sensor_1.0")
    ble_assert_zero(rc_name)

    ble_freertos_init()
    blehr_run_host_loop(timer)
    return 0
}

fn main() int {
    blehr_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_24_nimble_blehr",
        "espidf_nimble_blehr",
        &[
            EspFnSpec::pure("ble_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("ble_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("ble_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_nimble_init", vec![], ResOut::I32),
            EspFnSpec::pure("ble_log_nimble_init_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_timer_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ble_timer_stop", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_timer_reset", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ble_assert_zero", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_gatt_svr_init", vec![], ResOut::I32),
            EspFnSpec::pure("ble_gap_set_name", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("ble_freertos_init", vec![], ResOut::Void),
            EspFnSpec::pure("ble_freertos_deinit", vec![], ResOut::Void),
            EspFnSpec::pure("ble_log_host_started", vec![], ResOut::Void),
            EspFnSpec::pure("ble_hrs_hrm_handle", vec![], ResOut::I32),
            EspFnSpec::pure("ble_next_event_kind", vec![], ResOut::I32),
            EspFnSpec::pure("ble_ev_arg0", vec![], ResOut::I32),
            EspFnSpec::pure("ble_ev_arg1", vec![], ResOut::I32),
            EspFnSpec::pure("ble_id_infer_auto", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ble_last_addr_type", vec![], ResOut::I32),
            EspFnSpec::pure("ble_id_copy_and_print_addr", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure(
                "ble_adv_set_fields_default",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("ble_log_adv_fields_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_adv_start_und_gen", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ble_log_adv_start_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_log_connect", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_log_disconnect", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_log_adv_complete", vec![], ResOut::Void),
            EspFnSpec::pure("ble_log_subscribe", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_log_subscribe_conn", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_log_mtu", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ble_notify_hrm", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ble_log_reset", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_24_blehr", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_24_blehr", &trip);

    let mock_c = scratch.path().join("mock_blehr.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include "nvs_flash.h"
#include "freertos/FreeRTOSConfig.h"
#include "host/ble_hs.h"

uint16_t hrs_hrm_handle = 42;
struct ble_hs_cfg ble_hs_cfg = {0};

static int g_scenario = 0;
static int g_nvs_calls = 0;
static int g_ev_idx = 0;
static int g_cur_arg0 = 0;
static int g_cur_arg1 = 0;
static uint8_t g_last_addr_type = 0;
static struct os_mbuf g_mbuf = {0};
static TimerCallbackFunction_t g_timer_cb = NULL;
static ble_gap_event_fn *g_gap_cb = NULL;

typedef struct { int kind; int a0; int a1; } ScriptEv;
// 1=sync, 2=connect(st,ch), 3=disconnect(reason), 4=adv_complete,
// 5=subscribe(attr_h,notify), 6=mtu(ch,val), 7=timer_tick, 8=reset(reason)
static ScriptEv g_script[128];
static int g_script_len = 0;

static void build_script(void) {
    int n = 0;
    g_script[n++] = (ScriptEv){1, 0, 0};      // sync
    g_script[n++] = (ScriptEv){2, 13, 0};     // connect failed -> re-adv
    g_script[n++] = (ScriptEv){2, 0, 7};      // connect ok, conn=7
    g_script[n++] = (ScriptEv){6, 7, 247};    // mtu=247
    g_script[n++] = (ScriptEv){5, 42, 1};     // subscribe HRM on
    for (int i = 0; i < 72; ++i) {
        g_script[n++] = (ScriptEv){7, 0, 0};  // 90..159 -> wrap 90, 91
    }
    g_script[n++] = (ScriptEv){5, 99, 0};     // subscribe other handle -> stop
    g_script[n++] = (ScriptEv){7, 0, 0};      // tick while !notify -> stop & reset to 90
    g_script[n++] = (ScriptEv){5, 42, 1};     // re-subscribe HRM on
    g_script[n++] = (ScriptEv){7, 0, 0};      // 90
    g_script[n++] = (ScriptEv){7, 0, 0};      // 91
    g_script[n++] = (ScriptEv){3, 531, 0};    // disconnect -> re-adv
    g_script[n++] = (ScriptEv){4, 0, 0};      // adv complete -> re-adv
    g_script[n++] = (ScriptEv){8, 19, 0};     // host reset
    g_script_len = n;
}

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_scenario == 1 && g_nvs_calls == 1) {
        printf("nvs_init()->NEW_VER\n");
        return ESP_ERR_NVS_NEW_VERSION_FOUND;
    }
    printf("nvs_init()->OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) {
    printf("nvs_erase()->OK\n");
    return ESP_OK;
}
esp_err_t nimble_port_init(void) {
    if (g_scenario == 1) {
        printf("nimble_init()->FAIL\n");
        return ESP_FAIL;
    }
    printf("nimble_init()->OK\n");
    return ESP_OK;
}
TimerHandle_t xTimerCreate(const char *name, uint32_t period, int reload, void *id, TimerCallbackFunction_t cb) {
    (void)id;
    g_timer_cb = cb;
    printf("timer_create(%s,period=%u,reload=%d)\n", name, (unsigned)period, reload);
    return 1;
}
BaseType_t xTimerStop(TimerHandle_t h, uint32_t ticks) {
    printf("timer_stop(%d,ticks=%u)\n", h, (unsigned)ticks);
    return pdPASS;
}
BaseType_t xTimerReset(TimerHandle_t h, uint32_t ticks) {
    printf("timer_reset(%d,ticks=%u)\n", h, (unsigned)ticks);
    return pdPASS;
}
int gatt_svr_init(void) {
    printf("gatt_svr_init()\n");
    return 0;
}
int ble_svc_gap_device_name_set(const char *name) {
    printf("gap_name(%s)\n", name);
    return 0;
}
int ble_hs_id_infer_auto(int privacy, uint8_t *out_addr_type) {
    (void)privacy;
    *out_addr_type = 0;
    g_last_addr_type = 0;
    return 0;
}
int ble_hs_id_copy_addr(uint8_t id_addr_type, uint8_t *out_id_addr, int *out_is_nrpa) {
    (void)id_addr_type;
    (void)out_is_nrpa;
    static const uint8_t kAddr[6] = {0x11, 0x22, 0x33, 0x44, 0x55, 0xaa};
    memcpy(out_id_addr, kAddr, 6);
    return 0;
}
int ble_gap_adv_set_fields(const struct ble_hs_adv_fields *f) {
    printf("adv_fields(flags=0x%02x,tx_pres=%d,tx=%d,name=%.*s,len=%u,comp=%d)\n",
           f->flags, f->tx_pwr_lvl_is_present, (int)f->tx_pwr_lvl,
           (int)f->name_len, (const char *)f->name, (unsigned)f->name_len, f->name_is_complete);
    return 0;
}
int ble_gap_adv_start(uint8_t own_addr_type, const void *direct_addr, int32_t duration_ms,
                      const struct ble_gap_adv_params *p, ble_gap_event_fn *cb, void *cb_arg) {
    (void)direct_addr; (void)duration_ms; (void)cb_arg;
    g_gap_cb = cb;
    printf("adv_start(addr_type=%u,conn=%u,disc=%u)\n", own_addr_type, p->conn_mode, p->disc_mode);
    return 0;
}
struct os_mbuf *ble_hs_mbuf_from_flat(const void *buf, uint16_t len) {
    const uint8_t *p = (const uint8_t *)buf;
    g_mbuf.b0 = len > 0 ? p[0] : 0;
    g_mbuf.b1 = len > 1 ? p[1] : 0;
    g_mbuf.len = len;
    return &g_mbuf;
}
int ble_gatts_notify_custom(uint16_t conn_handle, uint16_t attr_handle, struct os_mbuf *om) {
    printf("notify(conn=%u,h=%u,len=%u,b0=0x%02x,hr=%u)\n",
           conn_handle, attr_handle, om->len, om->b0, om->b1);
    return 0;
}
void nimble_port_freertos_init(void (*host_task)(void *)) {
    printf("nimble_freertos_init()\n");
    if (host_task) host_task(NULL);
}
void nimble_port_freertos_deinit(void) {
    printf("nimble_freertos_deinit()\n");
}
void nimble_port_run(void) {
    for (int i = 0; i < g_script_len; ++i) {
        ScriptEv e = g_script[i];
        struct ble_gap_event ge;
        memset(&ge, 0, sizeof(ge));
        if (e.kind == 1 && ble_hs_cfg.sync_cb) {
            ble_hs_cfg.sync_cb();
        } else if (e.kind == 2 && g_gap_cb) {
            ge.type = BLE_GAP_EVENT_CONNECT;
            ge.connect.status = e.a0;
            ge.connect.conn_handle = (uint16_t)e.a1;
            g_gap_cb(&ge, NULL);
        } else if (e.kind == 3 && g_gap_cb) {
            ge.type = BLE_GAP_EVENT_DISCONNECT;
            ge.disconnect.reason = e.a0;
            g_gap_cb(&ge, NULL);
        } else if (e.kind == 4 && g_gap_cb) {
            ge.type = BLE_GAP_EVENT_ADV_COMPLETE;
            g_gap_cb(&ge, NULL);
        } else if (e.kind == 5 && g_gap_cb) {
            ge.type = BLE_GAP_EVENT_SUBSCRIBE;
            ge.subscribe.attr_handle = (uint16_t)e.a0;
            ge.subscribe.cur_notify = (uint8_t)e.a1;
            g_gap_cb(&ge, NULL);
        } else if (e.kind == 6 && g_gap_cb) {
            ge.type = BLE_GAP_EVENT_MTU;
            ge.mtu.conn_handle = (uint16_t)e.a0;
            ge.mtu.value = (uint16_t)e.a1;
            g_gap_cb(&ge, NULL);
        } else if (e.kind == 7 && g_timer_cb) {
            g_timer_cb(1);
        } else if (e.kind == 8 && ble_hs_cfg.reset_cb) {
            ble_hs_cfg.reset_cb(e.a0);
        }
    }
}

// Auto FFI hooks sharing exact trace output
int32_t ble_nvs_init(void) { return nvs_flash_init(); }
int32_t ble_nvs_erase(void) { return nvs_flash_erase(); }
void ble_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t ble_nimble_init(void) { return nimble_port_init(); }
void ble_log_nimble_init_err(int32_t r) { printf("E Failed to init nimble %d \n", r); }
int32_t ble_timer_create(const uint8_t *s, uint64_t n, int32_t period, int32_t reload) {
    char buf[64];
    size_t c = n < 63 ? (size_t)n : 63;
    memcpy(buf, s, c);
    buf[c] = '\0';
    return xTimerCreate(buf, (uint32_t)period, reload, NULL, NULL);
}
void ble_timer_stop(int32_t h, int32_t ticks) { (void)xTimerStop(h, (uint32_t)ticks); }
int32_t ble_timer_reset(int32_t h, int32_t ticks) { return xTimerReset(h, (uint32_t)ticks); }
void ble_assert_zero(int32_t rc) { if (rc != 0) exit(72); }
int32_t ble_gatt_svr_init(void) { return gatt_svr_init(); }
int32_t ble_gap_set_name(const uint8_t *s, uint64_t n) {
    char buf[64];
    size_t c = n < 63 ? (size_t)n : 63;
    memcpy(buf, s, c);
    buf[c] = '\0';
    return ble_svc_gap_device_name_set(buf);
}
void ble_freertos_init(void) { printf("nimble_freertos_init()\n"); }
void ble_freertos_deinit(void) { nimble_port_freertos_deinit(); }
void ble_log_host_started(void) { printf("I NimBLE_BLE_HeartRate: BLE Host Task Started\n"); }
int32_t ble_hrs_hrm_handle(void) { return (int32_t)hrs_hrm_handle; }
int32_t ble_next_event_kind(void) {
    if (g_ev_idx >= g_script_len) return 0;
    ScriptEv e = g_script[g_ev_idx++];
    g_cur_arg0 = e.a0;
    g_cur_arg1 = e.a1;
    return e.kind;
}
int32_t ble_ev_arg0(void) { return g_cur_arg0; }
int32_t ble_ev_arg1(void) { return g_cur_arg1; }
int32_t ble_id_infer_auto(int32_t priv) {
    uint8_t t = 0;
    int rc = ble_hs_id_infer_auto(priv, &t);
    return rc;
}
int32_t ble_last_addr_type(void) { return (int32_t)g_last_addr_type; }
void ble_id_copy_and_print_addr(int32_t addr_type) {
    uint8_t a[6] = {0};
    ble_hs_id_copy_addr((uint8_t)addr_type, a, NULL);
    printf("I Device Address: I %02x:%02x:%02x:%02x:%02x:%02xI \n", a[5], a[4], a[3], a[2], a[1], a[0]);
}
int32_t ble_adv_set_fields_default(int32_t flags, int32_t tx_pres, int32_t tx,
                                   const uint8_t *s, uint64_t n, int32_t len, int32_t comp) {
    char buf[64];
    size_t c = n < 63 ? (size_t)n : 63;
    memcpy(buf, s, c);
    buf[c] = '\0';
    struct ble_hs_adv_fields f;
    memset(&f, 0, sizeof(f));
    f.flags = (uint8_t)flags;
    f.tx_pwr_lvl_is_present = tx_pres;
    f.tx_pwr_lvl = (int8_t)tx;
    f.name = (uint8_t *)buf;
    f.name_len = (uint8_t)len;
    f.name_is_complete = comp;
    return ble_gap_adv_set_fields(&f);
}
void ble_log_adv_fields_err(int32_t rc) { printf("E error setting advertisement data; rc=%d\n", rc); }
int32_t ble_adv_start_und_gen(int32_t addr_type, int32_t conn_mode, int32_t disc_mode) {
    struct ble_gap_adv_params p;
    memset(&p, 0, sizeof(p));
    p.conn_mode = (uint8_t)conn_mode;
    p.disc_mode = (uint8_t)disc_mode;
    return ble_gap_adv_start((uint8_t)addr_type, NULL, BLE_HS_FOREVER, &p, NULL, NULL);
}
void ble_log_adv_start_err(int32_t rc) { printf("E error enabling advertisement; rc=%d\n", rc); }
void ble_log_connect(int32_t st) { printf("I connection %s; status=%d\n", st == 0 ? "established" : "failed", st); }
void ble_log_disconnect(int32_t reason) { printf("I disconnect; reason=%d\n", reason); }
void ble_log_adv_complete(void) { printf("I adv complete\n"); }
void ble_log_subscribe(int32_t cur, int32_t h) { printf("I subscribe event; cur_notify=%d\n value handle; val_handle=%d\n", cur, h); }
void ble_log_subscribe_conn(int32_t ch) { printf("I BLE_GAP_SUBSCRIBE_EVENT: conn_handle from subscribe=%d\n", ch); }
void ble_log_mtu(int32_t ch, int32_t val) { printf("I mtu update event; conn_handle=%d mtu=%d\n", ch, val); }
int32_t ble_notify_hrm(int32_t ch, int32_t h, int32_t b0, int32_t b1) {
    uint8_t hrm[2];
    hrm[0] = (uint8_t)b0;
    hrm[1] = (uint8_t)b1;
    struct os_mbuf *om = ble_hs_mbuf_from_flat(hrm, 2);
    return ble_gatts_notify_custom((uint16_t)ch, (uint16_t)h, om);
}
void ble_log_reset(int32_t reason) { printf("E Resetting state; reason=%d\n", reason); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    build_script();
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc;
        g_nvs_calls = 0;
        g_ev_idx = 0;
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t blehr_app_main(void);
int main(void) {
    build_script();
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc;
        g_nvs_calls = 0;
        g_ev_idx = 0;
        printf("=== SCENARIO %d ===\n", sc);
        (void)blehr_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_blehr_app_main(void);
int32_t blehr_app_main(void) { return fn_blehr_app_main().value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc, &official_inc],
        &["-DOFFICIAL_DRIVER"],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official blehr");
    assert_eq!(aas_out, off_out, "AA2C-std != Official blehr");
    assert_eq!(ra_out, off_out, "RA2C != Official blehr");
    assert!(off_out.contains("hr=159)") && off_out.contains("hr=90)") && off_out.contains("Failed to init nimble -1"));

    println!(
        "[T7-24 nimble/blehr] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 7 — EXAMPLE 25: `protocols/sntp/main/sntp_example_main.c`
// LwIP SNTP + RTC Boot Count + POSIX Timezones + Smooth-Sync i64 Microsecond
// Error Injection / `adjtime` Convergence + Deep Sleep
// ============================================================================
#[test]
fn t7_25_espidf_sntp_deep_sleep_parity() {
    let scratch = ScratchDir::new("t7_sntp");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/sntp/main/sntp_example_main.c");
    assert!(official_c.is_file(), "official sntp_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include <stdint.h>\n#include <inttypes.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_TIMEOUT 0x107\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(73); } while (0)\n#define portTICK_PERIOD_MS 10\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n#define RTC_DATA_ATTR\n").unwrap();
    fs::write(mock_inc.join("esp_sleep.h"), "#pragma once\n#include <stdint.h>\nvoid esp_deep_sleep(uint64_t time_in_us);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\nesp_err_t example_connect(void);\nesp_err_t example_disconnect(void);\n").unwrap();
    fs::write(
        mock_inc.join("lwip/ip_addr.h"),
        r#"#pragma once
#include <stddef.h>
typedef struct { uint32_t addr; } ip_addr_t;
char *ipaddr_ntoa_r(const ip_addr_t *addr, char *buf, int buflen);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_netif_sntp.h"),
        r#"#pragma once
#include <stdbool.h>
#include <sys/time.h>
#include "esp_system.h"
#define SNTP_MAX_SERVERS 2
#define ESP_SNTP_SERVER_LIST(a, b) { a, b }
#define ESP_NETIF_SNTP_DEFAULT_CONFIG_MULTIPLE(cnt, ...) { .num_of_servers = (cnt), .servers = __VA_ARGS__, .smooth_sync = false, .sync_cb = NULL }
#define ESP_NETIF_SNTP_DEFAULT_CONFIG(srv) { .num_of_servers = 1, .servers = { srv, NULL }, .smooth_sync = false, .sync_cb = NULL }
typedef struct {
    int num_of_servers;
    const char *servers[2];
    bool smooth_sync;
    void (*sync_cb)(struct timeval *tv);
} esp_sntp_config_t;
esp_err_t esp_netif_sntp_init(const esp_sntp_config_t *cfg);
esp_err_t esp_netif_sntp_sync_wait(uint32_t tout);
void esp_netif_sntp_deinit(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_sntp.h"),
        r#"#pragma once
#include <time.h>
#include <sys/time.h>
#include "lwip/ip_addr.h"
#define SNTP_SYNC_MODE_SMOOTH 1
#define SNTP_SYNC_STATUS_COMPLETED 1
#define SNTP_SYNC_STATUS_IN_PROGRESS 2
int sntp_get_sync_mode(void);
int sntp_get_sync_status(void);
const char *esp_sntp_getservername(uint8_t idx);
const ip_addr_t *esp_sntp_getserver(uint8_t idx);
// Deterministic mock POSIX time hooks (intercepting system libc in unmodified official .c)
time_t sim_time(time_t *t);
struct tm *sim_localtime_r(const time_t *t, struct tm *out);
int sim_gettimeofday(struct timeval *tv, void *tz);
int sim_settimeofday(const struct timeval *tv, const void *tz);
int sim_setenv(const char *k, const char *v, int ov);
void sim_tzset(void);
size_t sim_strftime(char *buf, size_t max, const char *fmt, const struct tm *tm);
int sim_adjtime(const struct timeval *delta, struct timeval *olddelta);
#define time sim_time
#define localtime_r sim_localtime_r
#define gettimeofday sim_gettimeofday
#define settimeofday sim_settimeofday
#define setenv sim_setenv
#define tzset sim_tzset
#define strftime sim_strftime
#define adjtime sim_adjtime
"#,
    ).unwrap();

    // Auto port: exact boot_count, obtain_time, print_servers, retry loop, smooth-sync i64 us math, TZ format & deep sleep!
    let auto_src = r#"
fn sntp_print_servers() int {
    sntp_log_server_header()
    var i = 0
    while i < 2 {
        sntp_log_server_idx(i)
        i = i + 1
    }
    return 0
}

fn sntp_obtain_time() int {
    sntp_check_ok(sntp_nvs_init())
    sntp_check_ok(sntp_netif_init())
    sntp_check_ok(sntp_event_loop_init())
    sntp_check_ok(sntp_example_connect())

    sntp_log_init_and_start()
    sntp_init_two_servers("time.nist.gov", "pool.ntp.org", 1)
    sntp_print_servers()

    var retry = 0
    let retry_count = 15
    var waiting = 1
    while waiting != 0 {
        let rc = sntp_sync_wait(200)
        if rc == 263 {
            retry = retry + 1
            if retry < retry_count {
                sntp_log_waiting(retry, retry_count)
            } else {
                waiting = 0
            }
        } else {
            waiting = 0
        }
    }
    let _ = sntp_time_now()
    sntp_check_ok(sntp_example_disconnect())
    sntp_deinit()
    return 0
}

fn sntp_app_main(boot_count int) int {
    let bc = boot_count + 1
    sntp_log_boot_count(bc)

    let now0 = sntp_time_now()
    let yr = sntp_tm_year(now0)
    if yr < 116 {
        sntp_log_time_not_set()
        sntp_obtain_time()
        let _ = sntp_time_now()
    } else {
        sntp_log_add_error()
        let cur_sec = sntp_gettime_sec()
        let cur_usec = sntp_gettime_usec()
        let cpu_time = cur_sec * 1000000i64 + cur_usec
        let error_time = cpu_time + 500000i64
        let err_sec = error_time / 1000000i64
        let err_usec = error_time % 1000000i64
        sntp_settime(err_sec, err_usec)

        sntp_log_smooth_adjust()
        sntp_obtain_time()
        let _ = sntp_time_now()
    }

    sntp_format_tz("EST5EDT,M3.2.0/2,M11.1.0", "New York")
    sntp_format_tz("CST-8", "Shanghai")

    if sntp_get_sync_mode_val() == 1 {
        while sntp_get_sync_status_val() == 2 {
            sntp_adjtime_poll_and_log()
            sntp_delay(200)
        }
    }

    let deep_sleep_sec = 10
    sntp_log_deep_sleep(deep_sleep_sec)
    let sleep_us = 1000000i64 * (deep_sleep_sec as i64)
    sntp_deep_sleep(sleep_us)
    return bc
}

fn main() int {
    let b1 = sntp_app_main(0)
    let _ = sntp_app_main(b1)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_25_sntp",
        "espidf_sntp",
        &[
            EspFnSpec::pure("sntp_log_boot_count", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_time_now", vec![], ResOut::I64),
            EspFnSpec::pure("sntp_tm_year", vec![ResKind::I64], ResOut::I32),
            EspFnSpec::pure("sntp_log_time_not_set", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_log_add_error", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_gettime_sec", vec![], ResOut::I64),
            EspFnSpec::pure("sntp_gettime_usec", vec![], ResOut::I64),
            EspFnSpec::pure("sntp_settime", vec![ResKind::I64, ResKind::I64], ResOut::Void),
            EspFnSpec::pure("sntp_log_smooth_adjust", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_example_disconnect", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_log_init_and_start", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_init_two_servers", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_log_server_header", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_log_server_idx", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_sync_wait", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sntp_log_waiting", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_deinit", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_format_tz", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sntp_get_sync_mode_val", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_get_sync_status_val", vec![], ResOut::I32),
            EspFnSpec::pure("sntp_adjtime_poll_and_log", vec![], ResOut::Void),
            EspFnSpec::pure("sntp_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_log_deep_sleep", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sntp_deep_sleep", vec![ResKind::I64], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_25_sntp", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_25_sntp", &trip);

    let mock_c = scratch.path().join("mock_sntp.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include <time.h>
#include <sys/time.h>
#include "esp_system.h"
#include "esp_netif_sntp.h"
#include "lwip/ip_addr.h"

static int64_t g_now_sec = 0;
static int64_t g_now_usec = 0;
static int g_boot_round = 0;
static int g_wait_calls = 0;
static int g_sync_status = 1; // 1=COMPLETED, 2=IN_PROGRESS
static int g_adj_step = 0;
static char g_tz[64] = "UTC0";
static void (*g_sync_cb)(struct timeval *) = NULL;
static ip_addr_t g_srv1_ip = { 0xc000027bU };

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("connect()\n"); return ESP_OK; }
esp_err_t example_disconnect(void) { printf("disconnect()\n"); return ESP_OK; }
void vTaskDelay(uint32_t ticks) { printf("delay(%u)\n", (unsigned)ticks); }
void esp_deep_sleep(uint64_t us) {
    printf("deep_sleep(%llu)\n", (unsigned long long)us);
    g_now_sec += (int64_t)(us / 1000000ULL);
}

esp_err_t esp_netif_sntp_init(const esp_sntp_config_t *cfg) {
    g_sync_cb = cfg->sync_cb;
    g_wait_calls = 0;
    printf("sntp_init(n=%d,s0=%s,s1=%s,smooth=%d)\n",
           cfg->num_of_servers, cfg->servers[0], cfg->servers[1], cfg->smooth_sync ? 1 : 0);
    return ESP_OK;
}
void esp_netif_sntp_deinit(void) { printf("sntp_deinit()\n"); }
const char *esp_sntp_getservername(uint8_t idx) { return idx == 0 ? "time.nist.gov" : NULL; }
const ip_addr_t *esp_sntp_getserver(uint8_t idx) { (void)idx; return &g_srv1_ip; }
char *ipaddr_ntoa_r(const ip_addr_t *addr, char *buf, int buflen) {
    snprintf(buf, (size_t)buflen, "%u.%u.%u.%u",
             (addr->addr >> 24) & 0xff, (addr->addr >> 16) & 0xff,
             (addr->addr >> 8) & 0xff, addr->addr & 0xff);
    return buf;
}
esp_err_t esp_netif_sntp_sync_wait(uint32_t tout) {
    (void)tout;
    g_wait_calls++;
    if (g_boot_round == 0 && g_wait_calls <= 3) return ESP_ERR_TIMEOUT;
    if (g_boot_round == 1 && g_wait_calls <= 1) return ESP_ERR_TIMEOUT;
    if (g_boot_round == 0) {
        g_now_sec = 1735689600LL;
        g_now_usec = 250000LL;
        g_sync_status = 1;
    } else {
        g_sync_status = 2;
        g_adj_step = 0;
    }
    struct timeval tv = { .tv_sec = (time_t)g_now_sec, .tv_usec = (suseconds_t)g_now_usec };
    if (g_sync_cb) {
        g_sync_cb(&tv);
    } else {
        printf("I example: Notification of a time synchronization event\n");
    }
    return ESP_OK;
}
int sntp_get_sync_mode(void) { return 1; }
int sntp_get_sync_status(void) { return g_sync_status; }

time_t sim_time(time_t *t) {
    if (t) *t = (time_t)g_now_sec;
    return (time_t)g_now_sec;
}
struct tm *sim_localtime_r(const time_t *t, struct tm *out) {
    memset(out, 0, sizeof(*out));
    int64_t sec = (int64_t)(*t);
    out->tm_year = (sec < 1000000000LL) ? 70 : 125;
    out->tm_sec = (int)(sec % 60);
    return out;
}
int sim_gettimeofday(struct timeval *tv, void *tz) {
    (void)tz;
    tv->tv_sec = (time_t)g_now_sec;
    tv->tv_usec = (suseconds_t)g_now_usec;
    return 0;
}
int sim_settimeofday(const struct timeval *tv, const void *tz) {
    (void)tz;
    g_now_sec = (int64_t)tv->tv_sec;
    g_now_usec = (int64_t)tv->tv_usec;
    printf("settimeofday(%lld.%06lld)\n", (long long)g_now_sec, (long long)g_now_usec);
    return 0;
}
int sim_setenv(const char *k, const char *v, int ov) {
    (void)k; (void)ov;
    snprintf(g_tz, sizeof(g_tz), "%s", v);
    return 0;
}
void sim_tzset(void) {}
size_t sim_strftime(char *buf, size_t max, const char *fmt, const struct tm *tm) {
    (void)fmt; (void)tm;
    int offset = (g_tz[0] == 'C') ? 8 : -5;
    return (size_t)snprintf(buf, max, "TZ(%.32s)@%lld%+d", g_tz, (long long)g_now_sec, offset);
}
int sim_adjtime(const struct timeval *delta, struct timeval *olddelta) {
    (void)delta;
    static const long kUsec[3] = { 350250L, 120500L, 0L };
    int idx = g_adj_step < 3 ? g_adj_step : 2;
    olddelta->tv_sec = 0;
    olddelta->tv_usec = kUsec[idx];
    g_adj_step++;
    if (g_adj_step >= 3) g_sync_status = 1;
    return 0;
}

// Auto FFI hooks (LP64-exact `long long` for i64)
void sntp_log_boot_count(int32_t bc) { g_boot_round = bc - 1; printf("I example: Boot count: %d\n", bc); }
long long sntp_time_now(void) { return (long long)g_now_sec; }
int32_t sntp_tm_year(long long sec) { return sec < 1000000000LL ? 70 : 125; }
void sntp_log_time_not_set(void) { printf("I example: Time is not set yet. Connecting to WiFi and getting time over NTP.\n"); }
void sntp_log_add_error(void) { printf("I example: Add a error for test adjtime\n"); }
long long sntp_gettime_sec(void) { return (long long)g_now_sec; }
long long sntp_gettime_usec(void) { return (long long)g_now_usec; }
void sntp_settime(long long sec, long long usec) {
    struct timeval tv = { .tv_sec = (time_t)sec, .tv_usec = (suseconds_t)usec };
    sim_settimeofday(&tv, NULL);
}
void sntp_log_smooth_adjust(void) { printf("I example: Time was set, now just adjusting it. Use SMOOTH SYNC method.\n"); }
int32_t sntp_nvs_init(void) { return nvs_flash_init(); }
int32_t sntp_netif_init(void) { return esp_netif_init(); }
int32_t sntp_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t sntp_example_connect(void) { return example_connect(); }
int32_t sntp_example_disconnect(void) { return example_disconnect(); }
void sntp_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void sntp_log_init_and_start(void) { printf("I example: Initializing and starting SNTP\n"); }
void sntp_init_two_servers(const uint8_t *s0, uint64_t n0, const uint8_t *s1, uint64_t n1, int32_t smooth) {
    char b0[64], b1[64];
    size_t c0 = n0 < 63 ? (size_t)n0 : 63; memcpy(b0, s0, c0); b0[c0] = '\0';
    size_t c1 = n1 < 63 ? (size_t)n1 : 63; memcpy(b1, s1, c1); b1[c1] = '\0';
    esp_sntp_config_t cfg = { .num_of_servers = 2, .servers = { b0, b1 }, .smooth_sync = smooth != 0, .sync_cb = NULL };
    esp_netif_sntp_init(&cfg);
}
void sntp_log_server_header(void) { printf("I example: List of configured NTP servers:\n"); }
void sntp_log_server_idx(int32_t i) {
    const char *nm = esp_sntp_getservername((uint8_t)i);
    if (nm) {
        printf("I example: server %d: %s\n", i, nm);
    } else {
        char buff[48];
        if (ipaddr_ntoa_r(esp_sntp_getserver((uint8_t)i), buff, 48) != NULL)
            printf("I example: server %d: %s\n", i, buff);
    }
}
int32_t sntp_sync_wait(int32_t tout) { return esp_netif_sntp_sync_wait((uint32_t)tout); }
void sntp_log_waiting(int32_t r, int32_t tot) { printf("I example: Waiting for system time to be set... (%d/%d)\n", r, tot); }
void sntp_deinit(void) { esp_netif_sntp_deinit(); }
void sntp_format_tz(const uint8_t *tz, uint64_t tn, const uint8_t *city, uint64_t cn) {
    char tb[64], cb[64], out[64];
    size_t tc = tn < 63 ? (size_t)tn : 63; memcpy(tb, tz, tc); tb[tc] = '\0';
    size_t cc = cn < 63 ? (size_t)cn : 63; memcpy(cb, city, cc); cb[cc] = '\0';
    sim_setenv("TZ", tb, 1);
    sim_tzset();
    struct tm ti;
    time_t now = (time_t)g_now_sec;
    sim_localtime_r(&now, &ti);
    sim_strftime(out, sizeof(out), "%c", &ti);
    printf("I example: The current date/time in %s is: %s\n", cb, out);
}
int32_t sntp_get_sync_mode_val(void) { return sntp_get_sync_mode(); }
int32_t sntp_get_sync_status_val(void) { return sntp_get_sync_status(); }
void sntp_adjtime_poll_and_log(void) {
    struct timeval od;
    sim_adjtime(NULL, &od);
    printf("I example: Waiting for adjusting time ... outdelta = %jd sec: %li ms: %li us\n",
           (intmax_t)od.tv_sec, od.tv_usec / 1000, od.tv_usec % 1000);
}
void sntp_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); }
void sntp_log_deep_sleep(int32_t sec) { printf("I example: Entering deep sleep for %d seconds\n", sec); }
void sntp_deep_sleep(long long us) { esp_deep_sleep((uint64_t)us); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    g_boot_round = 0; app_main();
    g_boot_round = 1; app_main();
    return 0;
}
#else
extern int32_t sntp_app_main(int32_t bc);
int main(void) {
    int32_t b1 = sntp_app_main(0);
    (void)sntp_app_main(b1);
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_sntp_app_main(int32_t bc);
int32_t sntp_app_main(int32_t bc) { return fn_sntp_app_main(bc).value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_SNTP_TIME_SYNC_METHOD_SMOOTH=1",
            "-DCONFIG_LWIP_SNTP_MAX_SERVERS=2",
            "-DCONFIG_SNTP_TIME_SERVER=\"time.nist.gov\"",
        ],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official sntp");
    assert_eq!(aas_out, off_out, "AA2C-std != Official sntp");
    assert_eq!(ra_out, off_out, "RA2C != Official sntp");
    assert!(off_out.contains("Boot count: 2") && off_out.contains("settimeofday(1735689610.750000)") && off_out.contains("outdelta = 0 sec: 350 ms: 250 us"));

    println!(
        "[T7-25 protocols/sntp] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 7 — EXAMPLE 26: `protocols/sockets/tcp_client/main/tcp_client_v4.c`
// IPv4 POSIX TCP Client Reconnect + Send/Recv/Connect/Socket Error Recovery
// ============================================================================
#[test]
fn t7_26_espidf_tcp_client_v4_parity() {
    let scratch = ScratchDir::new("t7_tcp_client");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/sockets/tcp_client/main/tcp_client_v4.c");
    assert!(official_c.is_file(), "official tcp_client_v4.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdint.h>
#include <sys/socket.h>
#include <arpa/inet.h>
#include <errno.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
extern int sim_errno;
int sim_inet_pton(int af, const char *src, void *dst);
int sim_socket(int dom, int typ, int proto);
int sim_connect(int fd, const struct sockaddr *sa, socklen_t len);
ssize_t sim_send(int fd, const void *buf, size_t len, int flags);
ssize_t sim_recv(int fd, void *buf, size_t len, int flags);
int sim_shutdown(int fd, int how);
int sim_close(int fd);
#undef errno
#define errno sim_errno
#define inet_pton sim_inet_pton
#define socket sim_socket
#define connect sim_connect
#define send sim_send
#define recv sim_recv
#define shutdown sim_shutdown
#define close sim_close
"#,
    ).unwrap();

    // Auto port matching every loop/error branch of `tcp_client_v4.c`
    let auto_src = r#"
fn tcp_client_v4() int {
    let port = 3333
    var outer = 1
    while outer != 0 {
        tcp_prepare_ipv4("192.168.1.42", port)
        let sock = tcp_socket(2, 1, 0)
        if sock < 0 {
            tcp_log_socket_err(tcp_errno())
            outer = 0
        } else {
            tcp_log_connecting("192.168.1.42", port)
            let cerr = tcp_connect(sock)
            if cerr != 0 {
                tcp_log_connect_err(tcp_errno())
                outer = 0
            } else {
                tcp_log_connected()
                var inner = 1
                while inner != 0 {
                    let serr = tcp_send(sock, "Message from ESP32 ")
                    if serr < 0 {
                        tcp_log_send_err(tcp_errno())
                        inner = 0
                    } else {
                        let rlen = tcp_recv(sock, 127)
                        if rlen < 0 {
                            tcp_log_recv_err(tcp_errno())
                            inner = 0
                        } else {
                            tcp_log_received(rlen, "192.168.1.42")
                        }
                    }
                }
                if sock != -1 {
                    tcp_log_shutdown()
                    tcp_shutdown(sock, 0)
                    tcp_close(sock)
                }
            }
        }
    }
    return 0
}

fn main() int {
    tcp_client_v4()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_26_tcp_client",
        "espidf_tcp_client",
        &[
            EspFnSpec::pure("tcp_prepare_ipv4", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_socket", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcp_errno", vec![], ResOut::I32),
            EspFnSpec::pure("tcp_log_socket_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_log_connecting", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_connect", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcp_log_connect_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_log_connected", vec![], ResOut::Void),
            EspFnSpec::pure("tcp_send", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("tcp_log_send_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_recv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcp_log_recv_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_log_received", vec![ResKind::I32, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tcp_log_shutdown", vec![], ResOut::Void),
            EspFnSpec::pure("tcp_shutdown", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcp_close", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_26_tcp_client", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_26_tcp_client", &trip);

    let mock_c = scratch.path().join("mock_tcp_client.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <sys/socket.h>
#include <arpa/inet.h>

int sim_errno = 0;
static int g_scenario = 0;
static int g_attempt = 0;
static int g_msg_idx = 0;
static char g_last_rx[128] = {0};

int sim_inet_pton(int af, const char *src, void *dst) {
    (void)af; (void)dst;
    printf("inet_pton(%s)\n", src);
    return 1;
}
int sim_socket(int dom, int typ, int proto) {
    (void)dom; (void)typ; (void)proto;
    g_attempt++;
    if (g_scenario == 1) {
        sim_errno = 24;
        return -1;
    }
    return 4 + g_attempt;
}
int sim_connect(int fd, const struct sockaddr *sa, socklen_t len) {
    (void)sa; (void)len;
    printf("connect(fd=%d)\n", fd);
    if (g_attempt == 3) {
        sim_errno = 111;
        return -1;
    }
    g_msg_idx = 0;
    return 0;
}
ssize_t sim_send(int fd, const void *buf, size_t len, int flags) {
    (void)flags;
    printf("send(fd=%d,len=%zu,data='%.*s')\n", fd, len, (int)len, (const char *)buf);
    if (g_attempt == 2) {
        sim_errno = 32;
        return -1;
    }
    return (ssize_t)len;
}
ssize_t sim_recv(int fd, void *buf, size_t len, int flags) {
    (void)fd; (void)len; (void)flags;
    g_msg_idx++;
    if (g_msg_idx <= 2) {
        char tmp[32];
        int n = snprintf(tmp, sizeof(tmp), "ACK:%d", g_msg_idx);
        memcpy(buf, tmp, (size_t)n);
        memcpy(g_last_rx, tmp, (size_t)n);
        g_last_rx[n] = '\0';
        return n;
    }
    sim_errno = 104;
    return -1;
}
int sim_shutdown(int fd, int how) {
    printf("shutdown(fd=%d,how=%d)\n", fd, how);
    return 0;
}
int sim_close(int fd) {
    printf("close(fd=%d)\n", fd);
    return 0;
}

// Auto FFI hooks
void tcp_prepare_ipv4(const uint8_t *ip, uint64_t n, int32_t port) {
    (void)port;
    char buf[64];
    size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, ip, c); buf[c] = '\0';
    struct in_addr dst;
    sim_inet_pton(AF_INET, buf, &dst);
}
int32_t tcp_socket(int32_t d, int32_t t, int32_t p) { return sim_socket(d, t, p); }
int32_t tcp_errno(void) { return sim_errno; }
void tcp_log_socket_err(int32_t e) { printf("E example: Unable to create socket: errno %d\n", e); }
void tcp_log_connecting(const uint8_t *ip, uint64_t n, int32_t port) {
    printf("I example: Socket created, connecting to %.*s:%d\n", (int)n, (const char *)ip, port);
}
int32_t tcp_connect(int32_t fd) { return sim_connect(fd, NULL, 0); }
void tcp_log_connect_err(int32_t e) { printf("E example: Socket unable to connect: errno %d\n", e); }
void tcp_log_connected(void) { printf("I example: Successfully connected\n"); }
int32_t tcp_send(int32_t fd, const uint8_t *s, uint64_t n) { return (int32_t)sim_send(fd, s, (size_t)n, 0); }
void tcp_log_send_err(int32_t e) { printf("E example: Error occurred during sending: errno %d\n", e); }
int32_t tcp_recv(int32_t fd, int32_t max_len) {
    char tmp[128];
    return (int32_t)sim_recv(fd, tmp, (size_t)max_len, 0);
}
void tcp_log_recv_err(int32_t e) { printf("E example: recv failed: errno %d\n", e); }
void tcp_log_received(int32_t len, const uint8_t *ip, uint64_t n) {
    printf("I example: Received %d bytes from %.*s:\n", len, (int)n, (const char *)ip);
    printf("I example: %s\n", g_last_rx);
}
void tcp_log_shutdown(void) { printf("E example: Shutting down socket and restarting...\n"); }
void tcp_shutdown(int32_t fd, int32_t how) { (void)sim_shutdown(fd, how); }
void tcp_close(int32_t fd) { (void)sim_close(fd); }

#ifdef OFFICIAL_DRIVER
extern void tcp_client(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_attempt = 0; g_msg_idx = 0; sim_errno = 0;
        printf("=== SCENARIO %d ===\n", sc);
        tcp_client();
    }
    return 0;
}
#else
extern int32_t tcp_client_v4(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_attempt = 0; g_msg_idx = 0; sim_errno = 0;
        printf("=== SCENARIO %d ===\n", sc);
        (void)tcp_client_v4();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_tcp_client_v4(void);
int32_t tcp_client_v4(void) { return fn_tcp_client_v4().value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_IPV4=1",
            "-DCONFIG_EXAMPLE_IPV4_ADDR=\"192.168.1.42\"",
            "-DCONFIG_EXAMPLE_PORT=3333",
        ],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official tcp_client_v4");
    assert_eq!(aas_out, off_out, "AA2C-std != Official tcp_client_v4");
    assert_eq!(ra_out, off_out, "RA2C != Official tcp_client_v4");
    assert!(off_out.contains("ACK:2") && off_out.contains("errno 104") && off_out.contains("errno 32") && off_out.contains("errno 111") && off_out.contains("errno 24"));

    println!(
        "[T7-26 sockets/tcp_client_v4] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 7 — EXAMPLE 27: `storage/spiffs/main/spiffs_example_main.c`
// SPIFFS VFS Mount, Partition Consistency Repair, Format Fallback & POSIX I/O
// ============================================================================
#[test]
fn t7_27_espidf_spiffs_vfs_parity() {
    let scratch = ScratchDir::new("t7_spiffs");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("storage/spiffs/main/spiffs_example_main.c");
    assert!(official_c.is_file(), "official spiffs_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_err.h"),
        r#"#pragma once
#include <stdint.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NOT_FOUND 0x105
const char *esp_err_to_name(esp_err_t e);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, f, ...) printf("W %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_spiffs.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdbool.h>
#include <stddef.h>
#include <sys/stat.h>
#include "esp_err.h"
typedef struct {
    const char *base_path;
    const char *partition_label;
    size_t max_files;
    bool format_if_mount_failed;
} esp_vfs_spiffs_conf_t;
esp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *conf);
esp_err_t esp_vfs_spiffs_unregister(const char *partition_label);
esp_err_t esp_spiffs_check(const char *partition_label);
esp_err_t esp_spiffs_info(const char *partition_label, size_t *total_bytes, size_t *used_bytes);
esp_err_t esp_spiffs_format(const char *partition_label);
// Intercept POSIX file calls onto deterministic in-memory SPIFFS VFS
FILE *sim_fopen(const char *path, const char *mode);
int sim_fprintf(FILE *f, const char *fmt, ...);
int sim_fclose(FILE *f);
int sim_stat(const char *path, struct stat *st);
int sim_unlink(const char *path);
int sim_rename(const char *oldp, const char *newp);
char *sim_fgets(char *buf, int n, FILE *f);
#define fopen sim_fopen
#define fprintf sim_fprintf
#define fclose sim_fclose
#define stat(p, s) sim_stat(p, s)
#define unlink sim_unlink
#define rename sim_rename
#define fgets sim_fgets
"#,
    ).unwrap();

    let auto_src = r#"
fn spiffs_app_main() int {
    spiffs_log_init()
    let ret = spiffs_register("/spiffs", 5, 1)
    if ret != 0 {
        if ret == -1 {
            spiffs_log_mount_fail()
        } else if ret == 261 {
            spiffs_log_not_found()
        } else {
            spiffs_log_init_err(ret)
        }
        return ret
    }

    spiffs_log_check_start()
    let rc_chk1 = spiffs_check()
    if rc_chk1 != 0 {
        spiffs_log_check_fail(rc_chk1)
        return rc_chk1
    } else {
        spiffs_log_check_ok()
    }

    let rc_info = spiffs_info()
    if rc_info != 0 {
        spiffs_log_info_fail_and_format(rc_info)
        spiffs_format()
        return rc_info
    }
    let total = spiffs_last_total()
    let used = spiffs_last_used()
    spiffs_log_partition_size(total, used)

    if used > total {
        spiffs_log_used_gt_total()
        let rc_chk2 = spiffs_check()
        if rc_chk2 != 0 {
            spiffs_log_check_fail(rc_chk2)
            return rc_chk2
        } else {
            spiffs_log_check_ok()
        }
    }

    spiffs_log_opening()
    let wf = spiffs_fopen("/spiffs/hello.txt", "w")
    if wf == 0 {
        spiffs_log_open_write_fail()
        return -1
    }
    spiffs_write_text(wf, "Hello World!\n")
    spiffs_fclose(wf)
    spiffs_log_written()

    if spiffs_stat("/spiffs/foo.txt") == 0 {
        spiffs_unlink("/spiffs/foo.txt")
    }

    spiffs_log_renaming()
    if spiffs_rename("/spiffs/hello.txt", "/spiffs/foo.txt") != 0 {
        spiffs_log_rename_fail()
        return -1
    }

    spiffs_log_reading()
    let rf = spiffs_fopen("/spiffs/foo.txt", "r")
    if rf == 0 {
        spiffs_log_open_read_fail()
        return -1
    }
    spiffs_read_strip_and_log(rf)
    spiffs_fclose(rf)

    spiffs_unregister()
    spiffs_log_unmounted()
    return 0
}

fn main() int {
    spiffs_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_27_spiffs",
        "espidf_spiffs",
        &[
            EspFnSpec::pure("spiffs_log_init", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_register", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spiffs_log_mount_fail", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_log_not_found", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_log_init_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spiffs_log_check_start", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_check", vec![], ResOut::I32),
            EspFnSpec::pure("spiffs_log_check_fail", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spiffs_log_check_ok", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_info", vec![], ResOut::I32),
            EspFnSpec::pure("spiffs_log_info_fail_and_format", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spiffs_format", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_last_total", vec![], ResOut::I32),
            EspFnSpec::pure("spiffs_last_used", vec![], ResOut::I32),
            EspFnSpec::pure("spiffs_log_partition_size", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spiffs_log_used_gt_total", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_log_opening", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_fopen", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("spiffs_log_open_write_fail", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_write_text", vec![ResKind::I32, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("spiffs_fclose", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spiffs_log_written", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_stat", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("spiffs_unlink", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("spiffs_log_renaming", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_rename", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("spiffs_log_rename_fail", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_log_reading", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_log_open_read_fail", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_read_strip_and_log", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spiffs_unregister", vec![], ResOut::Void),
            EspFnSpec::pure("spiffs_log_unmounted", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_27_spiffs", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_27_spiffs", &trip);

    let mock_c = scratch.path().join("mock_spiffs.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>
#include <stdbool.h>
#include <sys/stat.h>
#include "esp_err.h"

typedef struct {
    const char *base_path;
    const char *partition_label;
    size_t max_files;
    bool format_if_mount_failed;
} esp_vfs_spiffs_conf_t;

static int g_scenario = 0;
static size_t g_last_total = 0;
static size_t g_last_used = 0;

typedef struct { int active; char path[64]; char data[128]; } VfsFile;
static VfsFile g_vfs[4];

static void reset_vfs(int pre_foo) {
    memset(g_vfs, 0, sizeof(g_vfs));
    if (pre_foo) {
        g_vfs[0].active = 1;
        strcpy(g_vfs[0].path, "/spiffs/foo.txt");
        strcpy(g_vfs[0].data, "stale\n");
    }
}
static int find_file(const char *p) {
    for (int i = 0; i < 4; ++i) {
        if (g_vfs[i].active && strcmp(g_vfs[i].path, p) == 0) return i;
    }
    return -1;
}

const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_FAIL) return "ESP_FAIL";
    if (e == ESP_ERR_NOT_FOUND) return "ESP_ERR_NOT_FOUND";
    return "ESP_ERR_UNKNOWN";
}

esp_err_t esp_vfs_spiffs_register(const esp_vfs_spiffs_conf_t *c) {
    printf("spiffs_register(base=%s,max=%zu,fmt=%d)\n", c->base_path, c->max_files, c->format_if_mount_failed ? 1 : 0);
    if (g_scenario == 3) return ESP_ERR_NOT_FOUND;
    return ESP_OK;
}
esp_err_t esp_vfs_spiffs_unregister(const char *lbl) {
    (void)lbl;
    printf("spiffs_unregister()\n");
    return ESP_OK;
}
esp_err_t esp_spiffs_check(const char *lbl) {
    (void)lbl;
    printf("spiffs_check()\n");
    return ESP_OK;
}
esp_err_t esp_spiffs_info(const char *lbl, size_t *total, size_t *used) {
    (void)lbl;
    if (g_scenario == 2) return ESP_FAIL;
    if (g_scenario == 1) {
        *total = 65536; *used = 70000;
    } else {
        *total = 524288; *used = 4096;
    }
    g_last_total = *total;
    g_last_used = *used;
    return ESP_OK;
}
esp_err_t esp_spiffs_format(const char *lbl) {
    (void)lbl;
    printf("spiffs_format()\n");
    return ESP_OK;
}

FILE *sim_fopen(const char *path, const char *mode) {
    if (mode[0] == 'w') {
        int idx = find_file(path);
        if (idx < 0) {
            for (int i = 0; i < 4; ++i) {
                if (!g_vfs[i].active) { idx = i; break; }
            }
        }
        if (idx < 0) return NULL;
        g_vfs[idx].active = 1;
        snprintf(g_vfs[idx].path, sizeof(g_vfs[idx].path), "%s", path);
        g_vfs[idx].data[0] = '\0';
        return (FILE *)(intptr_t)(idx + 1);
    }
    int idx = find_file(path);
    return idx >= 0 ? (FILE *)(intptr_t)(idx + 1) : NULL;
}
int sim_fprintf(FILE *f, const char *fmt, ...) {
    int idx = (int)(intptr_t)f - 1;
    va_list ap;
    va_start(ap, fmt);
    int r = vsnprintf(g_vfs[idx].data, sizeof(g_vfs[idx].data), fmt, ap);
    va_end(ap);
    return r;
}
int sim_fclose(FILE *f) { (void)f; return 0; }
int sim_stat(const char *path, struct stat *st) {
    (void)st;
    return find_file(path) >= 0 ? 0 : -1;
}
int sim_unlink(const char *path) {
    int idx = find_file(path);
    if (idx >= 0) {
        g_vfs[idx].active = 0;
        printf("unlink(%s)\n", path);
        return 0;
    }
    return -1;
}
int sim_rename(const char *oldp, const char *newp) {
    int idx = find_file(oldp);
    if (idx < 0) return -1;
    snprintf(g_vfs[idx].path, sizeof(g_vfs[idx].path), "%s", newp);
    printf("rename(%s->%s)\n", oldp, newp);
    return 0;
}
char *sim_fgets(char *buf, int n, FILE *f) {
    int idx = (int)(intptr_t)f - 1;
    snprintf(buf, (size_t)n, "%s", g_vfs[idx].data);
    return buf;
}

// Auto FFI hooks
void spiffs_log_init(void) { printf("I example: Initializing SPIFFS\n"); }
int32_t spiffs_register(const uint8_t *p, uint64_t n, int32_t max_f, int32_t fmt) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, p, c); buf[c] = '\0';
    esp_vfs_spiffs_conf_t conf = { .base_path = buf, .partition_label = NULL, .max_files = (size_t)max_f, .format_if_mount_failed = fmt != 0 };
    return esp_vfs_spiffs_register(&conf);
}
void spiffs_log_mount_fail(void) { printf("E example: Failed to mount or format filesystem\n"); }
void spiffs_log_not_found(void) { printf("E example: Failed to find SPIFFS partition\n"); }
void spiffs_log_init_err(int32_t e) { printf("E example: Failed to initialize SPIFFS (%s)\n", esp_err_to_name(e)); }
void spiffs_log_check_start(void) { printf("I example: Performing SPIFFS_check().\n"); }
int32_t spiffs_check(void) { return esp_spiffs_check(NULL); }
void spiffs_log_check_fail(int32_t e) { printf("E example: SPIFFS_check() failed (%s)\n", esp_err_to_name(e)); }
void spiffs_log_check_ok(void) { printf("I example: SPIFFS_check() successful\n"); }
int32_t spiffs_info(void) { size_t t = 0, u = 0; return esp_spiffs_info(NULL, &t, &u); }
void spiffs_log_info_fail_and_format(int32_t e) { printf("E example: Failed to get SPIFFS partition information (%s). Formatting...\n", esp_err_to_name(e)); }
void spiffs_format(void) { (void)esp_spiffs_format(NULL); }
int32_t spiffs_last_total(void) { return (int32_t)g_last_total; }
int32_t spiffs_last_used(void) { return (int32_t)g_last_used; }
void spiffs_log_partition_size(int32_t t, int32_t u) { printf("I example: Partition size: total: %d, used: %d\n", t, u); }
void spiffs_log_used_gt_total(void) { printf("W example: Number of used bytes cannot be larger than total. Performing SPIFFS_check().\n"); }
void spiffs_log_opening(void) { printf("I example: Opening file\n"); }
int32_t spiffs_fopen(const uint8_t *p, uint64_t pn, const uint8_t *m, uint64_t mn) {
    char pb[64], mb[8];
    size_t pc = pn < 63 ? (size_t)pn : 63; memcpy(pb, p, pc); pb[pc] = '\0';
    size_t mc = mn < 7 ? (size_t)mn : 7; memcpy(mb, m, mc); mb[mc] = '\0';
    return (int32_t)(intptr_t)sim_fopen(pb, mb);
}
void spiffs_log_open_write_fail(void) { printf("E example: Failed to open file for writing\n"); }
void spiffs_write_text(int32_t f, const uint8_t *s, uint64_t n) {
    char buf[128]; size_t c = n < 127 ? (size_t)n : 127; memcpy(buf, s, c); buf[c] = '\0';
    sim_fprintf((FILE *)(intptr_t)f, "%s", buf);
}
void spiffs_fclose(int32_t f) { sim_fclose((FILE *)(intptr_t)f); }
void spiffs_log_written(void) { printf("I example: File written\n"); }
int32_t spiffs_stat(const uint8_t *p, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, p, c); buf[c] = '\0';
    struct stat st;
    return sim_stat(buf, &st);
}
void spiffs_unlink(const uint8_t *p, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, p, c); buf[c] = '\0';
    sim_unlink(buf);
}
void spiffs_log_renaming(void) { printf("I example: Renaming file\n"); }
int32_t spiffs_rename(const uint8_t *a, uint64_t an, const uint8_t *b, uint64_t bn) {
    char ab[64], bb[64];
    size_t ac = an < 63 ? (size_t)an : 63; memcpy(ab, a, ac); ab[ac] = '\0';
    size_t bc = bn < 63 ? (size_t)bn : 63; memcpy(bb, b, bc); bb[bc] = '\0';
    return sim_rename(ab, bb);
}
void spiffs_log_rename_fail(void) { printf("E example: Rename failed\n"); }
void spiffs_log_reading(void) { printf("I example: Reading file\n"); }
void spiffs_log_open_read_fail(void) { printf("E example: Failed to open file for reading\n"); }
void spiffs_read_strip_and_log(int32_t f) {
    char line[64];
    sim_fgets(line, sizeof(line), (FILE *)(intptr_t)f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I example: Read from file: '%s'\n", line);
}
void spiffs_unregister(void) { esp_vfs_spiffs_unregister(NULL); }
void spiffs_log_unmounted(void) { printf("I example: SPIFFS unmounted\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 4; ++sc) {
        g_scenario = sc;
        reset_vfs(sc == 0);
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t spiffs_app_main(void);
int main(void) {
    for (int sc = 0; sc < 4; ++sc) {
        g_scenario = sc;
        reset_vfs(sc == 0);
        printf("=== SCENARIO %d ===\n", sc);
        (void)spiffs_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_spiffs_app_main(void);
int32_t spiffs_app_main(void) { return fn_spiffs_app_main().value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_SPIFFS_CHECK_ON_START=1"],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official spiffs");
    assert_eq!(aas_out, off_out, "AA2C-std != Official spiffs");
    assert_eq!(ra_out, off_out, "RA2C != Official spiffs");
    assert!(
        off_out.contains("Read from file: 'Hello World!'")
            && off_out.contains("used bytes cannot be larger than total")
            && off_out.contains("spiffs_format()")
            && off_out.contains("Failed to find SPIFFS partition")
    );

    println!(
        "[T7-27 storage/spiffs] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 7 — EXAMPLE 28: `peripherals/pcnt/rotary_encoder/main/rotary_encoder_example_main.c`
// Quadrature PCNT Unit + Glitch Filter + 2 Channels + 5 Watch Points + ISR Queue + Light Sleep
// ============================================================================
#[test]
fn t7_28_espidf_pcnt_rotary_encoder_parity() {
    let scratch = ScratchDir::new("t7_pcnt_rotary");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/pcnt/rotary_encoder/main/rotary_encoder_example_main.c");
    assert!(official_c.is_file(), "official rotary_encoder_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
#define pdTRUE 1
#define pdFALSE 0
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef int32_t QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_size);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *hpw);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(74); } while (0)
#define GPIO_INTR_LOW_LEVEL 4
esp_err_t gpio_wakeup_enable(int gpio_num, int intr_type);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_sleep.h"),
        r#"#pragma once
#include "driver/gpio.h"
esp_err_t esp_sleep_enable_gpio_wakeup(void);
esp_err_t esp_light_sleep_start(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/pulse_cnt.h"),
        r#"#pragma once
#include <stdbool.h>
#include <stdint.h>
#include "driver/gpio.h"
typedef int32_t pcnt_unit_handle_t;
typedef int32_t pcnt_channel_handle_t;
#define PCNT_CHANNEL_EDGE_ACTION_HOLD 0
#define PCNT_CHANNEL_EDGE_ACTION_INCREASE 1
#define PCNT_CHANNEL_EDGE_ACTION_DECREASE 2
#define PCNT_CHANNEL_LEVEL_ACTION_KEEP 0
#define PCNT_CHANNEL_LEVEL_ACTION_INVERSE 1
typedef struct { int high_limit; int low_limit; } pcnt_unit_config_t;
typedef struct { uint32_t max_glitch_ns; } pcnt_glitch_filter_config_t;
typedef struct { int edge_gpio_num; int level_gpio_num; } pcnt_chan_config_t;
typedef struct { int watch_point_value; int zero_cross_mode; } pcnt_watch_event_data_t;
typedef bool (*pcnt_watch_cb_t)(pcnt_unit_handle_t unit, const pcnt_watch_event_data_t *edata, void *user_ctx);
typedef struct { pcnt_watch_cb_t on_reach; } pcnt_event_callbacks_t;
esp_err_t pcnt_new_unit(const pcnt_unit_config_t *cfg, pcnt_unit_handle_t *ret_unit);
esp_err_t pcnt_unit_set_glitch_filter(pcnt_unit_handle_t unit, const pcnt_glitch_filter_config_t *cfg);
esp_err_t pcnt_new_channel(pcnt_unit_handle_t unit, const pcnt_chan_config_t *cfg, pcnt_channel_handle_t *ret_ch);
esp_err_t pcnt_channel_set_edge_action(pcnt_channel_handle_t ch, int pos_act, int neg_act);
esp_err_t pcnt_channel_set_level_action(pcnt_channel_handle_t ch, int high_act, int low_act);
esp_err_t pcnt_unit_add_watch_point(pcnt_unit_handle_t unit, int wp);
esp_err_t pcnt_unit_register_event_callbacks(pcnt_unit_handle_t unit, const pcnt_event_callbacks_t *cbs, void *user_data);
esp_err_t pcnt_unit_enable(pcnt_unit_handle_t unit);
esp_err_t pcnt_unit_clear_count(pcnt_unit_handle_t unit);
esp_err_t pcnt_unit_start(pcnt_unit_handle_t unit);
esp_err_t pcnt_unit_get_count(pcnt_unit_handle_t unit, int *value);
"#,
    ).unwrap();

    let auto_src = r#"
fn rotary_app_main() int {
    let high_limit = 100
    let low_limit = -100
    let gpio_a = 0
    let gpio_b = 2

    pcnt_log_step(0)
    let unit = pcnt_create_unit(high_limit, low_limit)
    pcnt_log_step(1)
    pcnt_set_glitch(unit, 1000)

    pcnt_log_step(2)
    let chan_a = pcnt_create_channel(unit, gpio_a, gpio_b)
    let chan_b = pcnt_create_channel(unit, gpio_b, gpio_a)

    pcnt_log_step(3)
    pcnt_set_edge(chan_a, 2, 1)
    pcnt_set_level(chan_a, 0, 1)
    pcnt_set_edge(chan_b, 1, 2)
    pcnt_set_level(chan_b, 0, 1)

    pcnt_log_step(4)
    var wp = low_limit
    while wp <= high_limit {
        pcnt_add_wp(unit, wp)
        wp = wp + 50
    }
    let queue = pcnt_queue_create(10, 4)
    pcnt_register_cb(unit, queue)

    pcnt_log_step(5)
    pcnt_enable(unit)
    pcnt_log_step(6)
    pcnt_clear(unit)
    pcnt_log_step(7)
    pcnt_start(unit)

    pcnt_gpio_wake_enable(gpio_a, 4)
    pcnt_sleep_enable_gpio_wake()
    pcnt_light_sleep_start()

    var running = 1
    while running != 0 {
        let got = pcnt_queue_recv(queue, 1000)
        if got < 0 {
            running = 0
        } else if got > 0 {
            let ev_cnt = pcnt_last_event_count()
            pcnt_log_watch_event(ev_cnt)
        } else {
            let p_cnt = pcnt_get_count(unit)
            pcnt_log_pulse_count(p_cnt)
        }
    }
    return 0
}

fn main() int {
    rotary_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_28_pcnt_rotary",
        "espidf_pcnt_rotary",
        &[
            EspFnSpec::pure("pcnt_log_step", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_create_unit", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pcnt_set_glitch", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_create_channel", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pcnt_set_edge", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_set_level", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_add_wp", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_queue_create", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pcnt_register_cb", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_enable", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_clear", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_start", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_gpio_wake_enable", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_sleep_enable_gpio_wake", vec![], ResOut::Void),
            EspFnSpec::pure("pcnt_light_sleep_start", vec![], ResOut::Void),
            EspFnSpec::pure("pcnt_queue_recv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pcnt_last_event_count", vec![], ResOut::I32),
            EspFnSpec::pure("pcnt_get_count", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pcnt_log_watch_event", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("pcnt_log_pulse_count", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_28_pcnt_rotary", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_28_pcnt_rotary", &trip);

    let mock_c = scratch.path().join("mock_pcnt_rotary.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>
#include "freertos/queue.h"
#include "driver/pulse_cnt.h"
#include "esp_sleep.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
#endif

static int g_next_ch = 1;
static int g_tick = 0;
static int g_pulse_val = 0;
static int g_q_has = 0;
static int g_q_val = 0;
static pcnt_watch_cb_t g_isr_cb = NULL;
static void *g_isr_ctx = NULL;

esp_err_t pcnt_new_unit(const pcnt_unit_config_t *cfg, pcnt_unit_handle_t *ret_unit) {
    *ret_unit = 1;
    printf("pcnt_new_unit(high=%d,low=%d)\n", cfg->high_limit, cfg->low_limit);
    return ESP_OK;
}
esp_err_t pcnt_unit_set_glitch_filter(pcnt_unit_handle_t u, const pcnt_glitch_filter_config_t *cfg) {
    printf("pcnt_glitch(u=%d,ns=%u)\n", u, (unsigned)cfg->max_glitch_ns);
    return ESP_OK;
}
esp_err_t pcnt_new_channel(pcnt_unit_handle_t u, const pcnt_chan_config_t *cfg, pcnt_channel_handle_t *ret_ch) {
    *ret_ch = g_next_ch++;
    printf("pcnt_new_ch(u=%d,ch=%d,edge=%d,lvl=%d)\n", u, *ret_ch, cfg->edge_gpio_num, cfg->level_gpio_num);
    return ESP_OK;
}
esp_err_t pcnt_channel_set_edge_action(pcnt_channel_handle_t ch, int pos, int neg) {
    printf("pcnt_edge(ch=%d,pos=%d,neg=%d)\n", ch, pos, neg);
    return ESP_OK;
}
esp_err_t pcnt_channel_set_level_action(pcnt_channel_handle_t ch, int hi, int lo) {
    printf("pcnt_level(ch=%d,hi=%d,lo=%d)\n", ch, hi, lo);
    return ESP_OK;
}
esp_err_t pcnt_unit_add_watch_point(pcnt_unit_handle_t u, int wp) {
    printf("pcnt_wp(u=%d,val=%d)\n", u, wp);
    return ESP_OK;
}
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_size) {
    printf("queue_create(len=%u,sz=%u)\n", (unsigned)len, (unsigned)item_size);
    return 10;
}
esp_err_t pcnt_unit_register_event_callbacks(pcnt_unit_handle_t u, const pcnt_event_callbacks_t *cbs, void *user_data) {
    g_isr_cb = cbs ? cbs->on_reach : NULL;
    g_isr_ctx = user_data;
    printf("pcnt_reg_cb(u=%d,q=%d)\n", u, (int)(intptr_t)user_data);
    return ESP_OK;
}
esp_err_t pcnt_unit_enable(pcnt_unit_handle_t u) { printf("pcnt_enable(%d)\n", u); return ESP_OK; }
esp_err_t pcnt_unit_clear_count(pcnt_unit_handle_t u) { printf("pcnt_clear(%d)\n", u); g_pulse_val = 0; return ESP_OK; }
esp_err_t pcnt_unit_start(pcnt_unit_handle_t u) { printf("pcnt_start(%d)\n", u); return ESP_OK; }
esp_err_t gpio_wakeup_enable(int gpio, int intr) { printf("gpio_wake(pin=%d,intr=%d)\n", gpio, intr); return ESP_OK; }
esp_err_t esp_sleep_enable_gpio_wakeup(void) { printf("sleep_en_gpio_wake()\n"); return ESP_OK; }
esp_err_t esp_light_sleep_start(void) { printf("light_sleep_start()\n"); return ESP_OK; }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *hpw) {
    (void)q;
    g_q_val = *(const int *)item;
    g_q_has = 1;
    if (hpw) *hpw = pdFALSE;
    return pdTRUE;
}
esp_err_t pcnt_unit_get_count(pcnt_unit_handle_t u, int *value) {
    (void)u;
    *value = g_pulse_val;
    return ESP_OK;
}

static int sim_step_queue(int *out_val) {
    g_tick++;
    g_q_has = 0;
    if (g_tick == 1) { g_pulse_val = 24; return 0; }
    if (g_tick == 2) {
        pcnt_watch_event_data_t ed = { .watch_point_value = 50, .zero_cross_mode = 0 };
        if (g_isr_cb) g_isr_cb(1, &ed, g_isr_ctx); else { g_q_val = 50; g_q_has = 1; }
    } else if (g_tick == 3) {
        pcnt_watch_event_data_t ed = { .watch_point_value = 100, .zero_cross_mode = 0 };
        if (g_isr_cb) g_isr_cb(1, &ed, g_isr_ctx); else { g_q_val = 100; g_q_has = 1; }
    } else if (g_tick == 4) {
        g_pulse_val = -12;
        return 0;
    } else if (g_tick == 5) {
        pcnt_watch_event_data_t ed = { .watch_point_value = -50, .zero_cross_mode = 0 };
        if (g_isr_cb) g_isr_cb(1, &ed, g_isr_ctx); else { g_q_val = -50; g_q_has = 1; }
    } else {
        return -1;
    }
    if (g_q_has) {
        *out_val = g_q_val;
        return 1;
    }
    return 0;
}

BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait) {
    (void)q; (void)wait;
    int v = 0;
    int r = sim_step_queue(&v);
    if (r < 0) {
#ifdef OFFICIAL_DRIVER
        longjmp(g_stop_jmp, 1);
#endif
        return 0;
    }
    if (r > 0) { *(int *)buf = v; return pdTRUE; }
    return pdFALSE;
}

// Auto FFI hooks
void pcnt_log_step(int32_t s) {
    static const char *kMsgs[8] = {
        "install pcnt unit",
        "set glitch filter",
        "install pcnt channels",
        "set edge and level actions for pcnt channels",
        "add watch points and register callbacks",
        "enable pcnt unit",
        "clear pcnt unit",
        "start pcnt unit",
    };
    printf("I example: %s\n", kMsgs[s & 7]);
}
int32_t pcnt_create_unit(int32_t hi, int32_t lo) {
    pcnt_unit_config_t c = { .high_limit = hi, .low_limit = lo };
    pcnt_unit_handle_t u = 0;
    ESP_ERROR_CHECK(pcnt_new_unit(&c, &u));
    return u;
}
void pcnt_set_glitch(int32_t u, int32_t ns) {
    pcnt_glitch_filter_config_t c = { .max_glitch_ns = (uint32_t)ns };
    ESP_ERROR_CHECK(pcnt_unit_set_glitch_filter(u, &c));
}
int32_t pcnt_create_channel(int32_t u, int32_t e, int32_t l) {
    pcnt_chan_config_t c = { .edge_gpio_num = e, .level_gpio_num = l };
    pcnt_channel_handle_t ch = 0;
    ESP_ERROR_CHECK(pcnt_new_channel(u, &c, &ch));
    return ch;
}
void pcnt_set_edge(int32_t ch, int32_t p, int32_t n) { ESP_ERROR_CHECK(pcnt_channel_set_edge_action(ch, p, n)); }
void pcnt_set_level(int32_t ch, int32_t h, int32_t l) { ESP_ERROR_CHECK(pcnt_channel_set_level_action(ch, h, l)); }
void pcnt_add_wp(int32_t u, int32_t wp) { ESP_ERROR_CHECK(pcnt_unit_add_watch_point(u, wp)); }
int32_t pcnt_queue_create(int32_t len, int32_t sz) { return xQueueCreate((uint32_t)len, (uint32_t)sz); }
void pcnt_register_cb(int32_t u, int32_t q) {
    pcnt_event_callbacks_t cbs = { .on_reach = NULL };
    ESP_ERROR_CHECK(pcnt_unit_register_event_callbacks(u, &cbs, (void *)(intptr_t)q));
}
void pcnt_enable(int32_t u) { ESP_ERROR_CHECK(pcnt_unit_enable(u)); }
void pcnt_clear(int32_t u) { ESP_ERROR_CHECK(pcnt_unit_clear_count(u)); }
void pcnt_start(int32_t u) { ESP_ERROR_CHECK(pcnt_unit_start(u)); }
void pcnt_gpio_wake_enable(int32_t pin, int32_t intr) { ESP_ERROR_CHECK(gpio_wakeup_enable(pin, intr)); }
void pcnt_sleep_enable_gpio_wake(void) { ESP_ERROR_CHECK(esp_sleep_enable_gpio_wakeup()); }
void pcnt_light_sleep_start(void) { ESP_ERROR_CHECK(esp_light_sleep_start()); }
int32_t pcnt_queue_recv(int32_t q, int32_t tout) {
    (void)q; (void)tout;
    int v = 0;
    int r = sim_step_queue(&v);
    if (r > 0) g_q_val = v;
    return r;
}
int32_t pcnt_last_event_count(void) { return g_q_val; }
int32_t pcnt_get_count(int32_t u) { int v = 0; ESP_ERROR_CHECK(pcnt_unit_get_count(u, &v)); return v; }
void pcnt_log_watch_event(int32_t v) { printf("I example: Watch point event, count: %d\n", v); }
void pcnt_log_pulse_count(int32_t v) { printf("I example: Pulse count: %d\n", v); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    if (setjmp(g_stop_jmp) == 0) {
        app_main();
    }
    return 0;
}
#else
extern int32_t rotary_app_main(void);
int main(void) {
    (void)rotary_app_main();
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_rotary_app_main(void);
int32_t rotary_app_main(void) { return fn_rotary_app_main().value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_WAKE_UP_LIGHT_SLEEP=1"],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official pcnt_rotary");
    assert_eq!(aas_out, off_out, "AA2C-std != Official pcnt_rotary");
    assert_eq!(ra_out, off_out, "RA2C != Official pcnt_rotary");
    assert!(off_out.contains("Watch point event, count: 100") && off_out.contains("Watch point event, count: -50") && off_out.contains("Pulse count: 24"));

    println!(
        "[T7-28 pcnt/rotary_encoder] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 7 — EXAMPLE 29: `system/ota/simple_ota_example/main/simple_ota_example.c`
// HTTPS OTA Firmware Upgrade + 32-Byte SHA-256 Partition Digest Formatting +
// 8-Event HTTP Client FSM + Reboot/Failure Recovery
// ============================================================================
#[test]
fn t7_29_espidf_simple_ota_parity() {
    let scratch = ScratchDir::new("t7_simple_ota");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("system/ota/simple_ota_example/main/simple_ota_example.c");
    assert!(official_c.is_file(), "official simple_ota_example.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\n#define portTICK_PERIOD_MS 10\ntypedef uint32_t TickType_t;\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(75); } while (0)\nvoid esp_restart(void);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, f, ...) printf("D %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_ota_ops.h"),
        r#"#pragma once
#include <stdint.h>
#include "esp_system.h"
#define ESP_BOOTLOADER_OFFSET 0x1000
#define ESP_PARTITION_TABLE_OFFSET 0x8000
#define ESP_PARTITION_TYPE_APP 0
typedef struct { uint32_t address; uint32_t size; int type; } esp_partition_t;
esp_err_t esp_partition_get_sha256(const esp_partition_t *part, uint8_t *sha_256);
const esp_partition_t *esp_ota_get_running_partition(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_crt_bundle.h"),
        "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_crt_bundle_attach(void *conf);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_http_client.h"),
        r#"#pragma once
#include <stdbool.h>
#include "esp_system.h"
typedef enum {
    HTTP_EVENT_ERROR = 0,
    HTTP_EVENT_ON_CONNECTED,
    HTTP_EVENT_HEADER_SENT,
    HTTP_EVENT_ON_HEADER,
    HTTP_EVENT_ON_DATA,
    HTTP_EVENT_ON_FINISH,
    HTTP_EVENT_DISCONNECTED,
    HTTP_EVENT_REDIRECT,
} esp_http_client_event_id_t;
typedef struct {
    esp_http_client_event_id_t event_id;
    const char *header_key;
    const char *header_value;
    int data_len;
} esp_http_client_event_t;
typedef esp_err_t (*http_event_handle_cb)(esp_http_client_event_t *evt);
typedef struct {
    const char *url;
    const char *cert_pem;
    esp_err_t (*crt_bundle_attach)(void *conf);
    http_event_handle_cb event_handler;
    bool keep_alive_enable;
} esp_http_client_config_t;
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_https_ota.h"),
        r#"#pragma once
#include "esp_http_client.h"
typedef struct { const esp_http_client_config_t *http_config; } esp_https_ota_config_t;
esp_err_t esp_https_ota(const esp_https_ota_config_t *ota_config);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("protocol_examples_common.h"),
        "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\nesp_err_t example_connect(void);\n",
    ).unwrap();
    fs::write(mock_inc.join("nvs.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        "#pragma once\n#include \"esp_system.h\"\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x1100\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1101\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_wifi.h"),
        "#pragma once\n#include \"esp_system.h\"\n#define WIFI_PS_NONE 0\nesp_err_t esp_wifi_set_ps(int type);\n",
    ).unwrap();

    // Auto port: pure Auto 32-byte nibble->ASCII hex SHA-256 formatter + 8-event HTTP FSM + OTA lifecycle!
    let auto_src = r#"
fn ota_hex_char(nibble int) int {
    if nibble < 10 {
        return 48 + nibble
    }
    return 87 + nibble
}

fn ota_format_and_print_sha256(which int) int {
    ota_sha_load(which)
    ota_hex_reset()
    var i = 0
    while i < 32 {
        let b = ota_sha_byte(i)
        let hi = (b / 16) % 16
        let lo = b % 16
        ota_hex_push(ota_hex_char(hi))
        ota_hex_push(ota_hex_char(lo))
        i = i + 1
    }
    ota_hex_flush(which)
    return 0
}

fn ota_handle_http_event(ev_id int) int {
    if ev_id == 0 {
        ota_log_http_ev(0)
    } else if ev_id == 1 {
        ota_log_http_ev(1)
    } else if ev_id == 2 {
        ota_log_http_ev(2)
    } else if ev_id == 3 {
        ota_log_http_header()
    } else if ev_id == 4 {
        ota_log_http_data(ota_http_data_len())
    } else if ev_id == 5 {
        ota_log_http_ev(5)
    } else if ev_id == 6 {
        ota_log_http_ev(6)
    } else if ev_id == 7 {
        ota_log_http_ev(7)
    }
    return 0
}

fn ota_task_run() int {
    ota_log_task_start()
    ota_log_downloading("https://ota.tab5.local/fw.bin")
    ota_https_begin("https://ota.tab5.local/fw.bin", 1)

    var pumping = 1
    while pumping != 0 {
        let ev = ota_next_http_event()
        if ev < 0 {
            pumping = 0
        } else {
            ota_handle_http_event(ev)
        }
    }

    let ret = ota_https_finish()
    if ret == 0 {
        ota_log_succeed()
        ota_restart()
    } else {
        ota_log_failed()
    }
    ota_delay(100)
    return 0
}

fn ota_app_main() int {
    ota_log_app_start()
    var err = ota_nvs_init()
    if err == 4352 || err == 4353 {
        ota_check_ok(ota_nvs_erase())
        err = ota_nvs_init()
    }
    ota_check_ok(err)

    ota_format_and_print_sha256(0)
    ota_format_and_print_sha256(1)

    ota_check_ok(ota_netif_init())
    ota_check_ok(ota_event_loop_init())
    ota_check_ok(ota_example_connect())
    ota_wifi_set_ps(0)

    ota_spawn_task("ota_example_task", 8192, 5)
    ota_task_run()
    return 0
}

fn main() int {
    ota_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_29_simple_ota",
        "espidf_simple_ota",
        &[
            EspFnSpec::pure("ota_log_app_start", vec![], ResOut::Void),
            EspFnSpec::pure("ota_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("ota_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("ota_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_sha_load", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_sha_byte", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ota_hex_reset", vec![], ResOut::Void),
            EspFnSpec::pure("ota_hex_push", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_hex_flush", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("ota_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("ota_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("ota_wifi_set_ps", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_log_task_start", vec![], ResOut::Void),
            EspFnSpec::pure("ota_log_downloading", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ota_https_begin", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_next_http_event", vec![], ResOut::I32),
            EspFnSpec::pure("ota_log_http_ev", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_log_http_header", vec![], ResOut::Void),
            EspFnSpec::pure("ota_http_data_len", vec![], ResOut::I32),
            EspFnSpec::pure("ota_log_http_data", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ota_https_finish", vec![], ResOut::I32),
            EspFnSpec::pure("ota_log_succeed", vec![], ResOut::Void),
            EspFnSpec::pure("ota_restart", vec![], ResOut::Void),
            EspFnSpec::pure("ota_log_failed", vec![], ResOut::Void),
            EspFnSpec::pure("ota_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_29_simple_ota", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_29_simple_ota", &trip);

    let mock_c = scratch.path().join("mock_simple_ota.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "esp_system.h"
#include "esp_ota_ops.h"
#include "esp_https_ota.h"
#include "nvs_flash.h"
#include "esp_wifi.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static int g_scenario = 0;
static int g_nvs_calls = 0;
static const esp_partition_t g_running_part = { .address = 0x10000, .size = 0x180000, .type = ESP_PARTITION_TYPE_APP };
static uint8_t g_sha_buf[32];
static char g_hex_buf[65];
static int g_hex_len = 0;

typedef struct {
    esp_http_client_event_id_t id;
    const char *hk;
    const char *hv;
    int dlen;
} HttpEv;

static const HttpEv kOkEvs[] = {
    { HTTP_EVENT_ON_CONNECTED, NULL, NULL, 0 },
    { HTTP_EVENT_HEADER_SENT, NULL, NULL, 0 },
    { HTTP_EVENT_ON_HEADER, "Content-Type", "application/octet-stream", 0 },
    { HTTP_EVENT_ON_HEADER, "Content-Length", "1048576", 0 },
    { HTTP_EVENT_ON_DATA, NULL, NULL, 4096 },
    { HTTP_EVENT_ON_DATA, NULL, NULL, 2048 },
    { HTTP_EVENT_ON_FINISH, NULL, NULL, 0 },
    { HTTP_EVENT_DISCONNECTED, NULL, NULL, 0 },
};
static const HttpEv kFailEvs[] = {
    { HTTP_EVENT_ON_CONNECTED, NULL, NULL, 0 },
    { HTTP_EVENT_REDIRECT, NULL, NULL, 0 },
    { HTTP_EVENT_ERROR, NULL, NULL, 0 },
    { HTTP_EVENT_DISCONNECTED, NULL, NULL, 0 },
};
static int g_ev_pos = 0;
static HttpEv g_cur_ev;

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_scenario == 0 && g_nvs_calls == 1) {
        printf("nvs_init()->NO_FREE_PAGES\n");
        return ESP_ERR_NVS_NO_FREE_PAGES;
    }
    printf("nvs_init()->OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("nvs_erase()->OK\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("connect()\n"); return ESP_OK; }
esp_err_t esp_wifi_set_ps(int type) { printf("wifi_set_ps(%d)\n", type); return ESP_OK; }
esp_err_t esp_crt_bundle_attach(void *conf) { (void)conf; return ESP_OK; }
const esp_partition_t *esp_ota_get_running_partition(void) { return &g_running_part; }
esp_err_t esp_partition_get_sha256(const esp_partition_t *p, uint8_t *out) {
    uint8_t seed = (p->address == ESP_BOOTLOADER_OFFSET) ? 0x1Au : 0xA5u;
    for (int i = 0; i < 32; ++i) {
        out[i] = (uint8_t)((seed + (uint8_t)(i * 17)) ^ (uint8_t)(i * 5));
    }
    return ESP_OK;
}
void esp_restart(void) { printf("esp_restart()\n"); }
void vTaskDelay(uint32_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
#ifdef OFFICIAL_DRIVER
    longjmp(g_done_jmp, 1);
#endif
}
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    printf("task_create(%s,stack=%u,prio=%d)\n", name, (unsigned)stack, prio);
    if (fn) fn(arg);
    return 1;
}
esp_err_t esp_https_ota(const esp_https_ota_config_t *cfg) {
    const esp_http_client_config_t *hc = cfg->http_config;
    printf("https_ota(url=%s,ka=%d,crt=%d)\n", hc->url, hc->keep_alive_enable ? 1 : 0, hc->crt_bundle_attach != NULL ? 1 : 0);
    const HttpEv *evs = (g_scenario == 0) ? kOkEvs : kFailEvs;
    int cnt = (g_scenario == 0) ? (int)(sizeof(kOkEvs) / sizeof(kOkEvs[0])) : (int)(sizeof(kFailEvs) / sizeof(kFailEvs[0]));
    for (int i = 0; i < cnt; ++i) {
        esp_http_client_event_t e = {
            .event_id = evs[i].id,
            .header_key = evs[i].hk,
            .header_value = evs[i].hv,
            .data_len = evs[i].dlen,
        };
        if (hc->event_handler) hc->event_handler(&e);
    }
    return (g_scenario == 0) ? ESP_OK : ESP_FAIL;
}

// Auto FFI hooks
void ota_log_app_start(void) { printf("I simple_ota_example: OTA example app_main start\n"); }
int32_t ota_nvs_init(void) { return nvs_flash_init(); }
int32_t ota_nvs_erase(void) { return nvs_flash_erase(); }
void ota_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void ota_sha_load(int32_t which) {
    esp_partition_t boot = { .address = ESP_BOOTLOADER_OFFSET, .size = ESP_PARTITION_TABLE_OFFSET, .type = ESP_PARTITION_TYPE_APP };
    esp_partition_get_sha256(which == 0 ? &boot : esp_ota_get_running_partition(), g_sha_buf);
}
int32_t ota_sha_byte(int32_t i) { return (int32_t)g_sha_buf[i & 31]; }
void ota_hex_reset(void) { g_hex_len = 0; }
void ota_hex_push(int32_t ch) { if (g_hex_len < 64) g_hex_buf[g_hex_len++] = (char)ch; }
void ota_hex_flush(int32_t which) {
    g_hex_buf[g_hex_len] = '\0';
    const char *lbl = (which == 0) ? "SHA-256 for bootloader: " : "SHA-256 for current firmware: ";
    printf("I simple_ota_example: %s %s\n", lbl, g_hex_buf);
}
int32_t ota_netif_init(void) { return esp_netif_init(); }
int32_t ota_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t ota_example_connect(void) { return example_connect(); }
void ota_wifi_set_ps(int32_t t) { (void)esp_wifi_set_ps(t); }
void ota_spawn_task(const uint8_t *s, uint64_t n, int32_t stack, int32_t prio) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, stack, prio);
}
void ota_log_task_start(void) { printf("I simple_ota_example: Starting OTA example task\n"); }
void ota_log_downloading(const uint8_t *s, uint64_t n) {
    printf("I simple_ota_example: Attempting to download update from %.*s\n", (int)n, (const char *)s);
}
void ota_https_begin(const uint8_t *s, uint64_t n, int32_t ka) {
    g_ev_pos = 0;
    printf("https_ota(url=%.*s,ka=%d,crt=1)\n", (int)n, (const char *)s, ka);
}
int32_t ota_next_http_event(void) {
    const HttpEv *evs = (g_scenario == 0) ? kOkEvs : kFailEvs;
    int cnt = (g_scenario == 0) ? (int)(sizeof(kOkEvs) / sizeof(kOkEvs[0])) : (int)(sizeof(kFailEvs) / sizeof(kFailEvs[0]));
    if (g_ev_pos >= cnt) return -1;
    g_cur_ev = evs[g_ev_pos++];
    return (int32_t)g_cur_ev.id;
}
void ota_log_http_ev(int32_t id) {
    static const char *kNames[8] = {
        "HTTP_EVENT_ERROR", "HTTP_EVENT_ON_CONNECTED", "HTTP_EVENT_HEADER_SENT", "HTTP_EVENT_ON_HEADER",
        "HTTP_EVENT_ON_DATA", "HTTP_EVENT_ON_FINISH", "HTTP_EVENT_DISCONNECTED", "HTTP_EVENT_REDIRECT"
    };
    printf("D simple_ota_example: %s\n", kNames[id & 7]);
}
void ota_log_http_header(void) {
    printf("D simple_ota_example: HTTP_EVENT_ON_HEADER, key=%s, value=%s\n", g_cur_ev.hk, g_cur_ev.hv);
}
int32_t ota_http_data_len(void) { return g_cur_ev.dlen; }
void ota_log_http_data(int32_t len) { printf("D simple_ota_example: HTTP_EVENT_ON_DATA, len=%d\n", len); }
int32_t ota_https_finish(void) { return (g_scenario == 0) ? ESP_OK : ESP_FAIL; }
void ota_log_succeed(void) { printf("I simple_ota_example: OTA Succeed, Rebooting...\n"); }
void ota_restart(void) { esp_restart(); }
void ota_log_failed(void) { printf("E simple_ota_example: Firmware upgrade failed\n"); }
void ota_delay(int32_t ticks) { printf("delay(%d)\n", ticks); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_nvs_calls = 0; g_ev_pos = 0;
        printf("=== SCENARIO %d ===\n", sc);
        if (setjmp(g_done_jmp) == 0) {
            app_main();
        }
    }
    return 0;
}
#else
extern int32_t ota_app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_nvs_calls = 0; g_ev_pos = 0;
        printf("=== SCENARIO %d ===\n", sc);
        (void)ota_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_ota_app_main(void);
int32_t ota_app_main(void) { return fn_ota_app_main().value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-Dasm=__asm__",
            "-DCONFIG_EXAMPLE_USE_CERT_BUNDLE=1",
            "-DCONFIG_EXAMPLE_CONNECT_WIFI=1",
            "-DCONFIG_EXAMPLE_FIRMWARE_UPGRADE_URL=\"https://ota.tab5.local/fw.bin\"",
        ],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official simple_ota");
    assert_eq!(aas_out, off_out, "AA2C-std != Official simple_ota");
    assert_eq!(ra_out, off_out, "RA2C != Official simple_ota");
    assert!(
        off_out.contains("SHA-256 for bootloader:")
            && off_out.contains("HTTP_EVENT_ON_DATA, len=4096")
            && off_out.contains("esp_restart()")
            && off_out.contains("Firmware upgrade failed")
    );

    println!(
        "[T7-29 ota/simple_ota] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 7 — EXAMPLE 30: `system/console/basic/main/console_example_main.c`
// ESP32-P4 USB-Serial-JTAG Console REPL + FATFS Wear-Levelling History (Tab5 Match)
// ============================================================================
#[test]
fn t7_30_espidf_console_basic_parity() {
    let scratch = ScratchDir::new("t7_console_basic");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("system/console/basic/main/console_example_main.c");
    assert!(official_c.is_file(), "official console_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NOT_FOUND 0x105
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(76); } while (0)
const char *esp_err_to_name(esp_err_t e);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_console.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_system.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct {
    const char *prompt;
    size_t max_cmdline_length;
    const char *history_save_path;
} esp_console_repl_config_t;
typedef struct { int usb_jtag; } esp_console_dev_usb_serial_jtag_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 256, .history_save_path = NULL }
#define ESP_CONSOLE_DEV_USB_SERIAL_JTAG_CONFIG_DEFAULT() { .usb_jtag = 1 }
esp_err_t esp_console_register_help_command(void);
esp_err_t esp_console_new_repl_usb_serial_jtag(const esp_console_dev_usb_serial_jtag_config_t *hw,
                                               const esp_console_repl_config_t *cfg,
                                               esp_console_repl_t **ret_repl);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_vfs_dev.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_vfs_fat.h"),
        r#"#pragma once
#include <stdbool.h>
#include "esp_system.h"
typedef int32_t wl_handle_t;
typedef struct { int max_files; bool format_if_mount_failed; } esp_vfs_fat_mount_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base_path, const char *partition_label,
                                           const esp_vfs_fat_mount_config_t *mount_cfg, wl_handle_t *wl_handle);
"#,
    ).unwrap();
    fs::write(mock_inc.join("nvs.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        "#pragma once\n#include \"esp_system.h\"\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x1100\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1101\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("cmd_system.h"),
        "#pragma once\nvoid register_system_common(void);\nvoid register_system_light_sleep(void);\nvoid register_system_deep_sleep(void);\n",
    ).unwrap();
    fs::write(mock_inc.join("cmd_wifi.h"), "#pragma once\nvoid register_wifi(void);\n").unwrap();
    fs::write(mock_inc.join("cmd_nvs.h"), "#pragma once\nvoid register_nvs(void);\n").unwrap();

    let auto_src = r#"
fn console_init_nvs() int {
    var err = con_nvs_init()
    if err == 4352 || err == 4353 {
        con_check_ok(con_nvs_erase())
        err = con_nvs_init()
    }
    con_check_ok(err)
    return 0
}

fn console_init_fs() int {
    let err = con_fat_mount("/data", "storage", 4, 1)
    if err != 0 {
        con_log_fat_err(err)
        return err
    }
    return 0
}

fn console_app_main() int {
    console_init_nvs()
    console_init_fs()
    con_log_history_enabled()

    con_reg_help()
    con_reg_sys_common()
    con_reg_sys_light_sleep()
    con_reg_sys_deep_sleep()
    con_reg_wifi()
    con_reg_nvs()

    let repl = con_new_repl_usb_jtag("esp32p4>", 256, "/data/history.txt")
    con_check_ok(con_start_repl(repl))
    return 0
}

fn main() int {
    console_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t7_30_console_basic",
        "espidf_console_basic",
        &[
            EspFnSpec::pure("con_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("con_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("con_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("con_fat_mount", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("con_log_fat_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("con_log_history_enabled", vec![], ResOut::Void),
            EspFnSpec::pure("con_reg_help", vec![], ResOut::Void),
            EspFnSpec::pure("con_reg_sys_common", vec![], ResOut::Void),
            EspFnSpec::pure("con_reg_sys_light_sleep", vec![], ResOut::Void),
            EspFnSpec::pure("con_reg_sys_deep_sleep", vec![], ResOut::Void),
            EspFnSpec::pure("con_reg_wifi", vec![], ResOut::Void),
            EspFnSpec::pure("con_reg_nvs", vec![], ResOut::Void),
            EspFnSpec::pure("con_new_repl_usb_jtag", vec![ResKind::ViewText, ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("con_start_repl", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t7_30_console_basic", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t7_30_console_basic", &trip);

    let mock_c = scratch.path().join("mock_console_basic.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_system.h"
#include "esp_console.h"
#include "esp_vfs_fat.h"
#include "nvs_flash.h"
#include "cmd_system.h"
#include "cmd_wifi.h"
#include "cmd_nvs.h"

static int g_scenario = 0;
static int g_nvs_calls = 0;
static esp_console_repl_t g_repl_obj = { .id = 7 };

const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_ERR_NOT_FOUND) return "ESP_ERR_NOT_FOUND";
    return "ESP_ERR_UNKNOWN";
}
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_scenario == 0 && g_nvs_calls == 1) {
        printf("nvs_init()->NEW_VER\n");
        return ESP_ERR_NVS_NEW_VERSION_FOUND;
    }
    printf("nvs_init()->OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("nvs_erase()->OK\n"); return ESP_OK; }
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *bp, const char *lbl, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl) {
    printf("fat_mount(path=%s,lbl=%s,max=%d,fmt=%d)\n", bp, lbl, cfg->max_files, cfg->format_if_mount_failed ? 1 : 0);
    if (g_scenario == 1) return ESP_ERR_NOT_FOUND;
    if (wl) *wl = 3;
    return ESP_OK;
}
esp_err_t esp_console_register_help_command(void) { printf("reg_cmd(help)\n"); return ESP_OK; }
void register_system_common(void) { printf("reg_cmd(system_common)\n"); }
void register_system_light_sleep(void) { printf("reg_cmd(light_sleep)\n"); }
void register_system_deep_sleep(void) { printf("reg_cmd(deep_sleep)\n"); }
void register_wifi(void) { printf("reg_cmd(wifi)\n"); }
void register_nvs(void) { printf("reg_cmd(nvs)\n"); }
esp_err_t esp_console_new_repl_usb_serial_jtag(const esp_console_dev_usb_serial_jtag_config_t *hw,
                                               const esp_console_repl_config_t *cfg,
                                               esp_console_repl_t **ret_repl) {
    printf("new_repl_usb_jtag(hw=%d,prompt=%s,max=%zu,hist=%s)\n",
           hw->usb_jtag, cfg->prompt, cfg->max_cmdline_length, cfg->history_save_path ? cfg->history_save_path : "(none)");
    *ret_repl = &g_repl_obj;
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    printf("start_repl(id=%d)\n", repl ? repl->id : -1);
    return ESP_OK;
}

// Auto FFI hooks
int32_t con_nvs_init(void) { return nvs_flash_init(); }
int32_t con_nvs_erase(void) { return nvs_flash_erase(); }
void con_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t con_fat_mount(const uint8_t *bp, uint64_t bn, const uint8_t *lbl, uint64_t ln, int32_t max_f, int32_t fmt) {
    char b0[64], b1[64];
    size_t c0 = bn < 63 ? (size_t)bn : 63; memcpy(b0, bp, c0); b0[c0] = '\0';
    size_t c1 = ln < 63 ? (size_t)ln : 63; memcpy(b1, lbl, c1); b1[c1] = '\0';
    esp_vfs_fat_mount_config_t cfg = { .max_files = max_f, .format_if_mount_failed = fmt != 0 };
    wl_handle_t wl = 0;
    return esp_vfs_fat_spiflash_mount_rw_wl(b0, b1, &cfg, &wl);
}
void con_log_fat_err(int32_t e) { printf("E example: Failed to mount FATFS (%s)\n", esp_err_to_name(e)); }
void con_log_history_enabled(void) { printf("I example: Command history enabled\n"); }
void con_reg_help(void) { (void)esp_console_register_help_command(); }
void con_reg_sys_common(void) { register_system_common(); }
void con_reg_sys_light_sleep(void) { register_system_light_sleep(); }
void con_reg_sys_deep_sleep(void) { register_system_deep_sleep(); }
void con_reg_wifi(void) { register_wifi(); }
void con_reg_nvs(void) { register_nvs(); }
int32_t con_new_repl_usb_jtag(const uint8_t *pr, uint64_t pn, int32_t max_len, const uint8_t *hist, uint64_t hn) {
    char pb[64], hb[64];
    size_t pc = pn < 63 ? (size_t)pn : 63; memcpy(pb, pr, pc); pb[pc] = '\0';
    size_t hc = hn < 63 ? (size_t)hn : 63; memcpy(hb, hist, hc); hb[hc] = '\0';
    esp_console_dev_usb_serial_jtag_config_t hw = ESP_CONSOLE_DEV_USB_SERIAL_JTAG_CONFIG_DEFAULT();
    esp_console_repl_config_t cfg = ESP_CONSOLE_REPL_CONFIG_DEFAULT();
    cfg.prompt = pb;
    cfg.max_cmdline_length = (size_t)max_len;
    cfg.history_save_path = hb;
    esp_console_repl_t *r = NULL;
    ESP_ERROR_CHECK(esp_console_new_repl_usb_serial_jtag(&hw, &cfg, &r));
    return r ? r->id : -1;
}
int32_t con_start_repl(int32_t id) {
    esp_console_repl_t tmp = { .id = id };
    return esp_console_start_repl(&tmp);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_nvs_calls = 0;
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t console_app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_nvs_calls = 0;
        printf("=== SCENARIO %d ===\n", sc);
        (void)console_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"extern a2x_result fn_console_app_main(void);
int32_t console_app_main(void) { return fn_console_app_main().value; }
"#,
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_IDF_TARGET=\"esp32p4\"",
            "-DSOC_USB_SERIAL_JTAG_SUPPORTED=1",
            "-DCONFIG_ESP_CONSOLE_SECONDARY_NONE=1",
            "-DCONFIG_CONSOLE_STORE_HISTORY=1",
            "-DCONFIG_CONSOLE_MAX_COMMAND_LINE_LENGTH=256",
            "-DSOC_LIGHT_SLEEP_SUPPORTED=1",
            "-DSOC_DEEP_SLEEP_SUPPORTED=1",
            "-DCONFIG_ESP_HOST_WIFI_ENABLED=1",
            "-DCONFIG_ESP_CONSOLE_USB_SERIAL_JTAG=1",
        ],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bin"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bin"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bin"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "AA2C-opt != Official console_basic");
    assert_eq!(aas_out, off_out, "AA2C-std != Official console_basic");
    assert_eq!(ra_out, off_out, "RA2C != Official console_basic");
    assert!(
        off_out.contains("prompt=esp32p4>")
            && off_out.contains("Failed to mount FATFS (ESP_ERR_NOT_FOUND)")
            && off_out.contains("start_repl(id=7)")
    );

    println!(
        "[T7-30 console/basic] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
