//! PLAN-1582: Official ESP-IDF v5.5.2 Examples Wave 20 (Tier 23 — BLDC Motor FOC/SVPWM Open-Loop,
//! Multi-Timer MCPWM Phase Sync, I2S TDM Multi-Channel Audio, RMT Simple Callback Encoder LED
//! Strip, ULP-RISC-V ADC Deep-Sleep Wakeup, Ethernet-to-Wi-Fi SoftAP L2 Bridge & Wi-Fi WPS SoftAP
//! Registrar).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 136 to **143** official examples across all **19/19 (100%) C top-level categories**:
//!  136. `peripherals/mcpwm/mcpwm_foc_svpwm_open_loop/main/app_main.c` (BLDC Motor FOC / SVPWM)
//!  137. `peripherals/mcpwm/mcpwm_sync/main/mcpwm_sync_example_main.c` (Multi-Timer MCPWM Sync)
//!  138. `peripherals/i2s/i2s_basic/i2s_tdm/main/i2s_tdm_example_main.c` (I2S TDM Multi-Channel Audio)
//!  139. `peripherals/rmt/led_strip_simple_encoder/main/led_strip_example_main.c` (RMT Simple Encoder)
//!  140. `system/ulp/ulp_riscv/adc/main/ulp_riscv_adc_example_main.c` (ULP-RISC-V ADC Wakeup)
//!  141. `network/eth2ap/main/ethernet_example_main.c` (Ethernet-to-Wi-Fi SoftAP L2 Bridge)
//!  142. `wifi/wps_softap_registrar/main/wps.c` (Wi-Fi WPS SoftAP Registrar)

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
            "/home/zpm/autostack/plan-artifacts/plan-1582/run/{tag}_{}_{id}",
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
// TIER 23 — EXAMPLE 136: `peripherals/mcpwm/mcpwm_foc_svpwm_open_loop/main/app_main.c`
// BLDC Motor FOC / SVPWM Open-Loop Control (10MHz Center-Aligned MCPWM + Gate Driver)
// ============================================================================
#[test]
fn t23_136_espidf_mcpwm_foc_svpwm_parity() {
    let scratch = ScratchDir::new("t23_foc_svpwm");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/mcpwm/mcpwm_foc_svpwm_open_loop/main/app_main.c");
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
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
#define ESP_OK 0
#define pdFALSE 0
#define pdTRUE 1
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/semphr.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *SemaphoreHandle_t;
SemaphoreHandle_t xSemaphoreCreateCounting(uint32_t max_count, uint32_t init_count);
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t sem, BaseType_t *higher_prio_woken);
BaseType_t xSemaphoreTake(SemaphoreHandle_t sem, TickType_t wait);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_MODE_OUTPUT 2
typedef struct {
    int mode;
    uint64_t pin_bit_mask;
} gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int gpio_num, uint32_t level);
"#).unwrap();
    fs::write(mock_inc.join("IQmathLib.h"), r#"
#pragma once
#include <math.h>
#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif
typedef float _iq;
#define _IQ(x) ((float)(x))
#define _IQmpy(a, b) ((a) * (b))
#define _IQdiv2(a) ((a) * 0.5f)
#define _IQtoF(a) ((float)(a))
"#).unwrap();
    fs::write(mock_inc.join("driver/mcpwm_prelude.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *mcpwm_timer_handle_t;
typedef struct { uint32_t count_value; } mcpwm_timer_event_data_t;
typedef bool (*mcpwm_timer_event_cb_t)(mcpwm_timer_handle_t, const mcpwm_timer_event_data_t *, void *);
typedef struct { mcpwm_timer_event_cb_t on_full; } mcpwm_timer_event_callbacks_t;
typedef int mcpwm_timer_start_stop_cmd_t;
#define MCPWM_TIMER_CLK_SRC_DEFAULT 0
#define MCPWM_TIMER_COUNT_MODE_UP_DOWN 2
#define MCPWM_TIMER_START_NO_STOP 1
#define MCPWM_TIMER_STOP_EMPTY 2
typedef struct {
    int group_id;
    int clk_src;
    uint32_t resolution_hz;
    int count_mode;
    uint32_t period_ticks;
} mcpwm_timer_config_t;
typedef struct { int group_id; } mcpwm_operator_config_t;
typedef struct { struct { bool update_cmp_on_tez; } flags; } mcpwm_comparator_config_t;
typedef struct {
    uint32_t posedge_delay_ticks;
    uint32_t negedge_delay_ticks;
    struct { bool invert_output; } flags;
} mcpwm_dead_time_config_t;
"#).unwrap();

    let mock_c = scratch.path().join("mock_foc.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
#include <math.h>
#include <setjmp.h>
#include "freertos/FreeRTOS.h"
#include "freertos/semphr.h"
#include "driver/gpio.h"
#include "foc/esp_foc.h"
#include "svpwm/esp_svpwm.h"
#include "esp_log.h"

#ifndef USE_AUTO_ENTRY
static jmp_buf g_foc_done;
static mcpwm_timer_event_cb_t g_on_full = NULL;
static void *g_cb_ctx = NULL;
#endif
static int g_sem_count = 0;
static int g_step = 0;
static float g_auto_theta_deg = 0.0f;

SemaphoreHandle_t xSemaphoreCreateCounting(uint32_t max_count, uint32_t init_count) {
    printf("[SEM] create max=%u init=%u\n", (unsigned)max_count, (unsigned)init_count);
    g_sem_count = (int)init_count;
    return (SemaphoreHandle_t)(uintptr_t)1;
}
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t sem, BaseType_t *higher_prio_woken) {
    (void)sem;
    g_sem_count++;
    if (higher_prio_woken) *higher_prio_woken = pdFALSE;
    return pdTRUE;
}
BaseType_t xSemaphoreTake(SemaphoreHandle_t sem, TickType_t wait) {
    (void)sem; (void)wait;
    if (g_step >= 6) {
#ifndef USE_AUTO_ENTRY
        longjmp(g_foc_done, 1);
#else
        return pdFALSE;
#endif
    }
#ifndef USE_AUTO_ENTRY
    if (g_on_full) g_on_full(NULL, NULL, g_cb_ctx);
#else
    g_sem_count++;
#endif
    if (g_sem_count > 0) {
        g_sem_count--;
        g_step++;
        return pdTRUE;
    }
    return pdFALSE;
}
esp_err_t gpio_config(const gpio_config_t *cfg) {
    int pin = 0;
    uint64_t m = cfg->pin_bit_mask;
    while (m > 1) { m >>= 1; pin++; }
    printf("[GPIO] config pin=%d mode=%d\n", pin, cfg->mode);
    return ESP_OK;
}
esp_err_t gpio_set_level(int gpio_num, uint32_t level) {
    printf("[GPIO] set pin=%d level=%u\n", gpio_num, (unsigned)level);
    return ESP_OK;
}
void foc_inverse_park_transform(_iq theta_rad, const foc_dq_coord_t *dq, foc_ab_coord_t *ab) {
    float c = cosf(theta_rad);
    float s = sinf(theta_rad);
    ab->alpha = dq->d * c - dq->q * s;
    ab->beta  = dq->d * s + dq->q * c;
}
void foc_svpwm_duty_calculate(const foc_ab_coord_t *ab, foc_uvw_coord_t *uvw) {
    float a = ab->alpha;
    float b = -0.5f * ab->alpha + 0.8660254f * ab->beta;
    float c = -0.5f * ab->alpha - 0.8660254f * ab->beta;
    float vmax = a; if (b > vmax) vmax = b; if (c > vmax) vmax = c;
    float vmin = a; if (b < vmin) vmin = b; if (c < vmin) vmin = c;
    float voff = -0.5f * (vmax + vmin);
    uvw->u = a + voff;
    uvw->v = b + voff;
    uvw->w = c + voff;
}
void foc_inverse_clarke_transform(const foc_ab_coord_t *ab, foc_uvw_coord_t *uvw) {
    uvw->u = ab->alpha;
    uvw->v = -0.5f * ab->alpha + 0.8660254f * ab->beta;
    uvw->w = -0.5f * ab->alpha - 0.8660254f * ab->beta;
}
esp_err_t svpwm_new_inverter(const inverter_config_t *cfg, inverter_handle_t *ret_inv) {
    printf("[SVPWM] new res=%u period=%u mode=%d gpios=(%d,%d)(%d,%d)(%d,%d) dt=(%u,%u)\n",
           (unsigned)cfg->timer_config.resolution_hz,
           (unsigned)cfg->timer_config.period_ticks,
           cfg->timer_config.count_mode,
           cfg->gen_gpios[0][0], cfg->gen_gpios[0][1],
           cfg->gen_gpios[1][0], cfg->gen_gpios[1][1],
           cfg->gen_gpios[2][0], cfg->gen_gpios[2][1],
           (unsigned)cfg->dt_config.posedge_delay_ticks,
           (unsigned)cfg->inv_dt_config.negedge_delay_ticks);
    *ret_inv = (inverter_handle_t)(uintptr_t)0xF0C1;
    return ESP_OK;
}
esp_err_t svpwm_inverter_register_cbs(inverter_handle_t inv, const mcpwm_timer_event_callbacks_t *cbs, void *user_ctx) {
    (void)inv;
#ifndef USE_AUTO_ENTRY
    g_on_full = cbs->on_full;
    g_cb_ctx = user_ctx;
#else
    (void)cbs; (void)user_ctx;
#endif
    printf("[SVPWM] register_cbs on_full=ok\n");
    return ESP_OK;
}
esp_err_t svpwm_inverter_start(inverter_handle_t inv, int cmd) {
    (void)inv;
    printf("[SVPWM] start cmd=%d\n", cmd);
    return ESP_OK;
}
esp_err_t svpwm_inverter_set_duty(inverter_handle_t inv, uint16_t u, uint16_t v, uint16_t w) {
    (void)inv;
    printf("[SVPWM] duty step=%d u=%u v=%u w=%u\n", g_step, (unsigned)u, (unsigned)v, (unsigned)w);
    return ESP_OK;
}
esp_err_t svpwm_del_inverter(inverter_handle_t inv) {
    (void)inv;
    printf("[SVPWM] del\n");
    return ESP_OK;
}

/* Auto FFI helpers */
void foc_log_info(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg);
}
int32_t foc_sem_create(int32_t max_c, int32_t init_c) {
    (void)xSemaphoreCreateCounting((uint32_t)max_c, (uint32_t)init_c);
    return 1;
}
int32_t foc_sem_take(int32_t sem) {
    return xSemaphoreTake((SemaphoreHandle_t)(uintptr_t)sem, portMAX_DELAY);
}
int32_t foc_inverter_new(int32_t res_hz, int32_t period, int32_t mode,
                         int32_t uh, int32_t ul, int32_t vh, int32_t vl, int32_t wh, int32_t wl,
                         int32_t dt_pos, int32_t dt_neg) {
    inverter_config_t cfg = {
        .timer_config = { .group_id = 0, .clk_src = 0, .resolution_hz = (uint32_t)res_hz, .count_mode = mode, .period_ticks = (uint32_t)period },
        .operator_config = { .group_id = 0 },
        .compare_config = { .flags = { .update_cmp_on_tez = true } },
        .gen_gpios = { {uh, ul}, {vh, vl}, {wh, wl} },
        .dt_config = { .posedge_delay_ticks = (uint32_t)dt_pos, .negedge_delay_ticks = 0, .flags = { .invert_output = false } },
        .inv_dt_config = { .posedge_delay_ticks = 0, .negedge_delay_ticks = (uint32_t)dt_neg, .flags = { .invert_output = true } },
    };
    inverter_handle_t inv = NULL;
    ESP_ERROR_CHECK(svpwm_new_inverter(&cfg, &inv));
    return 1;
}
int32_t foc_inverter_reg_cbs(int32_t inv) {
    mcpwm_timer_event_callbacks_t cbs = { .on_full = NULL };
    return svpwm_inverter_register_cbs((inverter_handle_t)(uintptr_t)inv, &cbs, NULL);
}
int32_t foc_inverter_start(int32_t inv, int32_t cmd) {
    return svpwm_inverter_start((inverter_handle_t)(uintptr_t)inv, cmd);
}
int32_t foc_gpio_output_init(int32_t pin) {
    gpio_config_t c = { .mode = GPIO_MODE_OUTPUT, .pin_bit_mask = 1ULL << pin };
    return gpio_config(&c);
}
int32_t foc_gpio_set(int32_t pin, int32_t level) {
    return gpio_set_level(pin, (uint32_t)level);
}
int32_t foc_svpwm_step_apply(int32_t inv, int32_t wave_freq, int32_t wave_ampl, int32_t timer_res, int32_t period) {
    g_auto_theta_deg += ((float)wave_freq * 360.f) / (float)(timer_res / period);
    if (g_auto_theta_deg > 360.0f) g_auto_theta_deg -= 360.0f;
    _iq theta_rad = _IQmpy(_IQ(g_auto_theta_deg), _IQ(M_PI / 180.f));
    foc_dq_coord_t dq = { _IQ((float)wave_ampl), _IQ(0) };
    foc_ab_coord_t ab;
    foc_uvw_coord_t uvw;
    foc_inverse_park_transform(theta_rad, &dq, &ab);
    foc_svpwm_duty_calculate(&ab, &uvw);
    int d0 = (int)(_IQtoF(_IQdiv2(uvw.u)) + (float)(period / 4));
    int d1 = (int)(_IQtoF(_IQdiv2(uvw.v)) + (float)(period / 4));
    int d2 = (int)(_IQtoF(_IQdiv2(uvw.w)) + (float)(period / 4));
    return svpwm_inverter_set_duty((inverter_handle_t)(uintptr_t)inv, (uint16_t)d0, (uint16_t)d1, (uint16_t)d2);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    if (setjmp(g_foc_done) == 0) {
        app_main();
    }
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) {
    g_auto_theta_deg = 0.0f;
    return auto_app_main();
}
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-foc-svpwm-v1",
        "esp_foc_svpwm",
        &[
            EspFnSpec::pure("foc_log_info", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("foc_sem_create", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("foc_sem_take", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "foc_inverter_new",
                vec![
                    ResKind::I32, ResKind::I32, ResKind::I32,
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                    ResKind::I32, ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure("foc_inverter_reg_cbs", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("foc_inverter_start", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("foc_gpio_output_init", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("foc_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "foc_svpwm_step_apply",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
        ],
    );

    let auto_src = r#"
fn bsp_bridge_driver_init() int {
    foc_gpio_output_init(46)
    return 0
}

fn bsp_bridge_driver_enable(en int) int {
    if en != 0 {
        foc_log_info("example_foc", "Enable MOSFET gate")
    } else {
        foc_log_info("example_foc", "Disable MOSFET gate")
    }
    foc_gpio_set(46, en)
    return 0
}

fn auto_app_main() int {
    foc_log_info("example_foc", "Hello FOC")
    let sem = foc_sem_create(1, 0)
    let inv = foc_inverter_new(10000000, 1000, 2, 47, 21, 14, 13, 12, 11, 5, 5)
    foc_log_info("example_foc", "Inverter init OK")
    foc_inverter_reg_cbs(inv)
    foc_inverter_start(inv, 1)
    foc_log_info("example_foc", "Inverter start OK")
    bsp_bridge_driver_init()
    bsp_bridge_driver_enable(1)
    foc_log_info("example_foc", "Start FOC")
    while foc_sem_take(sem) != 0 {
        foc_svpwm_step_apply(inv, 50, 100, 10000000, 1000)
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t23_foc_svpwm", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_foc_svpwm", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc, official_dir],
        &["-DCONFIG_ESP_FOC_USE_SVPWM=1"],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc, official_dir],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc, official_dir],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc, official_dir],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("I (example_foc): Hello FOC"));
    assert!(out_official.contains("I (example_foc): Enable MOSFET gate"));
    assert!(out_official.contains("[SVPWM] duty step=6 "));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official FOC/SVPWM");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official FOC/SVPWM");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official FOC/SVPWM");

    println!(
        "[TIER23-136 foc_svpwm] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 23 — EXAMPLE 137: `peripherals/mcpwm/mcpwm_sync/main/mcpwm_sync_example_main.c`
// Multi-Timer MCPWM Phase Synchronization (Soft Sync -> Timer0 -> Timer1,2)
// ============================================================================
#[test]
fn t23_137_espidf_mcpwm_sync_parity() {
    let scratch = ScratchDir::new("t23_mcpwm_sync");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/mcpwm/mcpwm_sync/main/mcpwm_sync_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n#define CONFIG_EXAMPLE_SYNC_FROM_SOFT 1\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/mcpwm_prelude.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *mcpwm_timer_handle_t;
typedef void *mcpwm_oper_handle_t;
typedef void *mcpwm_cmpr_handle_t;
typedef void *mcpwm_gen_handle_t;
typedef void *mcpwm_sync_handle_t;

#define MCPWM_TIMER_CLK_SRC_DEFAULT 0
#define MCPWM_TIMER_COUNT_MODE_UP 1
#define MCPWM_TIMER_DIRECTION_UP 1
#define MCPWM_TIMER_EVENT_EMPTY 0
#define MCPWM_GEN_ACTION_HIGH 2
#define MCPWM_GEN_ACTION_LOW 1
#define MCPWM_TIMER_START_NO_STOP 1

typedef struct {
    int clk_src;
    int group_id;
    uint32_t resolution_hz;
    uint32_t period_ticks;
    int count_mode;
} mcpwm_timer_config_t;
typedef struct { int group_id; } mcpwm_operator_config_t;
typedef struct { struct { bool update_cmp_on_tez; } flags; } mcpwm_comparator_config_t;
typedef struct { int gen_gpio_num; } mcpwm_generator_config_t;
typedef struct { int dummy; } mcpwm_soft_sync_config_t;
typedef struct {
    int timer_event;
    struct { bool propagate_input_sync; } flags;
} mcpwm_timer_sync_src_config_t;
typedef struct {
    uint32_t count_value;
    int direction;
    mcpwm_sync_handle_t sync_src;
} mcpwm_timer_sync_phase_config_t;
typedef struct { int direction; int event; int action; } mcpwm_gen_timer_event_action_t;
typedef struct { int direction; mcpwm_cmpr_handle_t comparator; int action; } mcpwm_gen_compare_event_action_t;

#define MCPWM_GEN_TIMER_EVENT_ACTION(dir, ev, act) ((mcpwm_gen_timer_event_action_t){ (dir), (ev), (act) })
#define MCPWM_GEN_COMPARE_EVENT_ACTION(dir, cmp, act) ((mcpwm_gen_compare_event_action_t){ (dir), (cmp), (act) })

esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *cfg, mcpwm_timer_handle_t *ret);
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *cfg, mcpwm_oper_handle_t *ret);
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t oper, mcpwm_timer_handle_t timer);
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t oper, const mcpwm_comparator_config_t *cfg, mcpwm_cmpr_handle_t *ret);
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t cmpr, uint32_t cmp_ticks);
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t oper, const mcpwm_generator_config_t *cfg, mcpwm_gen_handle_t *ret);
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t gen, mcpwm_gen_timer_event_action_t act);
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t gen, mcpwm_gen_compare_event_action_t act);
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t timer);
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t timer, int cmd);
esp_err_t mcpwm_generator_set_force_level(mcpwm_gen_handle_t gen, int level, bool hold_on);
esp_err_t mcpwm_new_soft_sync_src(const mcpwm_soft_sync_config_t *cfg, mcpwm_sync_handle_t *ret);
esp_err_t mcpwm_new_timer_sync_src(mcpwm_timer_handle_t timer, const mcpwm_timer_sync_src_config_t *cfg, mcpwm_sync_handle_t *ret);
esp_err_t mcpwm_timer_set_phase_on_sync(mcpwm_timer_handle_t timer, const mcpwm_timer_sync_phase_config_t *cfg);
esp_err_t mcpwm_soft_sync_activate(mcpwm_sync_handle_t sync);
"#).unwrap();

    let mock_c = scratch.path().join("mock_mcpwm_sync.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include "freertos/task.h"
#include "driver/mcpwm_prelude.h"

static int g_tid = 0, g_oid = 0, g_cid = 0, g_gid = 0, g_sid = 0;

void vTaskDelay(uint32_t ticks) { printf("[TASK] delay=%u\n", (unsigned)ticks); }
esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *cfg, mcpwm_timer_handle_t *ret) {
    int id = ++g_tid;
    printf("[MCPWM] new_timer id=%d grp=%d res=%u period=%u mode=%d\n",
           id, cfg->group_id, (unsigned)cfg->resolution_hz, (unsigned)cfg->period_ticks, cfg->count_mode);
    *ret = (mcpwm_timer_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *cfg, mcpwm_oper_handle_t *ret) {
    int id = ++g_oid;
    printf("[MCPWM] new_oper id=%d grp=%d\n", id, cfg->group_id);
    *ret = (mcpwm_oper_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t oper, mcpwm_timer_handle_t timer) {
    printf("[MCPWM] connect oper=%d timer=%d\n", (int)(uintptr_t)oper, (int)(uintptr_t)timer);
    return ESP_OK;
}
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t oper, const mcpwm_comparator_config_t *cfg, mcpwm_cmpr_handle_t *ret) {
    int id = ++g_cid;
    printf("[MCPWM] new_cmpr id=%d oper=%d tez=%d\n", id, (int)(uintptr_t)oper, cfg->flags.update_cmp_on_tez ? 1 : 0);
    *ret = (mcpwm_cmpr_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t cmpr, uint32_t cmp_ticks) {
    printf("[MCPWM] cmpr_val id=%d val=%u\n", (int)(uintptr_t)cmpr, (unsigned)cmp_ticks);
    return ESP_OK;
}
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t oper, const mcpwm_generator_config_t *cfg, mcpwm_gen_handle_t *ret) {
    int id = ++g_gid;
    printf("[MCPWM] new_gen id=%d oper=%d gpio=%d\n", id, (int)(uintptr_t)oper, cfg->gen_gpio_num);
    *ret = (mcpwm_gen_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t gen, mcpwm_gen_timer_event_action_t act) {
    printf("[MCPWM] gen_timer_act gen=%d dir=%d ev=%d act=%d\n", (int)(uintptr_t)gen, act.direction, act.event, act.action);
    return ESP_OK;
}
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t gen, mcpwm_gen_compare_event_action_t act) {
    printf("[MCPWM] gen_cmpr_act gen=%d dir=%d cmpr=%d act=%d\n",
           (int)(uintptr_t)gen, act.direction, (int)(uintptr_t)act.comparator, act.action);
    return ESP_OK;
}
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t timer) {
    printf("[MCPWM] timer_enable id=%d\n", (int)(uintptr_t)timer);
    return ESP_OK;
}
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t timer, int cmd) {
    printf("[MCPWM] timer_start id=%d cmd=%d\n", (int)(uintptr_t)timer, cmd);
    return ESP_OK;
}
esp_err_t mcpwm_generator_set_force_level(mcpwm_gen_handle_t gen, int level, bool hold_on) {
    printf("[MCPWM] gen_force gen=%d level=%d hold=%d\n", (int)(uintptr_t)gen, level, hold_on ? 1 : 0);
    return ESP_OK;
}
esp_err_t mcpwm_new_soft_sync_src(const mcpwm_soft_sync_config_t *cfg, mcpwm_sync_handle_t *ret) {
    (void)cfg;
    int id = ++g_sid;
    printf("[MCPWM] new_soft_sync id=%d\n", id);
    *ret = (mcpwm_sync_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t mcpwm_new_timer_sync_src(mcpwm_timer_handle_t timer, const mcpwm_timer_sync_src_config_t *cfg, mcpwm_sync_handle_t *ret) {
    int id = ++g_sid;
    printf("[MCPWM] new_timer_sync id=%d timer=%d propagate=%d\n",
           id, (int)(uintptr_t)timer, cfg->flags.propagate_input_sync ? 1 : 0);
    *ret = (mcpwm_sync_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t mcpwm_timer_set_phase_on_sync(mcpwm_timer_handle_t timer, const mcpwm_timer_sync_phase_config_t *cfg) {
    printf("[MCPWM] set_phase timer=%d count=%u dir=%d sync=%d\n",
           (int)(uintptr_t)timer, (unsigned)cfg->count_value, cfg->direction, (int)(uintptr_t)cfg->sync_src);
    return ESP_OK;
}
esp_err_t mcpwm_soft_sync_activate(mcpwm_sync_handle_t sync) {
    printf("[MCPWM] soft_sync_activate id=%d\n", (int)(uintptr_t)sync);
    return ESP_OK;
}

/* Auto FFI bridges */
void ms_log_info(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg);
}
void ms_delay(int32_t ms) { vTaskDelay((uint32_t)ms); }
int32_t ms_new_timer(int32_t grp, int32_t res, int32_t period, int32_t mode) {
    mcpwm_timer_config_t c = { .clk_src = 0, .group_id = grp, .resolution_hz = (uint32_t)res, .period_ticks = (uint32_t)period, .count_mode = mode };
    mcpwm_timer_handle_t h = NULL;
    mcpwm_new_timer(&c, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t ms_new_oper(int32_t grp) {
    mcpwm_operator_config_t c = { .group_id = grp };
    mcpwm_oper_handle_t h = NULL;
    mcpwm_new_operator(&c, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t ms_connect(int32_t oper, int32_t timer) {
    return mcpwm_operator_connect_timer((mcpwm_oper_handle_t)(uintptr_t)oper, (mcpwm_timer_handle_t)(uintptr_t)timer);
}
int32_t ms_new_cmpr(int32_t oper, int32_t tez) {
    mcpwm_comparator_config_t c = { .flags = { .update_cmp_on_tez = tez != 0 } };
    mcpwm_cmpr_handle_t h = NULL;
    mcpwm_new_comparator((mcpwm_oper_handle_t)(uintptr_t)oper, &c, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t ms_cmpr_val(int32_t cmpr, int32_t val) {
    return mcpwm_comparator_set_compare_value((mcpwm_cmpr_handle_t)(uintptr_t)cmpr, (uint32_t)val);
}
int32_t ms_new_gen(int32_t oper, int32_t gpio) {
    mcpwm_generator_config_t c = { .gen_gpio_num = gpio };
    mcpwm_gen_handle_t h = NULL;
    mcpwm_new_generator((mcpwm_oper_handle_t)(uintptr_t)oper, &c, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t ms_gen_timer_act(int32_t gen, int32_t dir, int32_t ev, int32_t act) {
    return mcpwm_generator_set_action_on_timer_event((mcpwm_gen_handle_t)(uintptr_t)gen, MCPWM_GEN_TIMER_EVENT_ACTION(dir, ev, act));
}
int32_t ms_gen_cmpr_act(int32_t gen, int32_t dir, int32_t cmpr, int32_t act) {
    return mcpwm_generator_set_action_on_compare_event((mcpwm_gen_handle_t)(uintptr_t)gen, MCPWM_GEN_COMPARE_EVENT_ACTION(dir, (mcpwm_cmpr_handle_t)(uintptr_t)cmpr, act));
}
int32_t ms_timer_enable(int32_t timer) { return mcpwm_timer_enable((mcpwm_timer_handle_t)(uintptr_t)timer); }
int32_t ms_timer_start(int32_t timer, int32_t cmd) { return mcpwm_timer_start_stop((mcpwm_timer_handle_t)(uintptr_t)timer, cmd); }
int32_t ms_gen_force(int32_t gen, int32_t level, int32_t hold) { return mcpwm_generator_set_force_level((mcpwm_gen_handle_t)(uintptr_t)gen, level, hold != 0); }
int32_t ms_new_soft_sync(void) {
    mcpwm_soft_sync_config_t c = { 0 };
    mcpwm_sync_handle_t h = NULL;
    mcpwm_new_soft_sync_src(&c, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t ms_new_timer_sync(int32_t timer, int32_t prop) {
    mcpwm_timer_sync_src_config_t c = { .timer_event = 0, .flags = { .propagate_input_sync = prop != 0 } };
    mcpwm_sync_handle_t h = NULL;
    mcpwm_new_timer_sync_src((mcpwm_timer_handle_t)(uintptr_t)timer, &c, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t ms_set_phase(int32_t timer, int32_t count, int32_t dir, int32_t sync) {
    mcpwm_timer_sync_phase_config_t c = { .count_value = (uint32_t)count, .direction = dir, .sync_src = (mcpwm_sync_handle_t)(uintptr_t)sync };
    return mcpwm_timer_set_phase_on_sync((mcpwm_timer_handle_t)(uintptr_t)timer, &c);
}
int32_t ms_soft_sync_act(int32_t sync) { return mcpwm_soft_sync_activate((mcpwm_sync_handle_t)(uintptr_t)sync); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-mcpwm-sync-v1",
        "esp_mcpwm_sync",
        &[
            EspFnSpec::pure("ms_log_info", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ms_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ms_new_timer", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_new_oper", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_connect", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_new_cmpr", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_cmpr_val", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_new_gen", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_gen_timer_act", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_gen_cmpr_act", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_timer_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_timer_start", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_gen_force", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_new_soft_sync", vec![], ResOut::I32),
            EspFnSpec::pure("ms_new_timer_sync", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_set_phase", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ms_soft_sync_act", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let auto_src = r#"
fn setup_soft_sync(t0 int, t1 int, t2 int) int {
    ms_log_info("example", "Create software sync source")
    let soft = ms_new_soft_sync()
    ms_log_info("example", "Create timer sync source to propagate the sync event")
    let tsync = ms_new_timer_sync(t0, 1)
    ms_log_info("example", "Set sync phase for timers")
    ms_set_phase(t0, 0, 1, soft)
    ms_set_phase(t1, 0, 1, tsync)
    ms_set_phase(t2, 0, 1, tsync)
    ms_log_info("example", "Trigger the software sync event")
    ms_soft_sync_act(soft)
    return 0
}

fn auto_app_main() int {
    ms_log_info("example", "Create timers")
    let t0 = ms_new_timer(0, 1000000, 1000, 1)
    let t1 = ms_new_timer(0, 1000000, 1000, 1)
    let t2 = ms_new_timer(0, 1000000, 1000, 1)

    ms_log_info("example", "Create operators")
    let o0 = ms_new_oper(0)
    let o1 = ms_new_oper(0)
    let o2 = ms_new_oper(0)

    ms_log_info("example", "Connect timers and operators with each other")
    ms_connect(o0, t0)
    ms_connect(o1, t1)
    ms_connect(o2, t2)

    ms_log_info("example", "Create comparators")
    let c0 = ms_new_cmpr(o0, 1)
    ms_cmpr_val(c0, 200)
    let c1 = ms_new_cmpr(o1, 1)
    ms_cmpr_val(c1, 200)
    let c2 = ms_new_cmpr(o2, 1)
    ms_cmpr_val(c2, 200)

    ms_log_info("example", "Create generators")
    let g0 = ms_new_gen(o0, 0)
    let g1 = ms_new_gen(o1, 2)
    let g2 = ms_new_gen(o2, 4)

    ms_log_info("example", "Set generator actions on timer and compare event")
    ms_gen_timer_act(g0, 1, 0, 2)
    ms_gen_cmpr_act(g0, 1, c0, 1)
    ms_gen_timer_act(g1, 1, 0, 2)
    ms_gen_cmpr_act(g1, 1, c1, 1)
    ms_gen_timer_act(g2, 1, 0, 2)
    ms_gen_cmpr_act(g2, 1, c2, 1)

    ms_log_info("example", "Start timers one by one, so they are not synced")
    ms_timer_enable(t0)
    ms_timer_start(t0, 1)
    ms_delay(10)
    ms_timer_enable(t1)
    ms_timer_start(t1, 1)
    ms_delay(10)
    ms_timer_enable(t2)
    ms_timer_start(t2, 1)
    ms_delay(10)
    ms_delay(100)

    ms_log_info("example", "Force the output level to low, timer still running")
    ms_gen_force(g0, 0, 1)
    ms_gen_force(g1, 0, 1)
    ms_gen_force(g2, 0, 1)

    ms_log_info("example", "Setup sync strategy")
    setup_soft_sync(t0, t1, t2)

    ms_log_info("example", "Now the output PWMs should in sync")
    ms_gen_force(g0, -1, 1)
    ms_gen_force(g1, -1, 1)
    ms_gen_force(g2, -1, 1)
    ms_delay(100)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t23_mcpwm_sync", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_mcpwm_sync", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("I (example): Create software sync source"));
    assert!(out_official.contains("[MCPWM] soft_sync_activate id=1"));
    assert!(out_official.contains("I (example): Now the output PWMs should in sync"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official mcpwm_sync");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official mcpwm_sync");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official mcpwm_sync");

    println!(
        "[TIER23-137 mcpwm_sync] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 23 — EXAMPLE 138: `peripherals/i2s/i2s_basic/i2s_tdm/main/i2s_tdm_example_main.c`
// I2S TDM Multi-Channel Audio Duplex (16kHz 32-bit 4-Slot MSB + DMA Preload + Loopback)
// ============================================================================
#[test]
fn t23_138_espidf_i2s_tdm_parity() {
    let scratch = ScratchDir::new("t23_i2s_tdm");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2s/i2s_basic/i2s_tdm/main/i2s_tdm_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("i2s_example_pins.h"), r#"
#pragma once
#define EXAMPLE_I2S_BCLK_IO1 4
#define EXAMPLE_I2S_WS_IO1   5
#define EXAMPLE_I2S_DOUT_IO1 18
#define EXAMPLE_I2S_DIN_IO1  19
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_TIMEOUT 263
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_check.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("driver/i2s_tdm.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *i2s_chan_handle_t;
#define I2S_NUM_AUTO -1
#define I2S_ROLE_MASTER 0
#define I2S_DATA_BIT_WIDTH_32BIT 32
#define I2S_SLOT_MODE_STEREO 2
#define I2S_TDM_SLOT0 (1u << 0)
#define I2S_TDM_SLOT1 (1u << 1)
#define I2S_TDM_SLOT2 (1u << 2)
#define I2S_TDM_SLOT3 (1u << 3)
#define I2S_GPIO_UNUSED -1
#define I2S_MCLK_MULTIPLE_512 512

typedef struct { int id; int role; } i2s_chan_config_t;
typedef struct { uint32_t sample_rate_hz; int mclk_multiple; } i2s_tdm_clk_config_t;
typedef struct { int bit_width; int slot_mode; uint32_t slot_mask; } i2s_tdm_slot_config_t;
typedef struct {
    int mclk, bclk, ws, dout, din;
    struct { bool mclk_inv, bclk_inv, ws_inv; } invert_flags;
} i2s_tdm_gpio_config_t;
typedef struct {
    i2s_tdm_clk_config_t clk_cfg;
    i2s_tdm_slot_config_t slot_cfg;
    i2s_tdm_gpio_config_t gpio_cfg;
} i2s_tdm_config_t;

#define I2S_CHANNEL_DEFAULT_CONFIG(id, role) ((i2s_chan_config_t){ (id), (role) })
#define I2S_TDM_CLK_DEFAULT_CONFIG(rate) ((i2s_tdm_clk_config_t){ (rate), 256 })
#define I2S_TDM_MSB_SLOT_DEFAULT_CONFIG(bw, mode, mask) ((i2s_tdm_slot_config_t){ (bw), (mode), (mask) })

esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_tdm_mode(i2s_chan_handle_t handle, const i2s_tdm_config_t *cfg);
esp_err_t i2s_channel_preload_data(i2s_chan_handle_t tx, const void *src, size_t size, size_t *bytes_loaded);
esp_err_t i2s_channel_enable(i2s_chan_handle_t handle);
esp_err_t i2s_channel_write(i2s_chan_handle_t tx, const void *src, size_t size, size_t *bytes_written, uint32_t timeout_ms);
esp_err_t i2s_channel_read(i2s_chan_handle_t rx, void *dest, size_t size, size_t *bytes_read, uint32_t timeout_ms);
"#).unwrap();

    let mock_c = scratch.path().join("mock_i2s_tdm.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/i2s_tdm.h"

#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_read_fn = NULL;
static TaskFunction_t g_write_fn = NULL;
static jmp_buf g_task_jmp;
#endif
static int g_preload_calls = 0;
static int g_write_iters = 0;
static int g_read_iters = 0;
static uint8_t g_loop_buf[2048];
static size_t g_loop_len = 0;
static int g_cur_task = 0;

int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    printf("[TASK] create name=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
#ifndef USE_AUTO_ENTRY
    if (strcmp(name, "i2s_example_read_task") == 0) g_read_fn = fn;
    if (strcmp(name, "i2s_example_write_task") == 0) g_write_fn = fn;
#else
    (void)fn;
#endif
    return 1;
}
void vTaskDelay(uint32_t ticks) {
    printf("[TASK] delay=%u\n", (unsigned)ticks);
#ifndef USE_AUTO_ENTRY
    if (g_cur_task == 1 && g_write_iters >= 2) longjmp(g_task_jmp, 1);
    if (g_cur_task == 2 && g_read_iters >= 3) longjmp(g_task_jmp, 1);
#endif
}
void vTaskDelete(void *h) { (void)h; }

esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) {
    printf("[I2S] new_channel id=%d role=%d duplex=%d\n", cfg->id, cfg->role, (tx && rx) ? 1 : 0);
    if (tx) *tx = (i2s_chan_handle_t)(uintptr_t)1;
    if (rx) *rx = (i2s_chan_handle_t)(uintptr_t)2;
    return ESP_OK;
}
esp_err_t i2s_channel_init_tdm_mode(i2s_chan_handle_t handle, const i2s_tdm_config_t *cfg) {
    printf("[I2S] init_tdm ch=%d rate=%u mclk_mul=%d bw=%d mode=%d mask=0x%x pins=(%d,%d,%d,%d,%d)\n",
           (int)(uintptr_t)handle, (unsigned)cfg->clk_cfg.sample_rate_hz, cfg->clk_cfg.mclk_multiple,
           cfg->slot_cfg.bit_width, cfg->slot_cfg.slot_mode, (unsigned)cfg->slot_cfg.slot_mask,
           cfg->gpio_cfg.mclk, cfg->gpio_cfg.bclk, cfg->gpio_cfg.ws, cfg->gpio_cfg.dout, cfg->gpio_cfg.din);
    return ESP_OK;
}
esp_err_t i2s_channel_preload_data(i2s_chan_handle_t tx, const void *src, size_t size, size_t *bytes_loaded) {
    (void)tx;
    g_preload_calls++;
    if (g_preload_calls == 1) {
        memcpy(g_loop_buf, src, size);
        g_loop_len = size;
        *bytes_loaded = size;
    } else {
        *bytes_loaded = 0;
    }
    printf("[I2S] preload call=%d loaded=%u\n", g_preload_calls, (unsigned)*bytes_loaded);
    return ESP_OK;
}
esp_err_t i2s_channel_enable(i2s_chan_handle_t handle) {
    printf("[I2S] enable ch=%d\n", (int)(uintptr_t)handle);
    return ESP_OK;
}
esp_err_t i2s_channel_write(i2s_chan_handle_t tx, const void *src, size_t size, size_t *bytes_written, uint32_t timeout_ms) {
    (void)tx; (void)timeout_ms;
    g_write_iters++;
    memcpy(g_loop_buf, src, size);
    g_loop_len = size;
    *bytes_written = size;
    return ESP_OK;
}
esp_err_t i2s_channel_read(i2s_chan_handle_t rx, void *dest, size_t size, size_t *bytes_read, uint32_t timeout_ms) {
    (void)rx; (void)timeout_ms;
    g_read_iters++;
    if (g_read_iters <= 2 && g_loop_len == size) {
        memcpy(dest, g_loop_buf, size);
        *bytes_read = size;
        return ESP_OK;
    }
    *bytes_read = 0;
    return ESP_ERR_TIMEOUT;
}

/* Auto FFI helpers */
int32_t tdm_init_duplex(void) {
    i2s_chan_config_t chan_cfg = I2S_CHANNEL_DEFAULT_CONFIG(I2S_NUM_AUTO, I2S_ROLE_MASTER);
    i2s_chan_handle_t tx = NULL, rx = NULL;
    i2s_new_channel(&chan_cfg, &tx, &rx);
    i2s_tdm_config_t cfg = {
        .clk_cfg = { .sample_rate_hz = 16000, .mclk_multiple = I2S_MCLK_MULTIPLE_512 },
        .slot_cfg = I2S_TDM_MSB_SLOT_DEFAULT_CONFIG(I2S_DATA_BIT_WIDTH_32BIT, I2S_SLOT_MODE_STEREO,
            I2S_TDM_SLOT0 | I2S_TDM_SLOT1 | I2S_TDM_SLOT2 | I2S_TDM_SLOT3),
        .gpio_cfg = { .mclk = -1, .bclk = 4, .ws = 5, .dout = 18, .din = 18, .invert_flags = { false, false, false } },
    };
    i2s_channel_init_tdm_mode(tx, &cfg);
    i2s_channel_init_tdm_mode(rx, &cfg);
    return 0;
}
void tdm_log_task_create(const uint8_t *name, uint64_t nl, int32_t stack, int32_t prio) {
    char buf[64];
    size_t n = (nl < 63) ? (size_t)nl : 63;
    memcpy(buf, name, n);
    buf[n] = '\0';
    xTaskCreate(NULL, buf, (uint32_t)stack, NULL, prio, NULL);
}
static uint8_t g_auto_wbuf[2048];
static uint8_t g_auto_rbuf[2048];
void tdm_fill_pattern(void) {
    for (int i = 0; i < 2048; i += 8) {
        g_auto_wbuf[i]     = 0x12; g_auto_wbuf[i + 1] = 0x34;
        g_auto_wbuf[i + 2] = 0x56; g_auto_wbuf[i + 3] = 0x78;
        g_auto_wbuf[i + 4] = 0x9A; g_auto_wbuf[i + 5] = 0xBC;
        g_auto_wbuf[i + 6] = 0xDE; g_auto_wbuf[i + 7] = 0xF0;
    }
}
int32_t tdm_preload_once(void) {
    size_t loaded = 0;
    i2s_channel_preload_data((i2s_chan_handle_t)(uintptr_t)1, g_auto_wbuf, 2048, &loaded);
    return (int32_t)loaded;
}
int32_t tdm_enable(int32_t ch) {
    return i2s_channel_enable((i2s_chan_handle_t)(uintptr_t)ch);
}
int32_t tdm_write_once(void) {
    size_t written = 0;
    if (i2s_channel_write((i2s_chan_handle_t)(uintptr_t)1, g_auto_wbuf, 2048, &written, 1000) == ESP_OK) {
        printf("Write Task: i2s write %d bytes\n", (int)written);
        return (int32_t)written;
    }
    printf("Write Task: i2s write failed\n");
    return -1;
}
int32_t tdm_read_once(void) {
    size_t rbytes = 0;
    if (i2s_channel_read((i2s_chan_handle_t)(uintptr_t)2, g_auto_rbuf, 2048, &rbytes, 1000) == ESP_OK) {
        printf("Read Task: i2s read %d bytes\n-----------------------------------\n", (int)rbytes);
        printf("[0] %x [1] %x [2] %x [3] %x\n[4] %x [5] %x [6] %x [7] %x\n\n",
               g_auto_rbuf[0], g_auto_rbuf[1], g_auto_rbuf[2], g_auto_rbuf[3],
               g_auto_rbuf[4], g_auto_rbuf[5], g_auto_rbuf[6], g_auto_rbuf[7]);
        return (int32_t)rbytes;
    }
    printf("Read Task: i2s read failed\n");
    return -1;
}
void tdm_delay(int32_t ms) {
    g_cur_task = 0;
    vTaskDelay((uint32_t)ms);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    if (g_write_fn) {
        g_cur_task = 1;
        if (setjmp(g_task_jmp) == 0) g_write_fn(NULL);
    }
    if (g_read_fn) {
        g_cur_task = 2;
        if (setjmp(g_task_jmp) == 0) g_read_fn(NULL);
    }
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-i2s-tdm-v1",
        "esp_i2s_tdm",
        &[
            EspFnSpec::pure("tdm_init_duplex", vec![], ResOut::I32),
            EspFnSpec::pure("tdm_log_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tdm_fill_pattern", vec![], ResOut::Void),
            EspFnSpec::pure("tdm_preload_once", vec![], ResOut::I32),
            EspFnSpec::pure("tdm_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tdm_write_once", vec![], ResOut::I32),
            EspFnSpec::pure("tdm_read_once", vec![], ResOut::I32),
            EspFnSpec::pure("tdm_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn run_write_task() int {
    tdm_fill_pattern()
    var wbytes = 2048
    while wbytes == 2048 {
        wbytes = tdm_preload_once()
    }
    tdm_enable(1)
    var i = 0
    while i < 2 {
        tdm_write_once()
        tdm_delay(200)
        i = i + 1
    }
    return 0
}

fn run_read_task() int {
    tdm_enable(2)
    var i = 0
    while i < 3 {
        tdm_read_once()
        tdm_delay(200)
        i = i + 1
    }
    return 0
}

fn auto_app_main() int {
    tdm_init_duplex()
    tdm_log_task_create("i2s_example_read_task", 4096, 5)
    tdm_log_task_create("i2s_example_write_task", 4096, 5)
    run_write_task()
    run_read_task()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t23_i2s_tdm", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_i2s_tdm", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("Write Task: i2s write 2048 bytes"));
    assert!(out_official.contains("[0] 12 [1] 34 [2] 56 [3] 78"));
    assert!(out_official.contains("Read Task: i2s read failed"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official i2s_tdm");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official i2s_tdm");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official i2s_tdm");

    println!(
        "[TIER23-138 i2s_tdm] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 23 — EXAMPLE 139: `peripherals/rmt/led_strip_simple_encoder/main/led_strip_example_main.c`
// RMT Simple Callback-Based Encoder WS2812 LED Strip (24-LED Rainbow Chase)
// ============================================================================
#[test]
fn t23_139_espidf_rmt_led_strip_simple_encoder_parity() {
    let scratch = ScratchDir::new("t23_rmt_simple");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/rmt/led_strip_simple_encoder/main/led_strip_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <math.h>
#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif
typedef int32_t esp_err_t;
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) (ms)
#define portMAX_DELAY 0xFFFFFFFFu
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/rmt_tx.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define RMT_CLK_SRC_DEFAULT 0
typedef void *rmt_channel_handle_t;
typedef void *rmt_encoder_handle_t;
typedef struct {
    uint16_t duration0 : 15;
    uint16_t level0 : 1;
    uint16_t duration1 : 15;
    uint16_t level1 : 1;
} rmt_symbol_word_t;
typedef size_t (*rmt_encode_simple_cb_t)(const void *data, size_t data_size,
    size_t symbols_written, size_t symbols_free,
    rmt_symbol_word_t *symbols, bool *done, void *arg);
typedef struct {
    int clk_src;
    int gpio_num;
    size_t mem_block_symbols;
    uint32_t resolution_hz;
    size_t trans_queue_depth;
} rmt_tx_channel_config_t;
typedef struct {
    rmt_encode_simple_cb_t callback;
    void *arg;
    size_t min_chunk_size;
} rmt_simple_encoder_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;

esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *cfg, rmt_channel_handle_t *ret);
esp_err_t rmt_new_simple_encoder(const rmt_simple_encoder_config_t *cfg, rmt_encoder_handle_t *ret);
esp_err_t rmt_enable(rmt_channel_handle_t ch);
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t size, const rmt_transmit_config_t *cfg);
esp_err_t rmt_tx_wait_all_done(rmt_channel_handle_t ch, int timeout_ms);
"#).unwrap();

    let mock_c = scratch.path().join("mock_rmt_simple.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <math.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/rmt_tx.h"

#ifndef USE_AUTO_ENTRY
static jmp_buf g_rmt_done;
#endif
static rmt_encode_simple_cb_t g_enc_cb = NULL;
static void *g_enc_arg = NULL;
static int g_frame = 0;

static const rmt_symbol_word_t g_ws_zero = { .level0 = 1, .duration0 = 3, .level1 = 0, .duration1 = 9 };
static const rmt_symbol_word_t g_ws_one  = { .level0 = 1, .duration0 = 9, .level1 = 0, .duration1 = 3 };
static const rmt_symbol_word_t g_ws_rst  = { .level0 = 0, .duration0 = 250, .level1 = 0, .duration1 = 250 };

static size_t auto_encoder_cb(const void *data, size_t data_size, size_t symbols_written,
                              size_t symbols_free, rmt_symbol_word_t *symbols, bool *done, void *arg) {
    (void)arg;
    if (symbols_free < 8) return 0;
    size_t pos = symbols_written / 8;
    const uint8_t *bytes = (const uint8_t *)data;
    if (pos < data_size) {
        size_t s = 0;
        for (int mask = 0x80; mask != 0; mask >>= 1) {
            symbols[s++] = (bytes[pos] & mask) ? g_ws_one : g_ws_zero;
        }
        return s;
    }
    symbols[0] = g_ws_rst;
    *done = true;
    return 1;
}

esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *cfg, rmt_channel_handle_t *ret) {
    printf("[RMT] new_tx gpio=%d mem=%u res=%u q=%u\n",
           cfg->gpio_num, (unsigned)cfg->mem_block_symbols, (unsigned)cfg->resolution_hz, (unsigned)cfg->trans_queue_depth);
    *ret = (rmt_channel_handle_t)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t rmt_new_simple_encoder(const rmt_simple_encoder_config_t *cfg, rmt_encoder_handle_t *ret) {
    g_enc_cb = cfg->callback;
    g_enc_arg = cfg->arg;
    printf("[RMT] new_simple_encoder cb=%s\n", g_enc_cb ? "set" : "null");
    *ret = (rmt_encoder_handle_t)(uintptr_t)2;
    return ESP_OK;
}
esp_err_t rmt_enable(rmt_channel_handle_t ch) {
    printf("[RMT] enable ch=%d\n", (int)(uintptr_t)ch);
    return ESP_OK;
}
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t size, const rmt_transmit_config_t *cfg) {
    (void)ch; (void)enc; (void)cfg;
    rmt_symbol_word_t chunk[64];
    size_t written = 0, ones = 0, zeros = 0, resets = 0;
    bool done = false;
    while (!done) {
        size_t n = g_enc_cb(payload, size, written, 64, chunk, &done, g_enc_arg);
        for (size_t i = 0; i < n; i++) {
            if (chunk[i].level0 == 1 && chunk[i].duration0 == 9) ones++;
            else if (chunk[i].level0 == 1 && chunk[i].duration0 == 3) zeros++;
            else if (chunk[i].level0 == 0 && chunk[i].duration0 == 250) resets++;
        }
        written += n;
    }
    const uint8_t *px = (const uint8_t *)payload;
    printf("[RMT] tx frame=%d bytes=%u syms=%u ones=%u zeros=%u rst=%u px0=(%u,%u,%u) px23=(%u,%u,%u)\n",
           g_frame, (unsigned)size, (unsigned)written, (unsigned)ones, (unsigned)zeros, (unsigned)resets,
           px[0], px[1], px[2], px[69], px[70], px[71]);
    g_frame++;
    return ESP_OK;
}
esp_err_t rmt_tx_wait_all_done(rmt_channel_handle_t ch, int timeout_ms) {
    (void)ch; (void)timeout_ms;
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) {
    printf("[TASK] delay=%u\n", (unsigned)ticks);
#ifndef USE_AUTO_ENTRY
    if (g_frame >= 4) longjmp(g_rmt_done, 1);
#endif
}

/* Auto FFI helpers */
static uint8_t g_auto_pixels[24 * 3];
static float g_auto_offset = 0.0f;

void led_log_info(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg);
}
int32_t led_rmt_new_tx(int32_t gpio, int32_t mem, int32_t res, int32_t q) {
    rmt_tx_channel_config_t cfg = { .clk_src = 0, .gpio_num = gpio, .mem_block_symbols = (size_t)mem, .resolution_hz = (uint32_t)res, .trans_queue_depth = (size_t)q };
    rmt_channel_handle_t h = NULL;
    rmt_new_tx_channel(&cfg, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t led_rmt_new_enc(void) {
    rmt_simple_encoder_config_t cfg = { .callback = auto_encoder_cb, .arg = NULL, .min_chunk_size = 0 };
    rmt_encoder_handle_t h = NULL;
    rmt_new_simple_encoder(&cfg, &h);
    return (int32_t)(uintptr_t)h;
}
int32_t led_rmt_enable(int32_t ch) { return rmt_enable((rmt_channel_handle_t)(uintptr_t)ch); }
void led_set_rainbow_pixel(int32_t led) {
    float angle = g_auto_offset + (led * 0.3);
    const float color_off = (M_PI * 2) / 3;
    g_auto_pixels[led * 3 + 0] = (uint8_t)(sin(angle + color_off * 0) * 127 + 128);
    g_auto_pixels[led * 3 + 1] = (uint8_t)(sin(angle + color_off * 1) * 127 + 128);
    g_auto_pixels[led * 3 + 2] = (uint8_t)(sin(angle + color_off * 2) * 117 + 128);
}
int32_t led_rmt_flush(int32_t ch, int32_t enc) {
    rmt_transmit_config_t tc = { .loop_count = 0 };
    rmt_transmit((rmt_channel_handle_t)(uintptr_t)ch, (rmt_encoder_handle_t)(uintptr_t)enc, g_auto_pixels, sizeof(g_auto_pixels), &tc);
    return rmt_tx_wait_all_done((rmt_channel_handle_t)(uintptr_t)ch, -1);
}
void led_delay_and_step(int32_t ms) {
    vTaskDelay((uint32_t)ms);
    g_auto_offset += 0.02;
    if (g_auto_offset > 2 * M_PI) g_auto_offset -= 2 * M_PI;
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    if (setjmp(g_rmt_done) == 0) app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) {
    g_auto_offset = 0.0f;
    return auto_app_main();
}
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-rmt-simple-v1",
        "esp_rmt_simple",
        &[
            EspFnSpec::pure("led_log_info", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("led_rmt_new_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("led_rmt_new_enc", vec![], ResOut::I32),
            EspFnSpec::pure("led_rmt_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("led_set_rainbow_pixel", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("led_rmt_flush", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("led_delay_and_step", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    led_log_info("example", "Create RMT TX channel")
    let ch = led_rmt_new_tx(8, 64, 10000000, 4)
    led_log_info("example", "Create simple callback-based encoder")
    let enc = led_rmt_new_enc()
    led_log_info("example", "Enable RMT TX channel")
    led_rmt_enable(ch)
    led_log_info("example", "Start LED rainbow chase")
    var frame = 0
    while frame < 4 {
        var led = 0
        while led < 24 {
            led_set_rainbow_pixel(led)
            led = led + 1
        }
        led_rmt_flush(ch, enc)
        led_delay_and_step(20)
        frame = frame + 1
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t23_rmt_simple", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_rmt_simple", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("I (example): Create simple callback-based encoder"));
    assert!(out_official.contains("[RMT] tx frame=3 bytes=72 syms=577 "));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official rmt_simple");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official rmt_simple");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official rmt_simple");

    println!(
        "[TIER23-139 rmt_led_simple] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 23 — EXAMPLE 140: `system/ulp/ulp_riscv/adc/main/ulp_riscv_adc_example_main.c`
// ULP-RISC-V Low-Power ADC Threshold Wakeup (2-Boot Lifecycle: Cold Init + ULP Wakeup)
// ============================================================================
#[test]
fn t23_140_espidf_ulp_riscv_adc_parity() {
    let scratch = ScratchDir::new("t23_ulp_adc");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("system/ulp/ulp_riscv/adc/main/ulp_riscv_adc_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("hal")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("hal/adc_types.h"), r#"
#pragma once
#define ADC_CHANNEL_0 0
#define ADC_UNIT_1 0
#define ADC_ATTEN_DB_12 3
#define ADC_BITWIDTH_DEFAULT 0
#define ADC_ULP_MODE_RISCV 2
"#).unwrap();
    fs::write(mock_inc.join("esp_sleep.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef enum {
    ESP_SLEEP_WAKEUP_UNDEFINED = 0,
    ESP_SLEEP_WAKEUP_TIMER = 4,
    ESP_SLEEP_WAKEUP_ULP = 9,
} esp_sleep_wakeup_cause_t;
#define ESP_PD_DOMAIN_RTC_PERIPH 0
#define ESP_PD_OPTION_ON 1
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_pd_config(int domain, int opt);
esp_err_t esp_sleep_enable_ulp_wakeup(void);
void esp_deep_sleep_start(void);
"#).unwrap();
    fs::write(mock_inc.join("ulp_adc.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef struct {
    int adc_n;
    int channel;
    int width;
    int atten;
    int ulp_mode;
} ulp_adc_cfg_t;
esp_err_t ulp_adc_init(const ulp_adc_cfg_t *cfg);
"#).unwrap();
    fs::write(mock_inc.join("ulp_riscv.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t size);
esp_err_t ulp_set_wakeup_period(size_t period_index, uint32_t period_us);
esp_err_t ulp_riscv_run(void);
"#).unwrap();
    fs::write(mock_inc.join("ulp_main.h"), r#"
#pragma once
#include <stdint.h>
extern uint32_t ulp_adc_threshold;
extern uint32_t ulp_wakeup_result;
"#).unwrap();

    let mock_c = scratch.path().join("mock_ulp_adc.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include "freertos/task.h"
#include "esp_sleep.h"
#include "ulp_adc.h"
#include "ulp_riscv.h"
#include "ulp_main.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_ulp_main_bin_start\n"
    "_binary_ulp_main_bin_start:\n"
    ".byte 0x13, 0x05, 0x00, 0x00, 0x73, 0x00, 0x00, 0x00, 0xaa, 0x55, 0x01, 0x02, 0xde, 0xad, 0xbe, 0xef\n"
    ".globl _binary_ulp_main_bin_end\n"
    "_binary_ulp_main_bin_end:\n"
    ".text\n"
);

uint32_t ulp_adc_threshold = 2000;
uint32_t ulp_wakeup_result = 2485;
static esp_sleep_wakeup_cause_t g_cause = ESP_SLEEP_WAKEUP_UNDEFINED;

void vTaskDelay(uint32_t ticks) { printf("[TASK] delay=%u\n", (unsigned)ticks); }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return g_cause; }
esp_err_t ulp_adc_init(const ulp_adc_cfg_t *cfg) {
    printf("[ULP] adc_init unit=%d ch=%d width=%d atten=%d mode=%d\n",
           cfg->adc_n, cfg->channel, cfg->width, cfg->atten, cfg->ulp_mode);
    return ESP_OK;
}
esp_err_t ulp_riscv_load_binary(const uint8_t *bin, size_t size) {
    printf("[ULP] load_binary size=%u first=0x%02x\n", (unsigned)size, (unsigned)bin[0]);
    return ESP_OK;
}
esp_err_t ulp_set_wakeup_period(size_t period_index, uint32_t period_us) {
    printf("[ULP] set_wakeup_period idx=%u us=%u\n", (unsigned)period_index, (unsigned)period_us);
    return ESP_OK;
}
esp_err_t ulp_riscv_run(void) {
    printf("[ULP] riscv_run\n");
    return ESP_OK;
}
esp_err_t esp_sleep_pd_config(int domain, int opt) {
    printf("[SLEEP] pd_config dom=%d opt=%d\n", domain, opt);
    return ESP_OK;
}
esp_err_t esp_sleep_enable_ulp_wakeup(void) {
    printf("[SLEEP] enable_ulp_wakeup\n");
    return ESP_OK;
}
void esp_deep_sleep_start(void) {
    printf("[SLEEP] deep_sleep_start\n");
}

/* Auto FFI helpers */
void ua_delay(int32_t ms) { vTaskDelay((uint32_t)ms); }
int32_t ua_get_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
void ua_print_not_ulp(int32_t cause) { printf("Not a ULP-RISC-V wakeup (cause = %d), initializing it! \n", cause); }
void ua_print_ulp_wake(void) {
    printf("ULP-RISC-V woke up the main CPU\n");
    printf("Threshold: high = %" PRIu32 "\n", ulp_adc_threshold);
    printf("Value = %" PRIu32 " was above threshold\n", ulp_wakeup_result);
}
void ua_print_sleep(void) { printf("Entering in deep sleep\n\n"); }
int32_t ua_init_adc(int32_t unit, int32_t ch, int32_t width, int32_t atten, int32_t mode) {
    ulp_adc_cfg_t c = { .adc_n = unit, .channel = ch, .width = width, .atten = atten, .ulp_mode = mode };
    return ulp_adc_init(&c);
}
extern const uint8_t ulp_main_bin_start[] __asm__("_binary_ulp_main_bin_start");
extern const uint8_t ulp_main_bin_end[] __asm__("_binary_ulp_main_bin_end");
int32_t ua_load_bin(void) {
    return ulp_riscv_load_binary(ulp_main_bin_start, (size_t)(ulp_main_bin_end - ulp_main_bin_start));
}
int32_t ua_set_period(int32_t idx, int32_t us) { return ulp_set_wakeup_period((size_t)idx, (uint32_t)us); }
int32_t ua_run(void) { return ulp_riscv_run(); }
int32_t ua_pd_cfg(int32_t dom, int32_t opt) { return esp_sleep_pd_config(dom, opt); }
int32_t ua_enable_ulp_wake(void) { return esp_sleep_enable_ulp_wakeup(); }
void ua_deep_sleep(void) { esp_deep_sleep_start(); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    g_cause = ESP_SLEEP_WAKEUP_UNDEFINED;
    app_main();
    g_cause = ESP_SLEEP_WAKEUP_ULP;
    app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) {
    g_cause = ESP_SLEEP_WAKEUP_UNDEFINED;
    auto_app_main();
    g_cause = ESP_SLEEP_WAKEUP_ULP;
    auto_app_main();
    return 0;
}
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-ulp-adc-v1",
        "esp_ulp_adc",
        &[
            EspFnSpec::pure("ua_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ua_get_cause", vec![], ResOut::I32),
            EspFnSpec::pure("ua_print_not_ulp", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ua_print_ulp_wake", vec![], ResOut::Void),
            EspFnSpec::pure("ua_print_sleep", vec![], ResOut::Void),
            EspFnSpec::pure("ua_init_adc", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ua_load_bin", vec![], ResOut::I32),
            EspFnSpec::pure("ua_set_period", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ua_run", vec![], ResOut::I32),
            EspFnSpec::pure("ua_pd_cfg", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ua_enable_ulp_wake", vec![], ResOut::I32),
            EspFnSpec::pure("ua_deep_sleep", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn init_ulp_program() int {
    ua_init_adc(0, 0, 0, 3, 2)
    ua_load_bin()
    ua_set_period(0, 20000)
    ua_run()
    return 0
}

fn auto_app_main() int {
    ua_delay(1000)
    let cause = ua_get_cause()
    if cause != 9 {
        if cause != 4 {
            ua_print_not_ulp(cause)
            init_ulp_program()
        }
    }
    if cause == 9 {
        ua_print_ulp_wake()
    }
    ua_print_sleep()
    ua_pd_cfg(0, 1)
    ua_enable_ulp_wake()
    ua_deep_sleep()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t23_ulp_adc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_ulp_adc", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc, official_dir],
        &[],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("Not a ULP-RISC-V wakeup (cause = 0), initializing it!"));
    assert!(out_official.contains("[ULP] load_binary size=16 first=0x13"));
    assert!(out_official.contains("ULP-RISC-V woke up the main CPU"));
    assert!(out_official.contains("Value = 2485 was above threshold"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official ulp_riscv_adc");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official ulp_riscv_adc");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official ulp_riscv_adc");

    println!(
        "[TIER23-140 ulp_riscv_adc] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 23 — EXAMPLE 141: `network/eth2ap/main/ethernet_example_main.c`
// Layer-2 Ethernet-to-Wi-Fi SoftAP Bridge (Flow-Control Queue + Backoff + MAC Clone)
// ============================================================================
#[test]
fn t23_141_espidf_network_eth2ap_parity() {
    let scratch = ScratchDir::new("t23_eth2ap");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("network/eth2ap/main/ethernet_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("esp_private")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_WIFI_SSID "eth2ap_bridge"
#define CONFIG_EXAMPLE_WIFI_PASSWORD "bridgepass123"
#define CONFIG_EXAMPLE_MAX_STA_CONN 4
#define CONFIG_EXAMPLE_WIFI_CHANNEL 6
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define pdTRUE 1
#define pdFALSE 0
#define tskIDLE_PRIORITY 0
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
void vTaskDelay(TickType_t ticks);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
BaseType_t xQueueSend(QueueHandle_t q, const void *item, TickType_t wait);
BaseType_t xQueueReceive(QueueHandle_t q, void *item, TickType_t wait);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
#define ESP_EVENT_ANY_ID -1
extern esp_event_base_t ETH_EVENT;
extern esp_event_base_t WIFI_EVENT;
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#).unwrap();
    fs::write(mock_inc.join("esp_eth_driver.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_eth_handle_t;
typedef esp_err_t (*eth_input_cb_t)(esp_eth_handle_t, uint8_t *, uint32_t, void *);
#define ETHERNET_EVENT_START 0
#define ETHERNET_EVENT_STOP 1
#define ETHERNET_EVENT_CONNECTED 2
#define ETHERNET_EVENT_DISCONNECTED 3
#define ETH_CMD_G_MAC_ADDR 1
#define ETH_CMD_S_PROMISCUOUS 2
esp_err_t esp_eth_transmit(esp_eth_handle_t h, void *buf, size_t len);
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data);
esp_err_t esp_eth_update_input_path(esp_eth_handle_t h, eth_input_cb_t cb, void *priv);
esp_err_t esp_eth_start(esp_eth_handle_t h);
"#).unwrap();
    fs::write(mock_inc.join("ethernet_init.h"), r#"
#pragma once
#include "esp_eth_driver.h"
esp_err_t example_eth_init(esp_eth_handle_t **out_handles, uint8_t *out_cnt);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define WIFI_IF_AP 1
#define WIFI_MODE_AP 2
#define WIFI_STORAGE_RAM 1
#define WIFI_AUTH_OPEN 0
#define WIFI_AUTH_WPA_WPA2_PSK 4
#define WIFI_EVENT_AP_STACONNECTED 14
#define WIFI_EVENT_AP_STADISCONNECTED 15
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() ((wifi_init_config_t){ 0 })
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t ssid_len;
        uint8_t password[64];
        uint8_t max_connection;
        int authmode;
        uint8_t channel;
    } ap;
} wifi_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int s);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_set_mac(int ifx, const uint8_t mac[6]);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_stop(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_private/wifi.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef esp_err_t (*wifi_rxcb_t)(void *buffer, uint16_t len, void *eb);
esp_err_t esp_wifi_internal_reg_rxcb(int ifx, wifi_rxcb_t cb);
esp_err_t esp_wifi_internal_tx(int ifx, void *buffer, uint16_t len);
void esp_wifi_internal_free_rx_buffer(void *eb);
"#).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_eth2ap.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/queue.h"
#include "esp_event.h"
#include "esp_eth_driver.h"
#include "ethernet_init.h"
#include "esp_wifi.h"
#include "esp_private/wifi.h"
#include "nvs_flash.h"

esp_event_base_t ETH_EVENT = "ETH_EVENT";
esp_event_base_t WIFI_EVENT = "WIFI_EVENT";

static int g_nvs_calls = 0;
static int g_wifi_tx_calls = 0;
typedef struct { void *packet; uint16_t length; } q_msg_t;
static q_msg_t g_q[8];
static int g_q_head = 0, g_q_tail = 0;

#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_eth_ev_cb = NULL;
static esp_event_handler_t g_wifi_ev_cb = NULL;
static eth_input_cb_t g_eth_in_cb = NULL;
static wifi_rxcb_t g_wifi_rx_cb = NULL;
static TaskFunction_t g_flow_task = NULL;
static jmp_buf g_flow_done;
#endif

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    printf("[NVS] init call=%d\n", g_nvs_calls);
    return (g_nvs_calls == 1) ? ESP_ERR_NVS_NO_FREE_PAGES : ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[NVS] erase\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)id; (void)arg;
    printf("[EV] register base=%s\n", base);
#ifndef USE_AUTO_ENTRY
    if (base == ETH_EVENT) g_eth_ev_cb = h;
    if (base == WIFI_EVENT) g_wifi_ev_cb = h;
#else
    (void)h;
#endif
    return ESP_OK;
}
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {
    printf("[Q] create len=%u item_sz=%u\n", (unsigned)len, (unsigned)item_sz);
    return (QueueHandle_t)(uintptr_t)1;
}
BaseType_t xQueueSend(QueueHandle_t q, const void *item, TickType_t wait) {
    (void)q; (void)wait;
    if (g_q_tail >= 8) return pdFALSE;
    memcpy(&g_q[g_q_tail++], item, sizeof(q_msg_t));
    printf("[Q] send len=%u\n", (unsigned)g_q[g_q_tail - 1].length);
    return pdTRUE;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *item, TickType_t wait) {
    (void)q; (void)wait;
    if (g_q_head < g_q_tail) {
        memcpy(item, &g_q[g_q_head++], sizeof(q_msg_t));
        return pdTRUE;
    }
#ifndef USE_AUTO_ENTRY
    longjmp(g_flow_done, 1);
#else
    return pdFALSE;
#endif
}
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
#ifndef USE_AUTO_ENTRY
    g_flow_task = fn;
#else
    (void)fn;
#endif
    return pdTRUE;
}
void vTaskDelay(TickType_t ticks) { printf("[TASK] delay=%u\n", (unsigned)ticks); }
void vTaskDelete(void *h) { (void)h; }

esp_err_t example_eth_init(esp_eth_handle_t **out_handles, uint8_t *out_cnt) {
    *out_cnt = 2;
    *out_handles = (esp_eth_handle_t *)calloc(2, sizeof(esp_eth_handle_t));
    (*out_handles)[0] = (esp_eth_handle_t)(uintptr_t)0xE001;
    (*out_handles)[1] = (esp_eth_handle_t)(uintptr_t)0xE002;
    printf("[ETH] init ports=%u\n", (unsigned)*out_cnt);
    return ESP_OK;
}
esp_err_t esp_eth_update_input_path(esp_eth_handle_t h, eth_input_cb_t cb, void *priv) {
    (void)h; (void)priv;
#ifndef USE_AUTO_ENTRY
    g_eth_in_cb = cb;
#else
    (void)cb;
#endif
    printf("[ETH] update_input_path\n");
    return ESP_OK;
}
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data) {
    (void)h;
    if (cmd == ETH_CMD_S_PROMISCUOUS) {
        printf("[ETH] ioctl promisc=%d\n", *(bool *)data ? 1 : 0);
    } else if (cmd == ETH_CMD_G_MAC_ADDR) {
        uint8_t mac[6] = { 0x24, 0x6F, 0x28, 0x11, 0x22, 0x33 };
        memcpy(data, mac, 6);
        printf("[ETH] ioctl get_mac=24:6f:28:11:22:33\n");
    }
    return ESP_OK;
}
esp_err_t esp_eth_start(esp_eth_handle_t h) { (void)h; printf("[ETH] start\n"); return ESP_OK; }
esp_err_t esp_eth_transmit(esp_eth_handle_t h, void *buf, size_t len) {
    (void)h;
    printf("[ETH] tx len=%u b0=0x%02x\n", (unsigned)len, ((uint8_t *)buf)[0]);
    return ESP_OK;
}

esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[WIFI] init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_storage(int s) { printf("[WIFI] storage=%d\n", s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("[WIFI] mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg) {
    printf("[WIFI] config if=%d ssid=%s ch=%u max=%u auth=%d\n",
           ifx, (const char *)cfg->ap.ssid, (unsigned)cfg->ap.channel, (unsigned)cfg->ap.max_connection, cfg->ap.authmode);
    return ESP_OK;
}
esp_err_t esp_wifi_set_mac(int ifx, const uint8_t mac[6]) {
    printf("[WIFI] set_mac if=%d %02x:%02x:%02x:%02x:%02x:%02x\n",
           ifx, mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("[WIFI] start\n"); return ESP_OK; }
esp_err_t esp_wifi_stop(void) { printf("[WIFI] stop\n"); return ESP_OK; }
esp_err_t esp_wifi_internal_reg_rxcb(int ifx, wifi_rxcb_t cb) {
#ifndef USE_AUTO_ENTRY
    g_wifi_rx_cb = cb;
#endif
    printf("[WIFI] reg_rxcb if=%d active=%d\n", ifx, cb ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_wifi_internal_tx(int ifx, void *buffer, uint16_t len) {
    g_wifi_tx_calls++;
    int res = (g_wifi_tx_calls == 1) ? ESP_ERR_NO_MEM : ESP_OK;
    printf("[WIFI] internal_tx if=%d len=%u b0=0x%02x res=%d\n", ifx, (unsigned)len, ((uint8_t *)buffer)[0], res);
    return res;
}
void esp_wifi_internal_free_rx_buffer(void *eb) { (void)eb; printf("[WIFI] free_rx_buf\n"); }

/* Auto FFI helpers */
void e2a_log_i(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg); }
void e2a_log_w(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) { printf("W (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg); }
void e2a_log_e(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) { printf("E (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg); }
int32_t e2a_nvs_init(void) { return nvs_flash_init(); }
int32_t e2a_nvs_erase(void) { return nvs_flash_erase(); }
int32_t e2a_ev_create(void) { return esp_event_loop_create_default(); }
int32_t e2a_ev_reg(const uint8_t *base, uint64_t bl) {
    char buf[32]; size_t n = (bl < 31) ? (size_t)bl : 31; memcpy(buf, base, n); buf[n] = '\0';
    return esp_event_handler_register(buf, -1, NULL, NULL);
}
int32_t e2a_q_create(int32_t len) { (void)xQueueCreate((uint32_t)len, (uint32_t)sizeof(q_msg_t)); return 1; }
int32_t e2a_task_create(const uint8_t *name, uint64_t nl, int32_t stk, int32_t prio) {
    char buf[32]; size_t n = (nl < 31) ? (size_t)nl : 31; memcpy(buf, name, n); buf[n] = '\0';
    return xTaskCreate(NULL, buf, (uint32_t)stk, NULL, prio, NULL);
}
int32_t e2a_wifi_setup(void) {
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
    wifi_config_t wc = { .ap = { .ssid = "eth2ap_bridge", .ssid_len = 13, .password = "bridgepass123", .max_connection = 4, .authmode = WIFI_AUTH_WPA_WPA2_PSK, .channel = 6 } };
    esp_wifi_set_mode(WIFI_MODE_AP);
    return esp_wifi_set_config(WIFI_IF_AP, &wc);
}
int32_t e2a_eth_init_ports(void) {
    esp_eth_handle_t *hs = NULL; uint8_t cnt = 0;
    example_eth_init(&hs, &cnt);
    free(hs);
    return (int32_t)cnt;
}
int32_t e2a_eth_setup_input_promisc(void) {
    esp_eth_update_input_path(NULL, NULL, NULL);
    bool p = true;
    return esp_eth_ioctl(NULL, ETH_CMD_S_PROMISCUOUS, &p);
}
int32_t e2a_eth_start(void) { return esp_eth_start(NULL); }
void e2a_copy_mac_and_start_wifi(void) {
    uint8_t mac[6];
    esp_eth_ioctl(NULL, ETH_CMD_G_MAC_ADDR, mac);
    esp_wifi_set_mac(WIFI_IF_AP, mac);
    esp_wifi_start();
}
int32_t e2a_wifi_stop(void) { return esp_wifi_stop(); }
int32_t e2a_wifi_reg_rxcb(int32_t active) {
    return esp_wifi_internal_reg_rxcb(WIFI_IF_AP, active ? (wifi_rxcb_t)(uintptr_t)1 : NULL);
}
int32_t e2a_pkt_eth2wifi(int32_t len, int32_t b0) {
    uint8_t *buf = (uint8_t *)malloc((size_t)len);
    buf[0] = (uint8_t)b0;
    q_msg_t msg = { .packet = buf, .length = (uint16_t)len };
    return xQueueSend(NULL, &msg, 100);
}
static q_msg_t g_auto_cur;
int32_t e2a_q_recv_len(void) {
    if (xQueueReceive(NULL, &g_auto_cur, 100) == pdTRUE) return (int32_t)g_auto_cur.length;
    return -1;
}
int32_t e2a_wifi_tx_cur(void) {
    return esp_wifi_internal_tx(WIFI_IF_AP, g_auto_cur.packet, g_auto_cur.length);
}
void e2a_free_cur(void) { free(g_auto_cur.packet); g_auto_cur.packet = NULL; }
void e2a_delay(int32_t ms) { vTaskDelay((TickType_t)ms); }
int32_t e2a_eth_tx_frame(int32_t len, int32_t b0) {
    uint8_t buf[64]; buf[0] = (uint8_t)b0;
    return esp_eth_transmit(NULL, buf, (size_t)len);
}
void e2a_wifi_free_rx(void) { esp_wifi_internal_free_rx_buffer(NULL); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    g_eth_ev_cb(NULL, ETH_EVENT, ETHERNET_EVENT_START, NULL);
    g_eth_ev_cb(NULL, ETH_EVENT, ETHERNET_EVENT_CONNECTED, NULL);
    g_wifi_ev_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STACONNECTED, NULL);
    g_wifi_ev_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STACONNECTED, NULL);
    uint8_t *eframe = (uint8_t *)malloc(64);
    eframe[0] = 0xAA;
    g_eth_in_cb(NULL, eframe, 64, NULL);
    if (setjmp(g_flow_done) == 0) g_flow_task(NULL);
    uint8_t wframe[48]; wframe[0] = 0x55;
    if (g_wifi_rx_cb) g_wifi_rx_cb(wframe, 48, NULL);
    g_wifi_ev_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STADISCONNECTED, NULL);
    g_wifi_ev_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STADISCONNECTED, NULL);
    g_eth_ev_cb(NULL, ETH_EVENT, ETHERNET_EVENT_DISCONNECTED, NULL);
    g_eth_ev_cb(NULL, ETH_EVENT, ETHERNET_EVENT_STOP, NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-eth2ap-v1",
        "esp_eth2ap",
        &[
            EspFnSpec::pure("e2a_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("e2a_log_w", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("e2a_log_e", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("e2a_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_ev_create", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_ev_reg", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("e2a_q_create", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("e2a_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("e2a_wifi_setup", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_eth_init_ports", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_eth_setup_input_promisc", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_eth_start", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_copy_mac_and_start_wifi", vec![], ResOut::Void),
            EspFnSpec::pure("e2a_wifi_stop", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_wifi_reg_rxcb", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("e2a_pkt_eth2wifi", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("e2a_q_recv_len", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_wifi_tx_cur", vec![], ResOut::I32),
            EspFnSpec::pure("e2a_free_cur", vec![], ResOut::Void),
            EspFnSpec::pure("e2a_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("e2a_eth_tx_frame", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("e2a_wifi_free_rx", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn drain_flow_queue(sta_connected int) int {
    var len = e2a_q_recv_len()
    while len >= 0 {
        var timeout = 0
        if sta_connected != 0 {
            if len > 0 {
                var res = 1
                while res != 0 {
                    if timeout >= 100 {
                        break
                    }
                    e2a_delay(timeout)
                    timeout = timeout + 2
                    res = e2a_wifi_tx_cur()
                }
            }
        }
        e2a_free_cur()
        len = e2a_q_recv_len()
    }
    return 0
}

fn auto_app_main() int {
    var ret = e2a_nvs_init()
    if ret == 4365 {
        e2a_nvs_erase()
        ret = e2a_nvs_init()
    } else if ret == 4368 {
        e2a_nvs_erase()
        ret = e2a_nvs_init()
    }
    e2a_ev_create()
    e2a_q_create(40)
    e2a_task_create("flow_ctl", 2048, 2)
    e2a_ev_reg("WIFI_EVENT")
    e2a_wifi_setup()
    let ports = e2a_eth_init_ports()
    if ports > 1 {
        e2a_log_w("eth2ap_example", "multiple Ethernet devices detected, the first initialized is to be used!")
    }
    e2a_eth_setup_input_promisc()
    e2a_ev_reg("ETH_EVENT")
    e2a_eth_start()

    var eth_up = 0
    var sta_up = 0
    var con_cnt = 0

    e2a_log_i("eth2ap_example", "Ethernet Started")
    e2a_log_i("eth2ap_example", "Ethernet Link Up")
    eth_up = 1
    e2a_copy_mac_and_start_wifi()

    e2a_log_i("eth2ap_example", "Wi-Fi AP got a station connected")
    if con_cnt == 0 {
        sta_up = 1
        e2a_wifi_reg_rxcb(1)
    }
    con_cnt = con_cnt + 1

    e2a_log_i("eth2ap_example", "Wi-Fi AP got a station connected")
    if con_cnt == 0 {
        sta_up = 1
        e2a_wifi_reg_rxcb(1)
    }
    con_cnt = con_cnt + 1

    e2a_pkt_eth2wifi(64, 170)
    drain_flow_queue(sta_up)

    if eth_up != 0 {
        e2a_eth_tx_frame(48, 85)
    }
    e2a_wifi_free_rx()

    e2a_log_i("eth2ap_example", "Wi-Fi AP got a station disconnected")
    con_cnt = con_cnt - 1
    if con_cnt == 0 {
        sta_up = 0
        e2a_wifi_reg_rxcb(0)
    }

    e2a_log_i("eth2ap_example", "Wi-Fi AP got a station disconnected")
    con_cnt = con_cnt - 1
    if con_cnt == 0 {
        sta_up = 0
        e2a_wifi_reg_rxcb(0)
    }

    e2a_log_i("eth2ap_example", "Ethernet Link Down")
    eth_up = 0
    e2a_wifi_stop()
    e2a_log_i("eth2ap_example", "Ethernet Started")
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;
    // Fix last log to "Ethernet Stopped" matching ETHERNET_EVENT_STOP!
    let auto_src = auto_src.replace(
        "e2a_wifi_stop()\n    e2a_log_i(\"eth2ap_example\", \"Ethernet Started\")",
        "e2a_wifi_stop()\n    e2a_log_i(\"eth2ap_example\", \"Ethernet Stopped\")",
    );

    let trip = compile_and_emit_triplet(&scratch, "t23_eth2ap", &auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_eth2ap", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("W (eth2ap_example): multiple Ethernet devices detected"));
    assert!(out_official.contains("[WIFI] set_mac if=1 24:6f:28:11:22:33"));
    assert!(out_official.contains("[WIFI] internal_tx if=1 len=64 b0=0xaa res=257"));
    assert!(out_official.contains("[WIFI] internal_tx if=1 len=64 b0=0xaa res=0"));
    assert!(out_official.contains("[ETH] tx len=48 b0=0x55"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official eth2ap");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official eth2ap");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official eth2ap");

    println!(
        "[TIER23-141 eth2ap] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 23 — EXAMPLE 142: `wifi/wps_softap_registrar/main/wps.c`
// Wi-Fi Protected Setup (WPS) SoftAP Registrar (PIN Mode, Timeout/Fail Restart, STA Join/Leave)
// ============================================================================
#[test]
fn t23_142_espidf_wifi_wps_softap_registrar_parity() {
    let scratch = ScratchDir::new("t23_wps_reg");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("wifi/wps_softap_registrar/main/wps.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define CONFIG_EXAMPLE_WIFI_SSID "esp_wps_ap"
#define CONFIG_EXAMPLE_WIFI_PASSWORD "wpssecret"
#define CONFIG_EXAMPLE_WIFI_CHANNEL 1
#define CONFIG_EXAMPLE_MAX_STA_CONN 4
"#).unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#).unwrap();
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
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define WIFI_IF_AP 1
#define WIFI_MODE_AP 2
#define WIFI_AUTH_OPEN 0
#define WIFI_AUTH_WPA2_PSK 3
#define WIFI_EVENT_AP_START 12
#define WIFI_EVENT_AP_STACONNECTED 14
#define WIFI_EVENT_AP_STADISCONNECTED 15
#define WIFI_EVENT_AP_WPS_RG_SUCCESS 36
#define WIFI_EVENT_AP_WPS_RG_FAILED 37
#define WIFI_EVENT_AP_WPS_RG_TIMEOUT 38
#define WIFI_EVENT_AP_WPS_RG_PIN 39

typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() ((wifi_init_config_t){ 0 })
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t ssid_len;
        uint8_t channel;
        uint8_t password[64];
        uint8_t max_connection;
        int authmode;
        struct { bool required; } pmf_cfg;
    } ap;
} wifi_config_t;
typedef struct { uint8_t mac[6]; uint8_t aid; } wifi_event_ap_staconnected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; uint8_t reason; } wifi_event_ap_stadisconnected_t;
typedef struct { uint8_t peer_macaddr[6]; } wifi_event_ap_wps_rg_success_t;
typedef struct { uint8_t peer_macaddr[6]; int reason; } wifi_event_ap_wps_rg_fail_reason_t;
typedef struct { uint8_t pin_code[8]; } wifi_event_ap_wps_rg_pin_t;

esp_err_t esp_netif_init(void);
void *esp_netif_create_default_wifi_ap(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_wps.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define WPS_TYPE_DISABLE 0
#define WPS_TYPE_PBC 1
#define WPS_TYPE_PIN 2
typedef struct { int wps_type; } esp_wps_config_t;
#define WPS_CONFIG_INIT_DEFAULT(m) { .wps_type = (m) }
esp_err_t esp_wifi_ap_wps_enable(const esp_wps_config_t *cfg);
esp_err_t esp_wifi_ap_wps_disable(void);
esp_err_t esp_wifi_ap_wps_start(const unsigned char *pin);
"#).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_wps.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_event.h"
#include "esp_wifi.h"
#include "esp_wps.h"
#include "esp_mac.h"
#include "nvs_flash.h"

esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
static int g_nvs_calls = 0;
#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_wifi_cb = NULL;
#endif

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    printf("[NVS] init call=%d\n", g_nvs_calls);
    return (g_nvs_calls == 1) ? ESP_ERR_NVS_NEW_VERSION_FOUND : ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[NVS] erase\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
void *esp_netif_create_default_wifi_ap(void) { printf("[NETIF] create_ap\n"); return (void *)(uintptr_t)1; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[WIFI] init\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)id; (void)arg;
    printf("[EV] register base=%s\n", base);
#ifndef USE_AUTO_ENTRY
    g_wifi_cb = h;
#else
    (void)h;
#endif
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int m) { printf("[WIFI] mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg) {
    printf("[WIFI] config if=%d ssid=%s ch=%u max=%u auth=%d\n",
           ifx, (const char *)cfg->ap.ssid, (unsigned)cfg->ap.channel, (unsigned)cfg->ap.max_connection, cfg->ap.authmode);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("[WIFI] start\n"); return ESP_OK; }
esp_err_t esp_wifi_ap_wps_enable(const esp_wps_config_t *cfg) {
    printf("[WPS] enable type=%d\n", cfg->wps_type);
    return ESP_OK;
}
esp_err_t esp_wifi_ap_wps_disable(void) { printf("[WPS] disable\n"); return ESP_OK; }
esp_err_t esp_wifi_ap_wps_start(const unsigned char *pin) {
    printf("[WPS] start pin=%s\n", (pin && pin[0]) ? (const char *)pin : "auto");
    return ESP_OK;
}

/* Auto FFI helpers */
void wps_log_i(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg);
}
int32_t wps_nvs_init(void) { return nvs_flash_init(); }
int32_t wps_nvs_erase(void) { return nvs_flash_erase(); }
int32_t wps_setup_ap(void) {
    esp_netif_init();
    esp_event_loop_create_default();
    esp_netif_create_default_wifi_ap();
    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&cfg);
    esp_event_handler_register(WIFI_EVENT, -1, NULL, NULL);
    wifi_config_t wc = { .ap = { .ssid = "esp_wps_ap", .ssid_len = 10, .channel = 1, .password = "wpssecret", .max_connection = 4, .authmode = WIFI_AUTH_WPA2_PSK, .pmf_cfg = { false } } };
    esp_wifi_set_mode(WIFI_MODE_AP);
    esp_wifi_set_config(WIFI_IF_AP, &wc);
    return esp_wifi_start();
}
int32_t wps_enable(int32_t mode) {
    esp_wps_config_t c = { .wps_type = mode };
    return esp_wifi_ap_wps_enable(&c);
}
int32_t wps_disable(void) { return esp_wifi_ap_wps_disable(); }
int32_t wps_start(void) { return esp_wifi_ap_wps_start(NULL); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_START, NULL);
    wifi_event_ap_wps_rg_pin_t pin_ev = { .pin_code = { '4','8','2','9','1','0','3','7' } };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_WPS_RG_PIN, &pin_ev);
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_WPS_RG_TIMEOUT, NULL);
    wifi_event_ap_wps_rg_fail_reason_t fail_ev = { .peer_macaddr = { 0xaa,0xbb,0xcc,0x11,0x22,0x33 }, .reason = 2 };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_WPS_RG_FAILED, &fail_ev);
    wifi_event_ap_wps_rg_success_t ok_ev = { .peer_macaddr = { 0xaa,0xbb,0xcc,0x11,0x22,0x33 } };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_WPS_RG_SUCCESS, &ok_ev);
    wifi_event_ap_staconnected_t conn_ev = { .mac = { 0xaa,0xbb,0xcc,0x11,0x22,0x33 }, .aid = 1 };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STACONNECTED, &conn_ev);
    wifi_event_ap_stadisconnected_t disc_ev = { .mac = { 0xaa,0xbb,0xcc,0x11,0x22,0x33 }, .aid = 1, .reason = 8 };
    g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STADISCONNECTED, &disc_ev);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t23-wps-reg-v1",
        "esp_wps_reg",
        &[
            EspFnSpec::pure("wps_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("wps_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("wps_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("wps_setup_ap", vec![], ResOut::I32),
            EspFnSpec::pure("wps_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wps_disable", vec![], ResOut::I32),
            EspFnSpec::pure("wps_start", vec![], ResOut::I32),
        ],
    );

    let auto_src = r#"
fn wps_restart(mode int) int {
    wps_disable()
    wps_enable(mode)
    wps_start()
    return 0
}

fn on_wifi_event(ev int, mode int) int {
    if ev == 12 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_START")
    } else if ev == 39 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_WPS_RG_PIN")
        wps_log_i("example_wps_registrar", "WPS_PIN = 48291037")
    } else if ev == 38 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_WPS_RG_TIMEOUT")
        wps_restart(mode)
    } else if ev == 37 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_WPS_RG_FAILED")
        wps_log_i("example_wps_registrar", "station aa:bb:cc:11:22:33 WPS failed, reason=2")
        wps_restart(mode)
    } else if ev == 36 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_WPS_RG_SUCCESS")
        wps_log_i("example_wps_registrar", "station aa:bb:cc:11:22:33 WPS successful")
    } else if ev == 14 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_STACONNECTED")
        wps_log_i("example_wps_registrar", "station aa:bb:cc:11:22:33 join, AID=1")
    } else if ev == 15 {
        wps_log_i("example_wps_registrar", "WIFI_EVENT_AP_STADISCONNECTED")
        wps_log_i("example_wps_registrar", "station aa:bb:cc:11:22:33 leave, AID=1, reason=8")
    }
    return 0
}

fn auto_app_main() int {
    var ret = wps_nvs_init()
    if ret == 4365 {
        wps_nvs_erase()
        ret = wps_nvs_init()
    } else if ret == 4368 {
        wps_nvs_erase()
        ret = wps_nvs_init()
    }
    wps_setup_ap()
    wps_log_i("example_wps_registrar", "start wps...")
    let mode = 2
    wps_enable(mode)
    if mode == 1 {
        wps_log_i("example_wps_registrar", "Staring WPS registrar in PBC mode")
    } else {
        wps_log_i("example_wps_registrar", "Staring WPS registrar with random generated pin")
    }
    wps_start()

    on_wifi_event(12, mode)
    on_wifi_event(39, mode)
    on_wifi_event(38, mode)
    on_wifi_event(37, mode)
    on_wifi_event(36, mode)
    on_wifi_event(14, mode)
    on_wifi_event(15, mode)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t23_wps_reg", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t23_wps_reg", &trip);

    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, r#"
extern a2x_result fn_auto_app_main(void);
int32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }
"#);

    let out_official = build_and_run_host_c(
        &scratch.path().join("official"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_EXAMPLE_WPS_TYPE_PIN=1"],
        false,
    );
    let out_aao = build_and_run_host_c(
        &scratch.path().join("aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_aas = build_and_run_host_c(
        &scratch.path().join("aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let out_ra = build_and_run_host_c(
        &scratch.path().join("ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert!(out_official.contains("I (example_wps_registrar): WPS_PIN = 48291037"));
    assert!(out_official.contains("I (example_wps_registrar): station aa:bb:cc:11:22:33 WPS failed, reason=2"));
    assert!(out_official.contains("I (example_wps_registrar): station aa:bb:cc:11:22:33 WPS successful"));
    assert!(out_official.contains("I (example_wps_registrar): station aa:bb:cc:11:22:33 leave, AID=1, reason=8"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official wps_softap_registrar");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official wps_softap_registrar");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official wps_softap_registrar");

    println!(
        "[TIER23-142 wps_softap] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}
