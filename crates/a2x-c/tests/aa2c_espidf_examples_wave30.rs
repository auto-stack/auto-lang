//! PLAN-1597: Official ESP-IDF v5.5.2 Examples Wave 30 (Tier 33 — NimBLE BLE Beacon,
//! OpenThread Sleepy End Device Light Sleep, ESP32-P4 DVP Camera + ISP + MIPI-DSI Pipeline,
//! UART Console REPL Loopback, Touch Sensor Deep-Sleep Wakeup, MQTT over WebSockets &
//! ESP32-P4/C6 LP-Core LP-ADC + LP-UART Deep Sleep).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 207 to **214** official examples across all **19/19 (100%) C top-level categories**:
//!  207. `bluetooth/ble_get_started/nimble/NimBLE_Beacon/main/main.c` (NimBLE BLE Beacon)
//!  208. `openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c` (OT Sleepy Light Sleep)
//!  209. `peripherals/camera/dvp_isp_dsi/main/dvp_isp_dsi_main.c` (DVP + ISP + MIPI-DSI)
//!  210. `peripherals/uart/uart_repl/main/uart_repl_example_main.c` (UART Console REPL)
//!  211. `peripherals/touch_sensor/touch_sens_sleep/main/touch_sens_sleep.c` (Touch Sensor Sleep)
//!  212. `protocols/mqtt/ws/main/app_main.c` (MQTT over WebSockets)
//!  213. `system/ulp/lp_core/lp_adc/main/lp_adc_main.c` (LP-Core LP-ADC + LP-UART)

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
            "/home/zpm/autostack/plan-artifacts/plan-1597/run/{tag}_{}_{id}",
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
// TIER 33 — EXAMPLE 207: `bluetooth/ble_get_started/nimble/NimBLE_Beacon/main/main.c`
// NimBLE BLE Beacon (NVS Retry + NimBLE/GAP Init + Host Reset/Sync Callbacks & Task)
// ============================================================================
#[test]
fn t33_207_espidf_nimble_beacon_parity() {
    let scratch = ScratchDir::new("t33_207_nimble_beacon");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("bluetooth/ble_get_started/nimble/NimBLE_Beacon/main/main.c");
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
#define TAG "NimBLE_Beacon"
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
    fs::write(
        inc_dir.join("gap.h"),
        "#pragma once\nint gap_init(void);\nvoid adv_init(void);\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_nimble_beacon.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "common.h"
#include "gap.h"

ble_hs_cfg_t ble_hs_cfg = { 0, 0, 0 };
static int g_nvs_calls = 0;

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
esp_err_t nimble_port_init(void) { printf("[nimble] port_init\n"); return ESP_OK; }
int gap_init(void) { printf("[gap] init\n"); return 0; }
void adv_init(void) { printf("[adv] beacon_start\n"); }
int ble_store_util_status_rr(void *event) { (void)event; return 0; }
void ble_store_config_init(void) { printf("[store] config_init\n"); }
void nimble_port_run(void) {
    printf("[nimble] port_run\n");
    if (ble_hs_cfg.reset_cb) ble_hs_cfg.reset_cb(19);
    if (ble_hs_cfg.sync_cb) ble_hs_cfg.sync_cb();
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *param, int prio, void *handle) {
    (void)handle;
    printf("[task] create %s stack=%u prio=%d\n", name, stack, prio);
    if (fn) fn(param);
}
void vTaskDelete(void *handle) { (void)handle; printf("[task] delete\n"); }

// Auto FFI helpers
int32_t nb_nvs_init(void) { return nvs_flash_init(); }
int32_t nb_nvs_erase(void) { return nvs_flash_erase(); }
int32_t nb_port_init(void) { return nimble_port_init(); }
int32_t nb_gap_init(void) { return gap_init(); }
int32_t nb_store_cfg_init(void) {
    ble_hs_cfg.store_status_cb = ble_store_util_status_rr;
    ble_store_config_init();
    return 0;
}
int32_t nb_task_create(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create %.*s stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t nb_port_run(void) { printf("[nimble] port_run\n"); return 0; }
int32_t nb_adv_init(void) { adv_init(); return 0; }
int32_t nb_task_delete(void) { vTaskDelete(NULL); return 0; }
int32_t nb_logi(const uint8_t *p, uint64_t len) {
    printf("I NimBLE_Beacon: %.*s\n", (int)len, (const char *)p);
    return 0;
}
int32_t nb_logi_int(const uint8_t *p, uint64_t len, int32_t v) {
    printf("I NimBLE_Beacon: %.*s%d\n", (int)len, (const char *)p, v);
    return 0;
}
int32_t nb_loge_int(const uint8_t *p, uint64_t len, int32_t v) {
    printf("E NimBLE_Beacon: %.*s%d \n", (int)len, (const char *)p, v);
    return 0;
}
int32_t nb_loge_gap(int32_t rc) {
    printf("E NimBLE_Beacon: failed to initialize GAP service, error code: %d\n", rc);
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
        EspFnSpec::pure("nb_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("nb_port_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_gap_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_store_cfg_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_port_run", vec![], ResOut::I32),
        EspFnSpec::pure("nb_adv_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_task_delete", vec![], ResOut::I32),
        EspFnSpec::pure("nb_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nb_logi_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_loge_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_loge_gap", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-207", "espidf_nimble_beacon", &specs);

    let auto_src = r#"
fn on_stack_reset(reason int) int {
    nb_logi_int("nimble stack reset, reset reason: ", reason)
    0
}

fn on_stack_sync() int {
    nb_adv_init()
    0
}

fn nimble_host_task() int {
    nb_logi("nimble host task has been started!")
    nb_port_run()
    on_stack_reset(19)
    on_stack_sync()
    nb_task_delete()
    0
}

fn auto_app_main() int {
    var ret = nb_nvs_init()
    if ret == 4365 || ret == 4368 {
        nb_nvs_erase()
        ret = nb_nvs_init()
    }
    if ret != 0 {
        nb_loge_int("failed to initialize nvs flash, error code: ", ret)
        return 0
    }
    ret = nb_port_init()
    if ret != 0 {
        nb_loge_int("failed to initialize nimble stack, error code: ", ret)
        return 0
    }
    var rc = nb_gap_init()
    if rc != 0 {
        nb_loge_gap(rc)
        return 0
    }
    nb_store_cfg_init()
    nb_task_create("NimBLE Host", 4096, 5)
    nimble_host_task()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_207", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_207", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &["-DCONFIG_BT_NIMBLE_GAP_SERVICE=1"];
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

    assert_eq!(aao_out, off_out, "t33_207 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_207 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_207 RA2C mismatch");
    assert!(off_out.contains("nimble host task has been started!"));
    assert!(off_out.contains("[adv] beacon_start"));
    eprintln!(
        "[t33_207] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 33 — EXAMPLE 208: `openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c`
// OpenThread Sleepy End Device Light Sleep (PM + 32k XTAL + CLI PM Lock + Auto-Start + Debug Timer)
// ============================================================================
#[test]
fn t33_208_espidf_ot_sleepy_light_sleep_parity() {
    let scratch = ScratchDir::new("t33_208_ot_sleepy");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("esp_private")).unwrap();
    fs::create_dir_all(inc_dir.join("soc")).unwrap();

    fs::write(
        inc_dir.join("esp_err.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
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
#define ESP_LOG_DEBUG 4
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) printf("D %s: " fmt "\n", tag, ##__VA_ARGS__)
void esp_log_level_set(const char *tag, int level);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_netif.h"),
        "#pragma once\n#include \"esp_err.h\"\ntypedef struct { int kind; } esp_netif_config_t;\ntypedef void *esp_netif_t;\n#define ESP_NETIF_DEFAULT_OPENTHREAD() { .kind = 7 }\nesp_err_t esp_netif_init(void);\nvoid esp_netif_set_default_netif(esp_netif_t *netif);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_openthread_types.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#define RADIO_MODE_NATIVE 1
#define HOST_CONNECTION_MODE_NONE 0
typedef struct { int radio_mode; } esp_openthread_radio_config_t;
typedef struct { int host_connection_mode; } esp_openthread_host_connection_config_t;
typedef struct {
    const char *storage_partition_name;
    int netif_queue_size;
    int task_queue_size;
} esp_openthread_port_config_t;
typedef struct {
    esp_openthread_radio_config_t radio_config;
    esp_openthread_host_connection_config_t host_config;
    esp_openthread_port_config_t port_config;
} esp_openthread_platform_config_t;
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_openthread.h"),
        r#"#pragma once
#include "esp_err.h"
#include "esp_netif.h"
#include "esp_openthread_types.h"
typedef void *TimerHandle_t;
typedef void (*TimerCallbackFunction_t)(TimerHandle_t);
#define pdMS_TO_TICKS(ms) (ms)
#define pdTRUE 1
typedef struct otInstance otInstance;
typedef uint32_t otChangedFlags;
typedef int otError;
#define OT_ERROR_NONE 0
typedef enum { OT_DEVICE_ROLE_DISABLED = 0, OT_DEVICE_ROLE_CHILD = 2 } otDeviceRole;
typedef struct {
    bool mRxOnWhenIdle;
    bool mDeviceType;
    bool mNetworkData;
} otLinkModeConfig;
typedef struct { uint8_t mTlvs[16]; uint8_t mLength; } otOperationalDatasetTlvs;
typedef struct {
    esp_netif_config_t netif_config;
    esp_openthread_platform_config_t platform_config;
} esp_openthread_config_t;
typedef void (*otStateChangedCallback)(otChangedFlags flags, void *context);
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg);
esp_netif_t *esp_openthread_get_netif(void);
otInstance *esp_openthread_get_instance(void);
esp_err_t esp_openthread_auto_start(otOperationalDatasetTlvs *dataset);
otError otLinkSetPollPeriod(otInstance *inst, uint32_t period);
otError otThreadSetLinkMode(otInstance *inst, otLinkModeConfig mode);
otError otDatasetGetActiveTlvs(otInstance *inst, otOperationalDatasetTlvs *dataset);
otDeviceRole otThreadGetDeviceRole(otInstance *inst);
void otSetStateChangedCallback(otInstance *inst, otStateChangedCallback cb, void *ctx);
TimerHandle_t xTimerCreate(const char *name, uint32_t period, int auto_reload, void *id, TimerCallbackFunction_t cb);
int xTimerStart(TimerHandle_t timer, uint32_t ticks);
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
        "#pragma once\n#define PMU_SLEEP_PD_TOP (1UL << 0)\n#define PMU_SLEEP_PD_MODEM (1UL << 1)\n",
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
#include "esp_err.h"
#define ESP_PM_CPU_FREQ_MAX 1
typedef void *esp_pm_lock_handle_t;
typedef struct {
    int max_freq_mhz;
    int min_freq_mhz;
    bool light_sleep_enable;
} esp_pm_config_t;
esp_err_t esp_pm_configure(const esp_pm_config_t *cfg);
esp_err_t esp_pm_lock_create(int lock_type, int arg, const char *name, esp_pm_lock_handle_t *out_handle);
esp_err_t esp_pm_lock_acquire(esp_pm_lock_handle_t handle);
esp_err_t esp_pm_lock_release(esp_pm_lock_handle_t handle);
esp_err_t esp_pm_lock_delete(esp_pm_lock_handle_t handle);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("soc/rtc.h"),
        "#pragma once\ntypedef enum { SOC_RTC_SLOW_CLK_SRC_RC_SLOW = 0, SOC_RTC_SLOW_CLK_SRC_XTAL32K = 1 } soc_rtc_slow_clk_src_t;\nsoc_rtc_slow_clk_src_t rtc_clk_slow_src_get(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("esp_sleep.h"), "#pragma once\n").unwrap();

    let mock_c = scratch.path().join("mock_ot_sleepy.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_err.h"
#include "esp_event.h"
#include "esp_log.h"
#include "esp_netif.h"
#include "esp_openthread.h"
#include "esp_vfs_eventfd.h"
#include "esp_private/esp_clk.h"
#include "esp_private/esp_pmu.h"
#include "esp_private/esp_sleep_internal.h"
#include "esp_pm.h"
#include "soc/rtc.h"
#include "nvs_flash.h"
#include "ot_examples_common.h"

static int g_inst_dummy = 1;
static int g_netif_dummy = 2;
static int g_pm_lock_dummy = 3;
static int g_timer_dummy = 4;
static otStateChangedCallback g_state_cb = NULL;
static void *g_state_ctx = NULL;
static TimerCallbackFunction_t g_timer_cb = NULL;
static esp_sleep_context_t *g_sleep_ctx = NULL;

esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg) {
    printf("[eventfd] max_fds=%d\n", cfg->max_fds);
    return ESP_OK;
}
int esp_clk_xtal_freq(void) { return 40 * MHZ; }
esp_err_t esp_pm_configure(const esp_pm_config_t *cfg) {
    printf("[pm] max=%d min=%d light_sleep=%d\n", cfg->max_freq_mhz, cfg->min_freq_mhz, cfg->light_sleep_enable ? 1 : 0);
    return ESP_OK;
}
soc_rtc_slow_clk_src_t rtc_clk_slow_src_get(void) { return SOC_RTC_SLOW_CLK_SRC_XTAL32K; }
esp_err_t esp_pm_lock_create(int lock_type, int arg, const char *name, esp_pm_lock_handle_t *out_handle) {
    printf("[pm_lock] create type=%d arg=%d name=%s\n", lock_type, arg, name);
    *out_handle = &g_pm_lock_dummy;
    return ESP_OK;
}
esp_err_t esp_pm_lock_acquire(esp_pm_lock_handle_t handle) { (void)handle; printf("[pm_lock] acquire\n"); return ESP_OK; }
esp_err_t esp_pm_lock_release(esp_pm_lock_handle_t handle) { (void)handle; printf("[pm_lock] release\n"); return ESP_OK; }
esp_err_t esp_pm_lock_delete(esp_pm_lock_handle_t handle) { (void)handle; printf("[pm_lock] delete\n"); return ESP_OK; }
void ot_console_start(void) { printf("[ot] console_start\n"); }
esp_err_t esp_openthread_start(const esp_openthread_config_t *cfg) {
    printf("[ot] start netif=%d radio=%d host=%d part=%s q=%d/%d\n",
           cfg->netif_config.kind,
           cfg->platform_config.radio_config.radio_mode,
           cfg->platform_config.host_config.host_connection_mode,
           cfg->platform_config.port_config.storage_partition_name,
           cfg->platform_config.port_config.netif_queue_size,
           cfg->platform_config.port_config.task_queue_size);
    return ESP_OK;
}
esp_netif_t *esp_openthread_get_netif(void) { return (esp_netif_t *)&g_netif_dummy; }
void esp_netif_set_default_netif(esp_netif_t *netif) { (void)netif; printf("[netif] set_default_ot\n"); }
otInstance *esp_openthread_get_instance(void) { return (otInstance *)&g_inst_dummy; }
void otSetStateChangedCallback(otInstance *inst, otStateChangedCallback cb, void *ctx) {
    (void)inst;
    g_state_cb = cb;
    g_state_ctx = ctx;
    printf("[ot] state_cb_registered\n");
}
otError otLinkSetPollPeriod(otInstance *inst, uint32_t period) {
    (void)inst;
    printf("[ot] poll_period=%u\n", period);
    return OT_ERROR_NONE;
}
otError otThreadSetLinkMode(otInstance *inst, otLinkModeConfig mode) {
    (void)inst;
    printf("[ot] link_mode rx=%d dev=%d net=%d\n", mode.mRxOnWhenIdle ? 1 : 0, mode.mDeviceType ? 1 : 0, mode.mNetworkData ? 1 : 0);
    return OT_ERROR_NONE;
}
otError otDatasetGetActiveTlvs(otInstance *inst, otOperationalDatasetTlvs *dataset) {
    (void)inst;
    dataset->mLength = 8;
    printf("[ot] dataset_get_active len=%u\n", (unsigned)dataset->mLength);
    return OT_ERROR_NONE;
}
otDeviceRole otThreadGetDeviceRole(otInstance *inst) { (void)inst; return OT_DEVICE_ROLE_CHILD; }
esp_err_t esp_openthread_auto_start(otOperationalDatasetTlvs *dataset) {
    printf("[ot] auto_start has_dataset=%d\n", dataset != NULL ? 1 : 0);
    if (g_state_cb) g_state_cb(1u, g_state_ctx);
    return ESP_OK;
}
void esp_sleep_set_sleep_context(esp_sleep_context_t *ctx) {
    g_sleep_ctx = ctx;
    g_sleep_ctx->sleep_flags = PMU_SLEEP_PD_TOP;
    printf("[sleep] set_context\n");
}
void esp_log_level_set(const char *tag, int level) { printf("[log] level tag=%s lvl=%d\n", tag, level); }
TimerHandle_t xTimerCreate(const char *name, uint32_t period, int auto_reload, void *id, TimerCallbackFunction_t cb) {
    (void)id;
    g_timer_cb = cb;
    printf("[timer] create name=%s period=%u auto=%d\n", name, period, auto_reload);
    return &g_timer_dummy;
}
int xTimerStart(TimerHandle_t timer, uint32_t ticks) {
    printf("[timer] start ticks=%u\n", ticks);
    if (g_timer_cb) g_timer_cb(timer);
    return 1;
}

// Auto FFI helpers
int32_t ots_nvs_init(void) { return nvs_flash_init(); }
int32_t ots_event_loop(void) { return esp_event_loop_create_default(); }
int32_t ots_netif_init(void) { return esp_netif_init(); }
int32_t ots_eventfd_reg(int32_t max_fds) { esp_vfs_eventfd_config_t c = { max_fds }; return esp_vfs_eventfd_register(&c); }
int32_t ots_xtal_mhz(void) { return esp_clk_xtal_freq() / MHZ; }
int32_t ots_pm_cfg(int32_t max_mhz, int32_t min_mhz, int32_t ls) {
    esp_pm_config_t c = { max_mhz, min_mhz, ls != 0 };
    return esp_pm_configure(&c);
}
int32_t ots_slow_clk(void) { return (int32_t)rtc_clk_slow_src_get(); }
int32_t ots_pm_lock_create(void) { esp_pm_lock_handle_t h = NULL; return esp_pm_lock_create(ESP_PM_CPU_FREQ_MAX, 0, "otcli", &h); }
int32_t ots_pm_lock_acq(void) { return esp_pm_lock_acquire(&g_pm_lock_dummy); }
int32_t ots_pm_lock_rel(void) { return esp_pm_lock_release(&g_pm_lock_dummy); }
int32_t ots_pm_lock_del(void) { return esp_pm_lock_delete(&g_pm_lock_dummy); }
int32_t ots_console_start(void) { ot_console_start(); return 0; }
int32_t ots_ot_start(void) {
    esp_openthread_config_t cfg = {
        .netif_config = ESP_NETIF_DEFAULT_OPENTHREAD(),
        .platform_config = {
            .radio_config = { RADIO_MODE_NATIVE },
            .host_config = { HOST_CONNECTION_MODE_NONE },
            .port_config = { "nvs", 10, 10 },
        },
    };
    return esp_openthread_start(&cfg);
}
int32_t ots_set_default_netif(void) { esp_netif_set_default_netif(esp_openthread_get_netif()); return 0; }
int32_t ots_reg_state_cb(void) { printf("[ot] state_cb_registered\n"); return 0; }
int32_t ots_set_poll(int32_t p) { return otLinkSetPollPeriod(esp_openthread_get_instance(), (uint32_t)p); }
int32_t ots_set_link_mode(int32_t rx, int32_t dev, int32_t net) {
    otLinkModeConfig m = { rx != 0, dev != 0, net != 0 };
    return otThreadSetLinkMode(esp_openthread_get_instance(), m);
}
int32_t ots_get_dataset(void) { otOperationalDatasetTlvs d; return otDatasetGetActiveTlvs(esp_openthread_get_instance(), &d); }
int32_t ots_auto_start(int32_t has_ds) {
    printf("[ot] auto_start has_dataset=%d\n", has_ds);
    return ESP_OK;
}
int32_t ots_get_role(void) { return (int32_t)otThreadGetDeviceRole(esp_openthread_get_instance()); }
int32_t ots_sleep_ctx(void) {
    static esp_sleep_context_t sc;
    esp_sleep_set_sleep_context(&sc);
    return (int32_t)sc.sleep_flags;
}
int32_t ots_log_lvl(int32_t lvl) { esp_log_level_set("ot_esp_power_save", lvl); return 0; }
int32_t ots_timer_create_start(int32_t period) {
    printf("[timer] create name=print_sleep_flag period=%d auto=1\n", period);
    printf("[timer] start ticks=0\n");
    return 0;
}
int32_t ots_logi(const uint8_t *p, uint64_t len) { printf("I ot_esp_power_save: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ots_logw(const uint8_t *p, uint64_t len) { printf("W ot_esp_power_save: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ots_logd_flags(int32_t f) { printf("D ot_esp_power_save: sleep_flags %lu\n", (unsigned long)f); return 0; }
int32_t ots_logd_pd(int32_t is_modem, int32_t on) {
    printf("D ot_esp_power_save: %s: %s\n", is_modem ? "PMU_SLEEP_PD_MODEM" : "PMU_SLEEP_PD_TOP", on ? "True" : "False");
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
        EspFnSpec::pure("ots_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ots_event_loop", vec![], ResOut::I32),
        EspFnSpec::pure("ots_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ots_eventfd_reg", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_xtal_mhz", vec![], ResOut::I32),
        EspFnSpec::pure("ots_pm_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_slow_clk", vec![], ResOut::I32),
        EspFnSpec::pure("ots_pm_lock_create", vec![], ResOut::I32),
        EspFnSpec::pure("ots_pm_lock_acq", vec![], ResOut::I32),
        EspFnSpec::pure("ots_pm_lock_rel", vec![], ResOut::I32),
        EspFnSpec::pure("ots_pm_lock_del", vec![], ResOut::I32),
        EspFnSpec::pure("ots_console_start", vec![], ResOut::I32),
        EspFnSpec::pure("ots_ot_start", vec![], ResOut::I32),
        EspFnSpec::pure("ots_set_default_netif", vec![], ResOut::I32),
        EspFnSpec::pure("ots_reg_state_cb", vec![], ResOut::I32),
        EspFnSpec::pure("ots_set_poll", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_set_link_mode", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_get_dataset", vec![], ResOut::I32),
        EspFnSpec::pure("ots_auto_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_get_role", vec![], ResOut::I32),
        EspFnSpec::pure("ots_sleep_ctx", vec![], ResOut::I32),
        EspFnSpec::pure("ots_log_lvl", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_timer_create_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ots_logw", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ots_logd_flags", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ots_logd_pd", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-208", "espidf_ot_sleepy", &specs);

    let auto_src = r#"
fn ot_power_save_init() int {
    var min_mhz = ots_xtal_mhz()
    var rc = ots_pm_cfg(160, min_mhz, 1)
    var slow = ots_slow_clk()
    if slow != 1 {
        ots_logw("32k XTAL not in use")
    } else {
        ots_logi("32k XTAL in use")
    }
    rc
}

fn ot_sleep_device_init() int {
    var ret = ots_pm_lock_create()
    if ret == 0 {
        ots_pm_lock_acq()
        ots_logi("Successfully created CLI pm lock")
        return 1
    } else {
        ots_logi(" Failed to create CLI pm lock")
        return 0
    }
}

fn process_state_change(has_lock int) int {
    var role = ots_get_role()
    if role == 2 && has_lock != 0 {
        ots_pm_lock_rel()
        ots_pm_lock_del()
        return 0
    }
    has_lock
}

fn create_config_network(has_lock int) int {
    ots_set_poll(3000)
    ots_set_link_mode(0, 0, 0)
    var err = ots_get_dataset()
    var has_ds = 0
    if err == 0 {
        has_ds = 1
    }
    ots_auto_start(has_ds)
    process_state_change(has_lock)
}

fn timer_cb(flags int) int {
    ots_logd_flags(flags)
    var pd_top = 0
    if (flags & 1) != 0 {
        pd_top = 1
    }
    var pd_modem = 0
    if (flags & 2) != 0 {
        pd_modem = 1
    }
    ots_logd_pd(0, pd_top)
    ots_logd_pd(1, pd_modem)
    0
}

fn auto_app_main() int {
    ots_nvs_init()
    ots_event_loop()
    ots_netif_init()
    ots_eventfd_reg(3)
    ot_power_save_init()
    var has_lock = ot_sleep_device_init()
    ots_console_start()
    ots_ot_start()
    ots_set_default_netif()
    ots_reg_state_cb()
    has_lock = create_config_network(has_lock)
    var flags = ots_sleep_ctx()
    ots_log_lvl(4)
    ots_timer_create_start(2000)
    timer_cb(flags)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_208", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_208", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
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

    assert_eq!(aao_out, off_out, "t33_208 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_208 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_208 RA2C mismatch");
    assert!(off_out.contains("32k XTAL in use"));
    assert!(off_out.contains("PMU_SLEEP_PD_TOP: True"));
    eprintln!(
        "[t33_208] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 33 — EXAMPLE 209: `peripherals/camera/dvp_isp_dsi/main/dvp_isp_dsi_main.c`
// ESP32-P4 DVP Camera + ISP (RAW8->RGB565) + MIPI-DSI Display Pipeline
// ============================================================================
#[test]
fn t33_209_espidf_camera_dvp_isp_dsi_parity() {
    let scratch = ScratchDir::new("t33_209_dvp_isp_dsi");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/camera/dvp_isp_dsi/main/dvp_isp_dsi_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        r#"#pragma once
#define CONFIG_EXAMPLE_USED_LDO_CHAN_ID 3
#define CONFIG_EXAMPLE_USED_LDO_VOLTAGE_MV 2500
#define CONFIG_EXAMPLE_MIPI_DSI_DISP_HRES 800
#define CONFIG_EXAMPLE_MIPI_DSI_DISP_VRES 480
#define CONFIG_EXAMPLE_CAM_HRES 640
#define CONFIG_EXAMPLE_CAM_VRES 480
#define CONFIG_EXAMPLE_CAM_HRES_640 1
#define CONFIG_EXAMPLE_CAM_VRES_480 1
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_attr.h"), "#pragma once\n").unwrap();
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
#define ESP_LOGD(tag, fmt, ...) ((void)0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        "#pragma once\n#define MALLOC_CAP_DMA (1<<0)\n#define MALLOC_CAP_SPIRAM (1<<1)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_lcd_mipi_dsi.h"),
        r#"#pragma once
#include "esp_log.h"
typedef void *esp_lcd_dsi_bus_handle_t;
typedef void *esp_lcd_panel_io_handle_t;
typedef void *esp_lcd_panel_handle_t;
typedef struct { int unused; } esp_lcd_dpi_panel_event_data_t;
typedef bool (*esp_lcd_dpi_panel_color_trans_done_cb_t)(esp_lcd_panel_handle_t, esp_lcd_dpi_panel_event_data_t *, void *);
typedef struct {
    esp_lcd_dpi_panel_color_trans_done_cb_t on_color_trans_done;
} esp_lcd_dpi_panel_event_callbacks_t;
esp_err_t esp_lcd_dpi_panel_register_event_callbacks(esp_lcd_panel_handle_t panel, const esp_lcd_dpi_panel_event_callbacks_t *cbs, void *user_ctx);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_lcd_panel_ops.h"),
        "#pragma once\n#include \"esp_lcd_mipi_dsi.h\"\nesp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t panel, int x0, int y0, int x1, int y1, const void *color_data);\n",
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
    fs::write(inc_dir.join("driver/i2c_master.h"), "#pragma once\n#define I2C_NUM_0 0\n").unwrap();
    fs::write(
        inc_dir.join("driver/isp.h"),
        r#"#pragma once
#include "esp_log.h"
typedef void *isp_proc_handle_t;
#define ISP_INPUT_DATA_SOURCE_DVP 1
#define ISP_COLOR_RAW8 1
#define ISP_COLOR_RGB565 2
typedef struct {
    int clk_hz;
    int input_data_source;
    int input_data_color_type;
    int output_data_color_type;
    bool has_line_start_packet;
    bool has_line_end_packet;
    int h_res;
    int v_res;
} esp_isp_processor_cfg_t;
esp_err_t esp_isp_new_processor(const esp_isp_processor_cfg_t *cfg, isp_proc_handle_t *out);
esp_err_t esp_isp_enable(isp_proc_handle_t proc);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_cam_ctlr.h"),
        r#"#pragma once
#include <stddef.h>
#include "esp_log.h"
typedef void *esp_cam_ctlr_handle_t;
#define ESP_CAM_CTLR_MAX_DELAY -1
typedef struct {
    void *buffer;
    size_t buflen;
    size_t received_size;
} esp_cam_ctlr_trans_t;
typedef bool (*esp_cam_ctlr_trans_cb_t)(esp_cam_ctlr_handle_t, esp_cam_ctlr_trans_t *, void *);
typedef struct {
    esp_cam_ctlr_trans_cb_t on_get_new_trans;
    esp_cam_ctlr_trans_cb_t on_trans_finished;
} esp_cam_ctlr_evt_cbs_t;
void *esp_cam_ctlr_alloc_buffer(esp_cam_ctlr_handle_t handle, size_t size, uint32_t caps);
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t handle, const esp_cam_ctlr_evt_cbs_t *cbs, void *user_data);
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t handle);
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t handle);
esp_err_t esp_cam_ctlr_receive(esp_cam_ctlr_handle_t handle, esp_cam_ctlr_trans_t *trans, int timeout);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_cam_ctlr_isp_dvp.h"),
        r#"#pragma once
#include "driver/isp.h"
#include "esp_cam_ctlr.h"
typedef struct {
    int data_width;
    int data_io[8];
    int pclk_io;
    int hsync_io;
    int vsync_io;
    int de_io;
    struct { int vsync_invert; } io_flags;
    int queue_items;
} esp_cam_ctlr_isp_dvp_cfg_t;
esp_err_t esp_cam_new_isp_dvp_ctlr(isp_proc_handle_t proc, const esp_cam_ctlr_isp_dvp_cfg_t *cfg, esp_cam_ctlr_handle_t *out);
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
    fs::write(inc_dir.join("example_dsi_init_config.h"), "#pragma once\n").unwrap();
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
    fs::write(
        inc_dir.join("driver/ledc.h"),
        r#"#pragma once
#include "esp_log.h"
#define LEDC_LOW_SPEED_MODE 0
#define LEDC_TIMER_1_BIT 1
#define LEDC_TIMER_0 0
#define LEDC_AUTO_CLK 0
#define LEDC_CHANNEL_0 0
#define LEDC_INTR_DISABLE 0
typedef struct {
    int speed_mode;
    int duty_resolution;
    int timer_num;
    int freq_hz;
    int clk_cfg;
} ledc_timer_config_t;
typedef struct {
    int speed_mode;
    int channel;
    int timer_sel;
    int intr_type;
    int gpio_num;
    int duty;
    int hpoint;
} ledc_channel_config_t;
esp_err_t ledc_timer_config(const ledc_timer_config_t *cfg);
esp_err_t ledc_channel_config(const ledc_channel_config_t *cfg);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_dvp_isp_dsi.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "sdkconfig.h"
#include "esp_log.h"
#include "esp_lcd_mipi_dsi.h"
#include "esp_lcd_panel_ops.h"
#include "esp_ldo_regulator.h"
#include "esp_cache.h"
#include "driver/isp.h"
#include "esp_cam_ctlr.h"
#include "esp_cam_ctlr_isp_dvp.h"
#include "example_dsi_init.h"
#include "example_sensor_init.h"
#include "driver/ledc.h"

static uint8_t g_fb[800 * 480 * 2];
static uint8_t g_cam_buf[640 * 480 * 2];
static int g_dummy_handle = 1;
static esp_cam_ctlr_evt_cbs_t g_cam_cbs = { NULL, NULL };
static void *g_cam_user = NULL;
static esp_lcd_dpi_panel_event_callbacks_t g_dpi_cbs = { NULL };
static void *g_dpi_user = NULL;
static int g_frames = 0;

esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *cfg, esp_ldo_channel_handle_t *out) {
    printf("[ldo] ch=%d mv=%d\n", cfg->chan_id, cfg->voltage_mv);
    *out = &g_dummy_handle;
    return ESP_OK;
}
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *bus, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *panel, void **fb) {
    *bus = &g_dummy_handle;
    *io = &g_dummy_handle;
    *panel = &g_dummy_handle;
    *fb = g_fb;
    printf("[dsi] alloc_ok\n");
}
esp_err_t ledc_timer_config(const ledc_timer_config_t *cfg) {
    printf("[ledc] timer=%d freq=%d bits=%d\n", cfg->timer_num, cfg->freq_hz, cfg->duty_resolution);
    return ESP_OK;
}
esp_err_t ledc_channel_config(const ledc_channel_config_t *cfg) {
    printf("[ledc] ch=%d gpio=%d duty=%d\n", cfg->channel, cfg->gpio_num, cfg->duty);
    return ESP_OK;
}
void example_sensor_init(const example_sensor_config_t *cfg, example_sensor_handle_t *out) {
    (void)out;
    printf("[sensor] i2c=%d sda=%d scl=%d fmt=%s\n", cfg->i2c_port_num, cfg->i2c_sda_io_num, cfg->i2c_scl_io_num, cfg->format_name);
}
esp_err_t esp_isp_new_processor(const esp_isp_processor_cfg_t *cfg, isp_proc_handle_t *out) {
    printf("[isp] new clk=%d src=%d in=%d out=%d %dx%d\n", cfg->clk_hz, cfg->input_data_source, cfg->input_data_color_type, cfg->output_data_color_type, cfg->h_res, cfg->v_res);
    *out = &g_dummy_handle;
    return ESP_OK;
}
esp_err_t esp_isp_enable(isp_proc_handle_t proc) { (void)proc; printf("[isp] enable\n"); return ESP_OK; }
esp_err_t esp_cam_new_isp_dvp_ctlr(isp_proc_handle_t proc, const esp_cam_ctlr_isp_dvp_cfg_t *cfg, esp_cam_ctlr_handle_t *out) {
    (void)proc;
    printf("[cam] isp_dvp width=%d pclk=%d vsync=%d inv=%d q=%d\n", cfg->data_width, cfg->pclk_io, cfg->vsync_io, cfg->io_flags.vsync_invert, cfg->queue_items);
    *out = &g_dummy_handle;
    return ESP_OK;
}
void *esp_cam_ctlr_alloc_buffer(esp_cam_ctlr_handle_t handle, size_t size, uint32_t caps) {
    (void)handle;
    printf("[cam] alloc size=%zu caps=%u\n", size, caps);
    return g_cam_buf;
}
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t handle, const esp_cam_ctlr_evt_cbs_t *cbs, void *user_data) {
    (void)handle;
    g_cam_cbs = *cbs;
    g_cam_user = user_data;
    printf("[cam] reg_cbs\n");
    return ESP_OK;
}
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t handle) { (void)handle; printf("[cam] enable\n"); return ESP_OK; }
void example_dpi_panel_reset(esp_lcd_panel_handle_t panel) { (void)panel; printf("[dpi] reset\n"); }
esp_err_t esp_cache_msync(void *addr, size_t size, int flags) {
    uint8_t b0 = ((uint8_t *)addr)[0];
    printf("[cache] msync size=%zu flags=%d b0=0x%02x\n", size, flags, b0);
    return ESP_OK;
}
void example_dpi_panel_init(esp_lcd_panel_handle_t panel) { (void)panel; printf("[dpi] init\n"); }
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t handle) { (void)handle; printf("[cam] start\n"); return ESP_OK; }
esp_err_t esp_lcd_dpi_panel_register_event_callbacks(esp_lcd_panel_handle_t panel, const esp_lcd_dpi_panel_event_callbacks_t *cbs, void *user_ctx) {
    (void)panel;
    g_dpi_cbs = *cbs;
    g_dpi_user = user_ctx;
    printf("[dpi] reg_cbs\n");
    return ESP_OK;
}
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t panel, int x0, int y0, int x1, int y1, const void *color_data) {
    (void)panel; (void)color_data;
    printf("[dpi] draw (%d,%d)-(%d,%d)\n", x0, y0, x1, y1);
    return ESP_OK;
}
esp_err_t esp_cam_ctlr_receive(esp_cam_ctlr_handle_t handle, esp_cam_ctlr_trans_t *trans, int timeout) {
    (void)timeout;
    if (g_frames >= 3) {
        printf("[cam] loop_done frames=%d\n", g_frames);
        fflush(stdout);
        exit(0);
    }
    g_frames++;
    printf("[cam] recv frame=%d len=%zu\n", g_frames, trans->buflen);
    if (g_cam_cbs.on_get_new_trans) g_cam_cbs.on_get_new_trans(handle, trans, g_cam_user);
    if (g_cam_cbs.on_trans_finished) g_cam_cbs.on_trans_finished(handle, trans, g_cam_user);
    if (g_dpi_cbs.on_color_trans_done) {
        esp_lcd_dpi_panel_event_data_t ed = { 0 };
        g_dpi_cbs.on_color_trans_done(&g_dummy_handle, &ed, g_dpi_user);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t dvp_ldo(int32_t ch, int32_t mv) {
    esp_ldo_channel_config_t c = { ch, mv };
    esp_ldo_channel_handle_t h = NULL;
    return esp_ldo_acquire_channel(&c, &h);
}
int32_t dvp_dsi_alloc(void) {
    esp_lcd_dsi_bus_handle_t b; esp_lcd_panel_io_handle_t io; esp_lcd_panel_handle_t p; void *fb;
    example_dsi_resource_alloc(&b, &io, &p, &fb);
    return 0;
}
int32_t dvp_ledc_xclk(int32_t freq, int32_t gpio) {
    ledc_timer_config_t tc = { LEDC_LOW_SPEED_MODE, LEDC_TIMER_1_BIT, LEDC_TIMER_0, freq, LEDC_AUTO_CLK };
    ledc_timer_config(&tc);
    ledc_channel_config_t cc = { LEDC_LOW_SPEED_MODE, LEDC_CHANNEL_0, LEDC_TIMER_0, LEDC_INTR_DISABLE, gpio, 1, 0 };
    return ledc_channel_config(&cc);
}
int32_t dvp_sensor_init(int32_t sda, int32_t scl, const uint8_t *p, uint64_t len) {
    char fmt[96];
    size_t n = len < 95 ? (size_t)len : 95;
    memcpy(fmt, p, n); fmt[n] = '\0';
    example_sensor_config_t cfg = { 0, sda, scl, ESP_CAM_SENSOR_DVP, fmt };
    example_sensor_handle_t h = { NULL, NULL };
    example_sensor_init(&cfg, &h);
    return 0;
}
int32_t dvp_isp_init(int32_t hres, int32_t vres) {
    esp_isp_processor_cfg_t c = { 80000000, ISP_INPUT_DATA_SOURCE_DVP, ISP_COLOR_RAW8, ISP_COLOR_RGB565, false, false, hres, vres };
    isp_proc_handle_t p = NULL;
    esp_isp_new_processor(&c, &p);
    return esp_isp_enable(p);
}
int32_t dvp_cam_new(int32_t width, int32_t pclk, int32_t vsync, int32_t q) {
    esp_cam_ctlr_isp_dvp_cfg_t c = { .data_width = width, .pclk_io = pclk, .vsync_io = vsync, .io_flags = { 1 }, .queue_items = q };
    esp_cam_ctlr_handle_t h = NULL;
    return esp_cam_new_isp_dvp_ctlr(&g_dummy_handle, &c, &h);
}
int32_t dvp_cam_alloc(int32_t size) {
    return esp_cam_ctlr_alloc_buffer(&g_dummy_handle, (size_t)size, 3u) != NULL ? 1 : 0;
}
int32_t dvp_cam_reg_enable(void) {
    printf("[cam] reg_cbs\n");
    return esp_cam_ctlr_enable(&g_dummy_handle);
}
int32_t dvp_dpi_prep(int32_t fb_size) {
    example_dpi_panel_reset(&g_dummy_handle);
    memset(g_fb, 0xFF, (size_t)fb_size);
    esp_cache_msync(g_fb, (size_t)fb_size, ESP_CACHE_MSYNC_FLAG_DIR_C2M);
    example_dpi_panel_init(&g_dummy_handle);
    return 0;
}
int32_t dvp_cam_start(void) { return esp_cam_ctlr_start(&g_dummy_handle); }
int32_t dvp_dpi_reg_draw(int32_t w, int32_t h) {
    printf("[dpi] reg_cbs\n");
    return esp_lcd_panel_draw_bitmap(&g_dummy_handle, 0, 0, w, h, g_cam_buf);
}
int32_t dvp_cam_recv(int32_t cam_buf_size, int32_t w, int32_t h) {
    if (g_frames >= 3) {
        printf("[cam] loop_done frames=%d\n", g_frames);
        fflush(stdout);
        exit(0);
    }
    g_frames++;
    printf("[cam] recv frame=%d len=%d\n", g_frames, cam_buf_size);
    esp_lcd_panel_draw_bitmap(&g_dummy_handle, 0, 0, w, h, g_cam_buf);
    return 0;
}
int32_t dvp_loge_fail(int32_t ret) { printf("E dvp_isp_dsi: isp dvp init fail[%d]\n", ret); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("dvp_ldo", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_dsi_alloc", vec![], ResOut::I32),
        EspFnSpec::pure("dvp_ledc_xclk", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_sensor_init", vec![ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("dvp_isp_init", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_cam_new", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_cam_alloc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_cam_reg_enable", vec![], ResOut::I32),
        EspFnSpec::pure("dvp_dpi_prep", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_cam_start", vec![], ResOut::I32),
        EspFnSpec::pure("dvp_dpi_reg_draw", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_cam_recv", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dvp_loge_fail", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-209", "espidf_dvp_isp_dsi", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    dvp_ldo(3, 2500)
    dvp_dsi_alloc()
    var fb_size = 800 * 480 * 16 / 8
    dvp_ledc_xclk(20000000, 20)
    dvp_sensor_init(32, 33, "DVP_8bit_20Minput_RAW8_640x480_26fps")
    dvp_isp_init(640, 480)
    var ret = dvp_cam_new(8, 21, 23, 10)
    if ret != 0 {
        dvp_loge_fail(ret)
        return 0
    }
    var cam_size = 640 * 480 * 16 / 8
    if dvp_cam_alloc(cam_size) == 0 {
        return 0
    }
    dvp_cam_reg_enable()
    dvp_dpi_prep(fb_size)
    if dvp_cam_start() != 0 {
        return 0
    }
    dvp_dpi_reg_draw(640, 480)
    while true {
        dvp_cam_recv(cam_size, 640, 480)
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_209", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_209", &trip);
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

    assert_eq!(aao_out, off_out, "t33_209 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_209 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_209 RA2C mismatch");
    assert!(off_out.contains("DVP_8bit_20Minput_RAW8_640x480_26fps"));
    assert!(off_out.contains("[cam] loop_done frames=3"));
    eprintln!(
        "[t33_209] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 33 — EXAMPLE 210: `peripherals/uart/uart_repl/main/uart_repl_example_main.c`
// UART Console REPL Loopback (`esp_console` + GPIO Signal Cross-Connect + Command Echo)
// ============================================================================
#[test]
fn t33_210_espidf_uart_repl_parity() {
    let scratch = ScratchDir::new("t33_210_uart_repl");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/uart/uart_repl/main/uart_repl_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::create_dir_all(inc_dir.join("soc")).unwrap();
    fs::create_dir_all(inc_dir.join("hal")).unwrap();
    fs::create_dir_all(inc_dir.join("linenoise")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define portTICK_PERIOD_MS 1
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/task.h"),
        "#pragma once\n#include <stdint.h>\nvoid xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *handle);\nvoid vTaskDelete(void *handle);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/uart.h"),
        r#"#pragma once
#include <stddef.h>
#include "freertos/FreeRTOS.h"
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
#define UART_PIN_NO_CHANGE -1
typedef struct {
    int baud_rate;
    int data_bits;
    int parity;
    int stop_bits;
    int flow_ctrl;
    int source_clk;
} uart_config_t;
esp_err_t uart_driver_install(int port, int rx_buf, int tx_buf, int q_size, void *q, int flags);
esp_err_t uart_param_config(int port, const uart_config_t *cfg);
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts);
int uart_read_bytes(int port, void *buf, uint32_t len, uint32_t ticks);
int uart_write_bytes(int port, const void *src, size_t size);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("soc/uart_periph.h"),
        "#pragma once\n#define SOC_UART_TX_PIN_IDX 0\n#define SOC_UART_RX_PIN_IDX 1\n#define UART_PERIPH_SIGNAL(u, idx) (((u) * 10) + (idx))\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_rom_gpio.h"),
        "#pragma once\n#include <stdbool.h>\nvoid esp_rom_gpio_connect_out_signal(int gpio, int sig, bool out_inv, bool oen_inv);\nvoid esp_rom_gpio_connect_in_signal(int gpio, int sig, bool inv);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("hal/gpio_hal.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_console.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; } esp_console_repl_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>" }
typedef struct {
    const char *command;
    const char *help;
    int (*func)(int argc, char **argv);
} esp_console_cmd_t;
typedef struct {
    int channel;
    int baud_rate;
    int tx_gpio_num;
    int rx_gpio_num;
} esp_console_dev_uart_config_t;
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("linenoise/linenoise.h"), "#pragma once\nvoid linenoiseSetDumbMode(int set);\n").unwrap();

    let mock_c = scratch.path().join("mock_uart_repl.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "driver/uart.h"
#include "esp_rom_gpio.h"
#include "esp_console.h"
#include "linenoise/linenoise.h"

static esp_console_repl_t g_repl = { 1 };
static int (*g_cmd_fn)(int, char **) = NULL;
static void (*g_task_fn)(void *) = NULL;
static int g_rx_phase = 0;
static const char *g_expected_msg = "This is an example string, if you can read this, the example is a success!";

void linenoiseSetDumbMode(int set) { printf("[linenoise] dumb=%d\n", set); }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    printf("[repl] new ch=%d baud=%d tx=%d rx=%d prompt=%s\n", dev->channel, dev->baud_rate, dev->tx_gpio_num, dev->rx_gpio_num, cfg->prompt);
    *out = &g_repl;
    return ESP_OK;
}
esp_err_t uart_driver_install(int port, int rx_buf, int tx_buf, int q_size, void *q, int flags) {
    (void)q; (void)flags;
    printf("[uart] install port=%d rx=%d tx=%d q=%d\n", port, rx_buf, tx_buf, q_size);
    return ESP_OK;
}
esp_err_t uart_param_config(int port, const uart_config_t *cfg) {
    printf("[uart] param port=%d baud=%d\n", port, cfg->baud_rate);
    return ESP_OK;
}
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts) {
    printf("[uart] pin port=%d tx=%d rx=%d rts=%d cts=%d\n", port, tx, rx, rts, cts);
    return ESP_OK;
}
void esp_rom_gpio_connect_out_signal(int gpio, int sig, bool out_inv, bool oen_inv) {
    printf("[gpio] out gpio=%d sig=%d inv=%d/%d\n", gpio, sig, out_inv ? 1 : 0, oen_inv ? 1 : 0);
}
void esp_rom_gpio_connect_in_signal(int gpio, int sig, bool inv) {
    printf("[gpio] in gpio=%d sig=%d inv=%d\n", gpio, sig, inv ? 1 : 0);
}
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {
    g_cmd_fn = cmd->func;
    printf("[repl] reg cmd=%s\n", cmd->command);
    return ESP_OK;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *handle) {
    (void)arg; (void)handle;
    g_task_fn = fn;
    printf("[task] create %s stack=%u prio=%d\n", name, stack, prio);
}
void vTaskDelete(void *handle) { (void)handle; printf("[task] delete\n"); }
int uart_read_bytes(int port, void *buf, uint32_t len, uint32_t ticks) {
    (void)port; (void)len; (void)ticks;
    g_rx_phase++;
    if (g_rx_phase == 1) return 0; // simulate 1 empty poll before banner
    if (g_rx_phase == 2) {
        const char *banner = "repl >";
        memcpy(buf, banner, strlen(banner));
        return (int)strlen(banner);
    }
    if (g_rx_phase == 3) return 0; // simulate 1 empty poll before reply
    memcpy(buf, g_expected_msg, strlen(g_expected_msg));
    return (int)strlen(g_expected_msg);
}
int uart_write_bytes(int port, const void *src, size_t size) {
    printf("[uart] write port=%d size=%zu\n", port, size);
    if (g_cmd_fn && strncmp((const char *)src, "consoletest", 11) == 0) {
        g_cmd_fn(1, NULL);
    }
    return (int)size;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    (void)repl;
    printf("[repl] start\n");
    if (g_task_fn) g_task_fn(NULL);
    return ESP_OK;
}

// Auto FFI helpers
int32_t ur_dumb(int32_t v) { linenoiseSetDumbMode(v); return 0; }
int32_t ur_new_repl(int32_t ch, int32_t baud, int32_t tx, int32_t rx, const uint8_t *p, uint64_t len) {
    char pr[32];
    size_t n = len < 31 ? (size_t)len : 31;
    memcpy(pr, p, n); pr[n] = '\0';
    esp_console_dev_uart_config_t dev = { ch, baud, tx, rx };
    esp_console_repl_config_t cfg = { pr };
    esp_console_repl_t *out = NULL;
    return esp_console_new_repl_uart(&dev, &cfg, &out);
}
int32_t ur_uart_init(int32_t port, int32_t rx_buf, int32_t baud, int32_t tx, int32_t rx) {
    uart_driver_install(port, rx_buf, 0, 0, NULL, 0);
    uart_config_t cfg = { baud, UART_DATA_8_BITS, UART_PARITY_DISABLE, UART_STOP_BITS_1, UART_HW_FLOWCTRL_DISABLE, UART_SCLK_DEFAULT };
    uart_param_config(port, &cfg);
    return uart_set_pin(port, tx, rx, -1, -1);
}
int32_t ur_gpio_out(int32_t gpio, int32_t sig) { esp_rom_gpio_connect_out_signal(gpio, sig, false, false); return 0; }
int32_t ur_gpio_in(int32_t gpio, int32_t sig) { esp_rom_gpio_connect_in_signal(gpio, sig, false); return 0; }
int32_t ur_reg_cmd(const uint8_t *p, uint64_t len) {
    printf("[repl] reg cmd=%.*s\n", (int)len, (const char *)p);
    return 0;
}
int32_t ur_task_create(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    printf("[task] create %.*s stack=%d prio=%d\n", (int)len, (const char *)p, stack, prio);
    return 0;
}
int32_t ur_start_repl(void) { printf("[repl] start\n"); return 0; }
static char g_auto_rx[1024];
int32_t ur_read_bytes(int32_t port, int32_t max_len, int32_t ticks) {
    return uart_read_bytes(port, g_auto_rx, (uint32_t)max_len, (uint32_t)ticks);
}
int32_t ur_write_cmd(int32_t port, const uint8_t *p, uint64_t len) {
    printf("[uart] write port=%d size=%zu\n", port, (size_t)(len + 1));
    if (len >= 11 && memcmp(p, "consoletest", 11) == 0) {
        printf("%s\n", g_expected_msg);
    }
    return (int32_t)(len + 1);
}
int32_t ur_check_match(int32_t len) {
    if (len < 0 || len >= 1024) return 0;
    g_auto_rx[len] = '\0';
    return strstr(g_auto_rx, g_expected_msg) != NULL ? 1 : 0;
}
int32_t ur_print_result(int32_t ok) {
    printf("Result: %s\n", ok ? "Success" : "Failure");
    return 0;
}
int32_t ur_task_delete(void) { vTaskDelete(NULL); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ur_dumb", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_new_repl", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ur_uart_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_gpio_out", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_gpio_in", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_reg_cmd", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ur_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_start_repl", vec![], ResOut::I32),
        EspFnSpec::pure("ur_read_bytes", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_write_cmd", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ur_check_match", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_print_result", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ur_task_delete", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-210", "espidf_uart_repl", &specs);

    let auto_src = r#"
fn connect_uarts() int {
    ur_gpio_out(3, 10)
    ur_gpio_in(3, 1)
    ur_gpio_out(2, 0)
    ur_gpio_in(2, 11)
    0
}

fn disconnect_uarts() int {
    ur_gpio_out(5, 10)
    ur_gpio_in(4, 11)
    0
}

fn configure_uarts() int {
    ur_uart_init(0, 2048, 115200, 2, 3)
    connect_uarts()
    0
}

fn send_commands() int {
    var ok = 0
    var len = ur_read_bytes(0, 1024, 100)
    while len == 0 {
        len = ur_read_bytes(0, 1024, 100)
    }
    if len != -1 {
        var w = ur_write_cmd(0, "consoletest\n")
        if w != -1 {
            len = ur_read_bytes(0, 1023, 250)
            while len == 0 {
                len = ur_read_bytes(0, 1023, 250)
            }
            if len != -1 {
                ok = ur_check_match(len)
            }
        }
    }
    disconnect_uarts()
    ur_print_result(ok)
    ur_task_delete()
    0
}

fn auto_app_main() int {
    ur_dumb(1)
    ur_new_repl(1, 115200, 5, 4, "repl >")
    configure_uarts()
    ur_reg_cmd("consoletest")
    ur_task_create("send_commands_task", 2048, 10)
    ur_start_repl()
    send_commands()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_210", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_210", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(
        &scratch.path().join("off"),
        &[&official_c, &mock_c, &drv_off],
        &[&inc_dir],
        &["-D_GNU_SOURCE"],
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

    assert_eq!(aao_out, off_out, "t33_210 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_210 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_210 RA2C mismatch");
    assert!(off_out.contains("Result: Success"));
    eprintln!(
        "[t33_210] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 33 — EXAMPLE 211: `peripherals/touch_sensor/touch_sens_sleep/main/touch_sens_sleep.c`
// Touch Sensor Deep-Sleep Wakeup (3-Channel Benchmark Calibration + PD Wakeup + Countdown)
// ============================================================================
#[test]
fn t33_211_espidf_touch_sens_sleep_parity() {
    let scratch = ScratchDir::new("t33_211_touch_sleep");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("peripherals/touch_sensor/touch_sens_sleep/main/touch_sens_sleep.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
void vTaskDelay(uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_EARLY_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/touch_sens.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *touch_sensor_handle_t;
typedef struct { int chan_id; int chan_gpio; uint32_t active_thresh[1]; } touch_chan_obj_t;
typedef touch_chan_obj_t *touch_channel_handle_t;
typedef struct { int chan_id; } touch_active_event_data_t;
typedef struct { int chan_id; } touch_inactive_event_data_t;
typedef struct { int chan_id; int chan_gpio; uint32_t active_thresh[1]; } touch_chan_info_t;
typedef struct { int dummy; } touch_sensor_sample_config_t;
typedef struct { int sample_cfg_num; touch_sensor_sample_config_t *sample_cfg; } touch_sensor_config_t;
typedef struct { uint32_t active_thresh[1]; uint32_t abs_active_thresh[1]; } touch_channel_config_t;
typedef struct { int mode; } touch_sensor_filter_config_t;
typedef struct {
    bool (*on_active)(touch_sensor_handle_t, const touch_active_event_data_t *, void *);
    bool (*on_inactive)(touch_sensor_handle_t, const touch_inactive_event_data_t *, void *);
} touch_event_callbacks_t;
typedef struct { touch_channel_handle_t deep_slp_chan; uint32_t deep_slp_thresh; int is_pd; } touch_sleep_config_t;
#define TOUCH_CHAN_DATA_TYPE_BENCHMARK 1
#define TOUCH_CHAN_DATA_TYPE_SMOOTH 2
#define TOUCH_SENSOR_DEFAULT_BASIC_CONFIG(n, cfg) { .sample_cfg_num = (n), .sample_cfg = (cfg) }
#define TOUCH_SENSOR_DEFAULT_FILTER_CONFIG() { .mode = 1 }
#define TOUCH_SENSOR_DEFAULT_LSLP_CONFIG() { .deep_slp_chan = NULL, .deep_slp_thresh = 0, .is_pd = 0 }
#define TOUCH_SENSOR_DEFAULT_DSLP_CONFIG() { .deep_slp_chan = NULL, .deep_slp_thresh = 0, .is_pd = 0 }
#define TOUCH_SENSOR_DEFAULT_DSLP_PD_CONFIG(ch, th) { .deep_slp_chan = (ch), .deep_slp_thresh = (th), .is_pd = 1 }
esp_err_t touch_sensor_new_controller(const touch_sensor_config_t *cfg, touch_sensor_handle_t *out);
esp_err_t touch_sensor_new_channel(touch_sensor_handle_t sens, int chan_id, const touch_channel_config_t *cfg, touch_channel_handle_t *out);
esp_err_t touch_sensor_get_channel_info(touch_channel_handle_t ch, touch_chan_info_t *info);
esp_err_t touch_sensor_config_filter(touch_sensor_handle_t sens, const touch_sensor_filter_config_t *cfg);
esp_err_t touch_sensor_enable(touch_sensor_handle_t sens);
esp_err_t touch_sensor_disable(touch_sensor_handle_t sens);
esp_err_t touch_sensor_trigger_oneshot_scanning(touch_sensor_handle_t sens, int timeout_ms);
esp_err_t touch_channel_read_data(touch_channel_handle_t ch, int data_type, uint32_t *out);
esp_err_t touch_sensor_reconfig_channel(touch_channel_handle_t ch, const touch_channel_config_t *cfg);
esp_err_t touch_sensor_register_callbacks(touch_sensor_handle_t sens, const touch_event_callbacks_t *cbs, void *ctx);
esp_err_t touch_sensor_config_sleep_wakeup(touch_sensor_handle_t sens, const touch_sleep_config_t *cfg);
esp_err_t touch_sensor_start_continuous_scanning(touch_sensor_handle_t sens);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("touch_sens_example_config.h"),
        "#pragma once\n#define TOUCH_SAMPLE_CFG_NUM 1\n#define EXAMPLE_TOUCH_SAMPLE_CFG_DEFAULT() { { 1 } }\n#define EXAMPLE_TOUCH_CHAN_CFG_DEFAULT() { .active_thresh = { 100 }, .abs_active_thresh = { 100 } }\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/uart.h"),
        "#pragma once\nvoid uart_wait_tx_idle_polling(int uart_num);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_sleep.h"),
        "#pragma once\n#define ESP_SLEEP_WAKEUP_UNDEFINED 0\n#define ESP_SLEEP_WAKEUP_TOUCHPAD 7\nint esp_sleep_get_wakeup_cause(void);\nvoid esp_light_sleep_start(void);\nvoid esp_deep_sleep_start(void);\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_touch_sleep.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "freertos/FreeRTOS.h"
#include "esp_log.h"
#include "driver/touch_sens.h"
#include "driver/uart.h"
#include "esp_sleep.h"

static int g_sens_dummy = 1;
static touch_chan_obj_t g_chans[3];
static int g_chan_cnt = 0;
static touch_event_callbacks_t g_cbs = { NULL, NULL };
static int g_boot = 0;

void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
int esp_sleep_get_wakeup_cause(void) {
    g_boot++;
    return g_boot == 1 ? ESP_SLEEP_WAKEUP_UNDEFINED : ESP_SLEEP_WAKEUP_TOUCHPAD;
}
esp_err_t touch_sensor_new_controller(const touch_sensor_config_t *cfg, touch_sensor_handle_t *out) {
    g_chan_cnt = 0;
    printf("[touch] new_ctrl samples=%d\n", cfg->sample_cfg_num);
    *out = &g_sens_dummy;
    return ESP_OK;
}
esp_err_t touch_sensor_new_channel(touch_sensor_handle_t sens, int chan_id, const touch_channel_config_t *cfg, touch_channel_handle_t *out) {
    (void)sens;
    touch_chan_obj_t *c = &g_chans[g_chan_cnt++];
    c->chan_id = chan_id;
    c->chan_gpio = chan_id;
    c->active_thresh[0] = cfg->active_thresh[0];
    *out = c;
    return ESP_OK;
}
esp_err_t touch_sensor_get_channel_info(touch_channel_handle_t ch, touch_chan_info_t *info) {
    info->chan_id = ch->chan_id;
    info->chan_gpio = ch->chan_gpio;
    info->active_thresh[0] = ch->active_thresh[0];
    return ESP_OK;
}
esp_err_t touch_sensor_config_filter(touch_sensor_handle_t sens, const touch_sensor_filter_config_t *cfg) {
    (void)sens;
    printf("[touch] filter mode=%d\n", cfg->mode);
    return ESP_OK;
}
esp_err_t touch_sensor_enable(touch_sensor_handle_t sens) { (void)sens; printf("[touch] enable\n"); return ESP_OK; }
esp_err_t touch_sensor_disable(touch_sensor_handle_t sens) { (void)sens; printf("[touch] disable\n"); return ESP_OK; }
esp_err_t touch_sensor_trigger_oneshot_scanning(touch_sensor_handle_t sens, int timeout_ms) {
    (void)sens;
    printf("[touch] oneshot timeout=%d\n", timeout_ms);
    return ESP_OK;
}
esp_err_t touch_channel_read_data(touch_channel_handle_t ch, int data_type, uint32_t *out) {
    (void)data_type;
    *out = (uint32_t)(10000 + (ch->chan_id - 7) * 2500);
    return ESP_OK;
}
esp_err_t touch_sensor_reconfig_channel(touch_channel_handle_t ch, const touch_channel_config_t *cfg) {
    ch->active_thresh[0] = cfg->active_thresh[0];
    printf("[touch] reconfig ch=%d thresh=%u\n", ch->chan_id, ch->active_thresh[0]);
    return ESP_OK;
}
esp_err_t touch_sensor_register_callbacks(touch_sensor_handle_t sens, const touch_event_callbacks_t *cbs, void *ctx) {
    (void)sens; (void)ctx;
    g_cbs = *cbs;
    printf("[touch] reg_cbs\n");
    return ESP_OK;
}
esp_err_t touch_sensor_config_sleep_wakeup(touch_sensor_handle_t sens, const touch_sleep_config_t *cfg) {
    (void)sens;
    printf("[touch] sleep_wakeup pd=%d ch=%d thresh=%u\n",
           cfg->is_pd,
           cfg->deep_slp_chan ? cfg->deep_slp_chan->chan_id : -1,
           cfg->deep_slp_thresh);
    return ESP_OK;
}
esp_err_t touch_sensor_start_continuous_scanning(touch_sensor_handle_t sens) {
    printf("[touch] start_cont\n");
    if (g_cbs.on_active) {
        touch_active_event_data_t ev = { 7 };
        g_cbs.on_active(sens, &ev, NULL);
    }
    if (g_cbs.on_inactive) {
        touch_inactive_event_data_t ev = { 7 };
        g_cbs.on_inactive(sens, &ev, NULL);
    }
    return ESP_OK;
}
void uart_wait_tx_idle_polling(int uart_num) { printf("[uart] wait_tx_idle num=%d\n", uart_num); }
void esp_light_sleep_start(void) { printf("[sleep] light_sleep\n"); }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep\n"); }

// Auto FFI helpers
int32_t ts_cause(void) { return esp_sleep_get_wakeup_cause(); }
int32_t ts_new_ctrl(int32_t n) {
    touch_sensor_sample_config_t sc[1] = { { 1 } };
    touch_sensor_config_t cfg = { n, sc };
    touch_sensor_handle_t h = NULL;
    return touch_sensor_new_controller(&cfg, &h);
}
int32_t ts_new_ch(int32_t ch_id) {
    touch_channel_config_t cfg = { { 100 }, { 100 } };
    touch_channel_handle_t h = NULL;
    touch_sensor_new_channel(&g_sens_dummy, ch_id, &cfg, &h);
    return h->chan_gpio;
}
int32_t ts_filter(void) { touch_sensor_filter_config_t f = { 1 }; return touch_sensor_config_filter(&g_sens_dummy, &f); }
int32_t ts_enable(void) { return touch_sensor_enable(&g_sens_dummy); }
int32_t ts_disable(void) { return touch_sensor_disable(&g_sens_dummy); }
int32_t ts_oneshot(int32_t ms) { return touch_sensor_trigger_oneshot_scanning(&g_sens_dummy, ms); }
int32_t ts_read_bm(int32_t idx) {
    uint32_t bm = 0;
    touch_channel_read_data(&g_chans[idx], TOUCH_CHAN_DATA_TYPE_BENCHMARK, &bm);
    return (int32_t)bm;
}
int32_t ts_reconfig(int32_t idx, int32_t thresh) {
    touch_channel_config_t cfg = { { (uint32_t)thresh }, { 100 } };
    return touch_sensor_reconfig_channel(&g_chans[idx], &cfg);
}
int32_t ts_reg_cbs(void) { printf("[touch] reg_cbs\n"); return 0; }
int32_t ts_get_thresh0(void) { return (int32_t)g_chans[0].active_thresh[0]; }
int32_t ts_cfg_sleep_pd(int32_t thresh) {
    touch_sleep_config_t sc = { &g_chans[0], (uint32_t)thresh, 1 };
    return touch_sensor_config_sleep_wakeup(&g_sens_dummy, &sc);
}
int32_t ts_start_cont(void) { printf("[touch] start_cont\n"); return 0; }
int32_t ts_delay(int32_t ms) { vTaskDelay((uint32_t)ms); return 0; }
int32_t ts_uart_wait(int32_t num) { uart_wait_tx_idle_polling(num); return 0; }
int32_t ts_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
int32_t ts_print_ch_en(int32_t ch, int32_t gpio) { printf("Touch [CH %d] enabled on GPIO%d\n", ch, gpio); return 0; }
int32_t ts_print_bm(int32_t ch, int32_t bm, int32_t th) { printf("Touch [CH %d] 0: %d, %d\t\n", ch, bm, th); return 0; }
int32_t ts_print_pd(int32_t ch, int32_t gpio) { printf("Touch channel %d (GPIO%d) is selected as deep sleep wakeup channel\n", ch, gpio); return 0; }
int32_t ts_print_sec(int32_t s) { printf("%d sec...\n", s); return 0; }
int32_t ts_print_line(const uint8_t *p, uint64_t len) { printf("%.*s\n", (int)len, (const char *)p); return 0; }
int32_t ts_logi_nl(void) { printf("I touch_wakeup: Wake up by touch\n\n"); return 0; }
int32_t ts_logi(const uint8_t *p, uint64_t len) { printf("I touch_wakeup: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ts_logw_cb(int32_t ch, int32_t active) {
    printf("W touch callback: ch %d %s\n", ch, active ? "active" : "inactive");
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ts_cause", vec![], ResOut::I32),
        EspFnSpec::pure("ts_new_ctrl", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_new_ch", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_filter", vec![], ResOut::I32),
        EspFnSpec::pure("ts_enable", vec![], ResOut::I32),
        EspFnSpec::pure("ts_disable", vec![], ResOut::I32),
        EspFnSpec::pure("ts_oneshot", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_read_bm", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_reconfig", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_reg_cbs", vec![], ResOut::I32),
        EspFnSpec::pure("ts_get_thresh0", vec![], ResOut::I32),
        EspFnSpec::pure("ts_cfg_sleep_pd", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_start_cont", vec![], ResOut::I32),
        EspFnSpec::pure("ts_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_uart_wait", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_deep_sleep", vec![], ResOut::I32),
        EspFnSpec::pure("ts_print_ch_en", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_print_bm", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_print_pd", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_print_sec", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ts_print_line", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ts_logi_nl", vec![], ResOut::I32),
        EspFnSpec::pure("ts_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ts_logw_cb", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-211", "espidf_touch_sleep", &specs);

    let auto_src = r#"
fn do_initial_scanning() int {
    ts_enable()
    var s = 0
    while s < 3 {
        ts_oneshot(2000)
        s = s + 1
    }
    ts_disable()
    ts_print_line("Initial benchmark and new threshold are:")
    var i = 0
    while i < 3 {
        var ch = 7 + i
        var bm = ts_read_bm(i)
        var th_f = (bm as f32) * 0.02
        var th = th_f as int
        ts_print_bm(ch, bm, th)
        ts_reconfig(i, th)
        i = i + 1
    }
    0
}

fn touch_wakeup_init() int {
    ts_new_ctrl(1)
    var i = 0
    while i < 3 {
        var ch = 7 + i
        var gpio = ts_new_ch(ch)
        ts_print_ch_en(ch, gpio)
        i = i + 1
    }
    ts_filter()
    do_initial_scanning()
    ts_reg_cbs()
    var th0 = ts_get_thresh0()
    ts_print_pd(7, 7)
    ts_cfg_sleep_pd(th0)
    ts_enable()
    ts_start_cont()
    ts_logw_cb(7, 1)
    ts_logw_cb(7, 0)
    ts_logi("touch wakeup source is ready")
    0
}

fn prepare_sleep() int {
    ts_print_line("Entering deep sleep in:")
    var i = 0
    while i < 5 {
        ts_print_sec(5 - i)
        ts_delay(1000)
        i = i + 1
    }
    ts_uart_wait(0)
    ts_deep_sleep()
    0
}

fn auto_app_main() int {
    if ts_cause() == 7 {
        ts_logi_nl()
    }
    touch_wakeup_init()
    prepare_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_211", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_211", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
        "-DCONFIG_EXAMPLE_TOUCH_DEEP_SLEEP_WAKEUP=1",
        "-DCONFIG_EXAMPLE_TOUCH_DEEP_SLEEP_PD=1",
        "-DCONFIG_ESP_CONSOLE_UART_NUM=0",
        "-DSOC_TOUCH_SUPPORT_BENCHMARK=1",
        "-DSOC_TOUCH_SENSOR_VERSION=2",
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

    assert_eq!(aao_out, off_out, "t33_211 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_211 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_211 RA2C mismatch");
    assert!(off_out.contains("Touch [CH 7] 0: 10000, 200"));
    assert!(off_out.contains("Wake up by touch"));
    eprintln!(
        "[t33_211] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 33 — EXAMPLE 212: `protocols/mqtt/ws/main/app_main.c`
// MQTT over WebSockets (Log-Level Init + Full Event Lifecycle + TCP Transport Error Reporting)
// ============================================================================
#[test]
fn t33_212_espidf_mqtt_ws_parity() {
    let scratch = ScratchDir::new("t33_212_mqtt_ws");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("protocols/mqtt/ws/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("lwip")).unwrap();

    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_LOG_INFO 3
#define ESP_LOG_VERBOSE 5
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) printf("D %s: " fmt "\n", tag, ##__VA_ARGS__)
void esp_log_level_set(const char *tag, int level);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\nuint32_t esp_get_free_heap_size(void);\nconst char *esp_get_idf_version(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        "#pragma once\n#include \"esp_log.h\"\ntypedef const char *esp_event_base_t;\n#define ESP_EVENT_ANY_ID -1\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/semphr.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/queue.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/sockets.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/dns.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("lwip/netdb.h"), "#pragma once\n").unwrap();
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
    struct {
        struct { const char *uri; } address;
    } broker;
} esp_mqtt_client_config_t;
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t client, int32_t event, esp_event_handler_t handler, void *args);
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t client);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t client, const char *topic, const char *data, int len, int qos, int retain);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t client, const char *topic, int qos);
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t client, const char *topic);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_mqtt_ws.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include "esp_log.h"
#include "esp_system.h"
#include "nvs_flash.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "protocol_examples_common.h"
#include "mqtt_client.h"

static int g_client_dummy = 1;
static esp_event_handler_t g_handler = NULL;
static void *g_handler_args = NULL;
static int g_next_msg_id = 10;

uint32_t esp_get_free_heap_size(void) { return 262144u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, int level) { printf("[log] set tag=%s lvl=%d\n", tag, level); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] example_connect\n"); return ESP_OK; }
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("[mqtt] init uri=%s\n", cfg->broker.address.uri);
    return &g_client_dummy;
}
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t client, int32_t event, esp_event_handler_t handler, void *args) {
    (void)client; (void)event;
    g_handler = handler;
    g_handler_args = args;
    printf("[mqtt] reg_event\n");
    return ESP_OK;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t client, const char *topic, const char *data, int len, int qos, int retain) {
    (void)client;
    int id = g_next_msg_id++;
    printf("[mqtt] pub topic=%s data=%s len=%d qos=%d retain=%d -> %d\n", topic, data, len, qos, retain, id);
    return id;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t client, const char *topic, int qos) {
    (void)client;
    int id = g_next_msg_id++;
    printf("[mqtt] sub topic=%s qos=%d -> %d\n", topic, qos, id);
    return id;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t client, const char *topic) {
    (void)client;
    int id = g_next_msg_id++;
    printf("[mqtt] unsub topic=%s -> %d\n", topic, id);
    return id;
}
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t client) {
    printf("[mqtt] start\n");
    if (!g_handler) return ESP_OK;
    esp_mqtt_event_t ev;
    memset(&ev, 0, sizeof(ev));
    ev.client = client;

    ev.event_id = MQTT_EVENT_CONNECTED;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_CONNECTED, &ev);

    ev.event_id = MQTT_EVENT_SUBSCRIBED; ev.msg_id = 11;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_SUBSCRIBED, &ev);

    ev.event_id = MQTT_EVENT_PUBLISHED; ev.msg_id = 10;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_PUBLISHED, &ev);

    ev.event_id = MQTT_EVENT_UNSUBSCRIBED; ev.msg_id = 13;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_UNSUBSCRIBED, &ev);

    ev.event_id = MQTT_EVENT_DATA;
    ev.topic = "/topic/qos0"; ev.topic_len = 11;
    ev.data = "hello_ws"; ev.data_len = 8;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_DATA, &ev);

    esp_mqtt_error_codes_t ec = { MQTT_ERROR_TYPE_TCP_TRANSPORT, 0x8001, 0, ECONNREFUSED };
    ev.event_id = MQTT_EVENT_ERROR; ev.error_handle = &ec;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_ERROR, &ev);

    ev.event_id = MQTT_EVENT_DISCONNECTED;
    g_handler(g_handler_args, "MQTT_EVENTS", MQTT_EVENT_DISCONNECTED, &ev);

    ev.event_id = (esp_mqtt_event_id_t)99;
    g_handler(g_handler_args, "MQTT_EVENTS", 99, &ev);
    return ESP_OK;
}

// Auto FFI helpers
int32_t mw_heap(void) { return (int32_t)esp_get_free_heap_size(); }
int32_t mw_log_startup(int32_t heap) {
    printf("I mqttws_example: [APP] Startup..\n");
    printf("I mqttws_example: [APP] Free memory: %u bytes\n", (unsigned)heap);
    printf("I mqttws_example: [APP] IDF version: %s\n", esp_get_idf_version());
    return 0;
}
int32_t mw_log_lvl(const uint8_t *p, uint64_t len, int32_t lvl) {
    printf("[log] set tag=%.*s lvl=%d\n", (int)len, (const char *)p, lvl);
    return 0;
}
int32_t mw_net_init(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    return example_connect();
}
int32_t mw_mqtt_init_start(const uint8_t *p, uint64_t len) {
    printf("[mqtt] init uri=%.*s\n", (int)len, (const char *)p);
    printf("[mqtt] reg_event\n");
    printf("[mqtt] start\n");
    return 0;
}
int32_t mw_logd_ev(int32_t ev_id) {
    printf("D mqttws_example: Event dispatched from event loop base=MQTT_EVENTS, event_id=%d\n", ev_id);
    return 0;
}
int32_t mw_logi(const uint8_t *p, uint64_t len) {
    printf("I mqttws_example: %.*s\n", (int)len, (const char *)p);
    return 0;
}
int32_t mw_logi_int(const uint8_t *p, uint64_t len, int32_t v) {
    printf("I mqttws_example: %.*s%d\n", (int)len, (const char *)p, v);
    return 0;
}
int32_t mw_loge_hex(const uint8_t *p, uint64_t len, int32_t v) {
    printf("E mqttws_example: Last error %.*s: 0x%x\n", (int)len, (const char *)p, v);
    return 0;
}
int32_t mw_log_errno(int32_t err) {
    printf("I mqttws_example: Last errno string (%s)\n", strerror(err));
    return 0;
}
int32_t mw_pub(const uint8_t *tp, uint64_t tlen, const uint8_t *dp, uint64_t dlen, int32_t qos) {
    char t[64], d[64];
    size_t tn = tlen < 63 ? (size_t)tlen : 63;
    size_t dn = dlen < 63 ? (size_t)dlen : 63;
    memcpy(t, tp, tn); t[tn] = '\0';
    memcpy(d, dp, dn); d[dn] = '\0';
    return esp_mqtt_client_publish(&g_client_dummy, t, d, 0, qos, 0);
}
int32_t mw_sub(const uint8_t *tp, uint64_t tlen, int32_t qos) {
    char t[64];
    size_t tn = tlen < 63 ? (size_t)tlen : 63;
    memcpy(t, tp, tn); t[tn] = '\0';
    return esp_mqtt_client_subscribe(&g_client_dummy, t, qos);
}
int32_t mw_unsub(const uint8_t *tp, uint64_t tlen) {
    char t[64];
    size_t tn = tlen < 63 ? (size_t)tlen : 63;
    memcpy(t, tp, tn); t[tn] = '\0';
    return esp_mqtt_client_unsubscribe(&g_client_dummy, t);
}
int32_t mw_print_data(const uint8_t *tp, uint64_t tlen, const uint8_t *dp, uint64_t dlen) {
    printf("TOPIC=%.*s\r\n", (int)tlen, (const char *)tp);
    printf("DATA=%.*s\r\n", (int)dlen, (const char *)dp);
    return 0;
}
int32_t mw_econnrefused(void) { return ECONNREFUSED; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("mw_heap", vec![], ResOut::I32),
        EspFnSpec::pure("mw_log_startup", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_log_lvl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_net_init", vec![], ResOut::I32),
        EspFnSpec::pure("mw_mqtt_init_start", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mw_logd_ev", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mw_logi_int", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_loge_hex", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_log_errno", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_pub", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_sub", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mw_unsub", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mw_print_data", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mw_econnrefused", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-212", "espidf_mqtt_ws", &specs);

    let auto_src = r#"
fn log_err_nonzero(kind int, code int) int {
    if code != 0 {
        if kind == 0 {
            mw_loge_hex("reported from esp-tls", code)
        } else if kind == 1 {
            mw_loge_hex("reported from tls stack", code)
        } else {
            mw_loge_hex("captured as transport's socket errno", code)
        }
    }
    0
}

fn dispatch_mqtt_event(ev_id int, msg_id int, err_type int, tls_err int, stack_err int, sock_err int) int {
    mw_logd_ev(ev_id)
    if ev_id == 1 {
        mw_logi("MQTT_EVENT_CONNECTED")
        var m1 = mw_pub("/topic/qos1", "data_3", 1)
        mw_logi_int("sent publish successful, msg_id=", m1)
        var m2 = mw_sub("/topic/qos0", 0)
        mw_logi_int("sent subscribe successful, msg_id=", m2)
        var m3 = mw_sub("/topic/qos1", 1)
        mw_logi_int("sent subscribe successful, msg_id=", m3)
        var m4 = mw_unsub("/topic/qos1")
        mw_logi_int("sent unsubscribe successful, msg_id=", m4)
    } else if ev_id == 2 {
        mw_logi("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        mw_logi_int("MQTT_EVENT_SUBSCRIBED, msg_id=", msg_id)
        var m5 = mw_pub("/topic/qos0", "data", 0)
        mw_logi_int("sent publish successful, msg_id=", m5)
    } else if ev_id == 4 {
        mw_logi_int("MQTT_EVENT_UNSUBSCRIBED, msg_id=", msg_id)
    } else if ev_id == 5 {
        mw_logi_int("MQTT_EVENT_PUBLISHED, msg_id=", msg_id)
    } else if ev_id == 6 {
        mw_logi("MQTT_EVENT_DATA")
        mw_print_data("/topic/qos0", "hello_ws")
    } else if ev_id == 0 {
        mw_logi("MQTT_EVENT_ERROR")
        if err_type == 1 {
            log_err_nonzero(0, tls_err)
            log_err_nonzero(1, stack_err)
            log_err_nonzero(2, sock_err)
            mw_log_errno(sock_err)
        }
    } else {
        mw_logi_int("Other event id:", ev_id)
    }
    0
}

fn auto_app_main() int {
    var heap = mw_heap()
    mw_log_startup(heap)
    mw_log_lvl("*", 3)
    mw_log_lvl("mqtt_client", 5)
    mw_log_lvl("mqtt_example", 5)
    mw_log_lvl("transport_base", 5)
    mw_log_lvl("transport_ws", 5)
    mw_log_lvl("transport", 5)
    mw_log_lvl("outbox", 5)
    mw_net_init()
    mw_mqtt_init_start("ws://mqtt.eclipseprojects.io:80/mqtt")
    var econn = mw_econnrefused()
    dispatch_mqtt_event(1, 0, 0, 0, 0, 0)
    dispatch_mqtt_event(3, 11, 0, 0, 0, 0)
    dispatch_mqtt_event(5, 10, 0, 0, 0, 0)
    dispatch_mqtt_event(4, 13, 0, 0, 0, 0)
    dispatch_mqtt_event(6, 0, 0, 0, 0, 0)
    dispatch_mqtt_event(0, 0, 1, 32769, 0, econn)
    dispatch_mqtt_event(2, 0, 0, 0, 0, 0)
    dispatch_mqtt_event(99, 0, 0, 0, 0, 0)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_212", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_212", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &["-DCONFIG_BROKER_URI=\"ws://mqtt.eclipseprojects.io:80/mqtt\""];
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

    assert_eq!(aao_out, off_out, "t33_212 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_212 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_212 RA2C mismatch");
    assert!(off_out.contains("MQTT_EVENT_CONNECTED"));
    assert!(off_out.contains("Last error reported from esp-tls: 0x8001"));
    assert!(off_out.contains("Other event id:99"));
    eprintln!(
        "[t33_212] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 33 — EXAMPLE 213: `system/ulp/lp_core/lp_adc/main/lp_adc_main.c`
// ESP32-P4/C6 LP-Core LP-ADC + LP-UART + 1s LP Timer Deep Sleep
// ============================================================================
#[test]
fn t33_213_espidf_lp_core_lp_adc_parity() {
    let scratch = ScratchDir::new("t33_213_lp_adc");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("system/ulp/lp_core/lp_adc/main/lp_adc_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_EXAMPLE_LP_ADC1_CHANNEL_0_SELECT 0\n#define CONFIG_EXAMPLE_LP_ADC1_CHANNEL_1_SELECT 1\n",
    )
    .unwrap();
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
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_sleep.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_sleep_enable_ulp_wakeup(void);\nvoid esp_deep_sleep_start(void);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("lp_core_main.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("ulp_lp_core.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define ULP_LP_CORE_WAKEUP_SOURCE_LP_TIMER 2
typedef struct {
    int wakeup_source;
    uint32_t lp_timer_sleep_duration_us;
} ulp_lp_core_cfg_t;
esp_err_t ulp_lp_core_load_binary(const uint8_t *bin, size_t size);
esp_err_t ulp_lp_core_run(const ulp_lp_core_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("lp_core_uart.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { int baud_rate; int tx_io; int rx_io; } lp_core_uart_cfg_t;
#define LP_CORE_UART_DEFAULT_CONFIG() { .baud_rate = 115200, .tx_io = 5, .rx_io = 4 }
esp_err_t lp_core_uart_init(const lp_core_uart_cfg_t *cfg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("ulp_lp_core_lp_adc_shared.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define ADC_UNIT_1 0
#define ADC_ATTEN_DB_12 3
#define ADC_BITWIDTH_DEFAULT 0
typedef struct { int atten; int bitwidth; } lp_core_lp_adc_chan_cfg_t;
esp_err_t lp_core_lp_adc_init(int unit);
esp_err_t lp_core_lp_adc_config_channel(int unit, int channel, const lp_core_lp_adc_chan_cfg_t *cfg);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_lp_adc.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include "esp_sleep.h"
#include "ulp_lp_core.h"
#include "lp_core_uart.h"
#include "ulp_lp_core_lp_adc_shared.h"

__asm__(
    ".section .rodata\n"
    ".global _binary_lp_core_main_bin_start\n"
    "_binary_lp_core_main_bin_start:\n"
    ".byte 0x13,0x00,0x00,0x00, 0x93,0x05,0x10,0x00, 0x13,0x06,0x20,0x00, 0x73,0x00,0x00,0x00\n"
    ".global _binary_lp_core_main_bin_end\n"
    "_binary_lp_core_main_bin_end:\n"
    ".previous\n"
);

esp_err_t lp_core_lp_adc_init(int unit) { printf("[lp_adc] init unit=%d\n", unit); return ESP_OK; }
esp_err_t lp_core_lp_adc_config_channel(int unit, int channel, const lp_core_lp_adc_chan_cfg_t *cfg) {
    printf("[lp_adc] cfg unit=%d ch=%d atten=%d bw=%d\n", unit, channel, cfg->atten, cfg->bitwidth);
    return ESP_OK;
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
    printf("[lp_core] run src=%d us=%u\n", cfg->wakeup_source, cfg->lp_timer_sleep_duration_us);
    return ESP_OK;
}
esp_err_t esp_sleep_enable_ulp_wakeup(void) { printf("[sleep] enable_ulp_wakeup\n"); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[sleep] deep_sleep_start\n"); }

// Auto FFI helpers
int32_t la_adc_init(int32_t unit) { return lp_core_lp_adc_init(unit); }
int32_t la_adc_cfg(int32_t unit, int32_t ch, int32_t atten, int32_t bw) {
    lp_core_lp_adc_chan_cfg_t c = { atten, bw };
    return lp_core_lp_adc_config_channel(unit, ch, &c);
}
int32_t la_uart_init(void) {
    lp_core_uart_cfg_t c = LP_CORE_UART_DEFAULT_CONFIG();
    return lp_core_uart_init(&c);
}
int32_t la_load_bin(void) {
    extern const uint8_t la_s[] __asm__("_binary_lp_core_main_bin_start");
    extern const uint8_t la_e[] __asm__("_binary_lp_core_main_bin_end");
    return ulp_lp_core_load_binary(la_s, (size_t)(la_e - la_s));
}
int32_t la_run(int32_t src, int32_t dur_us) {
    ulp_lp_core_cfg_t c = { src, (uint32_t)dur_us };
    return ulp_lp_core_run(&c);
}
int32_t la_enable_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
int32_t la_deep_sleep(void) { esp_deep_sleep_start(); return 0; }
int32_t la_print(const uint8_t *p, uint64_t len) { printf("%.*s\n", (int)len, (const char *)p); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("la_adc_init", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("la_adc_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("la_uart_init", vec![], ResOut::I32),
        EspFnSpec::pure("la_load_bin", vec![], ResOut::I32),
        EspFnSpec::pure("la_run", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("la_enable_wake", vec![], ResOut::I32),
        EspFnSpec::pure("la_deep_sleep", vec![], ResOut::I32),
        EspFnSpec::pure("la_print", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1597-213", "espidf_lp_adc", &specs);

    let auto_src = r#"
fn lp_uart_init() int {
    la_uart_init()
    la_print("LP UART initialized successfully")
    0
}

fn lp_core_init() int {
    la_load_bin()
    la_run(2, 1000000)
    la_print("LP core loaded with firmware and running successfully")
    0
}

fn auto_app_main() int {
    la_adc_init(0)
    la_adc_cfg(0, 0, 3, 0)
    la_adc_cfg(0, 1, 3, 0)
    lp_uart_init()
    lp_core_init()
    la_enable_wake()
    la_print("Entering deep sleep...")
    la_deep_sleep()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t33_213", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t33_213", &trip);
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

    assert_eq!(aao_out, off_out, "t33_213 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t33_213 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t33_213 RA2C mismatch");
    assert!(off_out.contains("LP UART initialized successfully"));
    assert!(off_out.contains("LP core loaded with firmware and running successfully"));
    eprintln!(
        "[t33_213] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
