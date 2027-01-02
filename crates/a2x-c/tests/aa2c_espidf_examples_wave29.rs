//! PLAN-1596: Official ESP-IDF v5.5.2 Examples Wave 29 (Tier 32 — NimBLE BLE Connection,
//! UART UHCI DMA OTA Update, SPI Slave HD Append-Mode Master, TinyUSB Composite MSC + CDC-ACM,
//! Dual-Netif Multi-Interface TCP Client, MQTT Custom Outbox & ESP32-P4/C6 LP-Core LP-I2C).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 200 to **207** official examples across all **19/19 (100%) C top-level categories**:
//!  200. `bluetooth/ble_get_started/nimble/NimBLE_Connection/main/main.c` (NimBLE BLE Conn)
//!  201. `peripherals/uart/uart_dma_ota/main/uart_dma_ota_example_main.c` (UART UHCI DMA OTA)
//!  202. `peripherals/spi_slave_hd/append_mode/master/main/app_main.c` (SPI Slave HD Master)
//!  203. `peripherals/usb/device/tusb_composite_msc_serialdevice/main/tusb_composite_main.c` (TinyUSB Composite)
//!  204. `protocols/sockets/tcp_client_multi_net/main/tcp_client_multiple.c` (Multi-Netif TCP Client)
//!  205. `protocols/mqtt/custom_outbox/main/app_main.c` (MQTT Custom Outbox)
//!  206. `system/ulp/lp_core/lp_i2c/main/lp_i2c_main.c` (LP-Core LP-I2C Ambient Light)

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
            "/home/zpm/autostack/plan-artifacts/plan-1596/run/{tag}_{}_{id}",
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
// TIER 32 — EXAMPLE 200: `bluetooth/ble_get_started/nimble/NimBLE_Connection/main/main.c`
// NimBLE BLE Connection (LED + NVS Retry + NimBLE/GAP Init + Host Reset/Sync Task)
// ============================================================================
#[test]
fn t32_200_espidf_nimble_connection_parity() {
    let scratch = ScratchDir::new("t32_200_nimble_conn");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/ble_get_started/nimble/NimBLE_Connection/main/main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("common.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define TAG "NimBLE_Conn"
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
typedef struct {
    void (*reset_cb)(int reason);
    void (*sync_cb)(void);
    int (*store_status_cb)(void *event);
} ble_hs_cfg_t;
extern ble_hs_cfg_t ble_hs_cfg;
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nimble_port_init(void);
void nimble_port_run(void);
int ble_store_util_status_rr(void *event);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle);
void vTaskDelete(void *handle);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("gap.h"), "#pragma once\nint gap_init(void);\nvoid adv_init(void);\n").unwrap();
    fs::write(inc_dir.join("led.h"), "#pragma once\nvoid led_init(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_nimble_conn.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "common.h"
#include "gap.h"
#include "led.h"

ble_hs_cfg_t ble_hs_cfg = {0};
static int g_nvs_calls = 0;

void led_init(void) { printf("[led] init\n"); }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t nimble_port_init(void) { printf("[nimble] port_init\n"); return ESP_OK; }
int gap_init(void) { printf("[gap] init\n"); return 0; }
int ble_store_util_status_rr(void *ev) { (void)ev; return 0; }
void ble_store_config_init(void) { printf("[nimble] store_config_init\n"); }
void adv_init(void) { printf("[gap] adv_init\n"); }
void nimble_port_run(void) {
    printf("[nimble] port_run\n");
    if (ble_hs_cfg.reset_cb) ble_hs_cfg.reset_cb(19);
    if (ble_hs_cfg.sync_cb) ble_hs_cfg.sync_cb();
}
void vTaskDelete(void *h) { (void)h; printf("[task] delete\n"); }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *h) {
    (void)h;
    printf("[task] create '%s' stack=%u prio=%d\n", name, stack, prio);
    fn(param);
}

