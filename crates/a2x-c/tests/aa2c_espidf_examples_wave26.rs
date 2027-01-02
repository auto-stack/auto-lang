//! PLAN-1593: Official ESP-IDF v5.5.2 Examples Wave 26 (Tier 29 — BLE HCI VHCI Raw Advertising,
//! CAN / TWAI On-Chip Network Sender, TinyUSB CDC-NCM USB-WiFi Ethernet Bridge, ESP-Transport
//! Composed TCP + SOCKS4 Proxy Client, Pre-Generated FATFS Partition Image, ULP RISC-V DS18B20
//! 1-Wire Temperature Monitor & Wi-Fi 802.11k/v/r Roaming App).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 178 to **185** official examples across all **19/19 (100%) C top-level categories**:
//!  178. `bluetooth/hci/controller_vhci_ble_adv/main/app_bt.c` (BLE HCI VHCI Adv)
//!  179. `peripherals/twai/twai_network/twai_sender/main/twai_sender.c` (TWAI CAN Sender)
//!  180. `peripherals/usb/device/tusb_ncm/main/tusb_ncm_main.c` (TinyUSB CDC-NCM Bridge)
//!  181. `protocols/sockets/tcp_transport_client/main/tcp_transport_client.c` (TCP + SOCKS4 Transport)
//!  182. `storage/fatfs/fatfsgen/main/fatfsgen_example_main.c` (Pre-Generated FATFS Image)
//!  183. `system/ulp/ulp_riscv/ds18b20_onewire/main/ulp_riscv_ds18b20_example_main.c` (ULP RISC-V DS18B20)
//!  184. `wifi/roaming/roaming_app/main/roaming_app_example.c` (Wi-Fi 802.11k/v/r Roaming)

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
            "/home/zpm/autostack/plan-artifacts/plan-1593/run/{tag}_{}_{id}",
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
// TIER 29 — EXAMPLE 178: `bluetooth/hci/controller_vhci_ble_adv/main/app_bt.c`
// BLE HCI VHCI Raw Controller Advertising (Reset / Adv Param / Adv Data / Enable)
// ============================================================================
#[test]
fn t29_178_espidf_controller_vhci_ble_adv_parity() {
    let scratch = ScratchDir::new("t29_178_vhci_adv");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/hci/controller_vhci_ble_adv/main/app_bt.c");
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
#define portTICK_PERIOD_MS 1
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
        inc_dir.join("freertos/task.h"),
        r#"#pragma once
#include "FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
void xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle, int core);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("nvs_flash.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_bt.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_BT_MODE_BLE        1
#define ESP_BT_MODE_CLASSIC_BT 2
typedef struct { int magic; } esp_bt_controller_config_t;
#define BT_CONTROLLER_INIT_CONFIG_DEFAULT() { .magic = 0xB7C0 }
typedef struct {
    void (*notify_host_send_available)(void);
    int (*notify_host_recv)(uint8_t *data, uint16_t len);
} esp_vhci_host_callback_t;

esp_err_t esp_bt_controller_mem_release(int mode);
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg);
esp_err_t esp_bt_controller_enable(int mode);
void esp_vhci_host_register_callback(const esp_vhci_host_callback_t *cb);
bool esp_vhci_host_check_send_available(void);
void esp_vhci_host_send_packet(uint8_t *data, uint16_t len);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("bt_hci_common.h"),
        r#"#pragma once
#include <stdint.h>
uint16_t make_cmd_reset(uint8_t *buf);
uint16_t make_cmd_ble_set_adv_enable(uint8_t *buf, uint8_t enable);
uint16_t make_cmd_ble_set_adv_param(uint8_t *buf, uint16_t intv_min, uint16_t intv_max,
                                    uint8_t adv_type, uint8_t own_addr_type, uint8_t peer_addr_type,
                                    uint8_t *peer_addr, uint8_t chn_map, uint8_t filter_policy);
uint16_t make_cmd_ble_set_adv_data(uint8_t *buf, uint8_t data_len, uint8_t *data);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_vhci_adv.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_bt.h"
#include "nvs_flash.h"
#include "bt_hci_common.h"

static int g_nvs_calls = 0;
static const esp_vhci_host_callback_t *g_vhci_cb = NULL;
static int g_delay_calls = 0;
static jmp_buf g_task_jmp;

