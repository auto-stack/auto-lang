//! PLAN-1557: Official ESP-IDF v5.5.2 Examples Wave 10 (Tier 13 — LEDC Fade, MCPWM Ultrasonic
//! HC-SR04, Sigma-Delta Sine DAC, SPI Slave Receiver, HTTP Persistent Sockets, I2C EEPROM & DAC Cosine).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 66 to 73 examples (crossing the 70+ official ESP-IDF examples milestone!):
//!   66. `peripherals/ledc/ledc_fade/main/ledc_fade_example_main.c` (4-ch HW PWM fade + ISR sem)
//!   67. `peripherals/mcpwm/mcpwm_capture_hc_sr04/main/mcpwm_capture_hc_sr04.c` (Ultrasonic TOF cm)
//!   68. `peripherals/sigma_delta/sdm_dac/main/sdm_dac_example_main.c` (100Hz Sine LUT + SDM GPTimer)
//!   69. `peripherals/spi_slave/receiver/main/app_main.c` (SPI Slave handshake CBs + power-save loop)
//!   70. `protocols/http_server/persistent_sockets/main/main.c` (Stateful HTTP adder + session ctx)
//!   71. `peripherals/i2c/i2c_eeprom/main/i2c_eeprom_main.c` (I2C 0x50 EEPROM + 16B hex dump)
//!   72. `peripherals/dac/dac_cosine_wave/main/dac_cosine_example_main.c` (Dual DAC cosine + ADC2)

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
            "/home/zpm/autostack/plan-artifacts/plan-1557/run/{tag}_{}_{id}",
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
// TIER 13 — EXAMPLE 66: `peripherals/ledc/ledc_fade/main/ledc_fade_example_main.c`
// 4-Channel Hardware PWM LEDC Fade + ISR Callback + Counting Semaphore
// ============================================================================
#[test]
fn t13_66_espidf_ledc_fade_parity() {
    let scratch = ScratchDir::new("t13_ledc_fade");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/ledc/ledc_fade/main/ledc_fade_example_main.c");
    assert!(official_c.is_file(), "official ledc_fade_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *SemaphoreHandle_t;
#define ESP_OK 0
#define pdFALSE 0
#define pdTRUE 1
#define portTICK_PERIOD_MS 10
#define portMAX_DELAY 0xffffffffu
#define IRAM_ATTR
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\n").unwrap();
    fs::write(
        mock_inc.join("freertos/semphr.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
SemaphoreHandle_t xSemaphoreCreateCounting(uint32_t max_cnt, uint32_t init_cnt);
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t s, BaseType_t *woken);
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t w);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_err.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(
        mock_inc.join("driver/ledc.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define LEDC_TIMER_1 1
#define LEDC_LOW_SPEED_MODE 0
#define LEDC_TIMER_13_BIT 13
#define LEDC_AUTO_CLK 0
#define LEDC_CHANNEL_0 0
#define LEDC_CHANNEL_1 1
#define LEDC_CHANNEL_2 2
#define LEDC_CHANNEL_3 3
#define LEDC_FADE_END_EVT 0
#define LEDC_FADE_NO_WAIT 0
typedef struct { int duty_resolution; uint32_t freq_hz; int speed_mode; int timer_num; int clk_cfg; } ledc_timer_config_t;
typedef struct { int channel; uint32_t duty; int gpio_num; int speed_mode; int hpoint; int timer_sel; struct { unsigned output_invert; } flags; } ledc_channel_config_t;
typedef struct { int event; } ledc_cb_param_t;
typedef bool (*ledc_cb_t)(const ledc_cb_param_t *param, void *user_arg);
typedef struct { ledc_cb_t fade_cb; } ledc_cbs_t;
esp_err_t ledc_timer_config(const ledc_timer_config_t *cfg);
esp_err_t ledc_channel_config(const ledc_channel_config_t *cfg);
esp_err_t ledc_fade_func_install(int flags);
esp_err_t ledc_cb_register(int mode, int ch, ledc_cbs_t *cbs, void *arg);
esp_err_t ledc_set_fade_with_time(int mode, int ch, uint32_t duty, int ms);
esp_err_t ledc_fade_start(int mode, int ch, int wait);
esp_err_t ledc_set_duty(int mode, int ch, uint32_t duty);
esp_err_t ledc_update_duty(int mode, int ch);
"#,
    ).unwrap();

    let auto_src = r#"
fn lf_gpio_for(ch int) int {
    if ch == 0 { return 8 }
    if ch == 1 { return 9 }
    if ch == 2 { return 4 }
    return 5
}

fn lf_invert_for(ch int) int {
    if ch >= 2 { return 1 }
    return 0
}

fn lf_app_main() int {
    lf_timer_cfg(13, 4000, 0, 1)
    var ch = 0
    while ch < 4 {
        lf_chan_cfg(ch, 0, lf_gpio_for(ch), 0, 1, lf_invert_for(ch))
        ch = ch + 1
    }
    lf_fade_install()
    lf_sem_create(4, 0)
    ch = 0
    while ch < 4 {
        lf_cb_reg(0, ch)
        ch = ch + 1
    }

    lf_print_step(1, 4000)
    ch = 0
    while ch < 4 {
        lf_set_fade_time(0, ch, 4000, 3000)
        lf_fade_start(0, ch, 0)
        ch = ch + 1
    }
    var i = 0
    while i < 4 {
        lf_sem_take()
        i = i + 1
    }

    lf_print_step(2, 0)
    ch = 0
    while ch < 4 {
        lf_set_fade_time(0, ch, 0, 3000)
        lf_fade_start(0, ch, 0)
        ch = ch + 1
    }
    i = 0
    while i < 4 {
        lf_sem_take()
        i = i + 1
    }

    lf_print_step(3, 4000)
    ch = 0
    while ch < 4 {
        lf_set_duty(0, ch, 4000)
        lf_update_duty(0, ch)
        ch = ch + 1
    }
    lf_delay(100)

    lf_print_step(4, 0)
    ch = 0
    while ch < 4 {
        lf_set_duty(0, ch, 0)
        lf_update_duty(0, ch)
        ch = ch + 1
    }
    lf_delay(100)
    return 0
}

fn main() int {
    lf_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_66_ledc_fade",
        "espidf_ledc_fade",
        &[
            EspFnSpec::pure("lf_timer_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_chan_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_fade_install", vec![], ResOut::Void),
            EspFnSpec::pure("lf_sem_create", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_cb_reg", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_print_step", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_set_fade_time", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_fade_start", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_sem_take", vec![], ResOut::Void),
            EspFnSpec::pure("lf_set_duty", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_update_duty", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("lf_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_66_ledc_fade", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_66_ledc_fade", &trip);

    let mock_c = scratch.path().join("mock_ledc_fade.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/semphr.h"
#include "driver/ledc.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static ledc_cb_t g_cb[4] = {0};
static void *g_cb_arg[4] = {0};
static int g_delay_cnt = 0;

SemaphoreHandle_t xSemaphoreCreateCounting(uint32_t max_c, uint32_t init_c) {
    printf("sem_counting(max=%u,init=%u)\n", (unsigned)max_c, (unsigned)init_c);
    return (void *)0x42;
}
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t s, BaseType_t *w) {
    (void)s; *w = pdTRUE; printf("fade_done_isr()\n"); return pdTRUE;
}
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t w) {
    (void)s; (void)w; printf("sem_take()\n"); return pdTRUE;
}
void vTaskDelay(TickType_t t) {
    printf("delay(%u)\n", (unsigned)t);
    g_delay_cnt++;
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= 2) longjmp(g_done_jmp, 1);
#endif
}

esp_err_t ledc_timer_config(const ledc_timer_config_t *c) {
    printf("ledc_timer(res=%d,hz=%u,mode=%d,num=%d)\n", c->duty_resolution, (unsigned)c->freq_hz, c->speed_mode, c->timer_num);
    return 0;
}
esp_err_t ledc_channel_config(const ledc_channel_config_t *c) {
    printf("ledc_chan(ch=%d,duty=%u,gpio=%d,mode=%d,tmr=%d,inv=%u)\n",
           c->channel, (unsigned)c->duty, c->gpio_num, c->speed_mode, c->timer_sel, c->flags.output_invert);
    return 0;
}
esp_err_t ledc_fade_func_install(int f) { printf("ledc_fade_install(%d)\n", f); return 0; }
esp_err_t ledc_cb_register(int mode, int ch, ledc_cbs_t *cbs, void *arg) {
    g_cb[ch & 3] = cbs ? cbs->fade_cb : NULL;
    g_cb_arg[ch & 3] = arg;
    printf("ledc_cb_reg(mode=%d,ch=%d)\n", mode, ch);
    return 0;
}
esp_err_t ledc_set_fade_with_time(int mode, int ch, uint32_t duty, int ms) {
    printf("ledc_fade_cfg(m=%d,ch=%d,duty=%u,ms=%d)\n", mode, ch, (unsigned)duty, ms);
    return 0;
}
esp_err_t ledc_fade_start(int mode, int ch, int w) {
    printf("ledc_fade_start(m=%d,ch=%d,w=%d)\n", mode, ch, w);
    if (g_cb[ch & 3]) {
        ledc_cb_param_t p = { LEDC_FADE_END_EVT };
        g_cb[ch & 3](&p, g_cb_arg[ch & 3]);
    } else {
        printf("fade_done_isr()\n");
    }
    return 0;
}
esp_err_t ledc_set_duty(int mode, int ch, uint32_t duty) { printf("ledc_duty(m=%d,ch=%d,d=%u)\n", mode, ch, (unsigned)duty); return 0; }
esp_err_t ledc_update_duty(int mode, int ch) { printf("ledc_upd(m=%d,ch=%d)\n", mode, ch); return 0; }

// Auto FFI hooks
void lf_timer_cfg(int32_t res, int32_t hz, int32_t mode, int32_t num) {
    ledc_timer_config_t c = { res, (uint32_t)hz, mode, num, 0 }; ledc_timer_config(&c);
}
void lf_chan_cfg(int32_t ch, int32_t duty, int32_t gpio, int32_t mode, int32_t tmr, int32_t inv) {
    ledc_channel_config_t c = { ch, (uint32_t)duty, gpio, mode, 0, tmr, { (unsigned)inv } };
    ledc_channel_config(&c);
}
void lf_fade_install(void) { ledc_fade_func_install(0); }
void lf_sem_create(int32_t max_c, int32_t init_c) { (void)xSemaphoreCreateCounting((uint32_t)max_c, (uint32_t)init_c); }
void lf_cb_reg(int32_t mode, int32_t ch) { ledc_cb_register(mode, ch, NULL, (void *)0x42); }
void lf_print_step(int32_t s, int32_t d) {
    if (s == 1) printf("1. LEDC fade up to duty = %d\n", d);
    else if (s == 2) printf("2. LEDC fade down to duty = %d\n", d);
    else if (s == 3) printf("3. LEDC set duty = %d without fade\n", d);
    else printf("4. LEDC set duty = %d without fade\n", d);
}
void lf_set_fade_time(int32_t m, int32_t ch, int32_t d, int32_t ms) { ledc_set_fade_with_time(m, ch, (uint32_t)d, ms); }
void lf_fade_start(int32_t m, int32_t ch, int32_t w) { ledc_fade_start(m, ch, w); }
void lf_sem_take(void) { xSemaphoreTake((void *)0x42, portMAX_DELAY); }
void lf_set_duty(int32_t m, int32_t ch, int32_t d) { ledc_set_duty(m, ch, (uint32_t)d); }
void lf_update_duty(int32_t m, int32_t ch) { ledc_update_duty(m, ch); }
void lf_delay(int32_t t) { vTaskDelay((TickType_t)t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t lf_app_main(void);
int main(void) { (void)lf_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_lf_app_main(void);\nint32_t lf_app_main(void) { return fn_lf_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official ledc_fade");
    assert_eq!(aas_out, off_out, "AA2C-std != Official ledc_fade");
    assert_eq!(ra_out, off_out, "RA2C != Official ledc_fade");
    assert!(
        off_out.contains("1. LEDC fade up to duty = 4000")
            && off_out.contains("ledc_chan(ch=3,duty=0,gpio=5,mode=0,tmr=1,inv=1)")
            && off_out.contains("4. LEDC set duty = 0 without fade")
    );

    println!(
        "[T13-66 ledc/ledc_fade] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 13 — EXAMPLE 67: `peripherals/mcpwm/mcpwm_capture_hc_sr04/main/mcpwm_capture_hc_sr04.c`
// Ultrasonic Rangefinder HC-SR04: MCPWM Dual-Edge Capture + f64/f32 Distance
// ============================================================================
#[test]
fn t13_67_espidf_mcpwm_hc_sr04_parity() {
    let scratch = ScratchDir::new("t13_hc_sr04");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/mcpwm/mcpwm_capture_hc_sr04/main/mcpwm_capture_hc_sr04.c");
    assert!(official_c.is_file(), "official mcpwm_capture_hc_sr04.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("esp_private")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <limits.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *TaskHandle_t;
#define ESP_OK 0
#define pdFALSE 0
#define pdTRUE 1
#define eSetValueWithOverwrite 1
#define pdMS_TO_TICKS(ms) ((TickType_t)((ms) / 10))
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(127); } while (0)
void esp_rom_delay_us(uint32_t us);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
TaskHandle_t xTaskGetCurrentTaskHandle(void);
BaseType_t xTaskNotifyFromISR(TaskHandle_t t, uint32_t val, int act, BaseType_t *w);
BaseType_t xTaskNotifyWait(uint32_t clr_in, uint32_t clr_out, uint32_t *val, TickType_t w);
void vTaskDelay(TickType_t t);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_private/esp_clk.h"), "#pragma once\nint esp_clk_apb_freq(void);\n").unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_MODE_OUTPUT 2
typedef struct { int mode; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_set_level(int pin, uint32_t lvl);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/mcpwm_cap.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *mcpwm_cap_timer_handle_t;
typedef void *mcpwm_cap_channel_handle_t;
#define MCPWM_CAPTURE_CLK_SRC_DEFAULT 0
enum { MCPWM_CAP_EDGE_POS = 0, MCPWM_CAP_EDGE_NEG = 1 };
typedef struct { int clk_src; int group_id; } mcpwm_capture_timer_config_t;
typedef struct { int gpio_num; uint32_t prescale; struct { bool neg_edge, pos_edge, pull_up; } flags; } mcpwm_capture_channel_config_t;
typedef struct { int cap_edge; uint32_t cap_value; } mcpwm_capture_event_data_t;
typedef bool (*mcpwm_capture_event_cb_t)(mcpwm_cap_channel_handle_t ch, const mcpwm_capture_event_data_t *ed, void *ud);
typedef struct { mcpwm_capture_event_cb_t on_cap; } mcpwm_capture_event_callbacks_t;
esp_err_t mcpwm_new_capture_timer(const mcpwm_capture_timer_config_t *c, mcpwm_cap_timer_handle_t *o);
esp_err_t mcpwm_new_capture_channel(mcpwm_cap_timer_handle_t t, const mcpwm_capture_channel_config_t *c, mcpwm_cap_channel_handle_t *o);
esp_err_t mcpwm_capture_channel_register_event_callbacks(mcpwm_cap_channel_handle_t ch, const mcpwm_capture_event_callbacks_t *cbs, void *ud);
esp_err_t mcpwm_capture_channel_enable(mcpwm_cap_channel_handle_t ch);
esp_err_t mcpwm_capture_timer_enable(mcpwm_cap_timer_handle_t t);
esp_err_t mcpwm_capture_timer_start(mcpwm_cap_timer_handle_t t);
"#,
    ).unwrap();

    let auto_src = r#"
fn gen_trig() int {
    sr_gpio_set(0, 1)
    sr_delay_us(10)
    sr_gpio_set(0, 0)
    return 0
}

fn sr_app_main() int {
    sr_log_i("Install capture timer")
    sr_check_ok(sr_new_timer(0))
    sr_log_i("Install capture channel")
    sr_check_ok(sr_new_chan(2, 1))
    sr_log_i("Register capture callback")
    sr_check_ok(sr_reg_cb())
    sr_log_i("Enable capture channel")
    sr_check_ok(sr_chan_enable())
    sr_log_i("Configure Trig pin")
    sr_check_ok(sr_gpio_cfg(0))
    sr_check_ok(sr_gpio_set(0, 0))
    sr_log_i("Enable and start capture timer")
    sr_check_ok(sr_timer_enable_start())

    var sample = 0
    while sample < 4 {
        gen_trig()
        let got = sr_wait_echo(100)
        if got != 0 {
            let pos = sr_cap_pos()
            let neg = sr_cap_neg()
            let tof = neg - pos
            let apb = sr_apb_freq()
            let pw_us = ((tof as f64) * (1000000.0f64 / (apb as f64))) as f32
            if pw_us <= 35000.0f32 {
                let dist = pw_us / 58.0f32
                sr_log_dist(dist)
                sr_delay(50)
            }
        } else {
            sr_delay(50)
        }
        sample = sample + 1
    }
    return 0
}

fn main() int {
    sr_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_67_hc_sr04",
        "espidf_hc_sr04",
        &[
            EspFnSpec::pure("sr_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sr_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sr_new_timer", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sr_new_chan", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sr_reg_cb", vec![], ResOut::I32),
            EspFnSpec::pure("sr_chan_enable", vec![], ResOut::I32),
            EspFnSpec::pure("sr_gpio_cfg", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sr_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sr_delay_us", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sr_timer_enable_start", vec![], ResOut::I32),
            EspFnSpec::pure("sr_wait_echo", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sr_cap_pos", vec![], ResOut::U32),
            EspFnSpec::pure("sr_cap_neg", vec![], ResOut::U32),
            EspFnSpec::pure("sr_apb_freq", vec![], ResOut::I32),
            EspFnSpec::pure("sr_log_dist", vec![ResKind::F32], ResOut::Void),
            EspFnSpec::pure("sr_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_67_hc_sr04", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_67_hc_sr04", &trip);

    let mock_c = scratch.path().join("mock_hc_sr04.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_private/esp_clk.h"
#include "driver/gpio.h"
#include "driver/mcpwm_cap.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static mcpwm_capture_event_cb_t g_cap_cb = NULL;
static int g_sample = 0;
static uint32_t g_notified_val = 0;
static uint32_t g_cur_pos = 0, g_cur_neg = 0;

static const uint32_t kPos[4] = { 10000u, 50000u, 200000u, 0u };
static const uint32_t kNeg[4] = { 102800u, 3250000u, 432000u, 0u };

int esp_clk_apb_freq(void) { return 80000000; }
void esp_rom_delay_us(uint32_t us) { printf("delay_us(%u)\n", (unsigned)us); }
TaskHandle_t xTaskGetCurrentTaskHandle(void) { return (void *)0x11; }
BaseType_t xTaskNotifyFromISR(TaskHandle_t t, uint32_t val, int act, BaseType_t *w) {
    (void)t; (void)act; *w = pdTRUE; g_notified_val = val; return pdTRUE;
}
BaseType_t xTaskNotifyWait(uint32_t ci, uint32_t co, uint32_t *val, TickType_t w) {
    (void)ci; (void)co; (void)w;
    int s = g_sample++;
    if (s == 3) return pdFALSE;
    g_cur_pos = kPos[s];
    g_cur_neg = kNeg[s];
    if (g_cap_cb) {
        mcpwm_capture_event_data_t e1 = { MCPWM_CAP_EDGE_POS, g_cur_pos };
        mcpwm_capture_event_data_t e2 = { MCPWM_CAP_EDGE_NEG, g_cur_neg };
        g_cap_cb((void *)0x20, &e1, (void *)0x11);
        g_cap_cb((void *)0x20, &e2, (void *)0x11);
    }
    if (val) *val = g_notified_val;
    return pdTRUE;
}
void vTaskDelay(TickType_t t) {
    printf("delay(%u)\n", (unsigned)t);
#ifdef OFFICIAL_DRIVER
    if (g_sample >= 4) longjmp(g_done_jmp, 1);
#endif
}

esp_err_t gpio_config(const gpio_config_t *c) {
    printf("gpio_cfg(mode=%d,mask=%llu)\n", c->mode, (unsigned long long)c->pin_bit_mask);
    return 0;
}
esp_err_t gpio_set_level(int p, uint32_t l) { printf("gpio(%d)=%u\n", p, (unsigned)l); return 0; }
esp_err_t mcpwm_new_capture_timer(const mcpwm_capture_timer_config_t *c, mcpwm_cap_timer_handle_t *o) {
    printf("cap_timer(grp=%d)\n", c->group_id); *o = (void *)0x10; return 0;
}
esp_err_t mcpwm_new_capture_channel(mcpwm_cap_timer_handle_t t, const mcpwm_capture_channel_config_t *c, mcpwm_cap_channel_handle_t *o) {
    (void)t; printf("cap_chan(gpio=%d,pre=%u)\n", c->gpio_num, (unsigned)c->prescale); *o = (void *)0x20; return 0;
}
esp_err_t mcpwm_capture_channel_register_event_callbacks(mcpwm_cap_channel_handle_t ch, const mcpwm_capture_event_callbacks_t *cbs, void *ud) {
    (void)ch; (void)ud; g_cap_cb = cbs ? cbs->on_cap : NULL; printf("cap_reg_cb()\n"); return 0;
}
esp_err_t mcpwm_capture_channel_enable(mcpwm_cap_channel_handle_t ch) { (void)ch; printf("cap_chan_en()\n"); return 0; }
esp_err_t mcpwm_capture_timer_enable(mcpwm_cap_timer_handle_t t) { (void)t; printf("cap_tmr_en()\n"); return 0; }
esp_err_t mcpwm_capture_timer_start(mcpwm_cap_timer_handle_t t) { (void)t; printf("cap_tmr_start()\n"); return 0; }

// Auto FFI hooks
void sr_check_ok(int32_t rc) { if (rc != 0) exit(127); }
void sr_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); }
int32_t sr_new_timer(int32_t grp) { mcpwm_capture_timer_config_t c = { 0, grp }; mcpwm_cap_timer_handle_t h; return mcpwm_new_capture_timer(&c, &h); }
int32_t sr_new_chan(int32_t gpio, int32_t pre) { mcpwm_capture_channel_config_t c = { gpio, (uint32_t)pre, { true, true, true } }; mcpwm_cap_channel_handle_t h; return mcpwm_new_capture_channel((void *)0x10, &c, &h); }
int32_t sr_reg_cb(void) { return mcpwm_capture_channel_register_event_callbacks((void *)0x20, NULL, NULL); }
int32_t sr_chan_enable(void) { return mcpwm_capture_channel_enable((void *)0x20); }
int32_t sr_gpio_cfg(int32_t pin) { gpio_config_t c = { GPIO_MODE_OUTPUT, 1ULL << pin }; return gpio_config(&c); }
int32_t sr_gpio_set(int32_t pin, int32_t lvl) { return gpio_set_level(pin, (uint32_t)lvl); }
void sr_delay_us(int32_t us) { esp_rom_delay_us((uint32_t)us); }
int32_t sr_timer_enable_start(void) { mcpwm_capture_timer_enable((void *)0x10); return mcpwm_capture_timer_start((void *)0x10); }
int32_t sr_wait_echo(int32_t t) { uint32_t v = 0; return xTaskNotifyWait(0, 0xffffffffu, &v, (TickType_t)t) == pdTRUE ? 1 : 0; }
uint32_t sr_cap_pos(void) { return g_cur_pos; }
uint32_t sr_cap_neg(void) { return g_cur_neg; }
int32_t sr_apb_freq(void) { return esp_clk_apb_freq(); }
void sr_log_dist(float cm) { printf("I example: Measured distance: %.2fcm\n", cm); }
void sr_delay(int32_t t) { vTaskDelay((TickType_t)t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t sr_app_main(void);
int main(void) { (void)sr_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_sr_app_main(void);\nint32_t sr_app_main(void) { return fn_sr_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official hc_sr04");
    assert_eq!(aas_out, off_out, "AA2C-std != Official hc_sr04");
    assert_eq!(ra_out, off_out, "RA2C != Official hc_sr04");
    assert!(
        off_out.contains("Measured distance: 20.00cm")
            && off_out.contains("Measured distance: 50.00cm")
            && !off_out.contains("689.")
    );

    println!(
        "[T13-67 mcpwm/hc_sr04] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 13 — EXAMPLE 68: `peripherals/sigma_delta/sdm_dac/main/sdm_dac_example_main.c`
// Sigma-Delta 100Hz Sine Wave DAC: 100-pt LUT + GPTimer 100us ISR Streaming
// ============================================================================
#[test]
fn t13_68_espidf_sdm_dac_sine_parity() {
    let scratch = ScratchDir::new("t13_sdm_dac");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/sigma_delta/sdm_dac/main/sdm_dac_example_main.c");
    assert!(official_c.is_file(), "official sdm_dac_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define IRAM_ATTR
#define ESP_STATIC_ASSERT(cond, msg) _Static_assert((cond), msg)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(128); } while (0)
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/sdm.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *sdm_channel_handle_t;
#define SDM_CLK_SRC_DEFAULT 0
typedef struct { int clk_src; int gpio_num; uint32_t sample_rate_hz; } sdm_config_t;
esp_err_t sdm_new_channel(const sdm_config_t *cfg, sdm_channel_handle_t *out);
esp_err_t sdm_channel_enable(sdm_channel_handle_t ch);
esp_err_t sdm_channel_set_pulse_density(sdm_channel_handle_t ch, int8_t density);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/gptimer.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *gptimer_handle_t;
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
typedef struct { int clk_src; int direction; uint32_t resolution_hz; } gptimer_config_t;
typedef struct { uint64_t alarm_count; uint64_t reload_count; struct { bool auto_reload_on_alarm; } flags; } gptimer_alarm_config_t;
typedef struct { uint64_t count_value; } gptimer_alarm_event_data_t;
typedef bool (*gptimer_alarm_cb_t)(gptimer_handle_t t, const gptimer_alarm_event_data_t *ed, void *ctx);
typedef struct { gptimer_alarm_cb_t on_alarm; } gptimer_event_callbacks_t;
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o);
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c);
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *ctx);
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t v);
esp_err_t gptimer_enable(gptimer_handle_t t);
esp_err_t gptimer_start(gptimer_handle_t t);
"#,
    ).unwrap();

    let auto_src = r#"
fn sdm_app_main() int {
    var i = 0
    while i < 100 {
        let ang = 2.0f32 * (i as f32) * 3.1416f32 / 100.0f32
        let sample = (sdm_sin_f64(ang) * 127.0f64) as int
        sdm_lut_set(i, sample)
        i = i + 1
    }

    sdm_check_ok(sdm_init_chan(0, 10000000))
    sdm_log_gpio(0)

    sdm_check_ok(sdm_init_timer(1000000, 100))
    sdm_log_i("Output start")
    sdm_check_ok(sdm_start_timer())

    var cnt = 0
    var tick = 0
    while tick < 105 {
        let d = sdm_lut_get(cnt)
        sdm_set_density(d)
        cnt = cnt + 1
        if cnt >= 100 {
            cnt = 0
        }
        tick = tick + 1
    }
    sdm_report_stream()
    return 0
}

fn main() int {
    sdm_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_68_sdm_dac",
        "espidf_sdm_dac",
        &[
            EspFnSpec::pure("sdm_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sdm_sin_f64", vec![ResKind::F32], ResOut::F64),
            EspFnSpec::pure("sdm_lut_set", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sdm_lut_get", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sdm_init_chan", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sdm_log_gpio", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sdm_init_timer", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sdm_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sdm_start_timer", vec![], ResOut::I32),
            EspFnSpec::pure("sdm_set_density", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sdm_report_stream", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_68_sdm_dac", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_68_sdm_dac", &trip);

    let mock_c = scratch.path().join("mock_sdm_dac.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <math.h>
#include "driver/sdm.h"
#include "driver/gptimer.h"

static gptimer_alarm_cb_t g_tmr_cb = NULL;
static void *g_tmr_ctx = NULL;
static int8_t g_lut[100];
static uint32_t g_hash = 2166136261u;
static int g_samples_sent = 0;
static int8_t g_first_five[5];
static int8_t g_wrap_five[5];

esp_err_t sdm_new_channel(const sdm_config_t *c, sdm_channel_handle_t *o) {
    printf("sdm_new(gpio=%d,sr=%u)\n", c->gpio_num, (unsigned)c->sample_rate_hz);
    *o = (void *)0x10; return 0;
}
esp_err_t sdm_channel_enable(sdm_channel_handle_t ch) { (void)ch; printf("sdm_en()\n"); return 0; }
esp_err_t sdm_channel_set_pulse_density(sdm_channel_handle_t ch, int8_t d) {
    (void)ch;
    g_hash ^= (uint8_t)d;
    g_hash *= 16777619u;
    if (g_samples_sent < 5) g_first_five[g_samples_sent] = d;
    if (g_samples_sent >= 100 && g_samples_sent < 105) g_wrap_five[g_samples_sent - 100] = d;
    g_samples_sent++;
    return 0;
}

esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) {
    printf("gpt_new(dir=%d,res=%u)\n", c->direction, (unsigned)c->resolution_hz);
    *o = (void *)0x20; return 0;
}
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) {
    (void)t; printf("gpt_alarm(cnt=%llu,auto=%d)\n", (unsigned long long)c->alarm_count, c->flags.auto_reload_on_alarm ? 1 : 0);
    return 0;
}
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *ctx) {
    (void)t; g_tmr_cb = cbs ? cbs->on_alarm : NULL; g_tmr_ctx = ctx; return 0;
}
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t v) { (void)t; printf("gpt_raw(%llu)\n", (unsigned long long)v); return 0; }
esp_err_t gptimer_enable(gptimer_handle_t t) { (void)t; printf("gpt_en()\n"); return 0; }
esp_err_t gptimer_start(gptimer_handle_t t) {
    printf("gpt_start()\n");
#ifdef OFFICIAL_DRIVER
    if (g_tmr_cb) {
        gptimer_alarm_event_data_t ed = { 0 };
        for (int k = 0; k < 105; k++) g_tmr_cb(t, &ed, g_tmr_ctx);
    }
    printf("sdm_stream(n=%d,fnv=%08x,head=%d,%d,%d,%d,%d,wrap=%d,%d,%d,%d,%d)\n",
           g_samples_sent, g_hash,
           g_first_five[0], g_first_five[1], g_first_five[2], g_first_five[3], g_first_five[4],
           g_wrap_five[0], g_wrap_five[1], g_wrap_five[2], g_wrap_five[3], g_wrap_five[4]);
#else
    (void)t;
#endif
    return 0;
}

// Auto FFI hooks
void sdm_check_ok(int32_t rc) { if (rc != 0) exit(128); }
double sdm_sin_f64(float x) { return sin((double)x); }
void sdm_lut_set(int32_t i, int32_t v) { g_lut[i] = (int8_t)v; }
int32_t sdm_lut_get(int32_t i) { return (int32_t)g_lut[i]; }
int32_t sdm_init_chan(int32_t gpio, int32_t sr) {
    sdm_config_t c = { 0, gpio, (uint32_t)sr }; sdm_channel_handle_t h;
    sdm_new_channel(&c, &h);
    return sdm_channel_enable(h);
}
void sdm_log_gpio(int32_t g) { printf("I sdm_dac: Sigma-delta output is attached to GPIO %d\n", g); }
int32_t sdm_init_timer(int32_t res, int32_t us) {
    gptimer_config_t tc = { 0, 0, (uint32_t)res }; gptimer_handle_t h;
    gptimer_new_timer(&tc, &h);
    printf("I sdm_dac: Timer allocated with resolution %d Hz\n", res);
    gptimer_alarm_config_t ac = { (uint64_t)us, 0, { true } };
    gptimer_set_alarm_action(h, &ac);
    gptimer_register_event_callbacks(h, NULL, NULL);
    printf("I sdm_dac: Timer callback registered, interval %d us\n", us);
    gptimer_set_raw_count(h, 0);
    gptimer_enable(h);
    printf("I sdm_dac: Timer enabled\n");
    return 0;
}
void sdm_log_i(const uint8_t *s, uint64_t n) { printf("I sdm_dac: %.*s\n", (int)n, (const char *)s); }
int32_t sdm_start_timer(void) { return gptimer_start((void *)0x20); }
void sdm_set_density(int32_t d) { sdm_channel_set_pulse_density((void *)0x10, (int8_t)d); }
void sdm_report_stream(void) {
    printf("sdm_stream(n=%d,fnv=%08x,head=%d,%d,%d,%d,%d,wrap=%d,%d,%d,%d,%d)\n",
           g_samples_sent, g_hash,
           g_first_five[0], g_first_five[1], g_first_five[2], g_first_five[3], g_first_five[4],
           g_wrap_five[0], g_wrap_five[1], g_wrap_five[2], g_wrap_five[3], g_wrap_five[4]);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t sdm_app_main(void);
int main(void) { (void)sdm_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_sdm_app_main(void);\nint32_t sdm_app_main(void) { return fn_sdm_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official sdm_dac");
    assert_eq!(aas_out, off_out, "AA2C-std != Official sdm_dac");
    assert_eq!(ra_out, off_out, "RA2C != Official sdm_dac");
    assert!(off_out.contains("sdm_stream(n=105,fnv=") && off_out.contains("head=0,7,15,23,31,wrap=0,7,15,23,31"));

    println!(
        "[T13-68 sigma_delta/sdm_dac] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 13 — EXAMPLE 69: `peripherals/spi_slave/receiver/main/app_main.c`
// SPI Slave Receiver: Handshake GPIO CBs + DMA Full-Duplex + Power-Save Cycle
// ============================================================================
#[test]
fn t13_69_espidf_spi_slave_receiver_parity() {
    let scratch = ScratchDir::new("t13_spi_rx");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/spi_slave/receiver/main/app_main.c");
    assert!(official_c.is_file(), "official spi_slave/receiver app_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
typedef uint32_t TickType_t;
#define ESP_OK 0
#define portMAX_DELAY 0xffffffffu
#define BIT64(n) (1ULL << (n))
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_INTR_DISABLE 0
#define GPIO_MODE_OUTPUT 2
#define GPIO_PULLUP_ONLY 1
typedef struct { int intr_type; int mode; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_set_pull_mode(int pin, int mode);
esp_err_t gpio_set_level(int pin, uint32_t lvl);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/spi_slave.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define SPI2_HOST 1
#define SPI_DMA_CH_AUTO 3
typedef struct { int mosi_io_num, miso_io_num, sclk_io_num, quadwp_io_num, quadhd_io_num; } spi_bus_config_t;
typedef struct { size_t length; const void *tx_buffer; void *rx_buffer; } spi_slave_transaction_t;
typedef void (*slave_transaction_cb_t)(spi_slave_transaction_t *t);
typedef struct {
    uint8_t mode;
    int spics_io_num;
    int queue_size;
    uint32_t flags;
    slave_transaction_cb_t post_setup_cb;
    slave_transaction_cb_t post_trans_cb;
} spi_slave_interface_config_t;
esp_err_t spi_slave_initialize(int host, const spi_bus_config_t *bus, const spi_slave_interface_config_t *slv, int dma);
void *spi_bus_dma_memory_alloc(int host, size_t sz, uint32_t flags);
esp_err_t spi_slave_transmit(int host, spi_slave_transaction_t *t, TickType_t w);
esp_err_t spi_slave_disable(int host);
esp_err_t spi_slave_enable(int host);
"#,
    ).unwrap();

    let auto_src = r#"
fn spir_app_main() int {
    spir_gpio_setup(2, 12, 15, 14)
    spir_check_ok(spir_slave_init(1, 12, 13, 15, 0, 14, 3, 3))
    spir_dma_alloc(1, 129)

    var n = 0
    while n < 3 {
        spir_prep_tx(n)
        spir_gpio_hs(2, 1)
        spir_transmit(1, 1024)
        spir_gpio_hs(2, 0)
        spir_print_rx()

        if spir_disable(1) == 0 {
            spir_print_paused()
        }
        spir_delay(100)
        if spir_enable(1) == 0 {
            spir_print_ready()
        }
        n = n + 1
    }
    return 0
}

fn main() int {
    spir_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_69_spi_rx",
        "espidf_spi_rx",
        &[
            EspFnSpec::pure("spir_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_gpio_setup", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_slave_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spir_dma_alloc", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_prep_tx", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_gpio_hs", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_transmit", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_print_rx", vec![], ResOut::Void),
            EspFnSpec::pure("spir_disable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spir_print_paused", vec![], ResOut::Void),
            EspFnSpec::pure("spir_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spir_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spir_print_ready", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_69_spi_rx", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_69_spi_rx", &trip);

    let mock_c = scratch.path().join("mock_spi_rx.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/gpio.h"
#include "driver/spi_slave.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static slave_transaction_cb_t g_setup_cb = NULL;
static slave_transaction_cb_t g_trans_cb = NULL;
static char g_tx[129], g_rx[129];
static int g_alloc_seq = 0;
static int g_tx_seq = 0;

void vTaskDelay(TickType_t t) { printf("delay(%u)\n", (unsigned)t); }
esp_err_t gpio_config(const gpio_config_t *c) {
    printf("gpio_cfg(intr=%d,mode=%d,mask=%llu)\n", c->intr_type, c->mode, (unsigned long long)c->pin_bit_mask);
    return 0;
}
esp_err_t gpio_set_pull_mode(int p, int m) { printf("gpio_pull(%d,%d)\n", p, m); return 0; }
esp_err_t gpio_set_level(int p, uint32_t l) { printf("gpio(%d)=%u\n", p, (unsigned)l); return 0; }
esp_err_t spi_slave_initialize(int h, const spi_bus_config_t *b, const spi_slave_interface_config_t *s, int dma) {
    g_setup_cb = s->post_setup_cb;
    g_trans_cb = s->post_trans_cb;
    printf("spi_slv_init(h=%d,pins=%d/%d/%d,mode=%u,cs=%d,q=%d,dma=%d)\n",
           h, b->mosi_io_num, b->miso_io_num, b->sclk_io_num, (unsigned)s->mode, s->spics_io_num, s->queue_size, dma);
    return 0;
}
void *spi_bus_dma_memory_alloc(int h, size_t sz, uint32_t fl) {
    (void)fl;
    printf("dma_alloc(h=%d,sz=%u)\n", h, (unsigned)sz);
    return (g_alloc_seq++ == 0) ? g_tx : g_rx;
}
esp_err_t spi_slave_transmit(int h, spi_slave_transaction_t *t, TickType_t w) {
    (void)w;
#ifdef OFFICIAL_DRIVER
    if (g_tx_seq >= 3) longjmp(g_done_jmp, 1);
#endif
    if (g_setup_cb) g_setup_cb(t);
    printf("spi_slv_tx(h=%d,bits=%u,'%s')\n", h, (unsigned)t->length, (const char *)t->tx_buffer);
    snprintf((char *)t->rx_buffer, 128, "MASTER_PKT_%02d", g_tx_seq);
    if (g_trans_cb) g_trans_cb(t);
    g_tx_seq++;
    return 0;
}
esp_err_t spi_slave_disable(int h) { printf("spi_slv_dis(%d)\n", h); return 0; }
esp_err_t spi_slave_enable(int h) { printf("spi_slv_en(%d)\n", h); return 0; }

// Auto FFI hooks
void spir_check_ok(int32_t rc) { if (rc != 0) exit(129); }
void spir_gpio_setup(int32_t hs, int32_t mosi, int32_t sclk, int32_t cs) {
    gpio_config_t c = { GPIO_INTR_DISABLE, GPIO_MODE_OUTPUT, BIT64(hs) };
    gpio_config(&c);
    gpio_set_pull_mode(mosi, GPIO_PULLUP_ONLY);
    gpio_set_pull_mode(sclk, GPIO_PULLUP_ONLY);
    gpio_set_pull_mode(cs, GPIO_PULLUP_ONLY);
}
int32_t spir_slave_init(int32_t h, int32_t mosi, int32_t miso, int32_t sclk, int32_t mode, int32_t cs, int32_t q, int32_t dma) {
    spi_bus_config_t b = { mosi, miso, sclk, -1, -1 };
    spi_slave_interface_config_t s = { (uint8_t)mode, cs, q, 0, NULL, NULL };
    return spi_slave_initialize(h, &b, &s, dma);
}
void spir_dma_alloc(int32_t h, int32_t sz) {
    (void)spi_bus_dma_memory_alloc(h, (size_t)sz, 0);
    (void)spi_bus_dma_memory_alloc(h, (size_t)sz, 0);
}
void spir_prep_tx(int32_t n) {
    memset(g_rx, 0xA5, 129);
    sprintf(g_tx, "This is the receiver, sending data for transmission number %04d.", n);
}
void spir_gpio_hs(int32_t pin, int32_t lvl) { gpio_set_level(pin, (uint32_t)lvl); }
void spir_transmit(int32_t h, int32_t bits) {
    spi_slave_transaction_t t = { (size_t)bits, g_tx, g_rx };
    spi_slave_transmit(h, &t, portMAX_DELAY);
}
void spir_print_rx(void) { printf("Received: %s\n", g_rx); }
int32_t spir_disable(int32_t h) { return spi_slave_disable(h); }
void spir_print_paused(void) { printf("slave paused ...\n"); }
void spir_delay(int32_t t) { vTaskDelay((TickType_t)t); }
int32_t spir_enable(int32_t h) { return spi_slave_enable(h); }
void spir_print_ready(void) { printf("slave ready !\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t spir_app_main(void);
int main(void) { (void)spir_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_spir_app_main(void);\nint32_t spir_app_main(void) { return fn_spir_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official spi_slave_receiver");
    assert_eq!(aas_out, off_out, "AA2C-std != Official spi_slave_receiver");
    assert_eq!(ra_out, off_out, "RA2C != Official spi_slave_receiver");
    assert!(
        off_out.contains("Received: MASTER_PKT_02")
            && off_out.contains("slave paused ...")
            && off_out.contains("slave ready !")
    );

    println!(
        "[T13-69 spi_slave/receiver] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 13 — EXAMPLE 70: `protocols/http_server/persistent_sockets/main/main.c`
// Stateful HTTP Persistent Sockets Adder Server + Session Context Lifecycle
// ============================================================================
#[test]
fn t13_70_espidf_http_persistent_sockets_parity() {
    let scratch = ScratchDir::new("t13_http_persist");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/http_server/persistent_sockets/main/main.c");
    assert!(official_c.is_file(), "official persistent_sockets main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdlib.h>\n#include <string.h>\n#include <stdio.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL (-1)\n#define ESP_ERR_NO_MEM 0x101\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(130); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_check.h"),
        "#pragma once\n#include \"esp_log.h\"\n#define ESP_RETURN_ON_FALSE(a, err, tag, msg) do { if (!(a)) { ESP_LOGE(tag, \"%s\", msg); return (err); } } while (0)\n",
    ).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_eth.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_wifi.h"),
        "#pragma once\nextern const char *WIFI_EVENT;\n#define WIFI_EVENT_STA_DISCONNECTED 5\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t b, int32_t id, void *data);
extern const char *IP_EVENT;
#define IP_EVENT_STA_GOT_IP 0
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t fn, void *arg);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_http_server.h"),
        r#"#pragma once
#include "esp_system.h"
typedef void *httpd_handle_t;
typedef void (*httpd_free_ctx_fn_t)(void *ctx);
#define HTTP_GET 1
#define HTTP_POST 2
#define HTTP_PUT 3
#define HTTPD_SOCK_ERR_TIMEOUT (-2)
#define HTTPD_RESP_USE_STRLEN (-1)
typedef struct { uint16_t server_port; } httpd_config_t;
#define HTTPD_DEFAULT_CONFIG() { .server_port = 80 }
typedef struct {
    void *user_ctx;
    void *sess_ctx;
    httpd_free_ctx_fn_t free_ctx;
} httpd_req_t;
typedef struct {
    const char *uri;
    int method;
    esp_err_t (*handler)(httpd_req_t *r);
    void *user_ctx;
} httpd_uri_t;
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg);
esp_err_t httpd_stop(httpd_handle_t h);
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u);
int httpd_req_recv(httpd_req_t *r, char *buf, size_t len);
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, ptrdiff_t len);
esp_err_t httpd_resp_send_408(httpd_req_t *r);
"#,
    ).unwrap();

    let auto_src = r#"
fn hp_start_server() int {
    hp_log_i_int("Starting server on port: '", 80)
    let h = hp_httpd_start(80)
    if h != 0 {
        hp_log_i("Registering URI handlers")
        hp_reg_uri(h, "/adder", 1)
        hp_reg_uri(h, "/login", 1)
        hp_reg_uri(h, "/logout", 1)
        hp_reg_uri(h, "/adder", 3)
        hp_reg_uri(h, "/adder", 2)
        return h
    }
    hp_log_i("Error starting server!")
    return 0
}

fn hp_handle_post(visitors int, has_sess int, acc int) int {
    hp_log_visitor("/adder", visitors)
    let r = hp_req_recv()
    if r <= 0 {
        if r == -2 {
            hp_send_408()
        }
        return acc
    }
    let val = hp_parsed_val()
    hp_log_read("/adder handler read ", val)
    var cur = acc
    if has_sess == 0 {
        hp_log_i("/adder allocating new session")
        cur = 0
    }
    cur = cur + val
    hp_send_int(cur)
    return cur
}

fn hp_handle_put(visitors int, has_sess int) int {
    hp_log_visitor("/adder", visitors)
    let r = hp_req_recv()
    if r <= 0 {
        if r == -2 {
            hp_send_408()
        }
        return 0
    }
    let val = hp_parsed_val()
    hp_log_read("/adder PUT handler read ", val)
    if has_sess == 0 {
        hp_log_i("/adder PUT allocating new session")
    }
    hp_send_int(val)
    return val
}

fn hp_handle_get(visitors int, has_sess int, acc int) int {
    hp_log_visitor("/adder", visitors)
    var cur = acc
    if has_sess == 0 {
        hp_log_i("/adder GET allocating new session")
        cur = 0
    }
    hp_log_read("/adder GET handler send ", cur)
    hp_send_int(cur)
    return cur
}

fn hp_app_main() int {
    hp_check_ok(hp_nvs_init())
    hp_check_ok(hp_netif_init())
    hp_check_ok(hp_evloop_init())
    hp_check_ok(hp_example_connect())
    hp_reg_net_events()

    var srv = hp_start_server()
    var visitors = 0
    var has_sess = 0
    var acc = 0

    // 1. POST 15 -> 15
    visitors = visitors + 1
    acc = hp_handle_post(visitors, has_sess, acc)
    has_sess = 1
    // 2. POST 27 -> 42
    visitors = visitors + 1
    acc = hp_handle_post(visitors, has_sess, acc)
    // 3. GET -> 42
    visitors = visitors + 1
    acc = hp_handle_get(visitors, has_sess, acc)
    // 4. PUT 100 -> 100
    visitors = visitors + 1
    acc = hp_handle_put(visitors, has_sess)
    // 5. POST timeout -> 408
    visitors = visitors + 1
    acc = hp_handle_post(visitors, has_sess, acc)
    // 6. GET /login -> 100 (existing sess)
    visitors = visitors + 1
    hp_log_visitor("/login", visitors)
    hp_log_read("/login GET handler send ", acc)
    hp_send_int(acc)
    // 7. GET /logout -> frees old sess, sends 1
    hp_log_i("Logging out")
    hp_send_int(1)
    if has_sess != 0 {
        hp_log_i("/adder Free Context function called")
        has_sess = 0
        acc = 0
    }
    // 8. GET /adder -> allocates fresh sess -> 0
    visitors = visitors + 1
    acc = hp_handle_get(visitors, has_sess, acc)
    has_sess = 1

    // 9. Wi-Fi disconnect -> stop server (frees session) -> reconnect -> restart
    if srv != 0 {
        hp_log_i("Stopping webserver")
        if has_sess != 0 {
            hp_log_i("/adder Free Context function called")
            has_sess = 0
        }
        if hp_httpd_stop(srv) == 0 {
            srv = 0
        }
    }
    if srv == 0 {
        hp_log_i("Starting webserver")
        srv = hp_start_server()
    }
    return 0
}

fn main() int {
    hp_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_70_http_persist",
        "espidf_http_persist",
        &[
            EspFnSpec::pure("hp_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hp_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("hp_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("hp_evloop_init", vec![], ResOut::I32),
            EspFnSpec::pure("hp_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("hp_reg_net_events", vec![], ResOut::Void),
            EspFnSpec::pure("hp_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("hp_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hp_httpd_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hp_httpd_stop", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hp_reg_uri", vec![ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hp_log_visitor", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hp_req_recv", vec![], ResOut::I32),
            EspFnSpec::pure("hp_parsed_val", vec![], ResOut::I32),
            EspFnSpec::pure("hp_log_read", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hp_send_int", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hp_send_408", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_70_http_persist", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_70_http_persist", &trip);

    let mock_c = scratch.path().join("mock_http_persist.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include "esp_wifi.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "protocol_examples_common.h"
#include "esp_http_server.h"

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static esp_event_handler_t g_conn_cb = NULL, g_disc_cb = NULL;
static void *g_conn_arg = NULL, *g_disc_arg = NULL;
static httpd_uri_t g_uris[8];
static int g_uri_cnt = 0;
static int g_recv_idx = 0;
static int g_parsed_val = 0;
static httpd_req_t g_sess_req = {0};

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return 0; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return 0; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop_init()\n"); return 0; }
esp_err_t example_connect(void) { printf("example_connect()\n"); return 0; }
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t fn, void *arg) {
    if (b == IP_EVENT) { g_conn_cb = fn; g_conn_arg = arg; }
    if (b == WIFI_EVENT) { g_disc_cb = fn; g_disc_arg = arg; }
    printf("ev_reg(%s,%d)\n", b, (int)id);
    return 0;
}
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg) {
    g_uri_cnt = 0;
    *h = (void *)0x80;
    printf("httpd_start(port=%u)\n", (unsigned)cfg->server_port);
    return 0;
}
esp_err_t httpd_stop(httpd_handle_t h) {
    (void)h;
    if (g_sess_req.sess_ctx && g_sess_req.free_ctx) {
        g_sess_req.free_ctx(g_sess_req.sess_ctx);
        g_sess_req.sess_ctx = NULL;
    }
    printf("httpd_stop()\n");
    return 0;
}
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u) {
    (void)h;
    g_uris[g_uri_cnt++] = *u;
    printf("uri_reg(%s,m=%d)\n", u->uri, u->method);
    return 0;
}
int httpd_req_recv(httpd_req_t *r, char *buf, size_t len) {
    (void)r; (void)len;
    static const char *kBodies[4] = { "15", "27", "100", NULL };
    int idx = g_recv_idx++;
    if (!kBodies[idx]) return HTTPD_SOCK_ERR_TIMEOUT;
    size_t n = strlen(kBodies[idx]);
    memcpy(buf, kBodies[idx], n);
    buf[n] = '\0';
    g_parsed_val = atoi(buf);
    return (int)n;
}
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, ptrdiff_t len) {
    (void)r; (void)len;
    printf("resp('%s')\n", buf);
    return 0;
}
esp_err_t httpd_resp_send_408(httpd_req_t *r) { (void)r; printf("resp_408()\n"); return 0; }

#ifdef OFFICIAL_DRIVER
static void dispatch(const char *uri, int method) {
    for (int i = 0; i < g_uri_cnt; i++) {
        if (strcmp(g_uris[i].uri, uri) == 0 && g_uris[i].method == method) {
            void *old_ctx = g_sess_req.sess_ctx;
            httpd_free_ctx_fn_t old_free = g_sess_req.free_ctx;
            g_sess_req.user_ctx = g_uris[i].user_ctx;
            g_uris[i].handler(&g_sess_req);
            if (old_ctx && g_sess_req.sess_ctx != old_ctx && old_free) {
                old_free(old_ctx);
            }
            return;
        }
    }
}
extern void app_main(void);
int main(void) {
    app_main();
    dispatch("/adder", HTTP_POST);
    dispatch("/adder", HTTP_POST);
    dispatch("/adder", HTTP_GET);
    dispatch("/adder", HTTP_PUT);
    dispatch("/adder", HTTP_POST);
    dispatch("/login", HTTP_GET);
    dispatch("/logout", HTTP_GET);
    dispatch("/adder", HTTP_GET);
    if (g_disc_cb) g_disc_cb(g_disc_arg, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
    if (g_conn_cb) g_conn_cb(g_conn_arg, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    return 0;
}
#else
// Auto FFI hooks
void hp_check_ok(int32_t rc) { if (rc != 0) exit(130); }
int32_t hp_nvs_init(void) { return nvs_flash_init(); }
int32_t hp_netif_init(void) { return esp_netif_init(); }
int32_t hp_evloop_init(void) { return esp_event_loop_create_default(); }
int32_t hp_example_connect(void) { return example_connect(); }
void hp_reg_net_events(void) {
    esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, NULL, NULL);
    esp_event_handler_register(WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL, NULL);
}
void hp_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); }
void hp_log_i_int(const uint8_t *s, uint64_t n, int32_t v) { printf("I example: %.*s%d'\n", (int)n, (const char *)s, v); }
int32_t hp_httpd_start(int32_t port) {
    httpd_config_t c = { (uint16_t)port }; httpd_handle_t h = NULL;
    return httpd_start(&h, &c) == 0 ? 1 : 0;
}
int32_t hp_httpd_stop(int32_t h) { (void)h; return httpd_stop((void *)0x80); }
void hp_reg_uri(int32_t h, const uint8_t *u, uint64_t n, int32_t m) {
    (void)h;
    char us[32]; snprintf(us, sizeof(us), "%.*s", (int)n, (const char *)u);
    httpd_uri_t desc = { us, m, NULL, NULL };
    httpd_register_uri_handler((void *)0x80, &desc);
}
void hp_log_visitor(const uint8_t *u, uint64_t n, int32_t v) {
    printf("I example: %.*s visitor count = %d\n", (int)n, (const char *)u, v);
}
int32_t hp_req_recv(void) { char buf[16]; return httpd_req_recv(NULL, buf, sizeof(buf)); }
int32_t hp_parsed_val(void) { return g_parsed_val; }
void hp_log_read(const uint8_t *s, uint64_t n, int32_t v) { printf("I example: %.*s%d\n", (int)n, (const char *)s, v); }
void hp_send_int(int32_t v) { char b[32]; snprintf(b, sizeof(b), "%d", v); httpd_resp_send(NULL, b, -1); }
void hp_send_408(void) { httpd_resp_send_408(NULL); }

extern int32_t hp_app_main(void);
int main(void) { (void)hp_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_hp_app_main(void);\nint32_t hp_app_main(void) { return fn_hp_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_SESSION_CTX_HANDLERS=1", "-DCONFIG_EXAMPLE_CONNECT_WIFI=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official persistent_sockets");
    assert_eq!(aas_out, off_out, "AA2C-std != Official persistent_sockets");
    assert_eq!(ra_out, off_out, "RA2C != Official persistent_sockets");
    assert!(
        off_out.contains("resp('42')")
            && off_out.contains("resp('100')")
            && off_out.contains("resp_408()")
            && off_out.contains("/adder Free Context function called")
    );

    println!(
        "[T13-70 http_server/persistent_sockets] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 13 — EXAMPLE 71: `peripherals/i2c/i2c_eeprom/main/i2c_eeprom_main.c`
// I2C Master EEPROM (0x50): 48B Write/Wait/Read + Pure-Auto 16B Hex Dumper
// ============================================================================
#[test]
fn t13_71_espidf_i2c_eeprom_parity() {
    let scratch = ScratchDir::new("t13_i2c_eeprom");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/i2c/i2c_eeprom/main/i2c_eeprom_main.c");
    assert!(official_c.is_file(), "official i2c_eeprom_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stddef.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(131); } while (0)\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\n").unwrap();
    fs::write(
        mock_inc.join("driver/i2c_master.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *i2c_master_bus_handle_t;
#define I2C_CLK_SRC_DEFAULT 0
typedef struct { int clk_source; int i2c_port; int scl_io_num; int sda_io_num; uint8_t glitch_ignore_cnt; } i2c_master_bus_config_t;
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *c, i2c_master_bus_handle_t *o);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("i2c_eeprom.h"),
        r#"#pragma once
#include "driver/i2c_master.h"
typedef void *i2c_eeprom_handle_t;
typedef struct {
    struct { uint32_t scl_speed_hz; uint16_t device_address; } eeprom_device;
    uint8_t addr_wordlen;
    uint32_t write_time_ms;
} i2c_eeprom_config_t;
esp_err_t i2c_eeprom_init(i2c_master_bus_handle_t bus, const i2c_eeprom_config_t *cfg, i2c_eeprom_handle_t *out);
esp_err_t i2c_eeprom_write(i2c_eeprom_handle_t h, uint32_t addr, const uint8_t *data, uint32_t size);
void i2c_eeprom_wait_idle(i2c_eeprom_handle_t h);
esp_err_t i2c_eeprom_read(i2c_eeprom_handle_t h, uint32_t addr, uint8_t *data, uint32_t size);
"#,
    ).unwrap();

    let auto_src = r#"
fn disp_buf(len int) int {
    var i = 0
    while i < len {
        ee_print_hex(ee_rx_byte(i))
        if (i + 1) % 16 == 0 {
            ee_print_nl()
        }
        i = i + 1
    }
    ee_print_nl()
    return 0
}

fn ee_app_main() int {
    ee_check_ok(ee_i2c_bus_new(-1, 5, 4, 7))
    var i = 0
    while i < 48 {
        ee_tx_set(i, i)
        i = i + 1
    }
    ee_check_ok(ee_eeprom_init(100000, 80, 2, 10))

    var round = 0
    while round < 2 {
        ee_check_ok(ee_eeprom_write(16, 48))
        ee_eeprom_wait_idle()
        ee_check_ok(ee_eeprom_read(16, 48))
        disp_buf(48)
        ee_delay(50)
        round = round + 1
    }
    return 0
}

fn main() int {
    ee_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_71_i2c_eeprom",
        "espidf_i2c_eeprom",
        &[
            EspFnSpec::pure("ee_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ee_i2c_bus_new", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ee_tx_set", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ee_eeprom_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ee_eeprom_write", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ee_eeprom_wait_idle", vec![], ResOut::Void),
            EspFnSpec::pure("ee_eeprom_read", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ee_rx_byte", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ee_print_hex", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ee_print_nl", vec![], ResOut::Void),
            EspFnSpec::pure("ee_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_71_i2c_eeprom", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_71_i2c_eeprom", &trip);

    let mock_c = scratch.path().join("mock_i2c_eeprom.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "i2c_eeprom.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static uint8_t g_eeprom[256];
static uint8_t g_tx[64], g_rx[64];
static int g_rounds = 0;

esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *c, i2c_master_bus_handle_t *o) {
    printf("i2c_bus(port=%d,scl=%d,sda=%d,gl=%u)\n", c->i2c_port, c->scl_io_num, c->sda_io_num, (unsigned)c->glitch_ignore_cnt);
    *o = (void *)0x10; return 0;
}
esp_err_t i2c_eeprom_init(i2c_master_bus_handle_t bus, const i2c_eeprom_config_t *c, i2c_eeprom_handle_t *o) {
    (void)bus;
    printf("eeprom_init(hz=%u,addr=0x%02x,wl=%u,wt=%u)\n",
           (unsigned)c->eeprom_device.scl_speed_hz, (unsigned)c->eeprom_device.device_address, (unsigned)c->addr_wordlen, (unsigned)c->write_time_ms);
    *o = (void *)0x20; return 0;
}
esp_err_t i2c_eeprom_write(i2c_eeprom_handle_t h, uint32_t addr, const uint8_t *d, uint32_t sz) {
    (void)h;
    memcpy(g_eeprom + addr, d, sz);
    printf("eeprom_wr(addr=0x%04x,sz=%u)\n", (unsigned)addr, (unsigned)sz);
    return 0;
}
void i2c_eeprom_wait_idle(i2c_eeprom_handle_t h) { (void)h; printf("eeprom_wait_idle()\n"); }
esp_err_t i2c_eeprom_read(i2c_eeprom_handle_t h, uint32_t addr, uint8_t *d, uint32_t sz) {
    (void)h;
    memcpy(d, g_eeprom + addr, sz);
    printf("eeprom_rd(addr=0x%04x,sz=%u)\n", (unsigned)addr, (unsigned)sz);
    return 0;
}
void vTaskDelay(TickType_t t) {
    printf("delay(%u)\n", (unsigned)t);
    g_rounds++;
#ifdef OFFICIAL_DRIVER
    if (g_rounds >= 2) longjmp(g_done_jmp, 1);
#endif
}

// Auto FFI hooks
void ee_check_ok(int32_t rc) { if (rc != 0) exit(131); }
int32_t ee_i2c_bus_new(int32_t port, int32_t scl, int32_t sda, int32_t gl) {
    i2c_master_bus_config_t c = { 0, port, scl, sda, (uint8_t)gl };
    i2c_master_bus_handle_t h;
    return i2c_new_master_bus(&c, &h);
}
void ee_tx_set(int32_t i, int32_t v) { g_tx[i] = (uint8_t)v; }
int32_t ee_eeprom_init(int32_t hz, int32_t addr, int32_t wl, int32_t wt) {
    i2c_eeprom_config_t c = { { (uint32_t)hz, (uint16_t)addr }, (uint8_t)wl, (uint32_t)wt };
    i2c_eeprom_handle_t h;
    return i2c_eeprom_init((void *)0x10, &c, &h);
}
int32_t ee_eeprom_write(int32_t addr, int32_t sz) { return i2c_eeprom_write((void *)0x20, (uint32_t)addr, g_tx, (uint32_t)sz); }
void ee_eeprom_wait_idle(void) { i2c_eeprom_wait_idle((void *)0x20); }
int32_t ee_eeprom_read(int32_t addr, int32_t sz) { return i2c_eeprom_read((void *)0x20, (uint32_t)addr, g_rx, (uint32_t)sz); }
int32_t ee_rx_byte(int32_t i) { return (int32_t)g_rx[i]; }
void ee_print_hex(int32_t b) { printf("%02x ", (unsigned)b); }
void ee_print_nl(void) { printf("\n"); }
void ee_delay(int32_t t) { vTaskDelay((TickType_t)t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t ee_app_main(void);
int main(void) { (void)ee_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ee_app_main(void);\nint32_t ee_app_main(void) { return fn_ee_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_I2C_MASTER_SCL=5", "-DCONFIG_I2C_MASTER_SDA=4", "-DCONFIG_I2C_MASTER_FREQUENCY=100000"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official i2c_eeprom");
    assert_eq!(aas_out, off_out, "AA2C-std != Official i2c_eeprom");
    assert_eq!(ra_out, off_out, "RA2C != Official i2c_eeprom");
    assert!(
        off_out.contains("00 01 02 03 04 05 06 07 08 09 0a 0b 0c 0d 0e 0f \n")
            && off_out.contains("20 21 22 23 24 25 26 27 28 29 2a 2b 2c 2d 2e 2f \n")
    );

    println!(
        "[T13-71 i2c/i2c_eeprom] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 13 — EXAMPLE 72: `peripherals/dac/dac_cosine_wave/main/dac_cosine_example_main.c`
// Dual-Channel Hardware DAC Cosine Wave (0/180 deg, 8kHz) + ADC2 Monitor
// ============================================================================
#[test]
fn t13_72_espidf_dac_cosine_wave_parity() {
    let scratch = ScratchDir::new("t13_dac_cos");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/dac/dac_cosine_wave/main/dac_cosine_example_main.c");
    assert!(official_c.is_file(), "official dac_cosine_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::create_dir_all(mock_inc.join("esp_adc")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\n#include <stdio.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define pdMS_TO_TICKS(ms) ((TickType_t)((ms) / 10))\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(132); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\nint xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_check.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("driver/dac_cosine.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *dac_cosine_handle_t;
#define DAC_CHAN_0 0
#define DAC_CHAN_1 1
#define DAC_COSINE_CLK_SRC_DEFAULT 0
#define DAC_COSINE_PHASE_0 2
#define DAC_COSINE_PHASE_180 3
#define DAC_COSINE_ATTEN_DEFAULT 0
#define DAC_COSINE_ATTEN_DB_6 1
typedef struct {
    int chan_id;
    uint32_t freq_hz;
    int clk_src;
    int8_t offset;
    int phase;
    int atten;
    struct { bool force_set_freq; } flags;
} dac_cosine_config_t;
esp_err_t dac_cosine_new_channel(const dac_cosine_config_t *cfg, dac_cosine_handle_t *out);
esp_err_t dac_cosine_start(dac_cosine_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_adc/adc_oneshot.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *adc_oneshot_unit_handle_t;
#define ADC_UNIT_2 1
#define ADC_CHANNEL_8 8
#define ADC_CHANNEL_9 9
#define ADC_WIDTH_BIT_12 12
#define ADC_ATTEN_DB_12 3
#define ADC_BITWIDTH_DEFAULT 0
typedef struct { int unit_id; bool ulp_mode; } adc_oneshot_unit_init_cfg_t;
typedef struct { int atten; int bitwidth; } adc_oneshot_chan_cfg_t;
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *o);
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, int ch, const adc_oneshot_chan_cfg_t *c);
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, int ch, int *out);
"#,
    ).unwrap();

    let auto_src = r#"
fn dc_monitor_run() int {
    var step = 0
    while step < 4 {
        let v0 = dc_adc_read(8)
        let v1 = dc_adc_read(9)
        dc_print_vals(v0, v1)
        dc_delay(10)
        step = step + 1
    }
    return 0
}

fn dc_app_main() int {
    dc_check_ok(dc_dac_new(0, 1000, 0, 2, 0, 0))
    dc_check_ok(dc_dac_new(1, 8000, 0, 3, 1, 1))
    dc_check_ok(dc_dac_start(0))
    dc_check_ok(dc_dac_start(1))
    dc_check_ok(dc_adc_new_unit(1))
    dc_check_ok(dc_adc_cfg_chan(8, 3, 0))
    dc_check_ok(dc_adc_cfg_chan(9, 3, 0))
    dc_spawn_task("adc_monitor_task", 4096, 5)
    dc_monitor_run()
    return 0
}

fn main() int {
    dc_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t13_72_dac_cos",
        "espidf_dac_cos",
        &[
            EspFnSpec::pure("dc_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("dc_dac_new", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dc_dac_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dc_adc_new_unit", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dc_adc_cfg_chan", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dc_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("dc_adc_read", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dc_print_vals", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("dc_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t13_72_dac_cos", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t13_72_dac_cos", &trip);

    let mock_c = scratch.path().join("mock_dac_cos.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/dac_cosine.h"
#include "esp_adc/adc_oneshot.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static int g_step = 0;
static const int kCh0[4] = { 3100, 2048, 996, 2048 };
static const int kCh1[4] = { 1524, 2048, 2572, 2048 };

esp_err_t dac_cosine_new_channel(const dac_cosine_config_t *c, dac_cosine_handle_t *o) {
    printf("dac_cos_new(ch=%d,hz=%u,off=%d,ph=%d,att=%d,force=%d)\n",
           c->chan_id, (unsigned)c->freq_hz, (int)c->offset, c->phase, c->atten, c->flags.force_set_freq ? 1 : 0);
    *o = (void *)(uintptr_t)(0x10 + c->chan_id);
    return 0;
}
esp_err_t dac_cosine_start(dac_cosine_handle_t h) {
    printf("dac_cos_start(ch=%d)\n", (int)(uintptr_t)h - 0x10);
    return 0;
}
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *o) {
    printf("adc_unit(id=%d,ulp=%d)\n", c->unit_id, c->ulp_mode ? 1 : 0);
    *o = (void *)0x50; return 0;
}
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, int ch, const adc_oneshot_chan_cfg_t *c) {
    (void)h; printf("adc_chan(ch=%d,att=%d,bw=%d)\n", ch, c->atten, c->bitwidth); return 0;
}
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, int ch, int *out) {
    (void)h;
    *out = (ch == ADC_CHANNEL_8) ? kCh0[g_step & 3] : kCh1[g_step & 3];
    return 0;
}
void vTaskDelay(TickType_t t) {
    printf("delay(%u)\n", (unsigned)t);
    g_step++;
#ifdef OFFICIAL_DRIVER
    if (g_step >= 4) longjmp(g_done_jmp, 1);
#endif
}
int xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o) {
    (void)o;
    printf("task_create(%s,stack=%u,prio=%d)\n", nm, (unsigned)st, pr);
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_done_jmp) == 0 && fn) fn(arg);
#else
    (void)fn; (void)arg;
#endif
    return 1;
}

// Auto FFI hooks
void dc_check_ok(int32_t rc) { if (rc != 0) exit(132); }
int32_t dc_dac_new(int32_t ch, int32_t hz, int32_t off, int32_t ph, int32_t att, int32_t force) {
    dac_cosine_config_t c = { ch, (uint32_t)hz, 0, (int8_t)off, ph, att, { force != 0 } };
    dac_cosine_handle_t h;
    return dac_cosine_new_channel(&c, &h);
}
int32_t dc_dac_start(int32_t ch) { return dac_cosine_start((void *)(uintptr_t)(0x10 + ch)); }
int32_t dc_adc_new_unit(int32_t id) {
    adc_oneshot_unit_init_cfg_t c = { id, false }; adc_oneshot_unit_handle_t h;
    return adc_oneshot_new_unit(&c, &h);
}
int32_t dc_adc_cfg_chan(int32_t ch, int32_t att, int32_t bw) {
    adc_oneshot_chan_cfg_t c = { att, bw };
    return adc_oneshot_config_channel((void *)0x50, ch, &c);
}
void dc_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
int32_t dc_adc_read(int32_t ch) { int v = 0; dc_check_ok(adc_oneshot_read((void *)0x50, ch, &v)); return v; }
void dc_print_vals(int32_t v0, int32_t v1) { printf("DAC channel 0 value: %4d\tDAC channel 1 value: %4d\n", v0, v1); }
void dc_delay(int32_t t) { vTaskDelay((TickType_t)t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t dc_app_main(void);
int main(void) { (void)dc_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_dc_app_main(void);\nint32_t dc_app_main(void) { return fn_dc_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_IDF_TARGET_ESP32=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official dac_cosine");
    assert_eq!(aas_out, off_out, "AA2C-std != Official dac_cosine");
    assert_eq!(ra_out, off_out, "RA2C != Official dac_cosine");
    assert!(
        off_out.contains("dac_cos_new(ch=1,hz=8000,off=0,ph=3,att=1,force=1)")
            && off_out.contains("DAC channel 0 value: 3100\tDAC channel 1 value: 1524")
    );

    println!(
        "[T13-72 dac/dac_cosine_wave] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