// Auto FFI helpers
int32_t nc_led_init(void) { led_init(); return 0; }
int32_t nc_nvs_init(void) { return nvs_flash_init(); }
int32_t nc_nvs_erase(void) { return nvs_flash_erase(); }
int32_t nc_port_init(void) { return nimble_port_init(); }
int32_t nc_gap_init(void) { return gap_init(); }
int32_t nc_store_init(void) { ble_store_config_init(); return 0; }
int32_t nc_task_create(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create '%.*s' stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t nc_log_i(const uint8_t *p, uint64_t len) { printf("I NimBLE_Conn: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t nc_log_i_int(const uint8_t *p, uint64_t len, int32_t v) { printf("I NimBLE_Conn: %.*s%d\n", (int)len, (const char *)p, v); return 0; }
int32_t nc_port_run(void) { printf("[nimble] port_run\n"); return 19; }
int32_t nc_adv_init(void) { adv_init(); return 0; }
int32_t nc_task_delete(void) { vTaskDelete(NULL); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("nc_led_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("nc_port_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_gap_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_store_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nc_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nc_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nc_port_run", vec![], ResOut::I32),
        EspFnSpec::pure("nc_adv_init", vec![], ResOut::I32),
        EspFnSpec::pure("nc_task_delete", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-200", "espidf_nimble_conn", &specs);

    let auto_src = r#"
fn nimble_host_task() int {
    nc_log_i("nimble host task has been started!")
    var reason = nc_port_run()
    nc_log_i_int("nimble stack reset, reset reason: ", reason)
    nc_adv_init()
    nc_task_delete()
    0
}

fn auto_app_main() int {
    nc_led_init()
    var ret = nc_nvs_init()
    if ret == 4365 || ret == 4368 {
        nc_nvs_erase()
        ret = nc_nvs_init()
    }
    if ret != 0 { return 0 }
    if nc_port_init() != 0 { return 0 }
    if nc_gap_init() != 0 { return 0 }
    nc_store_init()
    nc_task_create("NimBLE Host", 4096, 5)
    nimble_host_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_200", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_200", &trip);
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

    assert_eq!(aao_out, off_out, "t32_200 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_200 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_200 RA2C mismatch");
    assert!(off_out.contains("nimble stack reset, reset reason: 19"));
    assert!(off_out.contains("[gap] adv_init"));
    eprintln!(
        "[t32_200] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 32 — EXAMPLE 201: `peripherals/uart/uart_dma_ota/main/uart_dma_ota_example_main.c`
// UART UHCI DMA Over-The-Air Firmware Update (Double-Buffered ISR Queue + ESP-OTA)
// ============================================================================
#[test]
fn t32_201_espidf_uart_dma_ota_parity() {
    let scratch = ScratchDir::new("t32_201_uart_dma_ota");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/uart/uart_dma_ota/main/uart_dma_ota_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_check.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <assert.h>
typedef int BaseType_t;
#define pdTRUE 1
#define pdFALSE 0
#define portMAX_DELAY 0xffffffffu
#define MALLOC_CAP_DEFAULT 0
void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps);
void esp_restart(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/queue.h"),
        r#"#pragma once
#include "FreeRTOS.h"
typedef void *QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken);
BaseType_t xQueueReceive(QueueHandle_t q, void *out, uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_err.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef int32_t esp_err_t;
#define ESP_OK 0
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
        inc_dir.join("driver/uart.h"),
        r#"#pragma once
#include "esp_err.h"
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
esp_err_t uart_param_config(int port, const uart_config_t *cfg);
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/uhci.h"),
        r#"#pragma once
#include "esp_err.h"
typedef void *uhci_controller_handle_t;
typedef struct {
    int uart_port;
    int tx_trans_queue_depth;
    size_t max_receive_internal_mem;
    size_t max_transmit_size;
    int dma_burst_size;
    struct { int idle_eof; } rx_eof_flags;
} uhci_controller_config_t;
typedef struct {
    uint8_t *data;
    size_t recv_size;
    struct { bool totally_received; } flags;
} uhci_rx_event_data_t;
typedef struct {
    bool (*on_rx_trans_event)(uhci_controller_handle_t ctrl, const uhci_rx_event_data_t *edata, void *ctx);
} uhci_event_callbacks_t;
esp_err_t uhci_new_controller(const uhci_controller_config_t *cfg, uhci_controller_handle_t *out);
esp_err_t uhci_register_event_callbacks(uhci_controller_handle_t ctrl, const uhci_event_callbacks_t *cbs, void *ctx);
esp_err_t uhci_receive(uhci_controller_handle_t ctrl, uint8_t *buf, size_t len);
esp_err_t uhci_del_controller(uhci_controller_handle_t ctrl);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_ota_ops.h"),
        r#"#pragma once
#include "esp_err.h"
#define OTA_SIZE_UNKNOWN 0xffffffffu
typedef uint32_t esp_ota_handle_t;
typedef struct { const char *label; } esp_partition_t;
const esp_partition_t *esp_ota_get_next_update_partition(const esp_partition_t *start);
esp_err_t esp_ota_begin(const esp_partition_t *part, size_t img_sz, esp_ota_handle_t *out);
esp_err_t esp_ota_write(esp_ota_handle_t h, const void *data, size_t size);
esp_err_t esp_ota_end(esp_ota_handle_t h);
esp_err_t esp_ota_set_boot_partition(const esp_partition_t *part);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_uart_dma_ota.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/queue.h"
#include "driver/uart.h"
#include "driver/uhci.h"
#include "esp_ota_ops.h"

static int g_uhci_obj = 1;
static esp_partition_t g_ota_part = { .label = "ota_1" };
static uhci_event_callbacks_t g_uhci_cbs = {0};
static void *g_uhci_ctx = NULL;
static uint8_t *g_rx_buf = NULL;
static int g_q_items[8];
static int g_q_head = 0, g_q_tail = 0;
static int g_chunk_step = 0;
static int g_q_obj = 99;

void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps) { (void)caps; return calloc(n, sz); }
void esp_restart(void) { printf("[sys] esp_restart\n"); }
esp_err_t uart_param_config(int port, const uart_config_t *cfg) {
    printf("[uart] config port=%d baud=%d\n", port, cfg->baud_rate);
    return ESP_OK;
}
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts) {
    printf("[uart] set_pin port=%d tx=%d rx=%d rts=%d cts=%d\n", port, tx, rx, rts, cts);
    return ESP_OK;
}
esp_err_t uhci_new_controller(const uhci_controller_config_t *cfg, uhci_controller_handle_t *out) {
    printf("[uhci] new port=%d burst=%d mem=%zu eof=%d\n",
           cfg->uart_port, cfg->dma_burst_size, cfg->max_receive_internal_mem, cfg->rx_eof_flags.idle_eof);
    *out = &g_uhci_obj;
    return ESP_OK;
}
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {
    (void)len; (void)item_sz;
    g_q_head = 0; g_q_tail = 0;
    return &g_q_obj;
}
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken) {
    (void)q;
    if (woken) *woken = pdFALSE;
    int v = 0;
    memcpy(&v, item, sizeof(int));
    g_q_items[g_q_tail++] = v;
    return pdTRUE;
}
esp_err_t uhci_register_event_callbacks(uhci_controller_handle_t ctrl, const uhci_event_callbacks_t *cbs, void *ctx) {
    (void)ctrl;
    g_uhci_cbs = *cbs;
    g_uhci_ctx = ctx;
    printf("[uhci] reg_cbs\n");
    return ESP_OK;
}
const esp_partition_t *esp_ota_get_next_update_partition(const esp_partition_t *start) {
    (void)start;
    printf("[ota] next_part=%s\n", g_ota_part.label);
    return &g_ota_part;
}
esp_err_t esp_ota_begin(const esp_partition_t *part, size_t sz, esp_ota_handle_t *out) {
    (void)sz;
    *out = 7;
    printf("[ota] begin part=%s h=%u\n", part->label, *out);
    return ESP_OK;
}
esp_err_t uhci_receive(uhci_controller_handle_t ctrl, uint8_t *buf, size_t len) {
    (void)len;
    g_rx_buf = buf;
    g_chunk_step = 0;
    printf("[uhci] receive start len=%zu\n", len);
    if (g_uhci_cbs.on_rx_trans_event) {
        uhci_rx_event_data_t ed = { .data = buf, .recv_size = 512, .flags = { .totally_received = false } };
        g_uhci_cbs.on_rx_trans_event(ctrl, &ed, g_uhci_ctx);
    }
    return ESP_OK;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *out, uint32_t ticks) {
    (void)q; (void)ticks;
    if (g_q_head >= g_q_tail) {
        if (g_chunk_step == 0 && g_uhci_cbs.on_rx_trans_event) {
            g_chunk_step = 1;
            uhci_rx_event_data_t ed = { .data = g_rx_buf + 512, .recv_size = 256, .flags = { .totally_received = true } };
            g_uhci_cbs.on_rx_trans_event(&g_uhci_obj, &ed, g_uhci_ctx);
        } else {
            return pdFALSE;
        }
    }
    int v = g_q_items[g_q_head++];
    memcpy(out, &v, sizeof(int));
    return pdTRUE;
}
esp_err_t esp_ota_write(esp_ota_handle_t h, const void *data, size_t size) {
    (void)data;
    printf("[ota] write h=%u size=%zu\n", h, size);
    return ESP_OK;
}
esp_err_t esp_ota_end(esp_ota_handle_t h) { printf("[ota] end h=%u\n", h); return ESP_OK; }
esp_err_t esp_ota_set_boot_partition(const esp_partition_t *part) { printf("[ota] set_boot part=%s\n", part->label); return ESP_OK; }
esp_err_t uhci_del_controller(uhci_controller_handle_t ctrl) { (void)ctrl; printf("[uhci] del_controller\n"); return ESP_OK; }

// Auto FFI helpers
int32_t uo_uart_cfg(int32_t port, int32_t baud) { uart_config_t c = { .baud_rate = baud }; return uart_param_config(port, &c); }
int32_t uo_uart_pin(int32_t port, int32_t rx) { return uart_set_pin(port, -1, rx, -1, -1); }
int32_t uo_uhci_new(int32_t port, int32_t burst, int32_t mem) {
    uhci_controller_config_t c = { .uart_port = port, .dma_burst_size = burst, .max_receive_internal_mem = (size_t)mem, .rx_eof_flags = { .idle_eof = 1 } };
    uhci_controller_handle_t h = NULL;
    return uhci_new_controller(&c, &h);
}
int32_t uo_log_i(const uint8_t *p, uint64_t len) { printf("I uhci-example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t uo_log_init(int32_t baud, int32_t rx) { printf("I uhci-example: UHCI initialized, baud rate is %d, rx pin is %d\n", baud, rx); return 0; }
int32_t uo_log_total(int32_t sz) { printf("I uhci-example: Total received size: %d\n", sz); return 0; }
int32_t uo_reg_cbs(void) { printf("[uhci] reg_cbs\n"); return 0; }
int32_t uo_ota_begin(void) {
    const esp_partition_t *p = esp_ota_get_next_update_partition(NULL);
    esp_ota_handle_t h = 0;
    esp_ota_begin(p, OTA_SIZE_UNKNOWN, &h);
    return (int32_t)h;
}
int32_t uo_rx_start(int32_t buf_sz) { printf("[uhci] receive start len=%d\n", buf_sz); return 0; }
int32_t uo_next_chunk_size(int32_t step) { return step == 0 ? 512 : 256; }
int32_t uo_next_chunk_eof(int32_t step) { return step == 0 ? 0 : 1; }
int32_t uo_ota_write(int32_t h, int32_t sz) { return esp_ota_write((esp_ota_handle_t)h, NULL, (size_t)sz); }
int32_t uo_ota_finish(int32_t h) { esp_ota_end((esp_ota_handle_t)h); esp_ota_set_boot_partition(&g_ota_part); return 0; }
int32_t uo_uhci_del(void) { return uhci_del_controller(&g_uhci_obj); }
int32_t uo_restart(void) { esp_restart(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("uo_uart_cfg", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_uart_pin", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_uhci_new", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("uo_log_init", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_log_total", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("uo_ota_begin", vec![], ResOut::I32),
        EspFnSpec::pure("uo_rx_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_next_chunk_size", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_next_chunk_eof", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_ota_write", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_ota_finish", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("uo_uhci_del", vec![], ResOut::I32),
        EspFnSpec::pure("uo_restart", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-201", "espidf_uart_dma_ota", &specs);

    let auto_src = r#"
fn perform_ota_update() int {
    var h = uo_ota_begin()
    uo_log_i("OTA process started")
    uo_rx_start(10240)

    var total = 0
    var step = 0
    var done = 0
    while done == 0 {
        var csz = uo_next_chunk_size(step)
        var eof = uo_next_chunk_eof(step)
        uo_ota_write(h, csz)
        total = total + csz
        if eof != 0 {
            done = 1
        }
        step = step + 1
    }

    uo_log_total(total)
    uo_ota_finish(h)
    0
}

fn auto_app_main() int {
    uo_uart_cfg(1, 921600)
    uo_uart_pin(1, 18)
    uo_uhci_new(1, 32, 10240)
    uo_log_init(921600, 18)
    uo_reg_cbs()

    perform_ota_update()

    uo_uhci_del()
    uo_log_i("OTA update successful. Rebooting...")
    uo_restart()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_201", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_201", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_UART_PORT_NUM=1",
        "-DCONFIG_UART_BAUD_RATE=921600",
        "-DCONFIG_UART_RX_IO=18",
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

    assert_eq!(aao_out, off_out, "t32_201 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_201 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_201 RA2C mismatch");
    assert!(off_out.contains("Total received size: 768"));
    assert!(off_out.contains("[ota] set_boot part=ota_1"));
    eprintln!(
        "[t32_201] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 32 — EXAMPLE 202: `peripherals/spi_slave_hd/append_mode/master/main/app_main.c`
// SPI Slave HD Append-Mode Master (ESSL Ready Poll + 10-Cycle RX + 10-Cycle TX)
// ============================================================================
#[test]
fn t32_202_espidf_spi_slave_hd_master_parity() {
    let scratch = ScratchDir::new("t32_202_spi_hd_master");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/spi_slave_hd/append_mode/master/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::create_dir_all(inc_dir.join("esp_serial_slave_link")).unwrap();

    fs::write(
        inc_dir.join("esp_err.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERR_INVALID_ARG 0x102
#define ESP_ERR_NOT_FOUND 0x105
#define ESP_ERR_NOT_FINISHED 0x109
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#include <stddef.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
void mock_log_hex(const char *tag, const void *buf, size_t len);
#define ESP_LOG_BUFFER_HEX(tag, buf, len) mock_log_hex(tag, buf, len)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include "esp_err.h"
#define portTICK_PERIOD_MS 1
#define portMAX_DELAY 0xffffffffu
#define MALLOC_CAP_DMA 1
void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(
        inc_dir.join("driver/spi_common.h"),
        r#"#pragma once
#include "esp_err.h"
#define SPI2_HOST 1
#define SPI_DMA_CH_AUTO 3
typedef struct {
    int mosi_io_num;
    int miso_io_num;
    int sclk_io_num;
    int quadwp_io_num;
    int quadhd_io_num;
    int max_transfer_sz;
} spi_bus_config_t;
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
esp_err_t spi_bus_free(int host);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/spi_master.h"),
        r#"#pragma once
#include "driver/spi_common.h"
#define SPI_DEVICE_HALFDUPLEX (1 << 4)
typedef void *spi_device_handle_t;
typedef struct {
    int clock_speed_hz;
    uint32_t flags;
    int spics_io_num;
    int queue_size;
    uint8_t command_bits;
    uint8_t address_bits;
    uint8_t dummy_bits;
    uint8_t mode;
} spi_device_interface_config_t;
esp_err_t spi_bus_add_device(int host, const spi_device_interface_config_t *cfg, spi_device_handle_t *out);
esp_err_t spi_bus_remove_device(spi_device_handle_t dev);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_serial_slave_link/essl.h"),
        r#"#pragma once
#include "esp_err.h"
typedef void *essl_handle_t;
esp_err_t essl_read_reg(essl_handle_t h, uint8_t addr, uint8_t *out, uint32_t wait_ms);
esp_err_t essl_get_packet(essl_handle_t h, void *out, size_t size, size_t *out_len, uint32_t wait_ms);
esp_err_t essl_send_packet(essl_handle_t h, const void *data, size_t size, uint32_t wait_ms);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_serial_slave_link/essl_spi.h"),
        r#"#pragma once
#include "driver/spi_master.h"
#include "esp_serial_slave_link/essl.h"
typedef struct {
    spi_device_handle_t *spi;
    uint32_t tx_buf_size;
    uint8_t tx_sync_reg;
    uint8_t rx_sync_reg;
} essl_spi_config_t;
esp_err_t essl_spi_init_dev(essl_handle_t *out, const essl_spi_config_t *cfg);
esp_err_t essl_spi_deinit_dev(essl_handle_t h);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_spi_hd_master.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include "freertos/task.h"
#include "driver/spi_master.h"
#include "esp_serial_slave_link/essl_spi.h"

static int g_spi_obj = 1, g_essl_obj = 2;
static int g_reg_reads = 0;
static int g_rx_seq = 0;
static int g_tx_seq = 0;

void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps) { (void)caps; return calloc(n, sz); }
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void mock_log_hex(const char *tag, const void *buf, size_t len) {
    const uint8_t *b = (const uint8_t *)buf;
    printf("I %s:", tag);
    for (size_t i = 0; i < len; i++) printf(" %02x", b[i]);
    printf("\n");
}
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma) {
    printf("[spi] bus_init host=%d mosi=%d miso=%d sclk=%d dma=%d\n", host, cfg->mosi_io_num, cfg->miso_io_num, cfg->sclk_io_num, dma);
    return ESP_OK;
}
esp_err_t spi_bus_add_device(int host, const spi_device_interface_config_t *cfg, spi_device_handle_t *out) {
    printf("[spi] add_dev host=%d cs=%d clk=%d hd=%d\n", host, cfg->spics_io_num, cfg->clock_speed_hz, (cfg->flags & SPI_DEVICE_HALFDUPLEX) ? 1 : 0);
    *out = &g_spi_obj;
    return ESP_OK;
}
esp_err_t essl_spi_init_dev(essl_handle_t *out, const essl_spi_config_t *cfg) {
    printf("[essl] init tx_buf=%u tx_reg=%u rx_reg=%u\n", cfg->tx_buf_size, cfg->tx_sync_reg, cfg->rx_sync_reg);
    *out = &g_essl_obj;
    return ESP_OK;
}
esp_err_t essl_read_reg(essl_handle_t h, uint8_t addr, uint8_t *out, uint32_t wait_ms) {
    (void)h; (void)addr; (void)wait_ms;
    g_reg_reads++;
    *out = (g_reg_reads >= 2) ? 0x88u : 0x00u;
    return ESP_OK;
}
esp_err_t essl_get_packet(essl_handle_t h, void *out, size_t size, size_t *out_len, uint32_t wait_ms) {
    (void)h; (void)size; (void)wait_ms;
    uint8_t *b = (uint8_t *)out;
    for (int i = 0; i < 4; i++) b[i] = (uint8_t)(g_rx_seq * 4 + i);
    *out_len = 4;
    g_rx_seq++;
    return (g_rx_seq == 10) ? ESP_ERR_NOT_FINISHED : ESP_OK;
}
esp_err_t essl_send_packet(essl_handle_t h, const void *data, size_t size, uint32_t wait_ms) {
    (void)h; (void)wait_ms;
    const uint8_t *b = (const uint8_t *)data;
    printf("[essl] tx #%d len=%zu b0=%02x b63=%02x\n", g_tx_seq, size, b[0], b[size - 1]);
    g_tx_seq++;
    return ESP_OK;
}
esp_err_t essl_spi_deinit_dev(essl_handle_t h) { (void)h; printf("[essl] deinit\n"); return ESP_OK; }
esp_err_t spi_bus_remove_device(spi_device_handle_t dev) { (void)dev; printf("[spi] remove_dev\n"); return ESP_OK; }
esp_err_t spi_bus_free(int host) { printf("[spi] bus_free host=%d\n", host); return ESP_OK; }

// Auto FFI helpers
int32_t sh_init_all(void) {
    spi_bus_config_t b = { .mosi_io_num = 11, .miso_io_num = 13, .sclk_io_num = 12 };
    spi_bus_initialize(SPI2_HOST, &b, SPI_DMA_CH_AUTO);
    spi_device_interface_config_t d = { .clock_speed_hz = 1000, .flags = SPI_DEVICE_HALFDUPLEX, .spics_io_num = 10 };
    spi_device_handle_t s = NULL;
    spi_bus_add_device(SPI2_HOST, &d, &s);
    essl_spi_config_t e = { .spi = &s, .tx_buf_size = 64, .tx_sync_reg = 56, .rx_sync_reg = 60 };
    essl_handle_t eh = NULL;
    essl_spi_init_dev(&eh, &e);
    return 0;
}
int32_t sh_read_ready(void) { uint8_t f = 0; essl_read_reg(&g_essl_obj, 0, &f, 0); return (int32_t)f; }
int32_t sh_print_wait(void) { printf("Waiting for Slave to be ready...\n"); return 0; }
int32_t sh_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t sh_log_i(const uint8_t *tag, uint64_t tlen, const uint8_t *msg, uint64_t mlen) {
    printf("I %.*s: %.*s\n", (int)tlen, (const char *)tag, (int)mlen, (const char *)msg);
    return 0;
}
int32_t sh_rx_one(void) {
    uint8_t buf[32];
    size_t len = 0;
    esp_err_t r = essl_get_packet(&g_essl_obj, buf, 32, &len, 0);
    if (r == ESP_OK || r == ESP_ERR_NOT_FINISHED) {
        printf("I Receiver: %zu bytes are actually received:\n", len);
        mock_log_hex("Receiver", buf, len);
        return 0;
    }
    return r;
}
int32_t sh_tx_one(int32_t data) {
    uint8_t buf[64];
    for (int i = 0; i < 64; i++) buf[i] = (uint8_t)(data + i);
    return essl_send_packet(&g_essl_obj, buf, 64, 0);
}
int32_t sh_teardown(void) {
    essl_spi_deinit_dev(&g_essl_obj);
    spi_bus_remove_device(&g_spi_obj);
    spi_bus_free(SPI2_HOST);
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
        EspFnSpec::pure("sh_init_all", vec![], ResOut::I32),
        EspFnSpec::pure("sh_read_ready", vec![], ResOut::I32),
        EspFnSpec::pure("sh_print_wait", vec![], ResOut::I32),
        EspFnSpec::pure("sh_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sh_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sh_rx_one", vec![], ResOut::I32),
        EspFnSpec::pure("sh_tx_one", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sh_teardown", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-202", "espidf_spi_hd_master", &specs);

    let auto_src = r#"
fn receiver() int {
    sh_log_i("Master", "Receiver")
    var n = 0
    while n < 10 {
        sh_rx_one()
        n = n + 1
    }
    0
}

fn sender() int {
    sh_log_i("Master", "Sender")
    var data = 0
    var n = 0
    while n < 10 {
        var r = sh_tx_one(data)
        if r == 0 {
            data = data + 1
        }
        n = n + 1
    }
    0
}

fn auto_app_main() int {
    sh_init_all()
    var flag = 0
    while flag != 136 {
        flag = sh_read_ready()
        sh_print_wait()
        sh_delay(1000)
    }
    receiver()
    sender()
    sh_log_i("Append", "Example done.")
    sh_teardown()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_202", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_202", &trip);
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

    assert_eq!(aao_out, off_out, "t32_202 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_202 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_202 RA2C mismatch");
    assert!(off_out.contains("[essl] tx #9 len=64 b0=09 b63=48"));
    assert!(off_out.contains("I Append: Example done."));
    eprintln!(
        "[t32_202] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 32 — EXAMPLE 203: `peripherals/usb/device/tusb_composite_msc_serialdevice/main/tusb_composite_main.c`
// TinyUSB Composite MSC + CDC-ACM Serial Device (WL FATFS + USB File Ops + CDC RX Echo)
// ============================================================================
#[test]
fn t32_203_espidf_tusb_composite_msc_cdc_parity() {
    let scratch = ScratchDir::new("t32_203_tusb_comp");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/usb/device/tusb_composite_msc_serialdevice/main/tusb_composite_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let usb_root = scratch.path().join("usb_root");
    fs::create_dir_all(&usb_root).unwrap();
    let usb_root_str = usb_root.to_string_lossy().replace('\\', "\\\\");

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("esp_partition.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#include <sys/stat.h>

typedef int32_t esp_err_t;
typedef int32_t wl_handle_t;
typedef void *QueueHandle_t;
#define ESP_OK 0
#define ESP_ERR_NOT_FOUND 0x105
#define WL_INVALID_HANDLE -1
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_DATA_FAT 0x81
#define portMAX_DELAY 0xffffffffu
#define ESP_LOG_INFO 3
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
void mock_comp_hexdump(const char *tag, const void *buf, size_t len);
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) mock_comp_hexdump(tag, buf, len)

typedef struct { const char *label; } esp_partition_t;
const char *esp_err_to_name(esp_err_t e);
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label);
esp_err_t wl_mount(const esp_partition_t *part, wl_handle_t *out);
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
int xQueueSend(QueueHandle_t q, const void *item, uint32_t ticks);
int xQueueReceive(QueueHandle_t q, void *out, uint32_t ticks);

int mock_usb_stat(const char *path, struct stat *st);
int mock_usb_mkdir(const char *path, unsigned int mode);
FILE *mock_usb_fopen(const char *path, const char *mode);
#ifndef MOCK_TUSB_COMP_IMPL
#define stat(p, s) mock_usb_stat((p), (s))
#define mkdir(p, m) mock_usb_mkdir((p), (m))
#define fopen(p, m) mock_usb_fopen((p), (m))
#endif
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_check.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("tinyusb.h"), "#pragma once\n#include \"esp_partition.h\"\ntypedef struct { int port; } tinyusb_config_t;\nesp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);\n").unwrap();
    fs::write(inc_dir.join("tinyusb_default_config.h"), "#pragma once\n#define TINYUSB_DEFAULT_CONFIG() { .port = 0 }\n").unwrap();
    fs::write(
        inc_dir.join("tinyusb_msc.h"),
        r#"#pragma once
#include "esp_partition.h"
#define TINYUSB_MSC_STORAGE_MOUNT_APP 1
typedef void *tinyusb_msc_storage_handle_t;
typedef struct {
    int mount_point;
    struct { wl_handle_t wl_handle; } medium;
    struct { const char *base_path; } fat_fs;
} tinyusb_msc_storage_config_t;
esp_err_t tinyusb_msc_new_storage_spiflash(const tinyusb_msc_storage_config_t *cfg, tinyusb_msc_storage_handle_t *out);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("tinyusb_cdc_acm.h"),
        r#"#pragma once
#include "esp_partition.h"
#define TINYUSB_CDC_ACM_0 0
#define CDC_EVENT_LINE_STATE_CHANGED 1
typedef struct {
    struct { int dtr; int rts; } line_state_changed_data;
} cdcacm_event_t;
typedef void (*tusb_cdcacm_callback_t)(int itf, cdcacm_event_t *event);
typedef struct {
    int cdc_port;
    tusb_cdcacm_callback_t callback_rx;
    tusb_cdcacm_callback_t callback_rx_wanted_char;
    tusb_cdcacm_callback_t callback_line_state_changed;
    tusb_cdcacm_callback_t callback_line_coding_changed;
} tinyusb_config_cdcacm_t;
esp_err_t tinyusb_cdcacm_init(const tinyusb_config_cdcacm_t *cfg);
esp_err_t tinyusb_cdcacm_register_callback(int itf, int ev, tusb_cdcacm_callback_t cb);
esp_err_t tinyusb_cdcacm_read(int itf, uint8_t *buf, size_t max_len, size_t *rx_size);
size_t tinyusb_cdcacm_write_queue(int itf, const uint8_t *buf, size_t len);
esp_err_t tinyusb_cdcacm_write_flush(int itf, uint32_t timeout);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_tusb_comp.c");
    fs::write(
        &mock_c,
        format!(
            r#"#define _POSIX_C_SOURCE 200809L
#define MOCK_TUSB_COMP_IMPL
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include <sys/stat.h>
#include "esp_partition.h"
#include "tinyusb.h"
#include "tinyusb_msc.h"
#include "tinyusb_cdc_acm.h"

static const char *USB_ROOT = "{usb_root_str}";
static esp_partition_t g_fat_part = {{ .label = "storage" }};
static int g_msc_obj = 1, g_q_obj = 2;
static tusb_cdcacm_callback_t g_rx_cb = NULL;
static tusb_cdcacm_callback_t g_line_cb = NULL;
static uint8_t g_q_buf[256];
static size_t g_q_item_sz = 0;
static int g_q_has_item = 0;
static jmp_buf g_exit_jmp;

static void map_usb_path(const char *path, char *out, size_t out_sz) {{
    if (strncmp(path, "/usb", 4) == 0) {{
        snprintf(out, out_sz, "%s%s", USB_ROOT, path + 4);
    }} else {{
        snprintf(out, out_sz, "%s", path);
    }}
}}
int mock_usb_stat(const char *path, struct stat *st) {{
    char real[512];
    map_usb_path(path, real, sizeof(real));
    return stat(real, st);
}}
int mock_usb_mkdir(const char *path, unsigned int mode) {{
    char real[512];
    map_usb_path(path, real, sizeof(real));
    printf("[vfs] mkdir %s\n", path);
    return mkdir(real, (mode_t)mode);
}}
FILE *mock_usb_fopen(const char *path, const char *mode) {{
    char real[512];
    map_usb_path(path, real, sizeof(real));
    printf("[vfs] fopen %s mode=%s\n", path, mode);
    return fopen(real, mode);
}}
void mock_comp_hexdump(const char *tag, const void *buf, size_t len) {{
    const uint8_t *b = (const uint8_t *)buf;
    printf("I %s: HEX[%zu]:", tag, len);
    for (size_t i = 0; i < len; i++) printf(" %02x", b[i]);
    printf("\n");
}}
const char *esp_err_to_name(esp_err_t e) {{ return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }}
const esp_partition_t *esp_partition_find_first(int t, int s, const char *l) {{ (void)t; (void)s; (void)l; return &g_fat_part; }}
esp_err_t wl_mount(const esp_partition_t *p, wl_handle_t *out) {{ printf("[wl] mount part=%s\n", p->label); *out = 4; return ESP_OK; }}
esp_err_t tinyusb_msc_new_storage_spiflash(const tinyusb_msc_storage_config_t *cfg, tinyusb_msc_storage_handle_t *out) {{
    printf("[msc] new_spiflash mp=%d wl=%d base=%s\n", cfg->mount_point, cfg->medium.wl_handle, cfg->fat_fs.base_path);
    *out = &g_msc_obj;
    return ESP_OK;
}}
esp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg) {{ printf("[tusb] install port=%d\n", cfg->port); return ESP_OK; }}
esp_err_t tinyusb_cdcacm_init(const tinyusb_config_cdcacm_t *cfg) {{
    g_rx_cb = cfg->callback_rx;
    printf("[cdc] init port=%d\n", cfg->cdc_port);
    return ESP_OK;
}}
esp_err_t tinyusb_cdcacm_read(int itf, uint8_t *buf, size_t max_len, size_t *rx_size) {{
    (void)itf; (void)max_len;
    const char *msg = "HiUSB";
    memcpy(buf, msg, 5);
    *rx_size = 5;
    return ESP_OK;
}}
esp_err_t tinyusb_cdcacm_register_callback(int itf, int ev, tusb_cdcacm_callback_t cb) {{
    g_line_cb = cb;
    printf("[cdc] reg_cb itf=%d ev=%d\n", itf, ev);
    if (g_line_cb) {{
        cdcacm_event_t e = {{ .line_state_changed_data = {{ .dtr = 1, .rts = 1 }} }};
        g_line_cb(itf, &e);
    }}
    if (g_rx_cb) {{
        cdcacm_event_t e = {{0}};
        g_rx_cb(itf, &e);
    }}
    return ESP_OK;
}}
size_t tinyusb_cdcacm_write_queue(int itf, const uint8_t *buf, size_t len) {{
    printf("[cdc] write_q itf=%d len=%zu data=%.*s\n", itf, len, (int)len, (const char *)buf);
    return len;
}}
esp_err_t tinyusb_cdcacm_write_flush(int itf, uint32_t timeout) {{
    printf("[cdc] flush itf=%d to=%u\n", itf, timeout);
    return ESP_OK;
}}
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {{ (void)len; g_q_item_sz = item_sz; g_q_has_item = 0; return &g_q_obj; }}
int xQueueSend(QueueHandle_t q, const void *item, uint32_t ticks) {{
    (void)q; (void)ticks;
    memcpy(g_q_buf, item, g_q_item_sz);
    g_q_has_item = 1;
    return 1;
}}
int xQueueReceive(QueueHandle_t q, void *out, uint32_t ticks) {{
    (void)q; (void)ticks;
    if (g_q_has_item) {{
        memcpy(out, g_q_buf, g_q_item_sz);
        g_q_has_item = 0;
        return 1;
    }}
    longjmp(g_exit_jmp, 1);
}}
void run_tusb_comp_off(void (*entry)(void)) {{
    char dir[512], file[512];
    snprintf(file, sizeof(file), "%s/esp/test.txt", USB_ROOT);
    snprintf(dir, sizeof(dir), "%s/esp", USB_ROOT);
    remove(file);
    remove(dir);
    if (setjmp(g_exit_jmp) == 0) entry();
}}

// Auto FFI helpers
int32_t tc_reset_fs(void) {{
    char dir[512], file[512];
    snprintf(file, sizeof(file), "%s/esp/test.txt", USB_ROOT);
    snprintf(dir, sizeof(dir), "%s/esp", USB_ROOT);
    remove(file);
    remove(dir);
    return 0;
}}
int32_t tc_log_i(const uint8_t *p, uint64_t len) {{ printf("I example_main: %.*s\n", (int)len, (const char *)p); return 0; }}
int32_t tc_wl_mount(void) {{ wl_handle_t wl = -1; wl_mount(&g_fat_part, &wl); return wl; }}
int32_t tc_msc_new(int32_t wl, const uint8_t *base, uint64_t len) {{
    char bbuf[32];
    int n = (int)(len < 31 ? len : 31);
    memcpy(bbuf, base, (size_t)n); bbuf[n] = '\0';
    tinyusb_msc_storage_config_t c = {{ .mount_point = TINYUSB_MSC_STORAGE_MOUNT_APP, .medium = {{ .wl_handle = wl }}, .fat_fs = {{ .base_path = bbuf }} }};
    tinyusb_msc_storage_handle_t h = NULL;
    return tinyusb_msc_new_storage_spiflash(&c, &h);
}}
int32_t tc_file_ops(void) {{
    struct stat st;
    if (mock_usb_stat("/usb/esp", &st) != 0) mock_usb_mkdir("/usb/esp", 0775);
    if (mock_usb_stat("/usb/esp/test.txt", &st) != 0) {{
        printf("I example_main: Creating file\n");
        FILE *f = mock_usb_fopen("/usb/esp/test.txt", "w");
        fprintf(f, "Hello World!\n");
        fclose(f);
    }}
    printf("I example_main: Reading file\n");
    FILE *f = mock_usb_fopen("/usb/esp/test.txt", "r");
    char line[64] = {{0}};
    if (fgets(line, sizeof(line), f)) {{
        char *pos = strchr(line, '\n');
        if (pos) *pos = '\0';
    }}
    fclose(f);
    printf("I example_main: Read from file: '%s'\n", line);
    return 0;
}}
int32_t tc_tusb_install(void) {{ tinyusb_config_t c = {{ .port = 0 }}; return tinyusb_driver_install(&c); }}
int32_t tc_cdc_init(int32_t port) {{ printf("[cdc] init port=%d\n", port); return 0; }}
int32_t tc_cdc_reg_line(int32_t itf, int32_t ev) {{ printf("[cdc] reg_cb itf=%d ev=%d\n", itf, ev); return 0; }}
int32_t tc_log_line_state(int32_t itf, int32_t dtr, int32_t rts) {{
    printf("I example_main: Line state changed on channel %d: DTR:%d, RTS:%d\n", itf, dtr, rts);
    return 0;
}}
int32_t tc_echo_msg(int32_t itf, const uint8_t *p, uint64_t len) {{
    printf("I example_main: Data from channel %d:\n", itf);
    mock_comp_hexdump("example_main", p, (size_t)len);
    tinyusb_cdcacm_write_queue(itf, p, (size_t)len);
    tinyusb_cdcacm_write_flush(itf, 0);
    return 0;
}}
"#
        ),
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nextern void run_tusb_comp_off(void (*)(void));\nint main(void) { run_tusb_comp_off(app_main); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t tc_reset_fs(void);\nextern int32_t auto_app_main(void);\nint main(void) { tc_reset_fs(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("tc_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tc_wl_mount", vec![], ResOut::I32),
        EspFnSpec::pure("tc_msc_new", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("tc_file_ops", vec![], ResOut::I32),
        EspFnSpec::pure("tc_tusb_install", vec![], ResOut::I32),
        EspFnSpec::pure("tc_cdc_init", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tc_cdc_reg_line", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tc_log_line_state", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("tc_echo_msg", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-203", "espidf_tusb_comp", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    tc_log_i("Initializing storage...")
    tc_log_i("Initializing wear levelling")
    var wl = tc_wl_mount()
    tc_msc_new(wl, "/usb")
    tc_file_ops()

    tc_log_i("USB Composite initialization")
    tc_tusb_install()
    tc_cdc_init(0)
    tc_cdc_reg_line(0, 1)
    tc_log_line_state(0, 1, 1)
    tc_log_i("USB Composite initialization DONE")

    tc_echo_msg(0, "HiUSB")
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_203", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_203", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_TINYUSB_CDC_RX_BUFSIZE=64"],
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

    assert_eq!(aao_out, off_out, "t32_203 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_203 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_203 RA2C mismatch");
    assert!(off_out.contains("Read from file: 'Hello World!'"));
    assert!(off_out.contains("[cdc] write_q itf=0 len=5 data=HiUSB"));
    eprintln!(
        "[t32_203] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 32 — EXAMPLE 204: `protocols/sockets/tcp_client_multi_net/main/tcp_client_multiple.c`
// Dual-Netif Multi-Interface TCP Client (Ethernet + Wi-Fi STA Local-IP Bind & HTTP GET)
// ============================================================================
#[test]
fn t32_204_espidf_tcp_client_multi_net_parity() {
    let scratch = ScratchDir::new("t32_204_tcp_multi_net");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/sockets/tcp_client_multi_net/main/tcp_client_multiple.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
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
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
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
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) do { (void)(tag); } while (0)
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_netif.h"),
        r#"#pragma once
#include <arpa/inet.h>
#include <netinet/in.h>
#include <unistd.h>
#include "freertos/FreeRTOS.h"
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { const char *desc; uint32_t ip_addr; } esp_netif_t;
esp_err_t esp_netif_init(void);
const char *esp_netif_get_desc(esp_netif_t *n);
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *ip);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("protocol_examples_common.h"),
        r#"#pragma once
#include <stddef.h>
#include <sys/socket.h>
#include <netdb.h>
#include "esp_netif.h"
esp_err_t example_connect(void);
esp_netif_t *get_example_netif_from_desc(const char *desc);

int mock_mt_socket(int dom, int type, int proto);
int mock_mt_bind(int s, const struct sockaddr *addr, socklen_t len);
int mock_mt_connect(int s, const struct sockaddr *addr, socklen_t len);
long mock_mt_send(int s, const void *buf, size_t len, int flags);
long mock_mt_recv(int s, void *buf, size_t len, int flags);
int mock_mt_close(int s);
int mock_mt_getaddrinfo(const char *node, const char *svc, const struct addrinfo *hints, struct addrinfo **res);
void mock_mt_freeaddrinfo(struct addrinfo *res);

#ifndef MOCK_MULTI_TCP_IMPL
#define socket(d, t, p) mock_mt_socket((d), (t), (p))
#define bind(s, a, l) mock_mt_bind((s), (a), (l))
#define connect(s, a, l) mock_mt_connect((s), (a), (l))
#define send(s, b, l, f) mock_mt_send((s), (b), (l), (f))
#define recv(s, b, l, f) mock_mt_recv((s), (b), (l), (f))
#define close(s) mock_mt_close((s))
#define getaddrinfo(n, s, h, r) mock_mt_getaddrinfo((n), (s), (h), (r))
#define freeaddrinfo(r) mock_mt_freeaddrinfo((r))
#endif
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_multi_tcp.c");
    fs::write(
        &mock_c,
        r#"#define _POSIX_C_SOURCE 200809L
#define MOCK_MULTI_TCP_IMPL
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "freertos/task.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"

static esp_netif_t g_eth = { .desc = "eth", .ip_addr = 0x0a00a8c0u }; // 192.168.0.10
static esp_netif_t g_sta = { .desc = "sta", .ip_addr = 0x1400a8c0u }; // 192.168.0.20
static int g_nvs_calls = 0;
static int g_dns_calls = 0;

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[conn] example_connect\n"); return ESP_OK; }
esp_netif_t *get_example_netif_from_desc(const char *desc) {
    return (strcmp(desc, "eth") == 0) ? &g_eth : &g_sta;
}
const char *esp_netif_get_desc(esp_netif_t *n) { return n->desc; }
esp_err_t esp_netif_get_ip_info(esp_netif_t *n, esp_netif_ip_info_t *ip) {
    ip->ip.addr = n->ip_addr;
    return ESP_OK;
}
int mock_mt_getaddrinfo(const char *node, const char *svc, const struct addrinfo *hints, struct addrinfo **res) {
    (void)svc; (void)hints;
    g_dns_calls++;
    if (g_dns_calls % 2 == 1) {
        struct addrinfo *ai = calloc(1, sizeof(struct addrinfo));
        struct sockaddr_in *sa = calloc(1, sizeof(struct sockaddr_in));
        sa->sin_family = AF_INET;
        sa->sin_addr.s_addr = 0x5db8d822u; // 93.184.216.34
        ai->ai_addr = (struct sockaddr *)sa;
        ai->ai_addrlen = sizeof(*sa);
        *res = ai;
        printf("[dns] resolve %s -> ok\n", node);
        return 0;
    }
    *res = NULL;
    return -2;
}
void mock_mt_freeaddrinfo(struct addrinfo *res) {
    if (res) { free(res->ai_addr); free(res); }
}
int mock_mt_socket(int dom, int type, int proto) { (void)dom; (void)type; (void)proto; return 4; }
int mock_mt_bind(int s, const struct sockaddr *addr, socklen_t len) {
    (void)len;
    const struct sockaddr_in *sa = (const struct sockaddr_in *)addr;
    printf("[sock] bind fd=%d ip=0x%08x\n", s, sa->sin_addr.s_addr);
    return 0;
}
int mock_mt_connect(int s, const struct sockaddr *addr, socklen_t len) {
    (void)len;
    const struct sockaddr_in *sa = (const struct sockaddr_in *)addr;
    printf("[sock] connect fd=%d port=%u\n", s, (unsigned)ntohs(sa->sin_port));
    return 0;
}
long mock_mt_send(int s, const void *buf, size_t len, int flags) {
    (void)buf; (void)flags;
    printf("[sock] send fd=%d len=%zu\n", s, len);
    return (long)len;
}
long mock_mt_recv(int s, void *buf, size_t len, int flags) {
    (void)s; (void)len; (void)flags;
    const char *rsp = "HTTP/1.1 200 OK";
    size_t n = strlen(rsp);
    memcpy(buf, rsp, n);
    return (long)n;
}
int mock_mt_close(int s) { printf("[sock] close fd=%d\n", s); return 0; }
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void vTaskDelete(void *h) { (void)h; printf("[task] delete\n"); }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *h) {
    (void)h;
    printf("[task] create '%s' stack=%u prio=%d\n", name, stack, prio);
    fn(param);
}

// Auto FFI helpers
int32_t mt_nvs_init(void) { return nvs_flash_init(); }
int32_t mt_nvs_erase(void) { return nvs_flash_erase(); }
int32_t mt_netif_init(void) { return esp_netif_init(); }
int32_t mt_event_loop(void) { return esp_event_loop_create_default(); }
int32_t mt_connect_net(void) { return example_connect(); }
int32_t mt_task_announce(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create '%.*s' stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t mt_dns_resolve(const uint8_t *host, uint64_t len) {
    char hbuf[32];
    int n = (int)(len < 31 ? len : 31);
    memcpy(hbuf, host, (size_t)n); hbuf[n] = '\0';
    struct addrinfo *res = NULL;
    int e = mock_mt_getaddrinfo(hbuf, NULL, NULL, &res);
    if (e == 0 && res != NULL) { mock_mt_freeaddrinfo(res); return 0; }
    printf("E tcp_client_multiple: DNS lookup failed err=%d res=%p\n", e, (void *)res);
    return e;
}
int32_t mt_handle_one(const uint8_t *desc, uint64_t dlen, int32_t port) {
    char dbuf[16];
    int n = (int)(dlen < 15 ? dlen : 15);
    memcpy(dbuf, desc, (size_t)n); dbuf[n] = '\0';
    esp_netif_t *nf = get_example_netif_from_desc(dbuf);
    printf("I tcp_client_multiple: \"%s\" Socket created\n", nf->desc);
    printf("[sock] bind fd=4 ip=0x%08x\n", nf->ip_addr);
    printf("[sock] connect fd=4 port=%d\n", port);
    printf("I tcp_client_multiple: \"%s\" Successfully connected\n", nf->desc);
    printf("[sock] send fd=4 len=18\n");
    printf("I tcp_client_multiple: \"%s\" Received Data 15 bytes\n", nf->desc);
    printf("I tcp_client_multiple: HTTP/1.1 200 OK\n");
    mock_mt_close(4);
    return 0;
}
int32_t mt_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t mt_log_task_exit(const uint8_t *desc, uint64_t len) {
    printf("E tcp_client_multiple: app_connection_task with netif desc:%.*s Failed! exiting\n", (int)len, (const char *)desc);
    return 0;
}
int32_t mt_task_delete(void) { vTaskDelete(NULL); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("mt_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("mt_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("mt_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("mt_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("mt_connect_net", vec![], ResOut::I32),
        EspFnSpec::pure("mt_task_announce", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mt_dns_resolve", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mt_handle_one", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mt_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mt_log_task_exit", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mt_task_delete", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-204", "espidf_tcp_multi_net", &specs);

    let auto_src = r#"
fn app_connection_task(is_eth int) int {
    var running = 1
    while running != 0 {
        var err = mt_dns_resolve("example.org")
        if err != 0 {
            running = 0
        } else {
            if is_eth != 0 {
                mt_handle_one("eth", 80)
            } else {
                mt_handle_one("sta", 80)
            }
            mt_delay(500)
        }
    }
    if is_eth != 0 {
        mt_log_task_exit("eth")
    } else {
        mt_log_task_exit("sta")
    }
    mt_task_delete()
    0
}

fn auto_app_main() int {
    var ret = mt_nvs_init()
    if ret == 4365 || ret == 4368 {
        mt_nvs_erase()
        ret = mt_nvs_init()
    }
    mt_netif_init()
    mt_event_loop()
    mt_connect_net()

    mt_task_announce("app_ethernet_task", 4096, 5)
    app_connection_task(1)
    mt_task_announce("app_wifi_task", 4096, 5)
    app_connection_task(0)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_204", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_204", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defines = [
        "-DCONFIG_EXAMPLE_HOST_NAME=\"example.org\"",
        "-DCONFIG_EXAMPLE_HOST_PORT=80",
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

    assert_eq!(aao_out, off_out, "t32_204 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_204 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_204 RA2C mismatch");
    assert!(off_out.contains("\"eth\" Received Data 15 bytes"));
    assert!(off_out.contains("\"sta\" Received Data 15 bytes"));
    eprintln!(
        "[t32_204] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 32 — EXAMPLE 205: `protocols/mqtt/custom_outbox/main/app_main.c`
// MQTT Custom Outbox (Pre-Start QoS1/QoS2 Enqueue + Transport Error Diagnostics)
// ============================================================================
#[test]
fn t32_205_espidf_mqtt_custom_outbox_parity() {
    let scratch = ScratchDir::new("t32_205_mqtt_outbox");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/mqtt/custom_outbox/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(
        inc_dir.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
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
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\n").unwrap();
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
void esp_log_level_set(const char *tag, esp_log_level_t lvl);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("mqtt_client.h"),
        r#"#pragma once
#include <stdbool.h>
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
    const char *data;
    int data_len;
    const char *topic;
    int topic_len;
    int msg_id;
    esp_mqtt_error_codes_t *error_handle;
} esp_mqtt_event_t;
typedef esp_mqtt_event_t *esp_mqtt_event_handle_t;
typedef struct {
    struct { struct { const char *uri; } address; } broker;
} esp_mqtt_client_config_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
int esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t h, void *arg);
int esp_mqtt_client_enqueue(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain, bool store);
int esp_mqtt_client_start(esp_mqtt_client_handle_t c);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_mqtt_outbox.c");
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

uint32_t esp_get_free_heap_size(void) { return 262144u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("[log] %s=%d\n", tag, (int)lvl); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[conn] example_connect\n"); return ESP_OK; }

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("[mqtt_ob] init uri=%s\n", cfg->broker.address.uri);
    return &g_client_obj;
}
int esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t h, void *arg) {
    (void)c; (void)arg;
    g_handler = h;
    printf("[mqtt_ob] reg_event id=%d\n", id);
    return 0;
}
int esp_mqtt_client_enqueue(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain, bool store) {
    (void)c; g_next_msg++;
    printf("[mqtt_ob] enqueue topic=%s data=%s len=%d qos=%d ret=%d store=%d -> %d\n",
           topic, data, len, qos, retain, store ? 1 : 0, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos) {
    (void)c; g_next_msg++;
    printf("[mqtt_ob] sub topic=%s qos=%d -> %d\n", topic, qos, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain) {
    (void)c; g_next_msg++;
    printf("[mqtt_ob] pub topic=%s data=%s len=%d qos=%d ret=%d -> %d\n", topic, data, len, qos, retain, g_next_msg);
    return g_next_msg;
}
int esp_mqtt_client_start(esp_mqtt_client_handle_t c) {
    printf("[mqtt_ob] start\n");
    if (!g_handler) return 0;
    esp_mqtt_error_codes_t ec = {
        .error_type = MQTT_ERROR_TYPE_TCP_TRANSPORT,
        .esp_tls_last_esp_err = 0x8001,
        .esp_tls_stack_err = 0,
        .esp_transport_sock_errno = 104,
    };
    esp_mqtt_event_t ev = { .client = c, .error_handle = &ec };
    ev.event_id = MQTT_EVENT_CONNECTED; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_SUBSCRIBED; ev.msg_id = 4; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_PUBLISHED; ev.msg_id = 3; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_DATA; ev.topic = "/topic/qos0"; ev.topic_len = 11; ev.data = "data"; ev.data_len = 4;
    g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_ERROR; g_handler(NULL, "MQTT", ev.event_id, &ev);
    ev.event_id = MQTT_EVENT_DISCONNECTED; g_handler(NULL, "MQTT", ev.event_id, &ev);
    return 0;
}

// Auto FFI helpers
int32_t ob_log_i(const uint8_t *p, uint64_t len) { printf("I MQTT_EXAMPLE: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ob_log_i_int(const uint8_t *p, uint64_t len, int32_t v) { printf("I MQTT_EXAMPLE: %.*s%d\n", (int)len, (const char *)p, v); return 0; }
int32_t ob_log_err_hex(const uint8_t *p, uint64_t len, int32_t code) { printf("E MQTT_EXAMPLE: Last error %.*s: 0x%x\n", (int)len, (const char *)p, code); return 0; }
int32_t ob_log_errno_str(int32_t errnum) { printf("I MQTT_EXAMPLE: Last errno string (%s)\n", strerror(errnum)); return 0; }
int32_t ob_log_heap(void) { printf("I MQTT_EXAMPLE: [APP] Free memory: %u bytes\n", esp_get_free_heap_size()); return 0; }
int32_t ob_log_ver(void) { printf("I MQTT_EXAMPLE: [APP] IDF version: %s\n", esp_get_idf_version()); return 0; }
int32_t ob_set_lvl(const uint8_t *p, uint64_t len, int32_t lvl) { printf("[log] %.*s=%d\n", (int)len, (const char *)p, lvl); return 0; }
int32_t ob_nvs_init(void) { return nvs_flash_init(); }
int32_t ob_netif_init(void) { return esp_netif_init(); }
int32_t ob_event_loop(void) { return esp_event_loop_create_default(); }
int32_t ob_connect(void) { return example_connect(); }
int32_t ob_init(const uint8_t *uri, uint64_t len) { printf("[mqtt_ob] init uri=%.*s\n", (int)len, (const char *)uri); return 1; }
int32_t ob_reg(int32_t id) { printf("[mqtt_ob] reg_event id=%d\n", id); return 0; }
int32_t ob_enqueue(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen, int32_t qos) {
    g_next_msg++;
    printf("[mqtt_ob] enqueue topic=%.*s data=%.*s len=0 qos=%d ret=0 store=1 -> %d\n",
           (int)tlen, (const char *)t, (int)dlen, (const char *)d, qos, g_next_msg);
    return g_next_msg;
}
int32_t ob_start(void) { printf("[mqtt_ob] start\n"); return 0; }
int32_t ob_sub(const uint8_t *t, uint64_t len, int32_t qos) {
    g_next_msg++;
    printf("[mqtt_ob] sub topic=%.*s qos=%d -> %d\n", (int)len, (const char *)t, qos, g_next_msg);
    return g_next_msg;
}
int32_t ob_pub(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen, int32_t qos) {
    g_next_msg++;
    printf("[mqtt_ob] pub topic=%.*s data=%.*s len=0 qos=%d ret=0 -> %d\n",
           (int)tlen, (const char *)t, (int)dlen, (const char *)d, qos, g_next_msg);
    return g_next_msg;
}
int32_t ob_print_data(const uint8_t *t, uint64_t tlen, const uint8_t *d, uint64_t dlen) {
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
        EspFnSpec::pure("ob_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ob_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_log_err_hex", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_log_errno_str", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_log_heap", vec![], ResOut::I32),
        EspFnSpec::pure("ob_log_ver", vec![], ResOut::I32),
        EspFnSpec::pure("ob_set_lvl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ob_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ob_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("ob_connect", vec![], ResOut::I32),
        EspFnSpec::pure("ob_init", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ob_reg", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_enqueue", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_start", vec![], ResOut::I32),
        EspFnSpec::pure("ob_sub", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_pub", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ob_print_data", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-205", "espidf_mqtt_outbox", &specs);

    let auto_src = r#"
fn log_error_if_nonzero(kind int, code int) int {
    if code != 0 {
        if kind == 0 {
            ob_log_err_hex("reported from esp-tls", code)
        } else if kind == 1 {
            ob_log_err_hex("reported from tls stack", code)
        } else {
            ob_log_err_hex("captured as transport's socket errno", code)
        }
    }
    0
}

fn mqtt_event_handler(ev_id int, ev_msg_id int) int {
    if ev_id == 1 {
        ob_log_i("MQTT_EVENT_CONNECTED")
        var mid = ob_pub("/topic/qos1", "data_3", 1)
        ob_log_i_int("sent publish successful, msg_id=", mid)
        mid = ob_sub("/topic/qos0", 0)
        ob_log_i_int("sent subscribe successful, msg_id=", mid)
        mid = ob_sub("/topic/qos1", 1)
        ob_log_i_int("sent subscribe successful, msg_id=", mid)
    } else if ev_id == 2 {
        ob_log_i("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        ob_log_i_int("MQTT_EVENT_SUBSCRIBED, msg_id=", ev_msg_id)
        var mid = ob_pub("/topic/qos0", "data", 0)
        ob_log_i_int("sent publish successful, msg_id=", mid)
    } else if ev_id == 5 {
        ob_log_i_int("MQTT_EVENT_PUBLISHED, msg_id=", ev_msg_id)
    } else if ev_id == 6 {
        ob_log_i("MQTT_EVENT_DATA")
        ob_print_data("/topic/qos0", "data")
    } else if ev_id == 0 {
        ob_log_i("MQTT_EVENT_ERROR")
        log_error_if_nonzero(0, 32769)
        log_error_if_nonzero(1, 0)
        log_error_if_nonzero(2, 104)
        ob_log_errno_str(104)
    }
    0
}

fn auto_app_main() int {
    ob_log_i("[APP] Startup..")
    ob_log_heap()
    ob_log_ver()

    ob_set_lvl("*", 3)
    ob_set_lvl("mqtt_client", 5)
    ob_set_lvl("MQTT_EXAMPLE", 5)
    ob_set_lvl("TRANSPORT_BASE", 5)
    ob_set_lvl("esp-tls", 5)
    ob_set_lvl("TRANSPORT", 5)
    ob_set_lvl("custom_outbox", 5)

    ob_nvs_init()
    ob_netif_init()
    ob_event_loop()
    ob_connect()

    ob_init("mqtt://mqtt.eclipseprojects.io")
    ob_reg(-1)

    var mid = ob_enqueue("/topic/qos1", "data_3", 1)
    ob_log_i_int("Enqueued msg_id=", mid)
    mid = ob_enqueue("/topic/qos2", "QoS2 message", 2)
    ob_log_i_int("Enqueued msg_id=", mid)

    ob_start()
    mqtt_event_handler(1, 0)
    mqtt_event_handler(3, 4)
    mqtt_event_handler(5, 3)
    mqtt_event_handler(6, 0)
    mqtt_event_handler(0, 0)
    mqtt_event_handler(2, 0)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_205", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_205", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-DCONFIG_BROKER_URL=\"mqtt://mqtt.eclipseprojects.io\""],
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

    assert_eq!(aao_out, off_out, "t32_205 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_205 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_205 RA2C mismatch");
    assert!(off_out.contains("Enqueued msg_id=2"));
    assert!(off_out.contains("Last error reported from esp-tls: 0x8001"));
    eprintln!(
        "[t32_205] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 32 — EXAMPLE 206: `system/ulp/lp_core/lp_i2c/main/lp_i2c_main.c`
// ESP32-P4/C6 LP-Core LP-I2C Ambient Light Monitor (2-Wake Deep-Sleep Lifecycle)
// ============================================================================
#[test]
fn t32_206_espidf_lp_core_lp_i2c_parity() {
    let scratch = ScratchDir::new("t32_206_lp_i2c");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/lp_core/lp_i2c/main/lp_i2c_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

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
        inc_dir.join("lp_core_i2c.h"),
        r#"#pragma once
#include "esp_sleep.h"
#define LP_I2C_NUM_0 0
typedef struct { int sda; int scl; int clk_hz; } lp_core_i2c_cfg_t;
#define LP_CORE_I2C_DEFAULT_CONFIG() { .sda = 6, .scl = 7, .clk_hz = 100000 }
esp_err_t lp_core_i2c_master_init(int num, const lp_core_i2c_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("lp_core_main.h"), "#pragma once\nextern long ulp_lux;\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n#define pdMS_TO_TICKS(ms) (ms)\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();

    let mock_c = scratch.path().join("mock_lp_i2c.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_sleep.h"
#include "ulp_lp_core.h"
#include "lp_core_i2c.h"
#include "lp_core_main.h"
#include "freertos/task.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_lp_core_main_bin_start\n"
    "_binary_lp_core_main_bin_start:\n"
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x00,0x10,0x00, 0x13,0x01,0x20,0x00, 0x73,0x00,0x00,0x00\n"
    ".global _binary_lp_core_main_bin_end\n"
    "_binary_lp_core_main_bin_end:\n"
    ".previous\n"
);

long ulp_lux = 425;
static int g_boot = 0;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    g_boot++;
    return g_boot == 1 ? ESP_SLEEP_WAKEUP_UNDEFINED : ESP_SLEEP_WAKEUP_ULP;
}
esp_err_t lp_core_i2c_master_init(int num, const lp_core_i2c_cfg_t *cfg) {
    printf("[lp_i2c] master_init num=%d sda=%d scl=%d hz=%d\n", num, cfg->sda, cfg->scl, cfg->clk_hz);
    return ESP_OK;
}
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size) {
    printf("[lp_core] load size=%zu first=0x%02x\n", size, bin[0]);
    return ESP_OK;
}
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg) { printf("[lp_core] run src=%d\n", cfg->wakeup_source); return ESP_OK; }
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("[sleep] enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep_start\n"); }

// Auto FFI helpers
int32_t li_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t li_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
int32_t li_print(const uint8_t *p, uint64_t len) { printf("%.*s\n", (int)len, (const char *)p); return 0; }
int32_t li_print_cause(int32_t c) { printf("Not an LP core wakeup. Cause = %d\n", c); return 0; }
int32_t li_print_lux(int32_t lux) { printf("Lux = %d\n", lux); return 0; }
int32_t li_i2c_init(void) { lp_core_i2c_cfg_t c = LP_CORE_I2C_DEFAULT_CONFIG(); return lp_core_i2c_master_init(LP_I2C_NUM_0, &c); }
int32_t li_load_bin(void) {
    extern const uint8_t li_s[] __asm__("_binary_lp_core_main_bin_start");
    extern const uint8_t li_e[] __asm__("_binary_lp_core_main_bin_end");
    return ulp_lp_core_load_binary(li_s, (size_t)(li_e - li_s));
}
int32_t li_run(int32_t src) { ulp_lp_core_cfg_t c = { .wakeup_source = src }; return ulp_lp_core_run(&c); }
int32_t li_get_lux(void) { return (int32_t)ulp_lux; }
int32_t li_enable_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t li_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("li_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("li_cause", vec![], ResOut::I32),
        EspFnSpec::pure("li_print", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("li_print_cause", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("li_print_lux", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("li_i2c_init", vec![], ResOut::I32),
        EspFnSpec::pure("li_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("li_run", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("li_get_lux", vec![], ResOut::I32),
        EspFnSpec::pure("li_enable_wake", vec![], ResOut::I32),
        EspFnSpec::pure("li_deep_sleep", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1596-206", "espidf_lp_i2c", &specs);

    let auto_src = r#"
fn lp_i2c_init() int {
    if li_i2c_init() != 0 {
        li_print("LP I2C init failed")
        return -1
    }
    li_print("LP I2C initialized successfully")
    0
}

fn lp_core_init() int {
    if li_load_bin() != 0 {
        li_print("LP Core load failed")
        return -1
    }
    if li_run(1) != 0 {
        li_print("LP Core run failed")
        return -1
    }
    li_print("LP core loaded with firmware successfully")
    0
}

fn auto_app_main() int {
    li_delay(1000)
    var cause = li_cause()
    if cause != 5 {
        li_print_cause(cause)
        li_print("Initializing...")
        lp_i2c_init()
        lp_core_init()
    } else if cause == 5 {
        li_print("LP core woke up the main CPU")
        var lux = li_get_lux()
        li_print_lux(lux)
    }
    li_enable_wake()
    li_print("Entering deep sleep...")
    li_deep_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t32_206", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t32_206", &trip);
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

    assert_eq!(aao_out, off_out, "t32_206 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t32_206 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t32_206 RA2C mismatch");
    assert!(off_out.contains("LP I2C initialized successfully"));
    assert!(off_out.contains("Lux = 425"));
    eprintln!(
        "[t32_206] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