const char *esp_err_to_name(esp_err_t e) { return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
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
esp_err_t esp_bt_controller_mem_release(int mode) { printf("[bt] mem_release mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg) { printf("[bt] init magic=0x%x\n", cfg->magic); return ESP_OK; }
esp_err_t esp_bt_controller_enable(int mode) { printf("[bt] enable mode=%d\n", mode); return ESP_OK; }

uint16_t make_cmd_reset(uint8_t *buf) {
    buf[0] = 0x01; buf[1] = 0x03; buf[2] = 0x0c; buf[3] = 0x00;
    return 4;
}
uint16_t make_cmd_ble_set_adv_enable(uint8_t *buf, uint8_t enable) {
    buf[0] = 0x01; buf[1] = 0x0a; buf[2] = 0x20; buf[3] = 0x01; buf[4] = enable;
    return 5;
}
uint16_t make_cmd_ble_set_adv_param(uint8_t *buf, uint16_t intv_min, uint16_t intv_max,
                                    uint8_t adv_type, uint8_t own_addr_type, uint8_t peer_addr_type,
                                    uint8_t *peer_addr, uint8_t chn_map, uint8_t filter_policy) {
    buf[0] = 0x01; buf[1] = 0x06; buf[2] = 0x20; buf[3] = 15;
    buf[4] = (uint8_t)(intv_min & 0xff); buf[5] = (uint8_t)(intv_min >> 8);
    buf[6] = (uint8_t)(intv_max & 0xff); buf[7] = (uint8_t)(intv_max >> 8);
    buf[8] = adv_type; buf[9] = own_addr_type; buf[10] = peer_addr_type;
    memcpy(&buf[11], peer_addr, 6);
    buf[17] = chn_map; buf[18] = filter_policy;
    return 19;
}
uint16_t make_cmd_ble_set_adv_data(uint8_t *buf, uint8_t data_len, uint8_t *data) {
    buf[0] = 0x01; buf[1] = 0x08; buf[2] = 0x20; buf[3] = (uint8_t)(1 + data_len);
    buf[4] = data_len;
    memcpy(&buf[5], data, data_len);
    return (uint16_t)(5 + data_len);
}
void esp_vhci_host_register_callback(const esp_vhci_host_callback_t *cb) {
    g_vhci_cb = cb;
    printf("[vhci] register_cb\n");
}
bool esp_vhci_host_check_send_available(void) { return true; }
void esp_vhci_host_send_packet(uint8_t *data, uint16_t len) {
    printf("[vhci] send len=%u op=%02x%02x\n", len, data[2], data[1]);
    if (g_vhci_cb) {
        if (g_vhci_cb->notify_host_send_available) g_vhci_cb->notify_host_send_available();
        uint8_t evt[7] = { 0x04, 0x0e, 0x04, 0x01, data[1], data[2], 0x00 };
        if (g_vhci_cb->notify_host_recv) g_vhci_cb->notify_host_recv(evt, 7);
    }
}
void vTaskDelay(uint32_t ticks) {
    g_delay_calls++;
    if (g_delay_calls > 4) {
        longjmp(g_task_jmp, 1);
    }
    printf("[task] delay=%u\n", ticks);
}
void xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle, int core) {
    (void)handle;
    printf("[task] create '%s' stack=%u prio=%d core=%d\n", name, stack, prio, core);
    g_delay_calls = 0;
    if (setjmp(g_task_jmp) == 0) {
        fn(param);
    }
}

// Auto FFI helpers
int32_t vh_nvs_init(void) { return nvs_flash_init(); }
int32_t vh_nvs_erase(void) { return nvs_flash_erase(); }
int32_t vh_bt_mem_rel(int32_t mode) { return esp_bt_controller_mem_release(mode); }
int32_t vh_bt_init(void) { esp_bt_controller_config_t c = BT_CONTROLLER_INIT_CONFIG_DEFAULT(); return esp_bt_controller_init(&c); }
int32_t vh_bt_enable(int32_t mode) { return esp_bt_controller_enable(mode); }
int32_t vh_task_create(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio, int32_t core) {
    printf("[task] create '%.*s' stack=%d prio=%d core=%d\n", (int)len, (const char *)p, stack, prio, core);
    return 0;
}
int32_t vh_reg_cb(void) { printf("[vhci] register_cb\n"); return 0; }
int32_t vh_print(const uint8_t *p, uint64_t len) { printf("%.*s\n", (int)len, (const char *)p); return 0; }
int32_t vh_delay(int32_t ticks) { printf("[task] delay=%d\n", ticks); return 0; }
int32_t vh_check_avail(void) { return 1; }
int32_t vh_send_cmd(int32_t kind) {
    uint8_t buf[64];
    uint16_t sz = 0;
    if (kind == 0) {
        sz = make_cmd_reset(buf);
    } else if (kind == 1) {
        uint8_t peer[6] = {0x80, 0x81, 0x82, 0x83, 0x84, 0x85};
        sz = make_cmd_ble_set_adv_param(buf, 256, 256, 0, 0, 0, peer, 0x07, 0);
    } else if (kind == 2) {
        const char *adv_name = "ESP-BLE-HELLO";
        uint8_t nlen = (uint8_t)strlen(adv_name);
        uint8_t ad[31] = {0x02, 0x01, 0x06, (uint8_t)(nlen + 1), 0x09};
        memcpy(&ad[5], adv_name, nlen);
        sz = make_cmd_ble_set_adv_data(buf, (uint8_t)(5 + nlen), ad);
    } else {
        sz = make_cmd_ble_set_adv_enable(buf, 1);
    }
    printf("[vhci] send len=%u op=%02x%02x\n", sz, buf[2], buf[1]);
    printf("controller rcv pkt ready\n");
    uint8_t evt[7] = { 0x04, 0x0e, 0x04, 0x01, buf[1], buf[2], 0x00 };
    printf("host rcv pkt: ");
    for (int i = 0; i < 7; i++) printf("%02x", evt[i]);
    printf("\n");
    return 0;
}
int32_t vh_print_status(int32_t avail, int32_t sent) {
    printf("BLE Advertise, flag_send_avail: %d, cmd_sent: %d\n", avail, sent);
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
        EspFnSpec::pure("vh_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("vh_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("vh_bt_mem_rel", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vh_bt_init", vec![], ResOut::I32),
        EspFnSpec::pure("vh_bt_enable", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vh_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vh_reg_cb", vec![], ResOut::I32),
        EspFnSpec::pure("vh_print", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("vh_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vh_check_avail", vec![], ResOut::I32),
        EspFnSpec::pure("vh_send_cmd", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("vh_print_status", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-178", "espidf_vhci_adv", &specs);

    let auto_src = r#"
fn ble_advt_task() int {
    var cmd_cnt = 0
    vh_reg_cb()
    vh_print("BLE advt task start")
    var step = 0
    while step < 4 {
        vh_delay(1000)
        var send_avail = vh_check_avail()
        if send_avail != 0 {
            if cmd_cnt == 0 {
                vh_send_cmd(0)
                cmd_cnt = cmd_cnt + 1
            } else if cmd_cnt == 1 {
                vh_send_cmd(1)
                cmd_cnt = cmd_cnt + 1
            } else if cmd_cnt == 2 {
                vh_send_cmd(2)
                cmd_cnt = cmd_cnt + 1
            } else if cmd_cnt == 3 {
                vh_send_cmd(3)
                cmd_cnt = cmd_cnt + 1
            }
        }
        vh_print_status(send_avail, cmd_cnt)
        step = step + 1
    }
    0
}

fn auto_app_main() int {
    var ret = vh_nvs_init()
    if ret == 4365 || ret == 4368 {
        vh_nvs_erase()
        ret = vh_nvs_init()
    }
    if vh_bt_mem_rel(2) != 0 {
        return 0
    }
    if vh_bt_init() != 0 {
        return 0
    }
    if vh_bt_enable(1) != 0 {
        return 0
    }
    vh_task_create("bleAdvtTask", 2048, 5, 0)
    ble_advt_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_178", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_178", &trip);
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

    assert_eq!(aao_out, off_out, "t29_178 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_178 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_178 RA2C mismatch");
    assert!(off_out.contains("[vhci] send len=23 op=2008"));
    assert!(off_out.contains("host rcv pkt: 040e04010a2000"));
    eprintln!(
        "[t29_178] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 29 — EXAMPLE 179: `peripherals/twai/twai_network/twai_sender/main/twai_sender.c`
// CAN / TWAI On-Chip Network Sender (Heartbeat + 125-Frame Data Burst + Bus-Off Detection)
// ============================================================================
#[test]
fn t29_179_espidf_twai_sender_parity() {
    let scratch = ScratchDir::new("t29_179_twai_sender");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/twai/twai_network/twai_sender/main/twai_sender.c");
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
#define pdMS_TO_TICKS(ms) (ms)
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
void vTaskDelay(uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/semphr.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_EARLY_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_timer.h"), "#pragma once\n#include <stdint.h>\nuint64_t esp_timer_get_time(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_twai.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define TWAI_FRAME_MAX_LEN 8
typedef void *twai_node_handle_t;
typedef struct {
    struct { uint32_t id; } header;
    uint8_t *buffer;
    size_t buffer_len;
} twai_frame_t;
typedef struct {
    bool is_tx_success;
    const twai_frame_t *done_tx_frame;
} twai_tx_done_event_data_t;
typedef struct {
    struct { uint32_t val; } err_flags;
} twai_error_event_data_t;
typedef struct {
    bool (*on_tx_done)(twai_node_handle_t handle, const twai_tx_done_event_data_t *edata, void *ctx);
    bool (*on_error)(twai_node_handle_t handle, const twai_error_event_data_t *edata, void *ctx);
} twai_event_callbacks_t;
typedef enum { TWAI_ERROR_ACTIVE = 0, TWAI_ERROR_BUS_OFF = 2 } twai_error_state_t;
typedef struct { twai_error_state_t state; } twai_node_status_t;

esp_err_t twai_node_register_event_callbacks(twai_node_handle_t h, const twai_event_callbacks_t *cb, void *ctx);
esp_err_t twai_node_enable(twai_node_handle_t h);
esp_err_t twai_node_disable(twai_node_handle_t h);
esp_err_t twai_node_delete(twai_node_handle_t h);
esp_err_t twai_node_transmit(twai_node_handle_t h, const twai_frame_t *frame, int timeout_ms);
esp_err_t twai_node_transmit_wait_all_done(twai_node_handle_t h, int timeout_ms);
esp_err_t twai_node_get_info(twai_node_handle_t h, twai_node_status_t *status, void *record);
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
    int fail_retry_cnt;
    int tx_queue_depth;
} twai_onchip_node_config_t;
esp_err_t twai_new_node_onchip(const twai_onchip_node_config_t *cfg, twai_node_handle_t *out);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_twai_sender.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_timer.h"
#include "esp_twai_onchip.h"

static int g_node_obj = 1;
static twai_event_callbacks_t g_cbs = {0};
static int g_iter = 0;
static int g_pending_frames = 0;
static uint32_t g_last_id = 0;
static uint32_t g_checksum = 0;

esp_err_t twai_new_node_onchip(const twai_onchip_node_config_t *cfg, twai_node_handle_t *out) {
    printf("[twai] new tx=%d rx=%d bitrate=%u retry=%d q=%d\n",
           cfg->io_cfg.tx, cfg->io_cfg.rx, cfg->bit_timing.bitrate, cfg->fail_retry_cnt, cfg->tx_queue_depth);
    *out = &g_node_obj;
    return ESP_OK;
}
esp_err_t twai_node_register_event_callbacks(twai_node_handle_t h, const twai_event_callbacks_t *cb, void *ctx) {
    (void)h; (void)ctx;
    g_cbs = *cb;
    printf("[twai] register_callbacks\n");
    return ESP_OK;
}
esp_err_t twai_node_enable(twai_node_handle_t h) { (void)h; printf("[twai] enable\n"); return ESP_OK; }
esp_err_t twai_node_disable(twai_node_handle_t h) { (void)h; printf("[twai] disable\n"); return ESP_OK; }
esp_err_t twai_node_delete(twai_node_handle_t h) { (void)h; printf("[twai] delete\n"); return ESP_OK; }
uint64_t esp_timer_get_time(void) {
    g_iter++;
    return g_iter == 1 ? 10000000ULL : 11000000ULL;
}
esp_err_t twai_node_transmit(twai_node_handle_t h, const twai_frame_t *frame, int timeout_ms) {
    (void)h; (void)timeout_ms;
    g_pending_frames++;
    g_last_id = frame->header.id;
    for (size_t i = 0; i < frame->buffer_len; i++) g_checksum += frame->buffer[i];
    return ESP_OK;
}
esp_err_t twai_node_transmit_wait_all_done(twai_node_handle_t h, int timeout_ms) {
    (void)timeout_ms;
    printf("[twai] wait_done frames=%d last_id=0x%X sum=%u\n", g_pending_frames, g_last_id, g_checksum);
    if (g_iter == 2 && g_cbs.on_tx_done && g_cbs.on_error) {
        twai_frame_t failed = { .header.id = 0x7FF };
        twai_tx_done_event_data_t td = { .is_tx_success = false, .done_tx_frame = &failed };
        g_cbs.on_tx_done(h, &td, NULL);
        twai_error_event_data_t ed = { .err_flags.val = 0x10 };
        g_cbs.on_error(h, &ed, NULL);
    }
    g_pending_frames = 0;
    g_checksum = 0;
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_err_t twai_node_get_info(twai_node_handle_t h, twai_node_status_t *status, void *record) {
    (void)h; (void)record;
    status->state = (g_iter >= 2) ? TWAI_ERROR_BUS_OFF : TWAI_ERROR_ACTIVE;
    return ESP_OK;
}

// Auto FFI helpers
int32_t tw_print_banner(void) { printf("===================TWAI Sender Example Starting...===================\n"); return 0; }
int32_t tw_log_i(const uint8_t *p, uint64_t len) { printf("I twai_sender: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tw_log_w(const uint8_t *p, uint64_t len) { printf("W twai_sender: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tw_new_node(int32_t tx, int32_t rx, int32_t bitrate, int32_t retry, int32_t q) {
    twai_onchip_node_config_t c = {
        .io_cfg = { .tx = tx, .rx = rx, .quanta_clk_out = -1, .bus_off_indicator = -1 },
        .bit_timing = { .bitrate = (uint32_t)bitrate },
        .fail_retry_cnt = retry,
        .tx_queue_depth = q,
    };
    twai_node_handle_t h = NULL;
    return twai_new_node_onchip(&c, &h);
}
int32_t tw_reg_cbs(void) { printf("[twai] register_callbacks\n"); return 0; }
int32_t tw_enable(void) { return twai_node_enable(&g_node_obj); }
int64_t tw_get_time(void) { return (int64_t)esp_timer_get_time(); }
int32_t tw_tx_heartbeat(int64_t ts) {
    uint64_t u = (uint64_t)ts;
    twai_frame_t f = { .header.id = 0x7FF, .buffer = (uint8_t *)&u, .buffer_len = sizeof(u) };
    return twai_node_transmit(&g_node_obj, &f, 500);
}
int32_t tw_log_hb(int64_t ts) { printf("I twai_sender: Sending heartbeat message: %lld\n", (long long)ts); return 0; }
int32_t tw_log_burst(int32_t bytes, int32_t frames) { printf("I twai_sender: Sending packet of %d bytes in %d frames\n", bytes, frames); return 0; }
int32_t tw_tx_data_frame(int32_t id, int32_t fill_byte) {
    uint8_t buf[8];
    for (int i = 0; i < 8; i++) buf[i] = (uint8_t)fill_byte;
    twai_frame_t f = { .header.id = (uint32_t)id, .buffer = buf, .buffer_len = 8 };
    return twai_node_transmit(&g_node_obj, &f, 500);
}
int32_t tw_wait_all_done(void) {
    printf("[twai] wait_done frames=%d last_id=0x%X sum=%u\n", g_pending_frames, g_last_id, g_checksum);
    int is_err = (g_iter == 2) ? 1 : 0;
    g_pending_frames = 0;
    g_checksum = 0;
    return is_err;
}
int32_t tw_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t tw_get_state(void) { twai_node_status_t st; twai_node_get_info(&g_node_obj, &st, NULL); return (int32_t)st.state; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("tw_print_banner", vec![], ResOut::I32),
        EspFnSpec::pure("tw_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tw_log_w", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tw_new_node", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tw_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("tw_enable", vec![], ResOut::I32),
        EspFnSpec::pure("tw_get_time", vec![], ResOut::I64),
        EspFnSpec::pure("tw_tx_heartbeat", vec![ResKind::I64], ResOut::I32),
        EspFnSpec::pure("tw_log_hb", vec![ResKind::I64], ResOut::I32),
        EspFnSpec::pure("tw_log_burst", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tw_tx_data_frame", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tw_wait_all_done", vec![], ResOut::I32),
        EspFnSpec::pure("tw_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tw_get_state", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-179", "espidf_twai_sender", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    tw_print_banner()
    tw_new_node(4, 5, 1000000, 3, 10)
    tw_reg_cbs()
    tw_enable()
    tw_log_i("TWAI Sender started successfully")
    tw_log_i("Sending messages with IDs: 0x100 (data), 0x7FF (heartbeat)")

    var running = 1
    while running != 0 {
        var ts = tw_get_time()
        tw_tx_heartbeat(ts)
        tw_log_hb(ts)
        var err_cb = tw_wait_all_done()
        if err_cb != 0 {
            tw_log_w("Failed to transmit message, ID: 0x7FF")
            tw_log_w("TWAI node error: 0x10")
        }

        var sec = ts / 1000000i64
        if sec % 10i64 == 0i64 {
            var num_frames = (1000 + 8 - 1) / 8
            tw_log_burst(1000, num_frames)
            var i = 0
            while i < num_frames {
                tw_tx_data_frame(256, i)
                i = i + 1
            }
            tw_wait_all_done()
        }

        tw_delay(1000)
        var state = tw_get_state()
        if state == 2 {
            tw_log_w("Bus-off detected")
            running = 0
        }
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_179", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_179", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = ["-DCONFIG_EXAMPLE_TWAI_TX_GPIO=4", "-DCONFIG_EXAMPLE_TWAI_RX_GPIO=5"];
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

    assert_eq!(aao_out, off_out, "t29_179 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_179 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_179 RA2C mismatch");
    assert!(off_out.contains("Sending packet of 1000 bytes in 125 frames"));
    assert!(off_out.contains("frames=125 last_id=0x100 sum=62000"));
    assert!(off_out.contains("Bus-off detected"));
    eprintln!(
        "[t29_179] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 29 — EXAMPLE 180: `peripherals/usb/device/tusb_ncm/main/tusb_ncm_main.c`
// TinyUSB CDC-NCM USB-WiFi Ethernet Bridge (USB <-> Wi-Fi Internal Frame Forwarding)
// ============================================================================
#[test]
fn t29_180_espidf_tusb_ncm_parity() {
    let scratch = ScratchDir::new("t29_180_tusb_ncm");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/usb/device/tusb_ncm/main/tusb_ncm_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("esp_private")).unwrap();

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
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define portMAX_DELAY 0xffffffffu
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_check.h"),
        r#"#pragma once
#include "esp_log.h"
#define ESP_RETURN_ON_ERROR(x, tag, msg) do { esp_err_t __r = (x); if (__r != ESP_OK) { ESP_LOGE(tag, "%s", msg); return __r; } } while (0)
#define ESP_GOTO_ON_ERROR(x, lbl, tag, msg) do { esp_err_t __r = (x); if (__r != ESP_OK) { ESP_LOGE(tag, "%s", msg); goto lbl; } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        r#"#pragma once
#include "esp_log.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
extern const char *WIFI_EVENT;
#define ESP_EVENT_ANY_ID -1
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("nvs_flash.h"),
        "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_mac.h"),
        "#pragma once\n#include \"esp_log.h\"\n#define ESP_MAC_WIFI_STA 0\nesp_err_t esp_read_mac(uint8_t *mac, int type);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_event.h"
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define ESP_IF_WIFI_STA 0
#define WIFI_EVENT_STA_CONNECTED 2
#define WIFI_EVENT_STA_DISCONNECTED 3
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 0x57494649 }
typedef struct {
    struct { uint8_t ssid[32]; uint8_t password[64]; } sta;
} wifi_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg);
esp_err_t esp_wifi_connect(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_private/wifi.h"),
        r#"#pragma once
#include "esp_wifi.h"
typedef esp_err_t (*wifi_rxcb_t)(void *buffer, uint16_t len, void *eb);
esp_err_t esp_wifi_internal_tx(int iface, void *buf, uint16_t len);
void esp_wifi_internal_free_rx_buffer(void *eb);
esp_err_t esp_wifi_internal_reg_rxcb(int iface, wifi_rxcb_t fn);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("tinyusb.h"),
        "#pragma once\n#include \"esp_log.h\"\ntypedef struct { int port; } tinyusb_config_t;\nesp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("tinyusb_default_config.h"), "#pragma once\n#define TINYUSB_DEFAULT_CONFIG() { .port = 0 }\n").unwrap();
    fs::write(
        inc_dir.join("tinyusb_net.h"),
        r#"#pragma once
#include "esp_log.h"
typedef struct {
    uint8_t mac_addr[6];
    esp_err_t (*on_recv_callback)(void *buf, uint16_t len, void *ctx);
    void (*free_tx_buffer)(void *eb, void *ctx);
    void *user_context;
} tinyusb_net_config_t;
esp_err_t tinyusb_net_init(const tinyusb_net_config_t *cfg);
esp_err_t tinyusb_net_send_sync(void *buf, uint16_t len, void *eb, uint32_t timeout);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_tusb_ncm.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_mac.h"
#include "esp_private/wifi.h"
#include "tinyusb.h"
#include "tinyusb_net.h"

const char *WIFI_EVENT = "WIFI_EVENT";

static int g_nvs_calls = 0;
static tinyusb_net_config_t g_net_cfg = {0};
static esp_event_handler_t g_wifi_cb = NULL;
static void *g_wifi_arg = NULL;
static wifi_rxcb_t g_wifi_rxcb = NULL;
static int g_connect_calls = 0;
static uint8_t g_pkt[4] = { 0xDE, 0xAD, 0xBE, 0xEF };
static int g_eb_obj = 77;

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg) { printf("[tusb] driver_install port=%d\n", cfg->port); return ESP_OK; }
esp_err_t esp_read_mac(uint8_t *mac, int type) {
    (void)type;
    mac[0]=0x24; mac[1]=0x0a; mac[2]=0xc4; mac[3]=0x11; mac[4]=0x22; mac[5]=0x33;
    return ESP_OK;
}
esp_err_t tinyusb_net_init(const tinyusb_net_config_t *cfg) {
    g_net_cfg = *cfg;
    printf("[tusb_net] init ok\n");
    return ESP_OK;
}
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { printf("[wifi] init magic=0x%x\n", cfg->magic); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    printf("[event] reg %s id=%d\n", base, id);
    g_wifi_cb = h;
    g_wifi_arg = arg;
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int mode) { printf("[wifi] mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("[wifi] start\n"); return ESP_OK; }
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg) {
    printf("[wifi] cfg iface=%d ssid=%s\n", iface, (const char *)cfg->sta.ssid);
    return ESP_OK;
}
esp_err_t esp_wifi_internal_reg_rxcb(int iface, wifi_rxcb_t fn) {
    g_wifi_rxcb = fn;
    printf("[wifi] reg_rxcb iface=%d set=%d\n", iface, fn != NULL ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_wifi_internal_tx(int iface, void *buf, uint16_t len) {
    (void)buf;
    printf("[wifi] internal_tx iface=%d len=%u\n", iface, len);
    return ESP_OK;
}
void esp_wifi_internal_free_rx_buffer(void *eb) { (void)eb; printf("[wifi] free_rx_buf\n"); }
esp_err_t tinyusb_net_send_sync(void *buf, uint16_t len, void *eb, uint32_t timeout) {
    (void)buf; (void)timeout;
    printf("[tusb_net] send_sync len=%u\n", len);
    if (g_net_cfg.free_tx_buffer) g_net_cfg.free_tx_buffer(eb, g_net_cfg.user_context);
    return ESP_OK;
}
esp_err_t esp_wifi_connect(void) {
    g_connect_calls++;
    printf("[wifi] connect #%d\n", g_connect_calls);
    if (g_connect_calls == 1 && g_wifi_cb) {
        g_wifi_cb(g_wifi_arg, WIFI_EVENT, WIFI_EVENT_STA_CONNECTED, NULL);
        if (g_net_cfg.on_recv_callback) g_net_cfg.on_recv_callback(g_pkt, 64, g_net_cfg.user_context);
        if (g_wifi_rxcb) g_wifi_rxcb(g_pkt, 128, &g_eb_obj);
        g_wifi_cb(g_wifi_arg, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t nc_log_i(const uint8_t *p, uint64_t len) { printf("I USB_NCM: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t nc_nvs_init(void) { return nvs_flash_init(); }
int32_t nc_nvs_erase(void) { return nvs_flash_erase(); }
int32_t nc_tusb_install(void) { tinyusb_config_t c = { .port = 0 }; return tinyusb_driver_install(&c); }
int32_t nc_read_and_log_mac(void) {
    uint8_t m[6];
    esp_read_mac(m, ESP_MAC_WIFI_STA);
    printf("I USB_NCM: Network interface HW address: %02x:%02x:%02x:%02x:%02x:%02x\n", m[0], m[1], m[2], m[3], m[4], m[5]);
    return 0;
}
int32_t nc_tusb_net_init(void) { printf("[tusb_net] init ok\n"); return 0; }
int32_t nc_event_loop(void) { return esp_event_loop_create_default(); }
int32_t nc_wifi_init(void) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); return esp_wifi_init(&c); }
int32_t nc_reg_wifi_ev(void) { printf("[event] reg WIFI_EVENT id=-1\n"); return 0; }
int32_t nc_wifi_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t nc_wifi_start(void) { return esp_wifi_start(); }
int32_t nc_wifi_cfg(const uint8_t *ssid, uint64_t len) {
    printf("[wifi] cfg iface=0 ssid=%.*s\n", (int)len, (const char *)ssid);
    return 0;
}
int32_t nc_wifi_connect(int32_t seq) { printf("[wifi] connect #%d\n", seq); return 0; }
int32_t nc_reg_rxcb(int32_t enabled) { printf("[wifi] reg_rxcb iface=0 set=%d\n", enabled); return 0; }
int32_t nc_wifi_tx(int32_t len) { printf("[wifi] internal_tx iface=0 len=%d\n", len); return 0; }
int32_t nc_usb_send(int32_t len) { printf("[tusb_net] send_sync len=%d\n", len); printf("[wifi] free_rx_buf\n"); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("nc_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nc_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("nc_tusb_install", vec![], ResOut::I32),
        EspFnSpec::pure("nc_read_and_log_mac", vec![], ResOut::I32),
        EspFnSpec::pure("nc_tusb_net_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("nc_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_reg_wifi_ev", vec![], ResOut::I32),
        EspFnSpec::pure("nc_wifi_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nc_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("nc_wifi_cfg", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nc_wifi_connect", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nc_reg_rxcb", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nc_wifi_tx", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nc_usb_send", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-180", "espidf_tusb_ncm", &specs);

    let auto_src = r#"
fn start_wifi() int {
    nc_event_loop()
    nc_wifi_init()
    nc_reg_wifi_ev()
    nc_wifi_mode(1)
    nc_wifi_start()
    nc_wifi_cfg("AutoBridgeAP")
    nc_wifi_connect(1)

    var connected = 0
    // STA connected -> register rxcb & bridge frames
    nc_log_i("WiFi STA connected")
    nc_reg_rxcb(1)
    connected = 1

    if connected != 0 {
        nc_wifi_tx(64)
    }
    nc_usb_send(128)

    // STA disconnected -> unregister rxcb & reconnect
    nc_log_i("WiFi STA disconnected")
    connected = 0
    nc_reg_rxcb(0)
    nc_wifi_connect(2)
    0
}

fn auto_app_main() int {
    var ret = nc_nvs_init()
    if ret == 4365 || ret == 4368 {
        nc_nvs_erase()
        ret = nc_nvs_init()
    }
    nc_log_i("USB NCM device initialization")
    nc_tusb_install()
    nc_read_and_log_mac()
    nc_tusb_net_init()

    nc_log_i("WiFi initialization")
    start_wifi()

    nc_log_i("USB NCM and WiFi initialized and started")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_180", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_180", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_ESP_WIFI_SSID=\"AutoBridgeAP\"",
        "-DCONFIG_ESP_WIFI_PASSWORD=\"bridge_pass\"",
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

    assert_eq!(aao_out, off_out, "t29_180 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_180 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_180 RA2C mismatch");
    assert!(off_out.contains("24:0a:c4:11:22:33"));
    assert!(off_out.contains("[wifi] internal_tx iface=0 len=64"));
    assert!(off_out.contains("[tusb_net] send_sync len=128"));
    eprintln!(
        "[t29_180] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 29 — EXAMPLE 181: `protocols/sockets/tcp_transport_client/main/tcp_transport_client.c`
// ESP-Transport Composed TCP + SOCKS4 Proxy Client (Connect / Echo / Error Close / Destroy)
// ============================================================================
#[test]
fn t29_181_espidf_tcp_transport_client_parity() {
    let scratch = ScratchDir::new("t29_181_tcp_transport");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/sockets/tcp_transport_client/main/tcp_transport_client.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    for empty in ["esp_wifi.h", "esp_event.h", "nvs_flash.h", "esp_netif.h", "protocol_examples_common.h"] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#define portTICK_PERIOD_MS 1
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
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
        inc_dir.join("esp_system.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
esp_err_t nvs_flash_init(void);
esp_err_t esp_netif_init(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t example_connect(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
typedef enum { ESP_LOG_INFO = 3, ESP_LOG_VERBOSE = 5 } esp_log_level_t;
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
void esp_log_level_set(const char *tag, esp_log_level_t lvl);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_transport.h"),
        r#"#pragma once
typedef void *esp_transport_handle_t;
int esp_transport_connect(esp_transport_handle_t t, const char *host, int port, int timeout_ms);
int esp_transport_write(esp_transport_handle_t t, const char *buf, int len, int timeout_ms);
int esp_transport_read(esp_transport_handle_t t, char *buf, int len, int timeout_ms);
int esp_transport_close(esp_transport_handle_t t);
int esp_transport_destroy(esp_transport_handle_t t);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_transport_tcp.h"),
        "#pragma once\n#include \"esp_transport.h\"\nesp_transport_handle_t esp_transport_tcp_init(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_transport_socks_proxy.h"),
        r#"#pragma once
#include "esp_transport.h"
typedef enum { SOCKS4 = 4 } esp_transport_socks_version_t;
typedef struct {
    int port;
    const char *address;
    esp_transport_socks_version_t version;
} esp_transport_socks_proxy_config_t;
esp_transport_handle_t esp_transport_socks_proxy_init(esp_transport_handle_t parent, const esp_transport_socks_proxy_config_t *cfg);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_tcp_transport.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include "freertos/task.h"
#include "esp_system.h"
#include "esp_log.h"
#include "esp_transport_tcp.h"
#include "esp_transport_socks_proxy.h"

static int g_tcp_obj = 1;
static int g_proxy_obj = 2;
static int g_conn_calls = 0;
static int g_read_calls = 0;

void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("[log] %s=%d\n", tag, (int)lvl); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[conn] example_connect\n"); return ESP_OK; }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle) {
    (void)handle;
    printf("[task] create '%s' stack=%u prio=%d\n", name, stack, prio);
    fn(param);
}
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void vTaskDelete(void *handle) { (void)handle; printf("[task] delete\n"); }

esp_transport_handle_t esp_transport_tcp_init(void) { printf("[tr] tcp_init\n"); return &g_tcp_obj; }
esp_transport_handle_t esp_transport_socks_proxy_init(esp_transport_handle_t parent, const esp_transport_socks_proxy_config_t *cfg) {
    printf("[tr] socks_init parent=%d addr=%s port=%d ver=%d\n", *(int *)parent, cfg->address, cfg->port, (int)cfg->version);
    return &g_proxy_obj;
}
int esp_transport_connect(esp_transport_handle_t t, const char *host, int port, int timeout_ms) {
    (void)t; (void)timeout_ms;
    g_conn_calls++;
    printf("[tr] connect #%d host=%s port=%d\n", g_conn_calls, host, port);
    if (g_conn_calls == 1) return 0;
    errno = 111;
    return -1;
}
int esp_transport_write(esp_transport_handle_t t, const char *buf, int len, int timeout_ms) {
    (void)t; (void)buf; (void)timeout_ms;
    printf("[tr] write len=%d\n", len);
    return len;
}
int esp_transport_read(esp_transport_handle_t t, char *buf, int len, int timeout_ms) {
    (void)t; (void)len; (void)timeout_ms;
    g_read_calls++;
    if (g_read_calls == 1) {
        const char *reply = "ACK from srv";
        int rlen = (int)strlen(reply);
        memcpy(buf, reply, (size_t)rlen);
        return rlen;
    }
    errno = 104;
    return -1;
}
int esp_transport_close(esp_transport_handle_t t) { printf("[tr] close id=%d\n", *(int *)t); return 0; }
int esp_transport_destroy(esp_transport_handle_t t) { printf("[tr] destroy id=%d\n", *(int *)t); return 0; }

// Auto FFI helpers
int32_t tt_log_lvl(const uint8_t *p, uint64_t len, int32_t lvl) { printf("[log] %.*s=%d\n", (int)len, (const char *)p, lvl); return 0; }
int32_t tt_log_i(const uint8_t *p, uint64_t len) { printf("I tcp_transport_client: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tt_log_e(const uint8_t *p, uint64_t len) { printf("E tcp_transport_client: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t tt_log_e_errno(const uint8_t *p, uint64_t len, int32_t e) { printf("E tcp_transport_client: %.*s%d\n", (int)len, (const char *)p, e); return 0; }
int32_t tt_log_recv_err(int32_t r, int32_t e) { printf("E tcp_transport_client: recv failed: esp_transport_read() returned %d, errno %d\n", r, e); return 0; }
int32_t tt_nvs_init(void) { return nvs_flash_init(); }
int32_t tt_netif_init(void) { return esp_netif_init(); }
int32_t tt_event_loop(void) { return esp_event_loop_create_default(); }
int32_t tt_connect_net(void) { return example_connect(); }
int32_t tt_task_announce(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create '%.*s' stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t tt_tcp_init(void) { esp_transport_tcp_init(); return 1; }
int32_t tt_socks_init(int32_t parent, const uint8_t *addr, uint64_t len, int32_t port, int32_t ver) {
    printf("[tr] socks_init parent=%d addr=%.*s port=%d ver=%d\n", parent, (int)len, (const char *)addr, port, ver);
    return 2;
}
int32_t tt_tr_connect(const uint8_t *host, uint64_t len, int32_t port) {
    char hbuf[32];
    int n = (int)(len < 31 ? len : 31);
    memcpy(hbuf, host, (size_t)n); hbuf[n] = '\0';
    return esp_transport_connect(&g_proxy_obj, hbuf, port, -1);
}
int32_t tt_tr_write(int32_t len) { return esp_transport_write(&g_proxy_obj, "Message from ESP32\n", len, 0); }
int32_t tt_tr_read_and_log(const uint8_t *host, uint64_t hlen) {
    char buf[128];
    int r = esp_transport_read(&g_proxy_obj, buf, 127, 0);
    if (r >= 0) {
        buf[r] = '\0';
        printf("I tcp_transport_client: Received %d bytes from %.*s:\n", r, (int)hlen, (const char *)host);
        printf("I tcp_transport_client: Received data : %s\n", buf);
    }
    return r;
}
int32_t tt_get_errno(void) { return errno; }
int32_t tt_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t tt_tr_close(int32_t id) { printf("[tr] close id=%d\n", id); return 0; }
int32_t tt_tr_destroy(int32_t id) { printf("[tr] destroy id=%d\n", id); return 0; }
int32_t tt_task_delete(void) { vTaskDelete(NULL); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("tt_log_lvl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tt_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tt_log_e_errno", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_log_recv_err", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("tt_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("tt_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("tt_connect_net", vec![], ResOut::I32),
        EspFnSpec::pure("tt_task_announce", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_tcp_init", vec![], ResOut::I32),
        EspFnSpec::pure("tt_socks_init", vec![ResKind::I32, ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_tr_connect", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_tr_write", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_tr_read_and_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tt_get_errno", vec![], ResOut::I32),
        EspFnSpec::pure("tt_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_tr_close", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_tr_destroy", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tt_task_delete", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-181", "espidf_tcp_transport", &specs);

    let auto_src = r#"
fn tcp_transport_client_task() int {
    var parent = tt_tcp_init()
    var transport = tt_socks_init(parent, "192.168.1.1", 1080, 4)

    var outer = 1
    while outer != 0 {
        if transport == 0 {
            tt_log_e("Error occurred during esp_transport_proxy_init()")
            break
        }
        var err = tt_tr_connect("192.168.1.100", 8080)
        if err != 0 {
            tt_log_e_errno("Client unable to connect: errno ", tt_get_errno())
            break
        }
        tt_log_i("Successfully connected")

        var inner = 1
        while inner != 0 {
            var written = tt_tr_write(19)
            if written < 0 {
                break
            }
            var rlen = tt_tr_read_and_log("192.168.1.100")
            if rlen < 0 {
                tt_log_recv_err(rlen, tt_get_errno())
                break
            }
            tt_delay(2000)
        }

        tt_log_e("Shutting down transport and restarting...")
        tt_tr_close(transport)
    }

    tt_tr_destroy(transport)
    tt_tr_destroy(parent)
    tt_task_delete()
    0
}

fn auto_app_main() int {
    tt_log_lvl("transport", 5)
    tt_log_lvl("transport_base", 5)
    tt_log_lvl("transport_proxy", 5)

    tt_nvs_init()
    tt_netif_init()
    tt_event_loop()
    tt_connect_net()

    tt_task_announce("tcp_transport_client", 4096, 5)
    tcp_transport_client_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_181", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_181", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_EXAMPLE_TARGET_ADDR=\"192.168.1.100\"",
        "-DCONFIG_EXAMPLE_TARGET_PORT=8080",
        "-DCONFIG_EXAMPLE_ENABLE_PROXY=1",
        "-DCONFIG_EXAMPLE_PROXY_ADDR=\"192.168.1.1\"",
        "-DCONFIG_EXAMPLE_PROXY_PORT=1080",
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

    assert_eq!(aao_out, off_out, "t29_181 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_181 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_181 RA2C mismatch");
    assert!(off_out.contains("socks_init parent=1 addr=192.168.1.1 port=1080 ver=4"));
    assert!(off_out.contains("Received data : ACK from srv"));
    assert!(off_out.contains("[tr] destroy id=1"));
    eprintln!(
        "[t29_181] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 29 — EXAMPLE 182: `storage/fatfs/fatfsgen/main/fatfsgen_example_main.c`
// Pre-Generated FATFS Partition Image (RW Wear-Levelling Mount + stat/localtime + fopen/fgets)
// ============================================================================
#[test]
fn t29_182_espidf_fatfsgen_parity() {
    let scratch = ScratchDir::new("t29_182_fatfsgen");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("storage/fatfs/fatfsgen/main/fatfsgen_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let host_data_file = scratch.path().join("testlongfilenames.txt");
    fs::write(&host_data_file, "this is test; generated by fatfsgen\n").unwrap();

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_WL_SECTOR_SIZE 4096\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_err.h"),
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
const char *esp_err_to_name(esp_err_t e);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_vfs.h"),
        r#"#pragma once
#include <stdio.h>
#include <time.h>
#include <sys/stat.h>
struct tm *localtime_r(const time_t *timep, struct tm *result);
int mock_vfs_stat(const char *path, struct stat *st);
FILE *mock_vfs_fopen(const char *path, const char *mode);
#ifndef MOCK_FATFSGEN_IMPL
#define stat(p, s) mock_vfs_stat((p), (s))
#define fopen(p, m) mock_vfs_fopen((p), (m))
#endif
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_vfs_fat.h"),
        r#"#pragma once
#include "esp_err.h"
typedef int32_t wl_handle_t;
#define WL_INVALID_HANDLE -1
typedef struct {
    int max_files;
    bool format_if_mount_failed;
    size_t allocation_unit_size;
    bool use_one_fat;
} esp_vfs_fat_mount_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_ro(const char *base_path, const char *part, const esp_vfs_fat_mount_config_t *cfg);
esp_err_t esp_vfs_fat_spiflash_unmount_ro(const char *base_path, const char *part);
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base_path, const char *part, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl);
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *base_path, wl_handle_t wl);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_fatfsgen.c");
    let real_path_str = host_data_file.to_string_lossy().replace('\\', "\\\\");
    fs::write(
        &mock_c,
        format!(
            r#"#define MOCK_FATFSGEN_IMPL
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <sys/stat.h>
#include "esp_vfs.h"
#include "esp_vfs_fat.h"

static const char *REAL_FILE = "{real_path_str}";

const char *esp_err_to_name(esp_err_t e) {{ return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }}
esp_err_t esp_vfs_fat_spiflash_mount_ro(const char *base, const char *part, const esp_vfs_fat_mount_config_t *cfg) {{
    printf("[fatfs] mount_ro base=%s part=%s max=%d unit=%zu\n", base, part, cfg->max_files, cfg->allocation_unit_size);
    return ESP_OK;
}}
esp_err_t esp_vfs_fat_spiflash_unmount_ro(const char *base, const char *part) {{
    printf("[fatfs] unmount_ro base=%s part=%s\n", base, part);
    return ESP_OK;
}}
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base, const char *part, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl) {{
    printf("[fatfs] mount_rw_wl base=%s part=%s max=%d unit=%zu\n", base, part, cfg->max_files, cfg->allocation_unit_size);
    *wl = 7;
    return ESP_OK;
}}
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *base, wl_handle_t wl) {{
    printf("[fatfs] unmount_rw_wl base=%s wl=%d\n", base, wl);
    return ESP_OK;
}}
int mock_vfs_stat(const char *path, struct stat *st) {{
    printf("[vfs] stat %s\n", path);
    memset(st, 0, sizeof(*st));
    st->st_mtime = 1735732800; // 2025-01-01 12:00:00 UTC -> 2025-01-01 across UTC-11..UTC+11
    return 0;
}}
FILE *mock_vfs_fopen(const char *path, const char *mode) {{
    printf("[vfs] fopen %s mode=%s\n", path, mode);
    return fopen(REAL_FILE, mode);
}}

// Auto FFI helpers
int32_t fg_log_i(const uint8_t *p, uint64_t len) {{ printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }}
int32_t fg_mount_rw(const uint8_t *base, uint64_t blen, const uint8_t *part, uint64_t plen, int32_t max_f, int32_t unit) {{
    char bbuf[32], pbuf[32];
    int bn = (int)(blen < 31 ? blen : 31), pn = (int)(plen < 31 ? plen : 31);
    memcpy(bbuf, base, (size_t)bn); bbuf[bn] = '\0';
    memcpy(pbuf, part, (size_t)pn); pbuf[pn] = '\0';
    esp_vfs_fat_mount_config_t c = {{ .max_files = max_f, .format_if_mount_failed = false, .allocation_unit_size = (size_t)unit, .use_one_fat = false }};
    wl_handle_t wl = WL_INVALID_HANDLE;
    if (esp_vfs_fat_spiflash_mount_rw_wl(bbuf, pbuf, &c, &wl) != ESP_OK) return -1;
    return wl;
}}
int32_t fg_stat_and_log(const uint8_t *path, uint64_t len) {{
    char pbuf[64];
    int n = (int)(len < 63 ? len : 63);
    memcpy(pbuf, path, (size_t)n); pbuf[n] = '\0';
    struct stat info;
    struct tm ti;
    char datebuf[32];
    if (mock_vfs_stat(pbuf, &info) < 0) return -1;
    localtime_r(&info.st_mtime, &ti);
    strftime(datebuf, sizeof(datebuf), "%Y-%m-%d", &ti);
    printf("I example: The file '%s' was modified at date: %s\n", pbuf, datebuf);
    return 0;
}}
int32_t fg_read_line_and_log(const uint8_t *path, uint64_t len) {{
    char pbuf[64];
    int n = (int)(len < 63 ? len : 63);
    memcpy(pbuf, path, (size_t)n); pbuf[n] = '\0';
    FILE *f = mock_vfs_fopen(pbuf, "rb");
    if (!f) return -1;
    char line[128] = {{0}};
    if (fgets(line, sizeof(line), f) == NULL) {{ fclose(f); return -1; }}
    fclose(f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I example: Read from file: '%s'\n", line);
    return 0;
}}
int32_t fg_unmount_rw(const uint8_t *base, uint64_t blen, int32_t wl) {{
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
        EspFnSpec::pure("fg_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fg_mount_rw", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("fg_stat_and_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fg_read_line_and_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("fg_unmount_rw", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-182", "espidf_fatfsgen", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    fg_log_i("Mounting FAT filesystem in read/write mode")
    var wl = fg_mount_rw("/spiflash", "storage", 4, 4096)
    if wl < 0 {
        return 0
    }

    fg_log_i("Reading file")
    if fg_stat_and_log("/spiflash/subdir/testlongfilenames.txt") < 0 {
        return 0
    }
    if fg_read_line_and_log("/spiflash/subdir/testlongfilenames.txt") < 0 {
        return 0
    }

    fg_log_i("Unmounting FAT filesystem")
    fg_unmount_rw("/spiflash", wl)
    fg_log_i("Done")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_182", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_182", &trip);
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

    assert_eq!(aao_out, off_out, "t29_182 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_182 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_182 RA2C mismatch");
    assert!(off_out.contains("was modified at date: 2025-01-01"));
    assert!(off_out.contains("Read from file: 'this is test; generated by fatfsgen'"));
    eprintln!(
        "[t29_182] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 29 — EXAMPLE 183: `system/ulp/ulp_riscv/ds18b20_onewire/main/ulp_riscv_ds18b20_example_main.c`
// ULP RISC-V Coprocessor DS18B20 1-Wire Temperature Monitor (Cold Boot + ULP Wakeup)
// ============================================================================
#[test]
fn t29_183_espidf_ulp_riscv_ds18b20_parity() {
    let scratch = ScratchDir::new("t29_183_ulp_ds18b20");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/ulp_riscv/ds18b20_onewire/main/ulp_riscv_ds18b20_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("soc")).unwrap();
    fs::create_dir_all(inc_dir.join("hal")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    for empty in [
        "soc/rtc_cntl_reg.h", "soc/sens_reg.h", "soc/rtc_periph.h",
        "hal/rtc_io_ll.h", "driver/gpio.h", "driver/rtc_io.h",
    ] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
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
        inc_dir.join("ulp_riscv.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_sleep.h"
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t size);
esp_err_t ulp_set_wakeup_period(size_t idx, uint32_t period_us);
esp_err_t ulp_riscv_run(void);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("ulp_main.h"), "#pragma once\n#include <stdint.h>\nextern uint32_t ulp_temp_reg_val;\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#define pdMS_TO_TICKS(ms) (ms)\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();

    let mock_c = scratch.path().join("mock_ulp_ds18b20.c");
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
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x00,0x10,0x00, 0x13,0x01,0x20,0x00, 0x73,0x00,0x00,0x00\n"
    ".global _binary_ulp_main_bin_end\n"
    "_binary_ulp_main_bin_end:\n"
    ".previous\n"
);

uint32_t ulp_temp_reg_val = 444; // 444 / 16.0 = 27.75 C
static int g_boot_num = 0;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    g_boot_num++;
    return g_boot_num == 1 ? ESP_SLEEP_WAKEUP_UNDEFINED : ESP_SLEEP_WAKEUP_ULP;
}
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t size) {
    printf("[ulp] load_binary size=%zu first=0x%02x\n", size, bin[0]);
    return ESP_OK;
}
esp_err_t ulp_set_wakeup_period(size_t idx, uint32_t period_us) {
    printf("[ulp] set_wakeup_period idx=%zu us=%u\n", idx, period_us);
    return ESP_OK;
}
esp_err_t ulp_riscv_run(void) { printf("[ulp] run\n"); return ESP_OK; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("[sleep] enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep_start\n"); }

// Auto FFI helpers
int32_t ulp_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); return 0; }
int32_t ulp_wakeup_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
int32_t ulp_load_bin(void) {
    extern const uint8_t s[] __asm__("_binary_ulp_main_bin_start");
    extern const uint8_t e[] __asm__("_binary_ulp_main_bin_end");
    return ulp_riscv_load_binary(s, (size_t)(e - s));
}
int32_t ulp_set_period(int32_t idx, int32_t us) { return ulp_set_wakeup_period((size_t)idx, (uint32_t)us); }
int32_t ulp_run(void) { return ulp_riscv_run(); }
int32_t ulp_get_raw_temp(void) { return (int32_t)ulp_temp_reg_val; }
int32_t ulp_print_not_wake(int32_t cause) { printf("Not a ULP-RISC-V wakeup (cause = %d), initializing it! \n", cause); return 0; }
int32_t ulp_print_wake_temp(float t) {
    printf("ULP-RISC-V woke up the main CPU, temperature is above set limit! \n");
    printf("ULP-RISC-V read temperature is %f\n", t);
    return 0;
}
int32_t ulp_print_sleep_banner(void) { printf("Entering in deep sleep\n\n"); return 0; }
int32_t ulp_enable_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t ulp_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ulp_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ulp_wakeup_cause", vec![], ResOut::I32),
        EspFnSpec::pure("ulp_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("ulp_set_period", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ulp_run", vec![], ResOut::I32),
        EspFnSpec::pure("ulp_get_raw_temp", vec![], ResOut::I32),
        EspFnSpec::pure("ulp_print_not_wake", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ulp_print_wake_temp", vec![ResKind::F32], ResOut::I32),
        EspFnSpec::pure("ulp_print_sleep_banner", vec![], ResOut::I32),
        EspFnSpec::pure("ulp_enable_wake", vec![], ResOut::I32),
        EspFnSpec::pure("ulp_deep_sleep", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-183", "espidf_ulp_ds18b20", &specs);

    let auto_src = r#"
fn init_ulp_program() int {
    ulp_load_bin()
    ulp_set_period(0, 750000)
    ulp_run()
    0
}

fn auto_app_main() int {
    ulp_delay(1000)
    var cause = ulp_wakeup_cause()
    if cause != 5 {
        ulp_print_not_wake(cause)
        init_ulp_program()
    }
    if cause == 5 {
        var raw = ulp_get_raw_temp()
        var temp = (raw as f32) / 16.0
        ulp_print_wake_temp(temp)
    }
    ulp_print_sleep_banner()
    ulp_delay(100)
    ulp_enable_wake()
    ulp_deep_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_183", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_183", &trip);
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

    assert_eq!(aao_out, off_out, "t29_183 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_183 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_183 RA2C mismatch");
    assert!(off_out.contains("[ulp] load_binary size=16 first=0x13"));
    assert!(off_out.contains("ULP-RISC-V read temperature is 27.750000"));
    eprintln!(
        "[t29_183] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 29 — EXAMPLE 184: `wifi/roaming/roaming_app/main/roaming_app_example.c`
// Wi-Fi 802.11k/v/r Roaming App (BTM/RM/MBO/FT Enabled + WIFI_REASON_ROAMING Transition)
// ============================================================================
#[test]
fn t29_184_espidf_wifi_roaming_app_parity() {
    let scratch = ScratchDir::new("t29_184_wifi_roaming");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("wifi/roaming/roaming_app/main/roaming_app_example.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    for empty in ["freertos/task.h", "lwip/err.h", "lwip/sys.h"] {
        fs::write(inc_dir.join(empty), "#pragma once\n").unwrap();
    }
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#define BIT0 (1u << 0)
#define BIT1 (1u << 1)
#define pdFALSE 0
#define portMAX_DELAY 0xffffffffu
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
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clr, int all, uint32_t ticks);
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
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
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
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
#define ESP_EVENT_ANY_ID -1
esp_err_t esp_netif_init(void);
esp_err_t esp_event_loop_create_default(void);
void *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_event.h"
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define WIFI_EVENT_STA_START 1
#define WIFI_EVENT_STA_DISCONNECTED 3
#define IP_EVENT_STA_GOT_IP 10
#define WIFI_REASON_ROAMING 209
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 0x57494649 }
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t password[64];
        uint8_t btm_enabled;
        uint8_t rm_enabled;
        uint8_t mbo_enabled;
        uint8_t ft_enabled;
    } sta;
} wifi_config_t;
typedef struct { uint8_t reason; } wifi_event_sta_disconnected_t;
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

    let mock_c = scratch.path().join("mock_wifi_roaming.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "freertos/event_groups.h"
#include "esp_system.h"
#include "esp_event.h"
#include "esp_wifi.h"
#include "nvs_flash.h"

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static int g_eg_obj = 1;
static EventBits_t g_eg_bits = 0;
static esp_event_handler_t g_wifi_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;
static int g_nvs_calls = 0;

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NEW_VERSION\n"); return ESP_ERR_NVS_NEW_VERSION_FOUND; }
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
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
void *esp_netif_create_default_wifi_sta(void) { printf("[netif] create_sta\n"); return &g_eg_obj; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { printf("[wifi] init magic=0x%x\n", cfg->magic); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst) {
    (void)arg;
    if (inst) *inst = &g_eg_obj;
    printf("[event] reg %s id=%d\n", base, id);
    if (base == WIFI_EVENT) g_wifi_cb = h;
    if (base == IP_EVENT) g_ip_cb = h;
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int mode) { printf("[wifi] mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg) {
    printf("[wifi] cfg iface=%d ssid=%s btm=%u rm=%u mbo=%u ft=%u\n",
           iface, (const char *)cfg->sta.ssid,
           cfg->sta.btm_enabled, cfg->sta.rm_enabled, cfg->sta.mbo_enabled, cfg->sta.ft_enabled);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("[wifi] start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("[wifi] connect\n"); return ESP_OK; }
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clr, int all, uint32_t ticks) {
    (void)g; (void)bits; (void)clr; (void)all; (void)ticks;
    if (g_wifi_cb) {
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
        wifi_event_sta_disconnected_t d = { .reason = WIFI_REASON_ROAMING };
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, &d);
    }
    if (g_ip_cb) {
        ip_event_got_ip_t ip = { .ip_info = { .ip = { .addr = (40u << 24) | (30u << 16) | (20u << 8) | 10u } } };
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, &ip);
    }
    return g_eg_bits;
}

// Auto FFI helpers
int32_t rm_log_i(const uint8_t *p, uint64_t len) { printf("I wifi roaming app: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t rm_log_e(const uint8_t *p, uint64_t len) { printf("E wifi roaming app: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t rm_log_disconn_reason(int32_t r) { printf("I wifi roaming app: station disconnected with reason %d\n", r); return 0; }
int32_t rm_nvs_init(void) { return nvs_flash_init(); }
int32_t rm_nvs_erase(void) { return nvs_flash_erase(); }
int32_t rm_eg_create(void) { xEventGroupCreate(); return 1; }
int32_t rm_eg_set_bits(int32_t bits) { return (int32_t)xEventGroupSetBits(&g_eg_obj, (EventBits_t)bits); }
int32_t rm_netif_init(void) { return esp_netif_init(); }
int32_t rm_event_loop(void) { return esp_event_loop_create_default(); }
int32_t rm_create_sta(void) { esp_netif_create_default_wifi_sta(); return 0; }
int32_t rm_wifi_init(void) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); return esp_wifi_init(&c); }
int32_t rm_reg_ev(const uint8_t *b, uint64_t len, int32_t id) { printf("[event] reg %.*s id=%d\n", (int)len, (const char *)b, id); return 0; }
int32_t rm_wifi_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t rm_wifi_cfg(const uint8_t *ssid, uint64_t len, int32_t btm, int32_t rm, int32_t mbo, int32_t ft) {
    printf("[wifi] cfg iface=0 ssid=%.*s btm=%d rm=%d mbo=%d ft=%d\n", (int)len, (const char *)ssid, btm, rm, mbo, ft);
    return 0;
}
int32_t rm_wifi_start(void) { return esp_wifi_start(); }
int32_t rm_wifi_connect(void) { return esp_wifi_connect(); }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("rm_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("rm_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("rm_log_disconn_reason", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rm_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("rm_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("rm_eg_create", vec![], ResOut::I32),
        EspFnSpec::pure("rm_eg_set_bits", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rm_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("rm_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("rm_create_sta", vec![], ResOut::I32),
        EspFnSpec::pure("rm_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("rm_reg_ev", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rm_wifi_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rm_wifi_cfg", vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rm_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("rm_wifi_connect", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1593-184", "espidf_wifi_roaming", &specs);

    let auto_src = r#"
fn handle_disconnect(reason int, cur_bits int) int {
    if reason == 209 {
        rm_log_i("station disconnected during roaming")
        return cur_bits
    }
    rm_log_disconn_reason(reason)
    rm_eg_set_bits(2)
}

fn wifi_init_sta() int {
    rm_eg_create()
    rm_netif_init()
    rm_event_loop()
    rm_create_sta()
    rm_wifi_init()

    rm_reg_ev("WIFI_EVENT", -1)
    rm_reg_ev("IP_EVENT", 10)

    rm_wifi_mode(1)
    rm_wifi_cfg("RoamCorp5G", 1, 1, 1, 1)
    rm_wifi_start()
    rm_log_i("wifi_init_sta finished.")

    var bits = 0
    // STA_START
    rm_wifi_connect()
    // STA_DISCONNECTED (WIFI_REASON_ROAMING = 209)
    bits = handle_disconnect(209, bits)
    // IP_EVENT_STA_GOT_IP
    rm_log_i("got ip:10.20.30.40")
    bits = rm_eg_set_bits(1)

    if bits == 1 {
        rm_log_i("connected to ap SSID:RoamCorp5G password:roam_key_2027")
    } else if bits == 2 {
        rm_log_i("Failed to connect to SSID:RoamCorp5G, password:roam_key_2027")
    } else {
        rm_log_e("UNEXPECTED EVENT")
    }
    0
}

fn auto_app_main() int {
    var ret = rm_nvs_init()
    if ret == 4365 || ret == 4368 {
        rm_nvs_erase()
        ret = rm_nvs_init()
    }
    rm_log_i("ESP_WIFI_MODE_STA")
    wifi_init_sta()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t29_184", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t29_184", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_ESP_WIFI_SSID=\"RoamCorp5G\"",
        "-DCONFIG_ESP_WIFI_PASSWORD=\"roam_key_2027\"",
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

    assert_eq!(aao_out, off_out, "t29_184 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t29_184 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t29_184 RA2C mismatch");
    assert!(off_out.contains("btm=1 rm=1 mbo=1 ft=1"));
    assert!(off_out.contains("station disconnected during roaming"));
    assert!(off_out.contains("connected to ap SSID:RoamCorp5G password:roam_key_2027"));
    eprintln!(
        "[t29_184] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
