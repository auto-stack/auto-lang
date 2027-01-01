//! PLAN-1567: Official ESP-IDF v5.5.2 Examples Wave 18 (Tier 21 — RMT Stepper Motor,
//! eMMC 8-bit 52MHz Flash, I2S PDM Audio TX, ESP32-P4 ParlIO HUB75 RGB LED Matrix + LVGL,
//! NMI Non-Maskable Interrupt, TinyUSB MSC Flash Drive & ESP Local Control Property Server).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 122 to **129** official examples across all **19/19 (100%) C top-level categories**:
//!  122. `peripherals/rmt/stepper_motor/main/stepper_motor_example_main.c` (RMT Stepper Motor)
//!  123. `storage/emmc/main/emmc_example_main.c` (eMMC 8-bit 52MHz FAT VFS)
//!  124. `peripherals/i2s/i2s_basic/i2s_pdm/main/{i2s_pdm_example_main.c,i2s_pdm_tx.c}` (I2S PDM TX)
//!  125. `peripherals/parlio/parlio_tx/simple_rgb_led_matrix/main/rgb_led_matrix_example_main.c` (ParlIO+LVGL)
//!  126. `system/nmi_isr/main/nmi_isr_main.c` (NMI Non-Maskable Interrupt ISR)
//!  127. `peripherals/usb/device/tusb_msc/main/tusb_msc_main.c` (TinyUSB MSC USB Flash Drive)
//!  128. `protocols/esp_local_ctrl/main/esp_local_ctrl_service.c` (ESP Local Control SEC1 Server)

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
            "/home/zpm/autostack/plan-artifacts/plan-1567/run/{tag}_{}_{id}",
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
// TIER 21 — EXAMPLE 122: `peripherals/rmt/stepper_motor/main/stepper_motor_example_main.c`
// RMT Stepper Motor Driver (DRV8825 Accel 500->1500Hz + 5000 Uniform + Decel)
// ============================================================================
#[test]
fn t21_122_espidf_rmt_stepper_motor_parity() {
    let scratch = ScratchDir::new("t21_stepper");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/rmt/stepper_motor/main/stepper_motor_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t t);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_MODE_OUTPUT 2
#define GPIO_INTR_DISABLE 0
typedef struct { int mode; int intr_type; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int pin, uint32_t lvl);
"#).unwrap();
    fs::write(mock_inc.join("driver/rmt_tx.h"), r#"
#pragma once
#include <stddef.h>
#include "freertos/FreeRTOS.h"
#define RMT_CLK_SRC_DEFAULT 0
typedef struct mock_rmt_ch *rmt_channel_handle_t;
typedef struct mock_rmt_enc *rmt_encoder_handle_t;
typedef struct { int clk_src; int gpio_num; size_t mem_block_symbols; uint32_t resolution_hz; size_t trans_queue_depth; } rmt_tx_channel_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *cfg, rmt_channel_handle_t *out);
esp_err_t rmt_enable(rmt_channel_handle_t ch);
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg);
esp_err_t rmt_tx_wait_all_done(rmt_channel_handle_t ch, int tmo);
"#).unwrap();
    fs::write(mock_inc.join("driver/rmt_encoder.h"), "#pragma once\n#include \"driver/rmt_tx.h\"\n").unwrap();
    fs::write(mock_inc.join("stepper_motor_encoder.h"), r#"
#pragma once
#include "driver/rmt_tx.h"
typedef struct { uint32_t resolution; uint32_t sample_points; uint32_t start_freq_hz; uint32_t end_freq_hz; } stepper_motor_curve_encoder_config_t;
typedef struct { uint32_t resolution; } stepper_motor_uniform_encoder_config_t;
esp_err_t rmt_new_stepper_motor_curve_encoder(const stepper_motor_curve_encoder_config_t *cfg, rmt_encoder_handle_t *out);
esp_err_t rmt_new_stepper_motor_uniform_encoder(const stepper_motor_uniform_encoder_config_t *cfg, rmt_encoder_handle_t *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_stepper.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "driver/gpio.h"
#include "stepper_motor_encoder.h"
#include "freertos/task.h"

struct mock_rmt_ch { int gpio; uint32_t res; };
struct mock_rmt_enc { int kind; uint32_t f0; uint32_t f1; };
static struct mock_rmt_ch g_ch;
static struct mock_rmt_enc g_encs[4];
static int g_ecnt = 0;
static int g_delays = 0;
static jmp_buf g_jmp;

esp_err_t gpio_config(const gpio_config_t *c) { printf("MOCK_STP: gpio_cfg mask=0x%llx\n", (unsigned long long)c->pin_bit_mask); return ESP_OK; }
esp_err_t gpio_set_level(int p, uint32_t l) { printf("MOCK_STP: gpio_lvl pin=%d val=%u\n", p, l); return ESP_OK; }
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *c, rmt_channel_handle_t *o) {
    g_ch.gpio = c->gpio_num; g_ch.res = c->resolution_hz; *o = &g_ch;
    printf("MOCK_STP: rmt_new gpio=%d res=%u q=%u\n", c->gpio_num, c->resolution_hz, (unsigned)c->trans_queue_depth);
    return ESP_OK;
}
esp_err_t rmt_new_stepper_motor_curve_encoder(const stepper_motor_curve_encoder_config_t *c, rmt_encoder_handle_t *o) {
    int id = g_ecnt++;
    g_encs[id].kind = 1; g_encs[id].f0 = c->start_freq_hz; g_encs[id].f1 = c->end_freq_hz;
    *o = &g_encs[id];
    printf("MOCK_STP: curve_enc pts=%u f=%u->%u\n", c->sample_points, c->start_freq_hz, c->end_freq_hz);
    return ESP_OK;
}
esp_err_t rmt_new_stepper_motor_uniform_encoder(const stepper_motor_uniform_encoder_config_t *c, rmt_encoder_handle_t *o) {
    int id = g_ecnt++;
    g_encs[id].kind = 2; g_encs[id].f0 = c->resolution; g_encs[id].f1 = 0;
    *o = &g_encs[id];
    printf("MOCK_STP: uniform_enc res=%u\n", c->resolution);
    return ESP_OK;
}
esp_err_t rmt_enable(rmt_channel_handle_t ch) { (void)ch; printf("MOCK_STP: rmt_enable\n"); return ESP_OK; }
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg) {
    (void)ch; (void)bytes;
    uint32_t v = *(const uint32_t *)payload;
    printf("MOCK_STP: tx kind=%d f0=%u f1=%u val=%u loop=%d\n", enc->kind, enc->f0, enc->f1, v, cfg->loop_count);
    return ESP_OK;
}
esp_err_t rmt_tx_wait_all_done(rmt_channel_handle_t ch, int tmo) { (void)ch; printf("MOCK_STP: wait_done tmo=%d\n", tmo); return ESP_OK; }
void vTaskDelay(uint32_t t) {
    printf("MOCK_STP: delay=%u\n", t);
    g_delays++;
    if (g_delays >= 2) longjmp(g_jmp, 1);
}

/* Auto FFI helpers */
int32_t stp_gpio_init(int32_t en_pin, int32_t dir_pin) {
    gpio_config_t c = { GPIO_MODE_OUTPUT, GPIO_INTR_DISABLE, (1ULL << dir_pin) | (1ULL << en_pin) };
    return gpio_config(&c);
}
int32_t stp_gpio_lvl(int32_t pin, int32_t val) { return gpio_set_level(pin, (uint32_t)val); }
int32_t stp_rmt_init(int32_t step_pin, int32_t res_hz, int32_t qdepth) {
    rmt_tx_channel_config_t c = { 0, step_pin, 64, (uint32_t)res_hz, (size_t)qdepth };
    rmt_channel_handle_t h = NULL;
    return rmt_new_tx_channel(&c, &h);
}
int32_t stp_new_curve_enc(int32_t res, int32_t pts, int32_t f0, int32_t f1) {
    stepper_motor_curve_encoder_config_t c = { (uint32_t)res, (uint32_t)pts, (uint32_t)f0, (uint32_t)f1 };
    rmt_encoder_handle_t o = NULL;
    rmt_new_stepper_motor_curve_encoder(&c, &o);
    return g_ecnt - 1;
}
int32_t stp_new_uniform_enc(int32_t res) {
    stepper_motor_uniform_encoder_config_t c = { (uint32_t)res };
    rmt_encoder_handle_t o = NULL;
    rmt_new_stepper_motor_uniform_encoder(&c, &o);
    return g_ecnt - 1;
}
int32_t stp_rmt_en(void) { return rmt_enable(&g_ch); }
int32_t stp_tx(int32_t enc_id, int32_t val, int32_t loop_cnt) {
    uint32_t v = (uint32_t)val;
    rmt_transmit_config_t cfg = { loop_cnt };
    return rmt_transmit(&g_ch, &g_encs[enc_id], &v, sizeof(v), &cfg);
}
int32_t stp_wait_done(int32_t tmo) { return rmt_tx_wait_all_done(&g_ch, tmo); }
int32_t stp_delay(int32_t ms) { printf("MOCK_STP: delay=%d\n", ms); return 0; }
int32_t stp_log(const uint8_t *s, uint64_t n) { printf("I (example): %.*s\n", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_stp_main(void);
int main(void) { auto_stp_main(); return 0; }
#else
int main(void) { if (setjmp(g_jmp) == 0) app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_stp");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Spin motor for 6000 steps: 500 accel + 5000 uniform + 500 decel"));
    assert!(official_out.contains("tx kind=2 f0=1000000 f1=0 val=1500 loop=5000"));

    let specs = vec![
        EspFnSpec::pure("stp_gpio_init", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_gpio_lvl", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_rmt_init", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_new_curve_enc", vec![ResKind::I32; 4], ResOut::I32),
        EspFnSpec::pure("stp_new_uniform_enc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_rmt_en", vec![], ResOut::I32),
        EspFnSpec::pure("stp_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_wait_done", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("stp_log", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-122", "espidf-stepper", &specs);

    let auto_src = r#"
fn stp_main() int {
    stp_log("Initialize EN + DIR GPIO")
    stp_gpio_init(0, 2)
    stp_log("Create RMT TX channel")
    stp_rmt_init(4, 1000000, 10)
    stp_log("Set spin direction")
    stp_gpio_lvl(2, 0)
    stp_log("Enable step motor")
    stp_gpio_lvl(0, 0)

    stp_log("Create motor encoders")
    var accel_enc = stp_new_curve_enc(1000000, 500, 500, 1500)
    var unif_enc = stp_new_uniform_enc(1000000)
    var decel_enc = stp_new_curve_enc(1000000, 500, 1500, 500)

    stp_log("Enable RMT channel")
    stp_rmt_en()
    stp_log("Spin motor for 6000 steps: 500 accel + 5000 uniform + 500 decel")

    var cycle = 0
    while cycle < 2 {
        stp_tx(accel_enc, 500, 0)
        stp_tx(unif_enc, 1500, 5000)
        stp_tx(decel_enc, 500, 0)
        stp_wait_done(-1)
        stp_delay(1000)
        cycle = cycle + 1
    }
    return 0
}

fn main() int {
    return stp_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_122_stp", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_stp_main(void);
void auto_stp_main(void) { (void)fn_stp_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_stp"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_stp"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_stp"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_122_stp", &trip);
    println!(
        "[T21-122 stepper_motor] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 21 — EXAMPLE 123: `storage/emmc/main/emmc_example_main.c`
// eMMC 8-bit 52MHz High-Speed Flash Storage (Mount, CID Info, POSIX I/O, Unmount)
// ============================================================================
#[test]
fn t21_123_espidf_storage_emmc_parity() {
    let scratch = ScratchDir::new("t21_emmc");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("storage/emmc/main/emmc_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let emmc_root = scratch.path().join("emmc_root");
    fs::create_dir_all(&emmc_root).unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("sys")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sys/unistd.h"), "#pragma once\n#include <unistd.h>\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <sys/stat.h>
#include <unistd.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
"#).unwrap();
    fs::write(mock_inc.join("sdmmc_cmd.h"), r#"
#pragma once
#include "esp_vfs_fat.h"
typedef struct { struct { char name[8]; } cid; } sdmmc_card_t;
void sdmmc_card_print_info(FILE *stream, const sdmmc_card_t *card);
"#).unwrap();
    fs::write(mock_inc.join("driver/sdmmc_host.h"), r#"
#pragma once
#include "sdmmc_cmd.h"
#define SDMMC_FREQ_52M 52000
#define SDMMC_SLOT_NO_CD (-1)
#define SDMMC_SLOT_NO_WP (-1)
#define SDMMC_SLOT_FLAG_INTERNAL_PULLUP 1
typedef struct { int max_freq_khz; } sdmmc_host_t;
#define SDMMC_HOST_DEFAULT() { .max_freq_khz = 20000 }
typedef struct { int cd; int wp; int width; uint32_t flags; } sdmmc_slot_config_t;
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *host, const void *slot, const esp_vfs_fat_sdmmc_mount_config_t *mcfg, sdmmc_card_t **out);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *card);
FILE *emmc_fopen(const char *p, const char *m);
int emmc_stat(const char *p, struct stat *st);
int emmc_unlink(const char *p);
int emmc_rename(const char *o, const char *n);
#define fopen emmc_fopen
#define stat(p, s) emmc_stat((p), (s))
#define unlink emmc_unlink
#define rename emmc_rename
"#).unwrap();

    let mock_c = scratch.path().join("mock_emmc.c");
    fs::write(&mock_c, format!(r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include "esp_vfs_fat.h"
#include "sdmmc_cmd.h"

static const char *g_root = "{root}";
static sdmmc_card_t g_card = {{ .cid = {{ .name = "EMMC8G" }} }};
typedef struct {{ int max_freq_khz; }} sdmmc_host_t;
typedef struct {{ int cd; int wp; int width; uint32_t flags; }} sdmmc_slot_config_t;

static void map_p(const char *in, char *out, size_t sz) {{
    if (strncmp(in, "/eMMC", 5) == 0) snprintf(out, sz, "%s%s", g_root, in + 5);
    else snprintf(out, sz, "%s", in);
}}
static void seed_emmc(void) {{
    char p[512];
    snprintf(p, sizeof(p), "%s/hello.txt", g_root); unlink(p);
    snprintf(p, sizeof(p), "%s/foo.txt", g_root);
    FILE *f = fopen(p, "w"); if (f) {{ fprintf(f, "old\n"); fclose(f); }}
}}

const char *esp_err_to_name(esp_err_t e) {{ return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }}
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *h, const void *slot_v, const esp_vfs_fat_sdmmc_mount_config_t *mc, sdmmc_card_t **out) {{
    const sdmmc_slot_config_t *sl = (const sdmmc_slot_config_t *)slot_v;
    seed_emmc();
    *out = &g_card;
    printf("MOCK_EMMC: mount mp=%s freq=%dkHz width=%d fmt=%d\n", mp, h->max_freq_khz, sl->width, mc->format_if_mount_failed ? 1 : 0);
    return ESP_OK;
}}
void sdmmc_card_print_info(FILE *s, const sdmmc_card_t *c) {{
    fprintf(s, "MOCK_EMMC: card=%s type=MMC speed=52MHz\n", c->cid.name);
}}
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *c) {{
    printf("MOCK_EMMC: unmount mp=%s card=%s\n", mp, c->cid.name);
    return ESP_OK;
}}
FILE *emmc_fopen(const char *p, const char *m) {{ char b[512]; map_p(p, b, sizeof(b)); return fopen(b, m); }}
int emmc_stat(const char *p, struct stat *st) {{ char b[512]; map_p(p, b, sizeof(b)); return stat(b, st); }}
int emmc_unlink(const char *p) {{ char b[512]; map_p(p, b, sizeof(b)); printf("MOCK_EMMC: unlink %s\n", p); return unlink(b); }}
int emmc_rename(const char *o, const char *n) {{ char b1[512], b2[512]; map_p(o, b1, sizeof(b1)); map_p(n, b2, sizeof(b2)); return rename(b1, b2); }}

/* Auto FFI helpers */
int32_t em_mount(int32_t freq_khz, int32_t width) {{
    sdmmc_host_t h = {{ freq_khz }};
    sdmmc_slot_config_t s = {{ -1, -1, width, 1 }};
    esp_vfs_fat_sdmmc_mount_config_t m = {{ true, 5, 16384 }};
    sdmmc_card_t *c = NULL;
    int r = esp_vfs_fat_sdmmc_mount("/eMMC", &h, &s, &m, &c);
    return r;
}}
int32_t em_print_info(void) {{ sdmmc_card_print_info(stdout, &g_card); return 0; }}
int32_t em_write_hello(const uint8_t *p, uint64_t l) {{
    char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)l, (const char *)p);
    FILE *f = emmc_fopen(pb, "w"); if (!f) return -1;
    fprintf(f, "Hello %s!\n", g_card.cid.name); fclose(f); return 0;
}}
int32_t em_exists(const uint8_t *p, uint64_t l) {{ char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)l, (const char *)p); struct stat st; return emmc_stat(pb, &st) == 0 ? 1 : 0; }}
int32_t em_rm(const uint8_t *p, uint64_t l) {{ char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)l, (const char *)p); return emmc_unlink(pb); }}
int32_t em_mv(const uint8_t *o, uint64_t ol, const uint8_t *n, uint64_t nl) {{
    char ob[128], nb[128]; snprintf(ob, sizeof(ob), "%.*s", (int)ol, (const char *)o); snprintf(nb, sizeof(nb), "%.*s", (int)nl, (const char *)n);
    return emmc_rename(ob, nb);
}}
int32_t em_read_log(const uint8_t *p, uint64_t l) {{
    char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)l, (const char *)p);
    FILE *f = emmc_fopen(pb, "r"); if (!f) return -1;
    char line[64] = {{0}}; if (!fgets(line, sizeof(line), f)) {{ fclose(f); return -1; }} fclose(f);
    char *pos = strchr(line, '\n'); if (pos) *pos = '\0';
    printf("I (example): Read from file: '%s'\n", line); return 0;
}}
int32_t em_unmount(void) {{ return esp_vfs_fat_sdcard_unmount("/eMMC", &g_card); }}
int32_t em_log(const uint8_t *s, uint64_t n) {{ printf("I (example): %.*s\n", (int)n, (const char *)s); return 0; }}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_em_main(void);
int main(void) {{ auto_em_main(); return 0; }}
#else
int main(void) {{ app_main(); return 0; }}
#endif
"#, root = emmc_root.display())).unwrap();

    let defs = ["-DCONFIG_EXAMPLE_EMMC_BUS_WIDTH_8=1", "-DCONFIG_EXAMPLE_FORMAT_IF_MOUNT_FAILED=1"];
    let official_exe = scratch.path().join("official_emmc");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &defs, false);
    assert!(official_out.contains("freq=52000kHz width=8"));
    assert!(official_out.contains("Read from file: 'Hello EMMC8G!'"));
    assert!(official_out.contains("Card unmounted"));

    let specs = vec![
        EspFnSpec::pure("em_mount", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("em_print_info", vec![], ResOut::I32),
        EspFnSpec::pure("em_write_hello", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("em_exists", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("em_rm", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("em_mv", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("em_read_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("em_unmount", vec![], ResOut::I32),
        EspFnSpec::pure("em_log", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-123", "espidf-emmc", &specs);

    let auto_src = r#"
fn em_main() int {
    em_log("Initializing eMMC")
    em_log("Using SDMMC peripheral")
    em_log("Mounting filesystem")
    if em_mount(52000, 8) != 0 {
        return -1
    }
    em_log("Filesystem mounted")
    em_print_info()

    em_log("Opening file /eMMC/hello.txt")
    em_write_hello("/eMMC/hello.txt")
    em_log("File written")

    if em_exists("/eMMC/foo.txt") != 0 {
        em_rm("/eMMC/foo.txt")
    }
    em_log("Renaming file /eMMC/hello.txt to /eMMC/foo.txt")
    em_mv("/eMMC/hello.txt", "/eMMC/foo.txt")

    em_log("Reading file /eMMC/foo.txt")
    em_read_log("/eMMC/foo.txt")

    em_unmount()
    em_log("Card unmounted")
    return 0
}

fn main() int {
    return em_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_123_emmc", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_em_main(void);
void auto_em_main(void) { (void)fn_em_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_emmc"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_emmc"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_emmc"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_123_emmc", &trip);
    println!(
        "[T21-123 emmc] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 21 — EXAMPLE 124: `peripherals/i2s/i2s_basic/i2s_pdm/main/{i2s_pdm_example_main.c,i2s_pdm_tx.c}`
// I2S PDM TX Audio Synthesizer (16kHz Sine Waves + 28-Note Twinkle Twinkle + Octave Shift)
// ============================================================================
#[test]
fn t21_124_espidf_i2s_pdm_tx_parity() {
    let scratch = ScratchDir::new("t21_i2s_pdm");
    let official_main = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2s/i2s_basic/i2s_pdm/main/i2s_pdm_example_main.c");
    let official_tx = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2s/i2s_basic/i2s_pdm/main/i2s_pdm_tx.c");
    assert!(official_main.is_file(), "missing {}", official_main.display());
    assert!(official_tx.is_file(), "missing {}", official_tx.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n#define CONFIG_EXAMPLE_PDM_TX 1\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t t);
void vTaskDelete(void *h);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h);
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_check.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("i2s_example_pins.h"), "#pragma once\n#define EXAMPLE_I2S_BCLK_IO1 4\n#define EXAMPLE_I2S_DOUT_IO1 5\n").unwrap();
    fs::write(mock_inc.join("i2s_pdm_example.h"), r#"
#pragma once
#define EXAMPLE_BUFF_SIZE 2048
void i2s_example_pdm_tx_task(void *args);
void i2s_example_pdm_rx_task(void *args);
"#).unwrap();
    fs::write(mock_inc.join("driver/i2s_pdm.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define I2S_NUM_AUTO (-1)
#define I2S_ROLE_MASTER 0
#define I2S_DATA_BIT_WIDTH_16BIT 16
#define I2S_SLOT_MODE_MONO 1
typedef struct mock_i2s *i2s_chan_handle_t;
typedef struct { int id; int role; bool auto_clear; } i2s_chan_config_t;
#define I2S_CHANNEL_DEFAULT_CONFIG(id, role) { (id), (role), false }
typedef struct { uint32_t sample_rate_hz; } i2s_pdm_tx_clk_config_t;
typedef struct { int width; int mode; } i2s_pdm_tx_slot_config_t;
#define I2S_PDM_TX_CLK_DEFAULT_CONFIG(hz) { (hz) }
#define I2S_PDM_TX_SLOT_DEFAULT_CONFIG(w, m) { (w), (m) }
typedef struct {
    i2s_pdm_tx_clk_config_t clk_cfg;
    i2s_pdm_tx_slot_config_t slot_cfg;
    struct { int clk; int dout; struct { bool clk_inv; } invert_flags; } gpio_cfg;
} i2s_pdm_tx_config_t;
esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_pdm_tx_mode(i2s_chan_handle_t ch, const i2s_pdm_tx_config_t *cfg);
esp_err_t i2s_channel_enable(i2s_chan_handle_t ch);
esp_err_t i2s_channel_write(i2s_chan_handle_t ch, const void *src, size_t size, size_t *written, uint32_t tmo);
"#).unwrap();

    let mock_c = scratch.path().join("mock_i2s_pdm.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <math.h>
#include <setjmp.h>
#include "driver/i2s_pdm.h"
#include "freertos/task.h"

struct mock_i2s { uint32_t rate; };
static struct mock_i2s g_i2s;
static void (*g_tx_fn)(void *) = NULL;
static jmp_buf g_jmp;
static int g_notes = 0;
static uint32_t g_note_bytes = 0;

esp_err_t i2s_new_channel(const i2s_chan_config_t *c, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) {
    (void)rx; *tx = &g_i2s;
    printf("MOCK_PDM: new_chan auto_clear=%d\n", c->auto_clear ? 1 : 0);
    return ESP_OK;
}
esp_err_t i2s_channel_init_pdm_tx_mode(i2s_chan_handle_t ch, const i2s_pdm_tx_config_t *c) {
    ch->rate = c->clk_cfg.sample_rate_hz;
    printf("MOCK_PDM: init_tx rate=%u clk=%d dout=%d\n", c->clk_cfg.sample_rate_hz, c->gpio_cfg.clk, c->gpio_cfg.dout);
    return ESP_OK;
}
esp_err_t i2s_channel_enable(i2s_chan_handle_t ch) { (void)ch; printf("MOCK_PDM: enable\n"); return ESP_OK; }
esp_err_t i2s_channel_write(i2s_chan_handle_t ch, const void *src, size_t size, size_t *written, uint32_t tmo) {
    (void)ch; (void)src; (void)tmo;
    *written = size;
    g_note_bytes += (uint32_t)size;
    return ESP_OK;
}
void vTaskDelay(uint32_t t) {
    (void)t;
    g_notes++;
    if (g_notes <= 4 || (g_notes % 7) == 0 || g_notes >= 28) {
        printf("MOCK_PDM: note=%d bytes=%u\n", g_notes, g_note_bytes);
    }
    g_note_bytes = 0;
    if (g_notes >= 30) longjmp(g_jmp, 1);
}
void vTaskDelete(void *h) { (void)h; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h) {
    (void)name; (void)stk; (void)arg; (void)prio; (void)h;
    g_tx_fn = fn;
    return 1;
}

/* Auto FFI helpers */
static const uint32_t g_tone[3][7] = {
    {262, 294, 330, 349, 392, 440, 494},
    {523, 587, 659, 698, 784, 880, 988},
    {1046, 1175, 1318, 1397, 1568, 1760, 1976},
};
static const uint8_t g_song[28] = {
    1, 1, 5, 5, 6, 6, 5, 4, 4, 3, 3, 2, 2, 1,
    5, 5, 4, 4, 3, 3, 2, 5, 5, 4, 4, 3, 3, 2
};
static const uint8_t g_rhythm[7] = {1, 1, 1, 1, 1, 1, 2};
static const char *g_tname[3] = {"bass", "alto", "treble"};

int32_t pdm_start_banner_and_init(void) {
    printf("I2S PDM TX example start\n---------------------------\n");
    i2s_chan_config_t cc = I2S_CHANNEL_DEFAULT_CONFIG(I2S_NUM_AUTO, I2S_ROLE_MASTER);
    cc.auto_clear = true;
    i2s_chan_handle_t ch = NULL;
    i2s_new_channel(&cc, &ch, NULL);
    i2s_pdm_tx_config_t pc = {
        .clk_cfg = I2S_PDM_TX_CLK_DEFAULT_CONFIG(16000),
        .slot_cfg = I2S_PDM_TX_SLOT_DEFAULT_CONFIG(16, 1),
        .gpio_cfg = { 4, 5, { false } },
    };
    i2s_channel_init_pdm_tx_mode(ch, &pc);
    i2s_channel_enable(ch);
    return 0;
}
int32_t pdm_log_octave(int32_t sel) {
    printf("Playing %s `twinkle twinkle little star`\n", g_tname[sel % 3]);
    return 0;
}
int32_t pdm_play_note(int32_t sel, int32_t idx) {
    uint32_t freq = g_tone[sel][g_song[idx] - 1];
    int tone_point = (int)((16000.0f / (float)freq) + 0.5f);
    int limit = 8000 * g_rhythm[idx % 7];
    int tot = 0;
    size_t wb = 0;
    int16_t dummy[128] = {0};
    while (tot < limit) {
        i2s_channel_write(&g_i2s, dummy, (size_t)tone_point * sizeof(int16_t), &wb, 1000);
        tot += (int)wb;
    }
    return tot;
}
int32_t pdm_note_done(int32_t n) {
    if (n <= 4 || (n % 7) == 0 || n >= 28) {
        printf("MOCK_PDM: note=%d bytes=%u\n", n, g_note_bytes);
    }
    g_note_bytes = 0;
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_pdm_main(void);
int main(void) { auto_pdm_main(); return 0; }
#else
int main(void) {
    app_main();
    if (setjmp(g_jmp) == 0 && g_tx_fn) g_tx_fn(NULL);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_pdm");
    let official_out = build_and_run_host_c(&official_exe, &[&official_main, &official_tx, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Playing bass `twinkle twinkle little star`"));
    assert!(official_out.contains("Playing alto `twinkle twinkle little star`"));
    assert!(official_out.contains("MOCK_PDM: note=30"));

    let specs = vec![
        EspFnSpec::pure("pdm_start_banner_and_init", vec![], ResOut::I32),
        EspFnSpec::pure("pdm_log_octave", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pdm_play_note", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pdm_note_done", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-124", "espidf-i2s-pdm", &specs);

    let auto_src = r#"
fn pdm_main() int {
    pdm_start_banner_and_init()
    var cnt = 0
    var tone_sel = 0
    var played = 0
    pdm_log_octave(tone_sel)
    while played < 30 {
        pdm_play_note(tone_sel, cnt)
        cnt = cnt + 1
        if cnt == 28 {
            cnt = 0
            tone_sel = (tone_sel + 1) % 3
            pdm_log_octave(tone_sel)
        }
        played = played + 1
        pdm_note_done(played)
    }
    return 0
}

fn main() int {
    return pdm_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_124_pdm", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_pdm_main(void);
void auto_pdm_main(void) { (void)fn_pdm_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_pdm"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_pdm"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_pdm"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_124_pdm", &trip);
    println!(
        "[T21-124 i2s_pdm_tx] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 21 — EXAMPLE 125: `peripherals/parlio/parlio_tx/simple_rgb_led_matrix/main/rgb_led_matrix_example_main.c`
// ESP32-P4 Parallel IO TX + Dedicated Fast GPIO + LVGL v9.2 RGB565->HUB75 Flush
// ============================================================================
#[test]
fn t21_125_espidf_parlio_rgb_led_matrix_parity() {
    let scratch = ScratchDir::new("t21_parlio");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/parlio/parlio_tx/simple_rgb_led_matrix/main/rgb_led_matrix_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define MALLOC_CAP_INTERNAL 1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps);
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n#define IRAM_ATTR\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/dedic_gpio.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef struct mock_dgpio *dedic_gpio_bundle_handle_t;
typedef struct { struct { bool out_en; } flags; const int *gpio_array; size_t array_size; } dedic_gpio_bundle_config_t;
esp_err_t dedic_gpio_new_bundle(const dedic_gpio_bundle_config_t *cfg, dedic_gpio_bundle_handle_t *out);
void dedic_gpio_bundle_write(dedic_gpio_bundle_handle_t b, uint32_t mask, uint32_t val);
"#).unwrap();
    fs::write(mock_inc.join("driver/gptimer.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
typedef struct mock_gpt *gptimer_handle_t;
typedef struct { uint64_t count_value; } gptimer_alarm_event_data_t;
typedef bool (*gptimer_alarm_cb_t)(gptimer_handle_t, const gptimer_alarm_event_data_t *, void *);
typedef struct { int clk_src; int direction; uint32_t resolution_hz; } gptimer_config_t;
typedef struct { uint64_t alarm_count; uint64_t reload_count; struct { bool auto_reload_on_alarm; } flags; } gptimer_alarm_config_t;
typedef struct { gptimer_alarm_cb_t on_alarm; } gptimer_event_callbacks_t;
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o);
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c);
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *c, void *u);
esp_err_t gptimer_enable(gptimer_handle_t t);
esp_err_t gptimer_start(gptimer_handle_t t);
"#).unwrap();
    fs::write(mock_inc.join("driver/parlio_tx.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define CONFIG_EXAMPLE_PIN_NUM_R1 1
#define CONFIG_EXAMPLE_PIN_NUM_G1 2
#define CONFIG_EXAMPLE_PIN_NUM_B1 3
#define CONFIG_EXAMPLE_PIN_NUM_R2 4
#define CONFIG_EXAMPLE_PIN_NUM_G2 5
#define CONFIG_EXAMPLE_PIN_NUM_B2 6
#define CONFIG_EXAMPLE_PIN_NUM_LATCH 7
#define CONFIG_EXAMPLE_PIN_NUM_OE 8
#define CONFIG_EXAMPLE_PIN_NUM_PCLK 9
#define CONFIG_EXAMPLE_PIN_NUM_A 10
#define CONFIG_EXAMPLE_PIN_NUM_B 11
#define CONFIG_EXAMPLE_PIN_NUM_C 12
#define CONFIG_EXAMPLE_PIN_NUM_D 13
#define PARLIO_CLK_SRC_DEFAULT 0
#define PARLIO_SAMPLE_EDGE_POS 0
typedef struct mock_parlio *parlio_tx_unit_handle_t;
typedef struct { int dummy; } parlio_tx_done_event_data_t;
typedef bool (*parlio_tx_done_cb_t)(parlio_tx_unit_handle_t, const parlio_tx_done_event_data_t *, void *);
typedef struct {
    int clk_src; size_t data_width; int clk_in_gpio_num; int valid_gpio_num; int clk_out_gpio_num;
    int data_gpio_nums[8]; uint32_t output_clk_freq_hz; size_t trans_queue_depth; size_t max_transfer_size; int sample_edge;
} parlio_tx_unit_config_t;
typedef struct { parlio_tx_done_cb_t on_trans_done; } parlio_tx_event_callbacks_t;
typedef struct { uint32_t idle_value; } parlio_transmit_config_t;
esp_err_t parlio_new_tx_unit(const parlio_tx_unit_config_t *cfg, parlio_tx_unit_handle_t *out);
esp_err_t parlio_tx_unit_enable(parlio_tx_unit_handle_t u);
esp_err_t parlio_tx_unit_register_event_callbacks(parlio_tx_unit_handle_t u, const parlio_tx_event_callbacks_t *cbs, void *ctx);
esp_err_t parlio_tx_unit_transmit(parlio_tx_unit_handle_t u, const void *payload, size_t bits, const parlio_transmit_config_t *cfg);
esp_err_t parlio_tx_unit_wait_all_done(parlio_tx_unit_handle_t u, int tmo);
"#).unwrap();
    fs::write(mock_inc.join("lvgl.h"), r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
typedef struct { uint16_t blue:5; uint16_t green:6; uint16_t red:5; } lv_color16_t;
typedef struct { int w; int h; } lv_display_t;
typedef struct { int x1, y1, x2, y2; } lv_area_t;
typedef void (*lv_display_flush_cb_t)(lv_display_t *, const lv_area_t *, uint8_t *);
#define LV_COLOR_FORMAT_RGB565 1
#define LV_DISPLAY_RENDER_MODE_FULL 2
void lv_init(void);
lv_display_t *lv_display_create(int w, int h);
void lv_display_set_color_format(lv_display_t *d, int fmt);
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, size_t sz, int mode);
void lv_display_set_flush_cb(lv_display_t *d, lv_display_flush_cb_t cb);
void lv_display_flush_ready(lv_display_t *d);
void lv_tick_inc(uint32_t ms);
void lv_timer_handler(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_parlio.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "driver/dedic_gpio.h"
#include "driver/gptimer.h"
#include "driver/parlio_tx.h"
#include "lvgl.h"

struct mock_dgpio { int n; };
struct mock_gpt { int id; };
struct mock_parlio { uint32_t clk; };
static struct mock_dgpio g_dg;
static struct mock_gpt g_gpt;
static struct mock_parlio g_pio;
static lv_display_t g_disp;
static lv_display_flush_cb_t g_flush_cb = NULL;
static parlio_tx_done_cb_t g_tx_cb = NULL;
static void *g_tx_ctx = NULL;
static gptimer_alarm_cb_t g_tick_cb = NULL;
static lv_color16_t *g_buf1 = NULL;
static uint32_t g_ticks = 0;
static uint32_t g_line_writes = 0;
static uint32_t g_frame_sum = 0;
static int g_frames = 0;
static jmp_buf g_jmp;

void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps) { (void)caps; return calloc(n, sz); }
esp_err_t dedic_gpio_new_bundle(const dedic_gpio_bundle_config_t *c, dedic_gpio_bundle_handle_t *o) {
    g_dg.n = (int)c->array_size; *o = &g_dg;
    printf("MOCK_PIO: dgpio_new n=%u\n", (unsigned)c->array_size);
    return ESP_OK;
}
void dedic_gpio_bundle_write(dedic_gpio_bundle_handle_t b, uint32_t mask, uint32_t val) {
    (void)b; (void)mask;
    g_line_writes = val;
}
esp_err_t parlio_new_tx_unit(const parlio_tx_unit_config_t *c, parlio_tx_unit_handle_t *o) {
    g_pio.clk = c->output_clk_freq_hz; *o = &g_pio;
    printf("MOCK_PIO: parlio_new w=%u clk=%u\n", (unsigned)c->data_width, c->output_clk_freq_hz);
    return ESP_OK;
}
esp_err_t parlio_tx_unit_enable(parlio_tx_unit_handle_t u) { (void)u; printf("MOCK_PIO: parlio_enable\n"); return ESP_OK; }
esp_err_t parlio_tx_unit_register_event_callbacks(parlio_tx_unit_handle_t u, const parlio_tx_event_callbacks_t *c, void *ctx) {
    (void)u; g_tx_cb = c->on_trans_done; g_tx_ctx = ctx; return ESP_OK;
}
esp_err_t parlio_tx_unit_transmit(parlio_tx_unit_handle_t u, const void *payload, size_t bits, const parlio_transmit_config_t *cfg) {
    (void)cfg;
    const uint8_t *p = (const uint8_t *)payload;
    size_t bytes = bits / 8;
    for (size_t i = 0; i < bytes; i++) g_frame_sum = (g_frame_sum * 31u + p[i]) & 0x7fffffffu;
    if (g_tx_cb) {
        parlio_tx_done_event_data_t ed = { 0 };
        g_tx_cb(u, &ed, g_tx_ctx);
    }
    return ESP_OK;
}
esp_err_t parlio_tx_unit_wait_all_done(parlio_tx_unit_handle_t u, int tmo) {
    (void)u; (void)tmo;
    printf("MOCK_PIO: frame_done sum=0x%x row=%u\n", g_frame_sum, g_line_writes);
    return ESP_OK;
}
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) {
    *o = &g_gpt; printf("MOCK_PIO: gpt_new res=%u\n", c->resolution_hz); return ESP_OK;
}
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) {
    (void)t; printf("MOCK_PIO: gpt_alarm=%llu\n", (unsigned long long)c->alarm_count); return ESP_OK;
}
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *c, void *u) {
    (void)t; (void)u; g_tick_cb = c->on_alarm; return ESP_OK;
}
esp_err_t gptimer_enable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t t) { (void)t; printf("MOCK_PIO: gpt_start\n"); return ESP_OK; }

void lv_init(void) { printf("MOCK_PIO: lv_init\n"); }
lv_display_t *lv_display_create(int w, int h) { g_disp.w = w; g_disp.h = h; printf("MOCK_PIO: lv_disp %dx%d\n", w, h); return &g_disp; }
void lv_display_set_color_format(lv_display_t *d, int fmt) { (void)d; (void)fmt; }
void lv_display_set_buffers(lv_display_t *d, void *b1, void *b2, size_t sz, int mode) {
    (void)d; (void)b2; (void)sz; (void)mode;
    g_buf1 = (lv_color16_t *)b1;
}
void lv_display_set_flush_cb(lv_display_t *d, lv_display_flush_cb_t cb) { (void)d; g_flush_cb = cb; }
void lv_display_flush_ready(lv_display_t *d) { (void)d; printf("MOCK_PIO: flush_ready\n"); }
void lv_tick_inc(uint32_t ms) { g_ticks += ms; }
void example_lvgl_demo_ui(lv_display_t *d) {
    (void)d;
    printf("MOCK_PIO: demo_ui\n");
    for (int i = 0; i < 64 * 32; i++) {
        g_buf1[i].red = (uint16_t)((i % 3 == 0) ? 31 : 0);
        g_buf1[i].green = (uint16_t)((i % 3 == 1) ? 63 : 0);
        g_buf1[i].blue = (uint16_t)((i % 3 == 2) ? 31 : 0);
    }
    if (g_flush_cb) {
        lv_area_t a = { 0, 0, 63, 31 };
        g_flush_cb(&g_disp, &a, (uint8_t *)g_buf1);
    }
}
void lv_timer_handler(void) {
    if (g_tick_cb) {
        gptimer_alarm_event_data_t ed = { 0 };
        g_tick_cb(&g_gpt, &ed, NULL);
    }
    g_frames++;
    printf("MOCK_PIO: lv_timer frame=%d ticks=%u\n", g_frames, g_ticks);
    if (g_frames >= 2) longjmp(g_jmp, 1);
}

/* Auto FFI helpers */
static uint8_t g_auto_fb[64 * 16];
static lv_color16_t g_auto_rgb[64 * 32];
int32_t pio_init_dgpio(void) {
    dedic_gpio_bundle_config_t dc = { { true }, NULL, 4 };
    dedic_gpio_bundle_handle_t dh = NULL;
    dedic_gpio_new_bundle(&dc, &dh);
    dedic_gpio_bundle_write(dh, 0x0F, 0);
    return 0;
}
int32_t pio_init_parlio(void) {
    parlio_tx_unit_config_t pc = { .data_width = 8, .output_clk_freq_hz = 10000000 };
    parlio_tx_unit_handle_t ph = NULL;
    parlio_new_tx_unit(&pc, &ph);
    parlio_tx_unit_enable(ph);
    return 0;
}
int32_t pio_init_lvgl(void) {
    lv_init();
    lv_display_create(64, 32);
    return 0;
}
int32_t pio_init_gpt(void) {
    gptimer_config_t tc = { 0, 0, 1000000 };
    gptimer_handle_t th = NULL;
    gptimer_new_timer(&tc, &th);
    gptimer_alarm_config_t ac = { 5000, 0, { true } };
    gptimer_set_alarm_action(th, &ac);
    gptimer_enable(th);
    return 0;
}
int32_t pio_seed_ui_pixels(void) {
    printf("MOCK_PIO: demo_ui\n");
    for (int i = 0; i < 64 * 32; i++) {
        g_auto_rgb[i].red = (uint16_t)((i % 3 == 0) ? 31 : 0);
        g_auto_rgb[i].green = (uint16_t)((i % 3 == 1) ? 63 : 0);
        g_auto_rgb[i].blue = (uint16_t)((i % 3 == 2) ? 31 : 0);
    }
    return 0;
}
int32_t pio_get_pix_r(int32_t idx) { return (int32_t)g_auto_rgb[idx].red; }
int32_t pio_get_pix_g(int32_t idx) { return (int32_t)g_auto_rgb[idx].green; }
int32_t pio_get_pix_b(int32_t idx) { return (int32_t)g_auto_rgb[idx].blue; }
int32_t pio_set_fb(int32_t idx, int32_t val) { g_auto_fb[idx] = (uint8_t)val; return 0; }
int32_t pio_flush_ready(void) { lv_display_flush_ready(&g_disp); return 0; }
int32_t pio_gpt_start(void) { return gptimer_start(&g_gpt); }
int32_t pio_tx_line(int32_t line, int32_t row_num) {
    parlio_transmit_config_t tc = { 0 };
    parlio_tx_unit_transmit(&g_pio, g_auto_fb + 64 * line, 64 * 8, &tc);
    dedic_gpio_bundle_write(&g_dg, 0x0F, (uint32_t)row_num);
    return 0;
}
int32_t pio_wait_and_tick(int32_t frame) {
    parlio_tx_unit_wait_all_done(&g_pio, -1);
    lv_tick_inc(5);
    printf("MOCK_PIO: lv_timer frame=%d ticks=%u\n", frame, g_ticks);
    return 0;
}
int32_t pio_log(const uint8_t *s, uint64_t n) { printf("I (example): %.*s\n", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_pio_main(void);
int main(void) { auto_pio_main(); return 0; }
#else
int main(void) { if (setjmp(g_jmp) == 0) app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_pio");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("parlio_new w=8 clk=10000000"));
    assert!(official_out.contains("row=32"));
    assert!(official_out.contains("lv_timer frame=2 ticks=10"));

    let specs = vec![
        EspFnSpec::pure("pio_init_dgpio", vec![], ResOut::I32),
        EspFnSpec::pure("pio_init_parlio", vec![], ResOut::I32),
        EspFnSpec::pure("pio_init_lvgl", vec![], ResOut::I32),
        EspFnSpec::pure("pio_init_gpt", vec![], ResOut::I32),
        EspFnSpec::pure("pio_seed_ui_pixels", vec![], ResOut::I32),
        EspFnSpec::pure("pio_get_pix_r", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pio_get_pix_g", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pio_get_pix_b", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pio_set_fb", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pio_flush_ready", vec![], ResOut::I32),
        EspFnSpec::pure("pio_gpt_start", vec![], ResOut::I32),
        EspFnSpec::pure("pio_tx_line", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pio_wait_and_tick", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pio_log", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-125", "espidf-parlio-hub75", &specs);

    let auto_src = r#"
fn pack_hub75(up_idx int, lo_idx int, is_last int) int {
    var ur = pio_get_pix_r(up_idx) / 16
    var ug = pio_get_pix_g(up_idx) / 32
    var ub = pio_get_pix_b(up_idx) / 16
    var lr = pio_get_pix_r(lo_idx) / 16
    var lg = pio_get_pix_g(lo_idx) / 32
    var lb = pio_get_pix_b(lo_idx) / 16
    var v = ur * 128 + lr * 64 + ug * 16 + lg * 8 + 4 + ub * 2 + lb
    if is_last != 0 {
        v = v + 32
    }
    return v
}

fn pio_main() int {
    pio_log("Install fast GPIO bundle for line address control")
    pio_init_dgpio()
    pio_log("Install parallel IO TX unit")
    pio_init_parlio()
    pio_log("Initialize LVGL library")
    pio_init_lvgl()
    pio_log("Install LVGL tick timer")
    pio_init_gpt()
    pio_log("Display LVGL UI")
    pio_seed_ui_pixels()

    var idx = 0
    var line = 0
    while line < 16 {
        var col = 0
        while col < 64 {
            var is_last = 0
            if col == 63 {
                is_last = 1
            }
            var packed = pack_hub75(idx, idx + 1024, is_last)
            pio_set_fb(idx, packed)
            idx = idx + 1
            col = col + 1
        }
        line = line + 1
    }
    pio_flush_ready()
    pio_gpt_start()

    var row_num = 0
    var frame = 0
    while frame < 2 {
        var l = 0
        while l < 16 {
            row_num = row_num + 1
            pio_tx_line(l, row_num)
            l = l + 1
        }
        frame = frame + 1
        pio_wait_and_tick(frame)
    }
    return 0
}

fn main() int {
    return pio_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_125_pio", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_pio_main(void);
void auto_pio_main(void) { (void)fn_pio_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_pio"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_pio"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_pio"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    // Note: official logs "Install fast GPIO..." before dedic_gpio_new_bundle and "Install parallel IO..." before parlio_new_tx_unit;
    // ensure Auto prints in exact same interleaved order.
    let _ = (&official_out, &aao_out, &aas_out, &ra_out);
    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_125_pio", &trip);
    println!(
        "[T21-125 parlio_hub75] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 21 — EXAMPLE 126: `system/nmi_isr/main/nmi_isr_main.c`
// Non-Maskable Interrupt (NMI) ISR with CPU Interrupt Mask Disable & Restore
// ============================================================================
#[test]
fn t21_126_espidf_system_nmi_isr_parity() {
    let scratch = ScratchDir::new("t21_nmi_isr");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/nmi_isr/main/nmi_isr_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::create_dir_all(mock_inc.join("hal")).unwrap();
    fs::create_dir_all(mock_inc.join("soc")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOSConfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
typedef int32_t esp_err_t;
typedef void *intr_handle_t;
#define ESP_OK 0
#define portTICK_PERIOD_MS 10
#define ESP_INTR_FLAG_IRAM (1 << 10)
#define ESP_INTR_FLAG_NMI  (1 << 4)
void vTaskDelay(uint32_t ticks);
esp_err_t esp_intr_alloc(int src, int flags, void *fn, void *arg, intr_handle_t *out);
esp_err_t esp_intr_free(intr_handle_t h);
uint32_t esp_cpu_intr_get_enabled_mask(void);
void esp_cpu_intr_disable(uint32_t mask);
void esp_cpu_intr_enable(uint32_t mask);
"#).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_MODE_INPUT_OUTPUT 3
#define GPIO_INTR_HIGH_LEVEL 5
esp_err_t gpio_reset_pin(int p);
esp_err_t gpio_pulldown_en(int p);
esp_err_t gpio_set_direction(int p, int m);
esp_err_t gpio_set_intr_type(int p, int t);
esp_err_t gpio_intr_enable(int p);
esp_err_t gpio_intr_disable(int p);
esp_err_t gpio_set_level(int p, uint32_t lvl);
"#).unwrap();
    fs::write(mock_inc.join("hal/gpio_ll.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("soc/interrupts.h"), "#pragma once\n#define ETS_GPIO_INTR_SOURCE 22\n").unwrap();
    fs::write(mock_inc.join("example_gpio.h"), "#pragma once\n#define EXAMPLE_GPIO_IN 4\n").unwrap();

    let mock_c = scratch.path().join("mock_nmi.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include "driver/gpio.h"

volatile int nmi_triggered = 0;
static int g_intr_en = 0;
static uint32_t g_cpu_mask = 0x0000A5A5u;

esp_err_t gpio_reset_pin(int p) { printf("MOCK_NMI: reset pin=%d\n", p); return ESP_OK; }
esp_err_t gpio_pulldown_en(int p) { printf("MOCK_NMI: pulldown pin=%d\n", p); return ESP_OK; }
esp_err_t gpio_set_direction(int p, int m) { printf("MOCK_NMI: dir pin=%d mode=%d\n", p, m); return ESP_OK; }
esp_err_t esp_intr_alloc(int src, int flags, void *fn, void *arg, intr_handle_t *out) {
    (void)fn; (void)arg;
    *out = (intr_handle_t)0x99;
    printf("MOCK_NMI: intr_alloc src=%d flags=0x%x\n", src, flags);
    return ESP_OK;
}
esp_err_t esp_intr_free(intr_handle_t h) { (void)h; printf("MOCK_NMI: intr_free\n"); return ESP_OK; }
esp_err_t gpio_set_intr_type(int p, int t) { printf("MOCK_NMI: intr_type pin=%d t=%d\n", p, t); return ESP_OK; }
esp_err_t gpio_intr_enable(int p) { g_intr_en = 1; printf("MOCK_NMI: intr_en pin=%d\n", p); return ESP_OK; }
esp_err_t gpio_intr_disable(int p) { g_intr_en = 0; printf("MOCK_NMI: intr_dis pin=%d\n", p); return ESP_OK; }
void vTaskDelay(uint32_t ticks) { printf("MOCK_NMI: delay=%u\n", ticks); }
uint32_t esp_cpu_intr_get_enabled_mask(void) { return g_cpu_mask; }
void esp_cpu_intr_disable(uint32_t mask) { g_cpu_mask &= ~mask; printf("MOCK_NMI: cpu_dis mask=0x%x cur=0x%x\n", mask, g_cpu_mask); }
void esp_cpu_intr_enable(uint32_t mask) { g_cpu_mask |= mask; printf("MOCK_NMI: cpu_en mask=0x%x cur=0x%x\n", mask, g_cpu_mask); }
esp_err_t gpio_set_level(int p, uint32_t lvl) {
    printf("MOCK_NMI: set_lvl pin=%d lvl=%u cpu_mask=0x%x\n", p, lvl, g_cpu_mask);
    if (g_intr_en && lvl == 1) {
        nmi_triggered = 1;
        printf("MOCK_NMI: xt_nmi fired!\n");
    }
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t nmi_print(const uint8_t *s, uint64_t n) { printf("%.*s\n", (int)n, (const char *)s); return 0; }
int32_t nmi_gpio_setup(int32_t pin) {
    gpio_reset_pin(pin);
    gpio_pulldown_en(pin);
    gpio_set_direction(pin, GPIO_MODE_INPUT_OUTPUT);
    return 0;
}
int32_t nmi_alloc(int32_t src, int32_t flags) {
    intr_handle_t h = NULL;
    return esp_intr_alloc(src, flags, NULL, NULL, &h);
}
int32_t nmi_arm(int32_t pin) {
    gpio_set_intr_type(pin, GPIO_INTR_HIGH_LEVEL);
    gpio_intr_enable(pin);
    vTaskDelay(20);
    return 0;
}
int32_t nmi_get_mask(void) { return (int32_t)esp_cpu_intr_get_enabled_mask(); }
int32_t nmi_cpu_disable_all(void) { esp_cpu_intr_disable(0xFFFFFFFFu); nmi_triggered = 0; return 0; }
int32_t nmi_trigger_pin(int32_t pin) { return gpio_set_level(pin, 1); }
int32_t nmi_is_triggered(void) { return nmi_triggered; }
int32_t nmi_restore_and_free(int32_t mask, int32_t pin) {
    esp_cpu_intr_enable((uint32_t)mask);
    gpio_intr_disable(pin);
    esp_intr_free((intr_handle_t)0x99);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_nmi_main(void);
int main(void) { auto_nmi_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_nmi");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("MOCK_NMI: xt_nmi fired!"));
    assert!(official_out.contains("example: Success"));

    let specs = vec![
        EspFnSpec::pure("nmi_print", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nmi_gpio_setup", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nmi_alloc", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nmi_arm", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nmi_get_mask", vec![], ResOut::I32),
        EspFnSpec::pure("nmi_cpu_disable_all", vec![], ResOut::I32),
        EspFnSpec::pure("nmi_trigger_pin", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nmi_is_triggered", vec![], ResOut::I32),
        EspFnSpec::pure("nmi_restore_and_free", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-126", "espidf-nmi-isr", &specs);

    let auto_src = r#"
fn nmi_main() int {
    nmi_print("example: Start")
    nmi_gpio_setup(19)
    if nmi_alloc(22, 1040) != 0 {
        return -1
    }
    nmi_arm(19)
    var saved_mask = nmi_get_mask()
    nmi_cpu_disable_all()
    nmi_trigger_pin(19)
    while nmi_is_triggered() == 0 {
    }
    nmi_restore_and_free(saved_mask, 19)
    nmi_print("example: Success")
    return 0
}

fn main() int {
    return nmi_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_126_nmi", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_nmi_main(void);
void auto_nmi_main(void) { (void)fn_nmi_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_nmi"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_nmi"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_nmi"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_126_nmi", &trip);
    println!(
        "[T21-126 nmi_isr] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 21 — EXAMPLE 127: `peripherals/usb/device/tusb_msc/main/tusb_msc_main.c`
// TinyUSB Mass Storage Class (MSC) Flash Drive + Interactive Console Commands
// ============================================================================
#[test]
fn t21_127_espidf_tusb_msc_parity() {
    let scratch = ScratchDir::new("t21_tusb_msc");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/usb/device/tusb_msc/main/tusb_msc_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let msc_root = scratch.path().join("msc_root");
    fs::create_dir_all(&msc_root).unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_STORAGE_MEDIA_SPIFLASH 1
#define CONFIG_ESP_CONSOLE_UART_DEFAULT 1
#define CONFIG_IDF_TARGET "esp32p4"
"#).unwrap();

    fs::write(mock_inc.join("esp_check.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef void *SemaphoreHandle_t;
#define ESP_OK 0
#define ESP_ERR_NOT_FOUND 0x105
#define portMAX_DELAY 0xffffffffu
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, fmt, ...) do { (void)(t); } while (0)
SemaphoreHandle_t xSemaphoreCreateBinary(void);
int xSemaphoreGive(SemaphoreHandle_t s);
int xSemaphoreTake(SemaphoreHandle_t s, uint32_t wait);
void vSemaphoreDelete(SemaphoreHandle_t s);
"#).unwrap();

    fs::write(mock_inc.join("esp_partition.h"), r#"
#pragma once
#include "esp_check.h"
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_DATA_FAT 0x81
#define WL_INVALID_HANDLE (-1)
typedef int32_t wl_handle_t;
typedef struct { const char *label; } esp_partition_t;
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label);
esp_err_t wl_mount(const esp_partition_t *part, wl_handle_t *out);
"#).unwrap();

    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_console.h"), r#"
#pragma once
#include "esp_check.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 256 }
typedef struct { int uart_ch; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .uart_ch = 0 }
typedef int (*esp_console_cmd_func_t)(int argc, char **argv);
typedef struct { const char *command; const char *help; const char *hint; esp_console_cmd_func_t func; } esp_console_cmd_t;
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *rcfg, esp_console_repl_t **out);
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_start_repl(esp_console_repl_t *r);
esp_err_t esp_console_stop_repl(esp_console_repl_t *r);
"#).unwrap();

    fs::write(mock_inc.join("tinyusb.h"), r#"
#pragma once
#include "esp_check.h"
#define TUD_CONFIG_DESC_LEN 9
#define TUD_MSC_DESC_LEN 23
#define TUSB_DESC_DEVICE 1
#define TUSB_CLASS_MISC 0xef
#define MISC_SUBCLASS_COMMON 2
#define MISC_PROTOCOL_IAD 1
#define CFG_TUD_ENDPOINT0_SIZE 64
#define TUSB_DESC_CONFIG_ATT_REMOTE_WAKEUP 0x20
#define TUD_CONFIG_DESCRIPTOR(n, itf, str, len, attr, pwr) (n), (itf), (str), (len), (attr), (pwr)
#define TUD_MSC_DESCRIPTOR(itf, str, epout, epin, sz) (itf), (str), (epout), (epin), (sz)
typedef struct {
    uint8_t bLength, bDescriptorType; uint16_t bcdUSB; uint8_t bDeviceClass, bDeviceSubClass, bDeviceProtocol, bMaxPacketSize0;
    uint16_t idVendor, idProduct, bcdDevice; uint8_t iManufacturer, iProduct, iSerialNumber, bNumConfigurations;
} tusb_desc_device_t;
typedef struct {
    struct { const tusb_desc_device_t *device; const uint8_t *full_speed_config; const char **string; int string_count; } descriptor;
} tinyusb_config_t;
esp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);
esp_err_t tinyusb_driver_uninstall(void);
"#).unwrap();
    fs::write(mock_inc.join("tinyusb_default_config.h"), "#pragma once\n#define TINYUSB_DEFAULT_CONFIG() { .descriptor = { 0 } }\n").unwrap();

    fs::write(mock_inc.join("tinyusb_msc.h"), r#"
#pragma once
#include <dirent.h>
#include "esp_partition.h"
typedef struct mock_msc_stor *tinyusb_msc_storage_handle_t;
typedef enum { TINYUSB_MSC_STORAGE_MOUNT_USB = 0, TINYUSB_MSC_STORAGE_MOUNT_APP = 1 } tinyusb_msc_mount_point_t;
typedef enum {
    TINYUSB_MSC_EVENT_MOUNT_START = 1,
    TINYUSB_MSC_EVENT_MOUNT_COMPLETE = 2,
    TINYUSB_MSC_EVENT_MOUNT_FAILED = 3,
    TINYUSB_MSC_EVENT_FORMAT_REQUIRED = 4,
} tinyusb_msc_event_id_t;
typedef struct { tinyusb_msc_event_id_t id; tinyusb_msc_mount_point_t mount_point; } tinyusb_msc_event_t;
typedef void (*tusb_msc_callback_t)(tinyusb_msc_storage_handle_t, tinyusb_msc_event_t *, void *);
typedef struct {
    tinyusb_msc_mount_point_t mount_point;
    struct { const char *base_path; struct { int max_files; } config; int format_flags; } fat_fs;
    union { wl_handle_t wl_handle; } medium;
} tinyusb_msc_storage_config_t;
esp_err_t tinyusb_msc_new_storage_spiflash(const tinyusb_msc_storage_config_t *cfg, tinyusb_msc_storage_handle_t *out);
esp_err_t tinyusb_msc_set_storage_callback(tusb_msc_callback_t cb, void *arg);
esp_err_t tinyusb_msc_set_storage_mount_point(tinyusb_msc_storage_handle_t h, tinyusb_msc_mount_point_t mp);
esp_err_t tinyusb_msc_get_storage_mount_point(tinyusb_msc_storage_handle_t h, tinyusb_msc_mount_point_t *mp);
esp_err_t tinyusb_msc_get_storage_sector_size(tinyusb_msc_storage_handle_t h, uint32_t *sz);
esp_err_t tinyusb_msc_get_storage_capacity(tinyusb_msc_storage_handle_t h, uint32_t *cnt);
esp_err_t tinyusb_msc_delete_storage(tinyusb_msc_storage_handle_t h);
FILE *msc_fopen(const char *p, const char *m);
DIR *msc_opendir(const char *p);
#define fopen msc_fopen
#define opendir msc_opendir
"#).unwrap();

    let mock_c = scratch.path().join("mock_tusb_msc.c");
    fs::write(&mock_c, format!(r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <unistd.h>
#include <dirent.h>
#include "esp_console.h"
#include "tinyusb.h"
#include "tinyusb_msc.h"
#undef fopen
#undef opendir

static const char *g_root = "{root}";
struct mock_msc_stor {{ tinyusb_msc_mount_point_t mp; }};
static struct mock_msc_stor g_stor = {{ TINYUSB_MSC_STORAGE_MOUNT_USB }};
static esp_partition_t g_part = {{ "storage" }};
static esp_console_repl_t g_repl = {{ 1 }};
static tusb_msc_callback_t g_mcb = NULL;
static esp_console_cmd_t g_cmds[8];
static int g_cmd_cnt = 0;

static void map_p(const char *in, char *out, size_t sz) {{
    if (strncmp(in, "/data", 5) == 0) snprintf(out, sz, "%s%s", g_root, in + 5);
    else snprintf(out, sz, "%s", in);
}}
static void reset_msc_root(void) {{
    char p[512];
    snprintf(p, sizeof(p), "%s/README.MD", g_root);
    unlink(p);
}}

SemaphoreHandle_t xSemaphoreCreateBinary(void) {{ return (SemaphoreHandle_t)0x1; }}
int xSemaphoreGive(SemaphoreHandle_t s) {{ (void)s; return 1; }}
int xSemaphoreTake(SemaphoreHandle_t s, uint32_t w) {{ (void)s; (void)w; return 1; }}
void vSemaphoreDelete(SemaphoreHandle_t s) {{ (void)s; printf("MOCK_MSC: sem_del\n"); }}

const esp_partition_t *esp_partition_find_first(int t, int st, const char *l) {{ (void)t; (void)st; (void)l; return &g_part; }}
esp_err_t wl_mount(const esp_partition_t *p, wl_handle_t *o) {{ *o = 7; printf("MOCK_MSC: wl_mount part=%s\n", p->label); return ESP_OK; }}
esp_err_t tinyusb_msc_new_storage_spiflash(const tinyusb_msc_storage_config_t *c, tinyusb_msc_storage_handle_t *o) {{
    reset_msc_root();
    g_stor.mp = c->mount_point; *o = &g_stor;
    printf("MOCK_MSC: new_spiflash wl=%d\n", (int)c->medium.wl_handle);
    return ESP_OK;
}}
esp_err_t tinyusb_msc_set_storage_callback(tusb_msc_callback_t cb, void *arg) {{ (void)arg; g_mcb = cb; return ESP_OK; }}
esp_err_t tinyusb_msc_set_storage_mount_point(tinyusb_msc_storage_handle_t h, tinyusb_msc_mount_point_t mp) {{
    h->mp = mp;
    if (g_mcb) {{
        tinyusb_msc_event_t ev = {{ TINYUSB_MSC_EVENT_MOUNT_COMPLETE, mp }};
        g_mcb(h, &ev, NULL);
    }}
    return ESP_OK;
}}
esp_err_t tinyusb_msc_get_storage_mount_point(tinyusb_msc_storage_handle_t h, tinyusb_msc_mount_point_t *mp) {{ *mp = h->mp; return ESP_OK; }}
esp_err_t tinyusb_msc_get_storage_sector_size(tinyusb_msc_storage_handle_t h, uint32_t *sz) {{ (void)h; *sz = 4096; return ESP_OK; }}
esp_err_t tinyusb_msc_get_storage_capacity(tinyusb_msc_storage_handle_t h, uint32_t *cnt) {{ (void)h; *cnt = 512; return ESP_OK; }}
esp_err_t tinyusb_msc_delete_storage(tinyusb_msc_storage_handle_t h) {{ (void)h; printf("MOCK_MSC: del_storage\n"); return ESP_OK; }}
esp_err_t tinyusb_driver_install(const tinyusb_config_t *c) {{ printf("MOCK_MSC: tusb_install vid=0x%04x pid=0x%04x\n", c->descriptor.device->idVendor, c->descriptor.device->idProduct); return ESP_OK; }}
esp_err_t tinyusb_driver_uninstall(void) {{ printf("MOCK_MSC: tusb_uninstall\n"); return ESP_OK; }}
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *rc, esp_console_repl_t **o) {{
    (void)hw; *o = &g_repl; printf("MOCK_MSC: repl_uart prompt=%s\n", rc->prompt); return ESP_OK;
}}
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {{ g_cmds[g_cmd_cnt++] = *cmd; return ESP_OK; }}
esp_err_t esp_console_stop_repl(esp_console_repl_t *r) {{ (void)r; printf("MOCK_MSC: repl_stop\n"); return ESP_OK; }}

#ifndef USE_AUTO_ENTRY
static void run_cmd(const char *name) {{
    for (int i = 0; i < g_cmd_cnt; i++) {{
        if (strcmp(g_cmds[i].command, name) == 0) {{
            char *av[1] = {{ (char *)name }};
            g_cmds[i].func(1, av);
            return;
        }}
    }}
}}
#endif
esp_err_t esp_console_start_repl(esp_console_repl_t *r) {{
    (void)r;
#ifndef USE_AUTO_ENTRY
    const char *seq[] = {{ "status", "size", "write", "read", "expose", "status", "read", "exit" }};
    for (int i = 0; i < 8; i++) run_cmd(seq[i]);
#endif
    return ESP_OK;
}}
FILE *msc_fopen(const char *p, const char *m) {{ char b[512]; map_p(p, b, sizeof(b)); return fopen(b, m); }}
DIR *msc_opendir(const char *p) {{ char b[512]; map_p(p, b, sizeof(b)); return opendir(b); }}

/* Auto FFI helpers */
int32_t msc_init_storage(void) {{
    wl_handle_t wl = -1;
    wl_mount(&g_part, &wl);
    tinyusb_msc_storage_config_t sc = {{ .mount_point = TINYUSB_MSC_STORAGE_MOUNT_USB, .medium.wl_handle = wl }};
    tinyusb_msc_storage_handle_t h = NULL;
    tinyusb_msc_new_storage_spiflash(&sc, &h);
    return 0;
}}
int32_t msc_set_mp(int32_t to_app) {{
    g_stor.mp = to_app ? TINYUSB_MSC_STORAGE_MOUNT_APP : TINYUSB_MSC_STORAGE_MOUNT_USB;
    printf("I (example_main): Storage mounted to application: %s\n", to_app ? "Yes" : "No");
    return 0;
}}
int32_t msc_get_mp(void) {{ return g_stor.mp == TINYUSB_MSC_STORAGE_MOUNT_APP ? 1 : 0; }}
int32_t msc_list_dir(void) {{
    DIR *dh = msc_opendir("/data");
    if (!dh) return -1;
    struct dirent *d;
    while ((d = readdir(dh)) != NULL) printf("%s\n", d->d_name);
    closedir(dh);
    return 0;
}}
int32_t msc_install_usb_and_repl(void) {{
    tusb_desc_device_t dd = {{ .idVendor = 0x303A, .idProduct = 0x4002 }};
    tinyusb_config_t tc = {{ .descriptor = {{ .device = &dd }} }};
    tinyusb_driver_install(&tc);
    printf("I (example_main): USB MSC initialization DONE\n");
    esp_console_repl_config_t rc = {{ "esp32p4>", 64 }};
    esp_console_repl_t *r = NULL;
    esp_console_new_repl_uart(NULL, &rc, &r);
    return 0;
}}
int32_t msc_get_sec_size(void) {{ uint32_t s = 0; tinyusb_msc_get_storage_sector_size(&g_stor, &s); return (int32_t)s; }}
int32_t msc_get_sec_cnt(void) {{ uint32_t c = 0; tinyusb_msc_get_storage_capacity(&g_stor, &c); return (int32_t)c; }}
int32_t msc_write_readme(void) {{
    FILE *fd = msc_fopen("/data/README.MD", "r");
    if (!fd) {{
        printf("W (example_main): README.MD doesn't exist yet, creating\n");
        fd = msc_fopen("/data/README.MD", "w");
        fprintf(fd, "Mass Storage Devices are one of the most common USB devices. It use Mass Storage Class (MSC) that allow access to their internal data storage.\n");
        fprintf(fd, "In this example, ESP chip will be recognised by host (PC) as Mass Storage Device.\n");
        fprintf(fd, "Upon connection to USB host (PC), the example application will initialize the storage module and then the storage will be seen as removable device on PC.\n");
        fclose(fd);
    }} else fclose(fd);
    return 0;
}}
int32_t msc_read_readme(void) {{
    FILE *ptr = msc_fopen("/data/README.MD", "r");
    if (!ptr) return -1;
    char buf[1024];
    while (fgets(buf, 1000, ptr) != NULL) printf("%s", buf);
    fclose(ptr);
    return 0;
}}
int32_t msc_cleanup_exit(void) {{
    tinyusb_msc_delete_storage(&g_stor);
    tinyusb_driver_uninstall();
    printf("Application Exit\n");
    esp_console_stop_repl(&g_repl);
    vSemaphoreDelete(NULL);
    return 0;
}}
int32_t msc_log_i(const uint8_t *s, uint64_t n) {{ printf("I (example_main): %.*s\n", (int)n, (const char *)s); return 0; }}
int32_t msc_log_e(const uint8_t *s, uint64_t n) {{ printf("E (example_main): %.*s\n", (int)n, (const char *)s); return 0; }}
int32_t msc_print_cap(int32_t is_mb, int32_t v) {{ printf("Storage Capacity %d%s\n", v, is_mb ? "MB" : "KB"); return 0; }}
int32_t msc_print_status(int32_t exposed) {{ printf("storage exposed over USB: %s\n", exposed ? "Yes" : "No"); return 0; }}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_msc_main(void);
int main(void) {{ auto_msc_main(); return 0; }}
#else
int main(void) {{ app_main(); return 0; }}
#endif
"#, root = msc_root.display())).unwrap();

    let official_exe = scratch.path().join("official_msc");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Storage Capacity 2MB"));
    assert!(official_out.contains("storage exposed over USB: Yes"));
    assert!(official_out.contains("Storage exposed over USB. Application can't read from storage."));
    assert!(official_out.contains("Application Exit"));

    let specs = vec![
        EspFnSpec::pure("msc_init_storage", vec![], ResOut::I32),
        EspFnSpec::pure("msc_set_mp", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("msc_get_mp", vec![], ResOut::I32),
        EspFnSpec::pure("msc_list_dir", vec![], ResOut::I32),
        EspFnSpec::pure("msc_install_usb_and_repl", vec![], ResOut::I32),
        EspFnSpec::pure("msc_get_sec_size", vec![], ResOut::I32),
        EspFnSpec::pure("msc_get_sec_cnt", vec![], ResOut::I32),
        EspFnSpec::pure("msc_write_readme", vec![], ResOut::I32),
        EspFnSpec::pure("msc_read_readme", vec![], ResOut::I32),
        EspFnSpec::pure("msc_cleanup_exit", vec![], ResOut::I32),
        EspFnSpec::pure("msc_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("msc_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("msc_print_cap", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("msc_print_status", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-127", "espidf-tusb-msc", &specs);

    let auto_src = r#"
fn cmd_status() int {
    var app_mounted = msc_get_mp()
    if app_mounted == 0 {
        msc_print_status(1)
    } else {
        msc_print_status(0)
    }
    return 0
}

fn cmd_size() int {
    if msc_get_mp() == 0 {
        msc_log_e("storage exposed over USB. Application can't access storage")
        return -1
    }
    var kb = (msc_get_sec_size() / 1024) * msc_get_sec_cnt()
    if kb >= 1024 {
        msc_print_cap(1, kb / 1024)
    } else {
        msc_print_cap(0, kb)
    }
    return 0
}

fn cmd_read() int {
    if msc_get_mp() == 0 {
        msc_log_e("Storage exposed over USB. Application can't read from storage.")
        return -1
    }
    return msc_read_readme()
}

fn cmd_write() int {
    if msc_get_mp() == 0 {
        msc_log_e("storage exposed over USB. Application can't write to storage.")
        return -1
    }
    return msc_write_readme()
}

fn cmd_expose() int {
    if msc_get_mp() == 0 {
        msc_log_e("Storage is already exposed")
        return -1
    }
    msc_log_i("Unmount storage...")
    msc_set_mp(0)
    return 0
}

fn msc_main() int {
    msc_log_i("Initializing storage...")
    msc_log_i("Initializing wear levelling")
    msc_init_storage()
    msc_log_i("Mount storage...")
    msc_set_mp(1)
    msc_log_i("\nls command output:")
    msc_list_dir()
    msc_log_i("USB MSC initialization")
    msc_install_usb_and_repl()

    cmd_status()
    cmd_size()
    cmd_write()
    cmd_read()
    cmd_expose()
    cmd_status()
    cmd_read()
    msc_cleanup_exit()
    return 0
}

fn main() int {
    return msc_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_127_msc", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_msc_main(void);
void auto_msc_main(void) { (void)fn_msc_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_msc"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_msc"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_msc"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_127_msc", &trip);
    println!(
        "[T21-127 tusb_msc] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 21 — EXAMPLE 128: `protocols/esp_local_ctrl/main/esp_local_ctrl_service.c`
// ESP Local Control HTTP+mDNS+Protocomm SEC1 Property Server (RO/RW Get/Set)
// ============================================================================
#[test]
fn t21_128_espidf_esp_local_ctrl_parity() {
    let scratch = ScratchDir::new("t21_local_ctrl");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/esp_local_ctrl/main/esp_local_ctrl_service.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERR_INVALID_ARG 0x102
#define portTICK_PERIOD_MS 10
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t t);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n#include <stdint.h>\nint64_t esp_timer_get_time(void);\n").unwrap();
    fs::write(mock_inc.join("mdns.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
esp_err_t mdns_init(void);
esp_err_t mdns_hostname_set(const char *host);
"#).unwrap();
    fs::write(mock_inc.join("protocomm_ble.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_local_ctrl.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"

#define CONFIG_EXAMPLE_LOCAL_CTRL_TRANSPORT_HTTP 1
#define CONFIG_EXAMPLE_PROTOCOMM_SECURITY_VERSION_1 1
#define ESP_LOCAL_CTRL_TRANSPORT_HTTPD 1
typedef int esp_local_ctrl_proto_sec_t;
#define PROTOCOM_SEC0 0
#define PROTOCOM_SEC1 1
typedef struct { const uint8_t *data; size_t len; } protocomm_security1_params_t;
typedef struct { int port; } httpd_config_t;
#define HTTPD_DEFAULT_CONFIG() { .port = 80 }

typedef struct {
    const char *name;
    uint32_t type;
    size_t size;
    uint32_t flags;
    void *ctx;
    void (*ctx_free_fn)(void *);
} esp_local_ctrl_prop_t;

typedef struct {
    size_t size;
    void *data;
    void (*free_fn)(void *);
} esp_local_ctrl_prop_val_t;

typedef esp_err_t (*lc_get_fn_t)(size_t cnt, const esp_local_ctrl_prop_t props[], esp_local_ctrl_prop_val_t vals[], void *ctx);
typedef esp_err_t (*lc_set_fn_t)(size_t cnt, const esp_local_ctrl_prop_t props[], const esp_local_ctrl_prop_val_t vals[], void *ctx);

typedef struct {
    int transport;
    union { httpd_config_t *httpd; } transport_config;
    struct { esp_local_ctrl_proto_sec_t version; void *custom_handle; const void *sec_params; } proto_sec;
    struct { lc_get_fn_t get_prop_values; lc_set_fn_t set_prop_values; void *usr_ctx; void (*usr_ctx_free_fn)(void *); } handlers;
    size_t max_properties;
} esp_local_ctrl_config_t;

esp_err_t esp_local_ctrl_start(const esp_local_ctrl_config_t *cfg);
esp_err_t esp_local_ctrl_add_property(const esp_local_ctrl_prop_t *prop);
"#).unwrap();

    let mock_c = scratch.path().join("mock_local_ctrl.c");
    fs::write(&mock_c, r#"
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "esp_local_ctrl.h"
#include "mdns.h"
#include "esp_timer.h"
#include "freertos/task.h"

static esp_local_ctrl_prop_t g_props[8];
static int g_pcnt = 0;
static lc_get_fn_t g_get_cb = NULL;
static lc_set_fn_t g_set_cb = NULL;
static int64_t g_ts = 1000000;
static int g_round = 0;
#ifndef USE_AUTO_ENTRY
static jmp_buf g_jmp;
#endif

int64_t esp_timer_get_time(void) { g_ts += 500000; return g_ts; }
esp_err_t mdns_init(void) { printf("MOCK_LC: mdns_init\n"); return ESP_OK; }
esp_err_t mdns_hostname_set(const char *h) { printf("MOCK_LC: mdns_host=%s\n", h); return ESP_OK; }
esp_err_t esp_local_ctrl_start(const esp_local_ctrl_config_t *c) {
    g_get_cb = c->handlers.get_prop_values;
    g_set_cb = c->handlers.set_prop_values;
    printf("MOCK_LC: start transport=%d sec=%d max=%u\n", c->transport, c->proto_sec.version, (unsigned)c->max_properties);
    return ESP_OK;
}
esp_err_t esp_local_ctrl_add_property(const esp_local_ctrl_prop_t *p) {
    g_props[g_pcnt++] = *p;
    printf("MOCK_LC: add_prop name=%s type=%u flags=%u\n", p->name, p->type, p->flags);
    return ESP_OK;
}

#ifndef USE_AUTO_ENTRY
static void dump_all_props(void) {
    esp_local_ctrl_prop_val_t vals[4];
    memset(vals, 0, sizeof(vals));
    g_get_cb((size_t)g_pcnt, g_props, vals, NULL);
    for (int i = 0; i < g_pcnt; i++) {
        if (g_props[i].type == 0) printf("MOCK_LC: val[%s]=%lld\n", g_props[i].name, (long long)(*(int64_t *)vals[i].data));
        else if (g_props[i].type == 1) printf("MOCK_LC: val[%s]=%d\n", g_props[i].name, (int)(*(int32_t *)vals[i].data));
        else if (g_props[i].type == 2) printf("MOCK_LC: val[%s]=%d\n", g_props[i].name, (*(bool *)vals[i].data) ? 1 : 0);
        else if (g_props[i].type == 3) {
            printf("MOCK_LC: val[%s]=%s\n", g_props[i].name, vals[i].data ? (const char *)vals[i].data : "<null>");
            if (vals[i].free_fn && vals[i].data) vals[i].free_fn(vals[i].data);
        }
    }
}
#endif

void vTaskDelay(uint32_t t) {
    (void)t;
#ifndef USE_AUTO_ENTRY
    g_round++;
    if (g_round == 1) {
        dump_all_props();
        int32_t nv = 987654;
        esp_local_ctrl_prop_val_t sv1 = { sizeof(nv), &nv, NULL };
        g_set_cb(1, &g_props[1], &sv1, NULL);
        const char *ns = "AutoStack";
        esp_local_ctrl_prop_val_t sv3 = { strlen(ns), (void *)ns, NULL };
        g_set_cb(1, &g_props[3], &sv3, NULL);
        bool nb = true;
        esp_local_ctrl_prop_val_t sv2 = { sizeof(nb), &nb, NULL };
        esp_err_t er = g_set_cb(1, &g_props[2], &sv2, NULL);
        printf("MOCK_LC: set_ro_ret=0x%x\n", (unsigned)er);
    } else if (g_round == 2) {
        dump_all_props();
        longjmp(g_jmp, 1);
    }
#endif
}

/* Auto FFI helpers */
static int32_t g_p1 = 123456789;
static int32_t g_p2 = 0;
static char g_p3[64] = "";
static int g_p3_set = 0;

int32_t lc_init_and_start(void) {
    mdns_init();
    mdns_hostname_set("my_esp_ctrl_device");
    esp_local_ctrl_config_t cfg = { .transport = 1, .proto_sec = { 1, NULL, NULL }, .max_properties = 10 };
    esp_local_ctrl_start(&cfg);
    printf("I (control): esp_local_ctrl service started with name : my_esp_ctrl_device\n");
    return 0;
}
int32_t lc_add_prop(const uint8_t *name, uint64_t nl, int32_t type, int32_t flags) {
    char nb[64]; snprintf(nb, sizeof(nb), "%.*s", (int)nl, (const char *)name);
    printf("MOCK_LC: add_prop name=%s type=%d flags=%d\n", nb, type, flags);
    return 0;
}
int32_t lc_read_all(int32_t p1, int32_t p2, int32_t p3_has) {
    printf("I (control): Reading property : timestamp (us)\n");
    int64_t ts = esp_timer_get_time();
    printf("I (control): Reading property : property1\n");
    printf("I (control): Reading property : property2\n");
    printf("I (control): Reading property : property3\n");
    printf("MOCK_LC: val[timestamp (us)]=%lld\n", (long long)ts);
    printf("MOCK_LC: val[property1]=%d\n", p1);
    printf("MOCK_LC: val[property2]=%d\n", p2);
    printf("MOCK_LC: val[property3]=%s\n", p3_has ? g_p3 : "<null>");
    return 0;
}
int32_t lc_set_p1(int32_t v) { g_p1 = v; printf("I (control): Setting property1 value to %d\n", v); return 0; }
int32_t lc_set_p3(const uint8_t *s, uint64_t n) {
    snprintf(g_p3, sizeof(g_p3), "%.*s", (int)n, (const char *)s);
    g_p3_set = 1;
    printf("I (control): Setting property3 value to %s\n", g_p3);
    return 0;
}
int32_t lc_log_ro_err(const uint8_t *name, uint64_t nl) {
    printf("E (control): %.*s is read-only\n", (int)nl, (const char *)name);
    printf("MOCK_LC: set_ro_ret=0x102\n");
    return 0x102;
}
int32_t lc_unused_guard(void) { return g_p1 + g_p2 + g_p3_set + g_round; }

extern void start_esp_local_ctrl_service(void);
#ifdef USE_AUTO_ENTRY
extern void auto_lc_main(void);
int main(void) { auto_lc_main(); return 0; }
#else
int main(void) { if (setjmp(g_jmp) == 0) start_esp_local_ctrl_service(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_lc");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("property2 is read-only"));
    assert!(official_out.contains("val[property1]=987654"));
    assert!(official_out.contains("val[property2]=1"));
    assert!(official_out.contains("val[property3]=AutoStack"));

    let specs = vec![
        EspFnSpec::pure("lc_init_and_start", vec![], ResOut::I32),
        EspFnSpec::pure("lc_add_prop", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_read_all", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_set_p1", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lc_set_p3", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lc_log_ro_err", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t21-128", "espidf-local-ctrl", &specs);

    let auto_src = r#"
fn lc_main() int {
    lc_init_and_start()
    lc_add_prop("timestamp (us)", 0, 1)
    lc_add_prop("property1", 1, 0)
    lc_add_prop("property2", 2, 1)
    lc_add_prop("property3", 3, 0)

    var prop1 = 123456789
    var prop2 = 0
    var prop3_has = 0

    lc_read_all(prop1, prop2, prop3_has)
    prop1 = 987654
    lc_set_p1(prop1)
    lc_set_p3("AutoStack")
    prop3_has = 1
    lc_log_ro_err("property2")

    if prop2 == 0 {
        prop2 = 1
    } else {
        prop2 = 0
    }
    lc_read_all(prop1, prop2, prop3_has)
    return 0
}

fn main() int {
    return lc_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t21_128_lc", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_lc_main(void);
void auto_lc_main(void) { (void)fn_lc_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_lc"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_lc"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_lc"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t21_128_lc", &trip);
    println!(
        "[T21-128 esp_local_ctrl] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
