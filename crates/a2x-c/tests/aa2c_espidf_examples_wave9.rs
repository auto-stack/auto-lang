//! PLAN-1556: Official ESP-IDF v5.5.2 Examples Wave 9 (Tier 12 — Tab5 ES8311 Audio Codec,
//! UART Events, Partition Ops, Hardware eFuse, MQTT-over-TLS, UDP Server & SPI Handshake Sender).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 59 to 66 examples (crossing 65+ official ESP-IDF examples!):
//!   59. `peripherals/i2s/i2s_codec/i2s_es8311/main/i2s_es8311_example.c` (Tab5 ES8311 I2C+I2S codec)
//!   60. `peripherals/uart/uart_events/main/uart_events_example_main.c` (UART 8-way HW event queue)
//!   61. `storage/partition_api/partition_ops/main/main.c` (SPI Flash partition erase/write/read/verify)
//!   62. `system/efuse/main/efuse_main.c` (eFuse security check + RS batch virtual write & readback)
//!   63. `protocols/mqtt/ssl/main/app_main.c` (MQTT over TLS + partition mmap binary publish + errors)
//!   64. `protocols/sockets/udp_server/main/udp_server.c` (IPv4 UDP echo server + timeout & recovery)
//!   65. `peripherals/spi_slave/sender/main/app_main.c` (SPI Master->Slave GPIO handshake + 1ms debounce)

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
            "/home/zpm/autostack/plan-artifacts/plan-1556/run/{tag}_{}_{id}",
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
// TIER 12 — EXAMPLE 59: `peripherals/i2s/i2s_codec/i2s_es8311/main/i2s_es8311_example.c`
// M5Stack Tab 5 ES8311 Audio Codec (I2C + I2S Full-Duplex Echo + HW Gain)
// ============================================================================
#[test]
fn t12_59_espidf_i2s_es8311_codec_parity() {
    let scratch = ScratchDir::new("t12_es8311");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2s/i2s_codec/i2s_es8311/main/i2s_es8311_example.c");
    assert!(official_c.is_file(), "official i2s_es8311_example.c missing");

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
#include <assert.h>
typedef int32_t esp_err_t;
typedef uint32_t TickType_t;
#define ESP_OK 0
#define ESP_FAIL (-1)
#define ESP_ERR_TIMEOUT 0x107
#define portTICK_PERIOD_MS 10
#define portMAX_DELAY 0xffffffffu
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(119); } while (0)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_check.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/i2c_master.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *i2c_master_bus_handle_t;
#define I2C_CLK_SRC_DEFAULT 0
typedef struct {
    int i2c_port;
    int sda_io_num;
    int scl_io_num;
    int clk_source;
    uint8_t glitch_ignore_cnt;
    struct { bool enable_internal_pullup; } flags;
} i2c_master_bus_config_t;
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *cfg, i2c_master_bus_handle_t *out);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/i2s_std.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *i2s_chan_handle_t;
#define I2S_ROLE_MASTER 0
#define I2S_DATA_BIT_WIDTH_16BIT 16
#define I2S_SLOT_MODE_STEREO 2
typedef struct { int id; int role; bool auto_clear; } i2s_chan_config_t;
#define I2S_CHANNEL_DEFAULT_CONFIG(num, r) { .id = (num), .role = (r), .auto_clear = false }
typedef struct { uint32_t sample_rate_hz; int mclk_multiple; } i2s_std_clk_config_t;
typedef struct { int bits; int mode; } i2s_std_slot_config_t;
typedef struct { int mclk, bclk, ws, dout, din; struct { bool mclk_inv, bclk_inv, ws_inv; } invert_flags; } i2s_std_gpio_config_t;
typedef struct { i2s_std_clk_config_t clk_cfg; i2s_std_slot_config_t slot_cfg; i2s_std_gpio_config_t gpio_cfg; } i2s_std_config_t;
#define I2S_STD_CLK_DEFAULT_CONFIG(sr) { .sample_rate_hz = (sr), .mclk_multiple = 256 }
#define I2S_STD_PHILIPS_SLOT_DEFAULT_CONFIG(b, m) { .bits = (b), .mode = (m) }
esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_std_mode(i2s_chan_handle_t ch, const i2s_std_config_t *cfg);
esp_err_t i2s_channel_enable(i2s_chan_handle_t ch);
esp_err_t i2s_channel_disable(i2s_chan_handle_t ch);
esp_err_t i2s_channel_read(i2s_chan_handle_t ch, void *buf, size_t bytes, size_t *out, uint32_t tmo);
esp_err_t i2s_channel_write(i2s_chan_handle_t ch, const void *buf, size_t bytes, size_t *out, uint32_t tmo);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_codec_dev_defaults.h"),
        r#"#pragma once
#include "driver/i2c_master.h"
#include "driver/i2s_std.h"
#define ES8311_CODEC_DEFAULT_ADDR 0x30
#define ESP_CODEC_DEV_WORK_MODE_BOTH 3
#define ESP_CODEC_DEV_TYPE_IN_OUT 3
#define ESP_CODEC_DEV_OK 0
typedef struct { int id; } audio_codec_ctrl_if_t;
typedef struct { int id; } audio_codec_data_if_t;
typedef struct { int id; } audio_codec_gpio_if_t;
typedef struct { int id; } audio_codec_if_t;
typedef struct { int port; uint8_t addr; i2c_master_bus_handle_t bus_handle; } audio_codec_i2c_cfg_t;
typedef struct { int port; i2s_chan_handle_t rx_handle; i2s_chan_handle_t tx_handle; } audio_codec_i2s_cfg_t;
typedef struct { float pa_voltage; float codec_dac_voltage; } esp_codec_dev_hw_gain_t;
typedef struct {
    const audio_codec_ctrl_if_t *ctrl_if;
    const audio_codec_gpio_if_t *gpio_if;
    int codec_mode;
    bool master_mode;
    bool use_mclk;
    int pa_pin;
    bool pa_reverted;
    esp_codec_dev_hw_gain_t hw_gain;
    int mclk_div;
} es8311_codec_cfg_t;
const audio_codec_ctrl_if_t *audio_codec_new_i2c_ctrl(const audio_codec_i2c_cfg_t *cfg);
const audio_codec_data_if_t *audio_codec_new_i2s_data(const audio_codec_i2s_cfg_t *cfg);
const audio_codec_gpio_if_t *audio_codec_new_gpio(void);
const audio_codec_if_t *es8311_codec_new(const es8311_codec_cfg_t *cfg);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_codec_dev.h"),
        r#"#pragma once
#include "esp_codec_dev_defaults.h"
typedef void *esp_codec_dev_handle_t;
typedef struct { int dev_type; const audio_codec_if_t *codec_if; const audio_codec_data_if_t *data_if; } esp_codec_dev_cfg_t;
typedef struct { uint8_t bits_per_sample; uint8_t channel; uint16_t channel_mask; uint32_t sample_rate; } esp_codec_dev_sample_info_t;
esp_codec_dev_handle_t esp_codec_dev_new(const esp_codec_dev_cfg_t *cfg);
int esp_codec_dev_open(esp_codec_dev_handle_t h, const esp_codec_dev_sample_info_t *info);
int esp_codec_dev_set_out_vol(esp_codec_dev_handle_t h, int vol);
int esp_codec_dev_set_in_gain(esp_codec_dev_handle_t h, float db);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_codec_dev_vol.h"), "#pragma once\n").unwrap();

    let auto_src = r#"
fn es_i2s_init() int {
    es_check_ok(es_i2s_new_chan(0, 0, 1))
    es_check_ok(es_i2s_init_std(1, 16000, 384, 16, 2, 30, 27, 29, 26, 28))
    es_check_ok(es_i2s_init_std(0, 16000, 384, 16, 2, 30, 27, 29, 26, 28))
    es_check_ok(es_i2s_enable(1))
    es_check_ok(es_i2s_enable(0))
    return 0
}

fn es_codec_init() int {
    es_check_ok(es_i2c_new_bus(0, 31, 32, 7, 1))
    es_codec_new_stack(0, 48, 0, 3, 53, 5.0f32, 3.3f32, 384)
    if es_codec_open(16, 2, 3, 16000) != 0 {
        es_log_e("Open codec device failed")
        return -1
    }
    if es_codec_set_vol(75) != 0 {
        es_log_e("set output volume failed")
        return -1
    }
    if es_codec_set_gain(24.0f32) != 0 {
        es_log_e("set input gain failed")
        return -1
    }
    return 0
}

fn es_echo_run() int {
    es_log_i("[echo] Echo start")
    var frame = 0
    while frame < 3 {
        let r_rc = es_i2s_read(2400, 1000)
        if r_rc != 0 {
            es_log_e("[echo] i2s read failed")
            return -1
        }
        let br = es_last_bytes_read()
        let w_rc = es_i2s_write(2400, 1000)
        if w_rc != 0 {
            es_log_e("[echo] i2s write failed")
            return -1
        }
        let bw = es_last_bytes_written()
        if br != bw {
            es_log_short_write(br, bw)
        }
        frame = frame + 1
    }
    return 0
}

fn es_app_main() int {
    es_print_banner()
    if es_i2s_init() != 0 {
        es_log_e("i2s driver init failed")
        return -1
    } else {
        es_log_i("i2s driver init success")
    }
    if es_codec_init() != 0 {
        es_log_e("es8311 codec init failed")
        return -1
    } else {
        es_log_i("es8311 codec init success")
    }
    es_spawn_task("i2s_echo", 8192, 5)
    es_echo_run()
    return 0
}

fn main() int {
    es_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_59_es8311",
        "espidf_es8311",
        &[
            EspFnSpec::pure("es_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("es_print_banner", vec![], ResOut::Void),
            EspFnSpec::pure("es_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("es_log_e", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("es_log_short_write", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("es_i2s_new_chan", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_i2s_init_std", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_i2s_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_i2c_new_bus", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_codec_new_stack", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::F32, ResKind::F32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("es_codec_open", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_codec_set_vol", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_codec_set_gain", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("es_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("es_i2s_read", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_last_bytes_read", vec![], ResOut::I32),
            EspFnSpec::pure("es_i2s_write", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("es_last_bytes_written", vec![], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_59_es8311", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_59_es8311", &trip);

    let mock_c = scratch.path().join("mock_es8311.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/i2c_master.h"
#include "driver/i2s_std.h"
#include "esp_codec_dev.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static audio_codec_ctrl_if_t g_ctrl = {1};
static audio_codec_data_if_t g_data = {2};
static audio_codec_gpio_if_t g_gpio = {3};
static audio_codec_if_t g_codec = {4};
static uint8_t g_pcm_buf[2400];
static int g_frame = 0;
static size_t g_last_br = 0;
static size_t g_last_bw = 0;

static uint32_t fnv1a(const uint8_t *b, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 16777619u; }
    return h;
}

esp_err_t i2s_new_channel(const i2s_chan_config_t *c, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) {
    printf("i2s_new(id=%d,role=%d,clr=%d)\n", c->id, c->role, c->auto_clear ? 1 : 0);
    *tx = (void *)0x10; *rx = (void *)0x20;
    return 0;
}
esp_err_t i2s_channel_init_std_mode(i2s_chan_handle_t ch, const i2s_std_config_t *c) {
    printf("i2s_std(%s,sr=%u,mclk_x=%d,bits=%d,slot=%d,pins=%d/%d/%d/%d/%d)\n",
           ch == (void *)0x10 ? "tx" : "rx", (unsigned)c->clk_cfg.sample_rate_hz, c->clk_cfg.mclk_multiple,
           c->slot_cfg.bits, c->slot_cfg.mode, c->gpio_cfg.mclk, c->gpio_cfg.bclk, c->gpio_cfg.ws, c->gpio_cfg.dout, c->gpio_cfg.din);
    return 0;
}
esp_err_t i2s_channel_enable(i2s_chan_handle_t ch) { printf("i2s_en(%s)\n", ch == (void *)0x10 ? "tx" : "rx"); return 0; }
esp_err_t i2s_channel_disable(i2s_chan_handle_t ch) { (void)ch; return 0; }
esp_err_t i2s_channel_read(i2s_chan_handle_t ch, void *buf, size_t bytes, size_t *out, uint32_t tmo) {
    (void)ch;
#ifdef OFFICIAL_DRIVER
    if (g_frame >= 3) longjmp(g_done_jmp, 1);
#endif
    uint8_t *p = (uint8_t *)buf;
    for (size_t i = 0; i < bytes; i++) p[i] = (uint8_t)((i * 13u + (size_t)g_frame * 29u) & 0xFFu);
    *out = bytes;
    g_last_br = bytes;
    printf("i2s_read(f=%d,n=%u,tmo=%u,fnv=%08x)\n", g_frame, (unsigned)bytes, (unsigned)tmo, fnv1a(p, bytes));
    return 0;
}
esp_err_t i2s_channel_write(i2s_chan_handle_t ch, const void *buf, size_t bytes, size_t *out, uint32_t tmo) {
    (void)ch;
    size_t w = (g_frame == 1) ? 1800u : bytes;
    *out = w;
    g_last_bw = w;
    printf("i2s_write(f=%d,req=%u,w=%u,tmo=%u,fnv=%08x)\n", g_frame, (unsigned)bytes, (unsigned)w, (unsigned)tmo, fnv1a((const uint8_t *)buf, bytes));
    g_frame++;
    return 0;
}
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *c, i2c_master_bus_handle_t *out) {
    printf("i2c_bus(port=%d,sda=%d,scl=%d,glitch=%u,pu=%d)\n", c->i2c_port, c->sda_io_num, c->scl_io_num, (unsigned)c->glitch_ignore_cnt, c->flags.enable_internal_pullup ? 1 : 0);
    *out = (void *)0x30; return 0;
}
const audio_codec_ctrl_if_t *audio_codec_new_i2c_ctrl(const audio_codec_i2c_cfg_t *c) {
    printf("codec_i2c(port=%d,addr=0x%02x)\n", c->port, (unsigned)c->addr);
    return &g_ctrl;
}
const audio_codec_data_if_t *audio_codec_new_i2s_data(const audio_codec_i2s_cfg_t *c) {
    printf("codec_i2s(port=%d)\n", c->port);
    return &g_data;
}
const audio_codec_gpio_if_t *audio_codec_new_gpio(void) { return &g_gpio; }
const audio_codec_if_t *es8311_codec_new(const es8311_codec_cfg_t *c) {
    printf("es8311_new(mode=%d,pa=%d,pa_v=%.1f,dac_v=%.1f,mclk_div=%d)\n",
           c->codec_mode, c->pa_pin, c->hw_gain.pa_voltage, c->hw_gain.codec_dac_voltage, c->mclk_div);
    return &g_codec;
}
esp_codec_dev_handle_t esp_codec_dev_new(const esp_codec_dev_cfg_t *c) {
    printf("codec_dev_new(type=%d)\n", c->dev_type);
    return (void *)0x40;
}
int esp_codec_dev_open(esp_codec_dev_handle_t h, const esp_codec_dev_sample_info_t *i) {
    (void)h;
    printf("codec_open(bits=%u,ch=%u,mask=0x%x,sr=%u)\n", (unsigned)i->bits_per_sample, (unsigned)i->channel, (unsigned)i->channel_mask, (unsigned)i->sample_rate);
    return 0;
}
int esp_codec_dev_set_out_vol(esp_codec_dev_handle_t h, int vol) { (void)h; printf("codec_vol(%d)\n", vol); return 0; }
int esp_codec_dev_set_in_gain(esp_codec_dev_handle_t h, float db) { (void)h; printf("codec_gain(%.1f)\n", db); return 0; }
void vTaskDelay(TickType_t t) { (void)t; }
void vTaskDelete(void *t) { (void)t; }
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
void es_check_ok(int32_t rc) { if (rc != 0) exit(119); }
void es_print_banner(void) { printf("i2s es8311 codec example start\n-----------------------------\n"); }
void es_log_i(const uint8_t *s, uint64_t n) { printf("I i2s_es8311: %.*s\n", (int)n, (const char *)s); }
void es_log_e(const uint8_t *s, uint64_t n) { printf("E i2s_es8311: %.*s\n", (int)n, (const char *)s); }
void es_log_short_write(int32_t br, int32_t bw) { printf("W i2s_es8311: [echo] %d bytes read but only %d bytes are written\n", br, bw); }
int32_t es_i2s_new_chan(int32_t id, int32_t role, int32_t clr) {
    i2s_chan_config_t c = { id, role, clr != 0 };
    i2s_chan_handle_t tx, rx;
    return i2s_new_channel(&c, &tx, &rx);
}
int32_t es_i2s_init_std(int32_t is_tx, int32_t sr, int32_t mx, int32_t bits, int32_t slot, int32_t mck, int32_t bck, int32_t ws, int32_t dout, int32_t din) {
    i2s_std_config_t c = { { (uint32_t)sr, mx }, { bits, slot }, { mck, bck, ws, dout, din, { false, false, false } } };
    return i2s_channel_init_std_mode(is_tx ? (void *)0x10 : (void *)0x20, &c);
}
int32_t es_i2s_enable(int32_t is_tx) { return i2s_channel_enable(is_tx ? (void *)0x10 : (void *)0x20); }
int32_t es_i2c_new_bus(int32_t port, int32_t sda, int32_t scl, int32_t gl, int32_t pu) {
    i2c_master_bus_config_t c = { port, sda, scl, 0, (uint8_t)gl, { pu != 0 } };
    i2c_master_bus_handle_t h = NULL;
    return i2c_new_master_bus(&c, &h);
}
void es_codec_new_stack(int32_t i2c_p, int32_t addr, int32_t i2s_p, int32_t mode, int32_t pa, float pav, float dacv, int32_t mdiv) {
    audio_codec_i2c_cfg_t ic = { i2c_p, (uint8_t)addr, (void *)0x30 };
    audio_codec_i2s_cfg_t sc = { i2s_p, (void *)0x20, (void *)0x10 };
    const audio_codec_ctrl_if_t *ci = audio_codec_new_i2c_ctrl(&ic);
    const audio_codec_data_if_t *di = audio_codec_new_i2s_data(&sc);
    const audio_codec_gpio_if_t *gi = audio_codec_new_gpio();
    es8311_codec_cfg_t ec = { ci, gi, mode, false, true, pa, false, { pav, dacv }, mdiv };
    const audio_codec_if_t *ei = es8311_codec_new(&ec);
    esp_codec_dev_cfg_t dc = { ESP_CODEC_DEV_TYPE_IN_OUT, ei, di };
    (void)esp_codec_dev_new(&dc);
}
int32_t es_codec_open(int32_t bits, int32_t ch, int32_t mask, int32_t sr) {
    esp_codec_dev_sample_info_t s = { (uint8_t)bits, (uint8_t)ch, (uint16_t)mask, (uint32_t)sr };
    return esp_codec_dev_open((void *)0x40, &s);
}
int32_t es_codec_set_vol(int32_t vol) { return esp_codec_dev_set_out_vol((void *)0x40, vol); }
int32_t es_codec_set_gain(float db) { return esp_codec_dev_set_in_gain((void *)0x40, db); }
void es_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
int32_t es_i2s_read(int32_t bytes, int32_t tmo) {
    size_t out = 0;
    return i2s_channel_read((void *)0x20, g_pcm_buf, (size_t)bytes, &out, (uint32_t)tmo);
}
int32_t es_last_bytes_read(void) { return (int32_t)g_last_br; }
int32_t es_i2s_write(int32_t bytes, int32_t tmo) {
    size_t out = 0;
    return i2s_channel_write((void *)0x10, g_pcm_buf, (size_t)bytes, &out, (uint32_t)tmo);
}
int32_t es_last_bytes_written(void) { return (int32_t)g_last_bw; }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t es_app_main(void);
int main(void) { (void)es_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_es_app_main(void);\nint32_t es_app_main(void) { return fn_es_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_MODE_ECHO=1",
            "-DCONFIG_EXAMPLE_VOICE_VOLUME=75",
            "-DCONFIG_EXAMPLE_MIC_GAIN=24",
            "-DCONFIG_EXAMPLE_PA_CTRL_IO=53",
            "-DCONFIG_EXAMPLE_I2C_SCL_IO=32",
            "-DCONFIG_EXAMPLE_I2C_SDA_IO=31",
            "-DCONFIG_EXAMPLE_I2S_MCLK_IO=30",
            "-DCONFIG_EXAMPLE_I2S_BCLK_IO=27",
            "-DCONFIG_EXAMPLE_I2S_WS_IO=29",
            "-DCONFIG_EXAMPLE_I2S_DOUT_IO=26",
            "-DCONFIG_EXAMPLE_I2S_DIN_IO=28",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official i2s_es8311");
    assert_eq!(aas_out, off_out, "AA2C-std != Official i2s_es8311");
    assert_eq!(ra_out, off_out, "RA2C != Official i2s_es8311");
    assert!(
        off_out.contains("es8311_new(mode=3,pa=53,pa_v=5.0,dac_v=3.3,mclk_div=384)")
            && off_out.contains("2400 bytes read but only 1800 bytes are written")
    );

    println!(
        "[T12-59 i2s/es8311_codec] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 12 — EXAMPLE 60: `peripherals/uart/uart_events/main/uart_events_example_main.c`
// UART Hardware Event Queue (DATA / OVF / FULL / BREAK / PARITY / FRAME / PATTERN)
// ============================================================================
#[test]
fn t12_60_espidf_uart_events_parity() {
    let scratch = ScratchDir::new("t12_uart_evts");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/uart/uart_events/main/uart_events_example_main.c");
    assert!(official_c.is_file(), "official uart_events_example_main.c missing");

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
#include <string.h>
#include <assert.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *QueueHandle_t;
#define ESP_OK 0
#define portMAX_DELAY 0xffffffffu
#define portTICK_PERIOD_MS 10
#define bzero(p, n) memset((p), 0, (n))
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nBaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t w);\nvoid xQueueReset(QueueHandle_t q);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOG_INFO 3\nvoid esp_log_level_set(const char *tag, int lvl);\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/uart.h"),
        r#"#pragma once
#include "freertos/queue.h"
#define UART_NUM_0 0
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
#define UART_PIN_NO_CHANGE (-1)
typedef enum {
    UART_DATA = 0, UART_BREAK = 1, UART_BUFFER_FULL = 2, UART_FIFO_OVF = 3,
    UART_FRAME_ERR = 4, UART_PARITY_ERR = 5, UART_DATA_BREAK = 6, UART_PATTERN_DET = 7
} uart_event_type_t;
typedef struct { uart_event_type_t type; size_t size; bool timeout_flag; } uart_event_t;
typedef struct { int baud_rate, data_bits, parity, stop_bits, flow_ctrl, source_clk; } uart_config_t;
esp_err_t uart_driver_install(int port, int rx_sz, int tx_sz, int q_sz, QueueHandle_t *q, int flags);
esp_err_t uart_param_config(int port, const uart_config_t *cfg);
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts);
esp_err_t uart_enable_pattern_det_baud_intr(int port, char chr, uint8_t num, int tout, int post, int pre);
esp_err_t uart_pattern_queue_reset(int port, int len);
int uart_read_bytes(int port, void *buf, uint32_t len, TickType_t w);
int uart_write_bytes(int port, const void *src, size_t len);
esp_err_t uart_flush_input(int port);
esp_err_t uart_get_buffered_data_len(int port, size_t *out);
int uart_pattern_pop_pos(int port);
"#,
    ).unwrap();

    let auto_src = r#"
fn uart_event_loop() int {
    var running = 1
    while running != 0 {
        let got = ue_queue_recv()
        if got == 0 {
            running = 0
        } else {
            let etype = ue_ev_type()
            let esize = ue_ev_size()
            ue_log_hdr(0)
            if etype == 0 {
                ue_log_data_sz(esize)
                ue_read_echo(0, esize)
            } else if etype == 3 {
                ue_log_i("hw fifo overflow")
                ue_flush_and_reset(0)
            } else if etype == 2 {
                ue_log_i("ring buffer full")
                ue_flush_and_reset(0)
            } else if etype == 1 {
                ue_log_i("uart rx break")
            } else if etype == 5 {
                ue_log_i("uart parity error")
            } else if etype == 4 {
                ue_log_i("uart frame error")
            } else if etype == 7 {
                let bsz = ue_buffered_len(0)
                let pos = ue_pat_pop_pos(0)
                ue_log_pat_hdr(pos, bsz)
                if pos == -1 {
                    ue_flush_input(0)
                } else {
                    ue_read_pat_pair(0, pos, 3)
                }
            } else {
                ue_log_other(etype)
            }
        }
    }
    return 0
}

fn ue_app_main() int {
    ue_set_log_level(3)
    ue_driver_install(0, 2048, 2048, 20)
    ue_param_config(0, 115200, 3, 0, 1, 0)
    ue_set_log_level(3)
    ue_set_pin(0, -1, -1, -1, -1)
    ue_enable_pattern(0, 43, 3, 9, 0, 0)
    ue_pat_queue_reset(0, 20)
    ue_spawn_task("uart_event_task", 3072, 12)
    uart_event_loop()
    return 0
}

fn main() int {
    ue_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_60_uart_evts",
        "espidf_uart_evts",
        &[
            EspFnSpec::pure("ue_set_log_level", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_driver_install", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_param_config", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_set_pin", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_enable_pattern", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_pat_queue_reset", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_queue_recv", vec![], ResOut::I32),
            EspFnSpec::pure("ue_ev_type", vec![], ResOut::I32),
            EspFnSpec::pure("ue_ev_size", vec![], ResOut::I32),
            EspFnSpec::pure("ue_log_hdr", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_log_data_sz", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_read_echo", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ue_flush_and_reset", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_buffered_len", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ue_pat_pop_pos", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ue_log_pat_hdr", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_flush_input", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_read_pat_pair", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ue_log_other", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_60_uart_evts", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_60_uart_evts", &trip);

    let mock_c = scratch.path().join("mock_uart_evts.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/uart.h"
#include "esp_log.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static int g_ev_idx = 0;
static int g_pat_idx = 0;
static int g_rd_step = 0;
static uart_event_t g_cur_ev;

static const uart_event_t kEvs[9] = {
    { UART_DATA, 12, false },
    { UART_FIFO_OVF, 0, false },
    { UART_BUFFER_FULL, 0, false },
    { UART_BREAK, 0, false },
    { UART_PARITY_ERR, 0, false },
    { UART_FRAME_ERR, 0, false },
    { UART_PATTERN_DET, 0, false },
    { UART_PATTERN_DET, 0, false },
    { (uart_event_type_t)99, 0, false },
};

void esp_log_level_set(const char *t, int l) { printf("log_lvl(%s,%d)\n", t, l); }
esp_err_t uart_driver_install(int p, int rx, int tx, int q, QueueHandle_t *oq, int f) {
    (void)f; *oq = (void *)0x88; printf("uart_install(p=%d,rx=%d,tx=%d,q=%d)\n", p, rx, tx, q); return 0;
}
esp_err_t uart_param_config(int p, const uart_config_t *c) {
    printf("uart_cfg(p=%d,baud=%d,bits=%d,par=%d,stop=%d,fc=%d)\n", p, c->baud_rate, c->data_bits, c->parity, c->stop_bits, c->flow_ctrl);
    return 0;
}
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) { printf("uart_pin(%d,%d,%d,%d,%d)\n", p, tx, rx, rts, cts); return 0; }
esp_err_t uart_enable_pattern_det_baud_intr(int p, char ch, uint8_t n, int t, int po, int pr) {
    printf("uart_pat(p=%d,ch='%c',n=%u,t=%d,%d,%d)\n", p, ch, (unsigned)n, t, po, pr); return 0;
}
esp_err_t uart_pattern_queue_reset(int p, int len) { printf("uart_pat_q(%d,%d)\n", p, len); return 0; }
int uart_read_bytes(int p, void *buf, uint32_t len, TickType_t w) {
    (void)p; (void)w;
    int s = g_rd_step++;
    if (s == 0) { memcpy(buf, "Hello UART0!", len); }
    else if (s == 1) { memcpy(buf, "CMD01", len); }
    else { memcpy(buf, "+++", len); }
    return (int)len;
}
int uart_write_bytes(int p, const void *src, size_t len) {
    printf("uart_tx(p=%d,'%.*s')\n", p, (int)len, (const char *)src);
    return (int)len;
}
esp_err_t uart_flush_input(int p) { printf("uart_flush(%d)\n", p); return 0; }
esp_err_t uart_get_buffered_data_len(int p, size_t *out) { (void)p; *out = (g_pat_idx == 0) ? 8 : 16; return 0; }
int uart_pattern_pop_pos(int p) { (void)p; int r = (g_pat_idx == 0) ? 5 : -1; g_pat_idx++; return r; }
void xQueueReset(QueueHandle_t q) { (void)q; printf("q_reset()\n"); }
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t w) {
    (void)q; (void)w;
    if (g_ev_idx >= 9) {
#ifdef OFFICIAL_DRIVER
        longjmp(g_done_jmp, 1);
#else
        return 0;
#endif
    }
    g_cur_ev = kEvs[g_ev_idx++];
    if (buf) memcpy(buf, &g_cur_ev, sizeof(g_cur_ev));
    return 1;
}
void vTaskDelete(void *t) { (void)t; }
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
void ue_set_log_level(int32_t l) { esp_log_level_set("uart_events", l); }
void ue_driver_install(int32_t p, int32_t rx, int32_t tx, int32_t q) { QueueHandle_t h; uart_driver_install(p, rx, tx, q, &h, 0); }
void ue_param_config(int32_t p, int32_t b, int32_t d, int32_t par, int32_t st, int32_t fc) {
    uart_config_t c = { b, d, par, st, fc, 0 }; uart_param_config(p, &c);
}
void ue_set_pin(int32_t p, int32_t tx, int32_t rx, int32_t rts, int32_t cts) { uart_set_pin(p, tx, rx, rts, cts); }
void ue_enable_pattern(int32_t p, int32_t ch, int32_t n, int32_t t, int32_t po, int32_t pr) {
    uart_enable_pattern_det_baud_intr(p, (char)ch, (uint8_t)n, t, po, pr);
}
void ue_pat_queue_reset(int32_t p, int32_t len) { uart_pattern_queue_reset(p, len); }
void ue_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
int32_t ue_queue_recv(void) { uart_event_t ev; return xQueueReceive((void *)0x88, &ev, portMAX_DELAY); }
int32_t ue_ev_type(void) { return (int32_t)g_cur_ev.type; }
int32_t ue_ev_size(void) { return (int32_t)g_cur_ev.size; }
void ue_log_hdr(int32_t p) { printf("I uart_events: uart[%d] event:\n", p); }
void ue_log_data_sz(int32_t sz) { printf("I uart_events: [UART DATA]: %d\n", sz); }
void ue_read_echo(int32_t p, int32_t sz) {
    uint8_t buf[64] = {0};
    uart_read_bytes(p, buf, (uint32_t)sz, portMAX_DELAY);
    printf("I uart_events: [DATA EVT]:\n");
    uart_write_bytes(p, buf, (size_t)sz);
}
void ue_log_i(const uint8_t *s, uint64_t n) { printf("I uart_events: %.*s\n", (int)n, (const char *)s); }
void ue_flush_and_reset(int32_t p) { uart_flush_input(p); xQueueReset((void *)0x88); }
int32_t ue_buffered_len(int32_t p) { size_t b = 0; uart_get_buffered_data_len(p, &b); return (int32_t)b; }
int32_t ue_pat_pop_pos(int32_t p) { return uart_pattern_pop_pos(p); }
void ue_log_pat_hdr(int32_t pos, int32_t bsz) { printf("I uart_events: [UART PATTERN DETECTED] pos: %d, buffered size: %d\n", pos, bsz); }
void ue_flush_input(int32_t p) { uart_flush_input(p); }
void ue_read_pat_pair(int32_t p, int32_t pos, int32_t plen) {
    uint8_t d[64] = {0}, pat[16] = {0};
    uart_read_bytes(p, d, (uint32_t)pos, 10);
    uart_read_bytes(p, pat, (uint32_t)plen, 10);
    printf("I uart_events: read data: %s\n", (const char *)d);
    printf("I uart_events: read pat : %s\n", (const char *)pat);
}
void ue_log_other(int32_t t) { printf("I uart_events: uart event type: %d\n", t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t ue_app_main(void);
int main(void) { (void)ue_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ue_app_main(void);\nint32_t ue_app_main(void) { return fn_ue_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official uart_events");
    assert_eq!(aas_out, off_out, "AA2C-std != Official uart_events");
    assert_eq!(ra_out, off_out, "RA2C != Official uart_events");
    assert!(
        off_out.contains("uart_tx(p=0,'Hello UART0!')")
            && off_out.contains("read data: CMD01")
            && off_out.contains("read pat : +++")
            && off_out.contains("uart event type: 99")
    );

    println!(
        "[T12-60 uart/uart_events] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 12 — EXAMPLE 61: `storage/partition_api/partition_ops/main/main.c`
// SPI Flash Partition API (Find / Erase / Write / Readback / Sector Erase)
// ============================================================================
#[test]
fn t12_61_espidf_partition_ops_parity() {
    let scratch = ScratchDir::new("t12_part_ops");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("storage/partition_api/partition_ops/main/main.c");
    assert!(official_c.is_file(), "official partition_ops main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_partition.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(121); } while (0)
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_ANY 0xff
typedef struct { const char *label; uint32_t size; uint32_t erase_size; } esp_partition_t;
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label);
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t size);
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t size);
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *dst, size_t size);
"#,
    ).unwrap();

    let auto_src = r#"
fn part_app_main() int {
    let p_sz = po_find_first(1, 255, "storage")
    let e_sz = po_erase_size()
    po_check_ok(po_erase_range(0, p_sz))
    po_check_ok(po_write_str(0, "ESP-IDF Partition Operations Example (Read, Erase, Write)"))
    po_log_written("ESP-IDF Partition Operations Example (Read, Erase, Write)")
    let rd_ok = po_read_verify_str(0, "ESP-IDF Partition Operations Example (Read, Erase, Write)")
    po_check_true(rd_ok)
    po_log_read("ESP-IDF Partition Operations Example (Read, Erase, Write)")
    po_check_ok(po_erase_range(0, e_sz))
    let er_ok = po_read_verify_ff(0, 58)
    po_check_true(er_ok)
    po_log_i("Erased data")
    po_log_i("Example end")
    return 0
}

fn main() int {
    part_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_61_part_ops",
        "espidf_part_ops",
        &[
            EspFnSpec::pure("po_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("po_check_true", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("po_find_first", vec![ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("po_erase_size", vec![], ResOut::I32),
            EspFnSpec::pure("po_erase_range", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("po_write_str", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("po_log_written", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("po_read_verify_str", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("po_log_read", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("po_read_verify_ff", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("po_log_i", vec![ResKind::ViewText], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_61_part_ops", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_61_part_ops", &trip);

    let mock_c = scratch.path().join("mock_part_ops.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include "esp_partition.h"

static const esp_partition_t g_part = { "storage", 0x40000u, 0x1000u };
static uint8_t g_flash[4096];

const esp_partition_t *esp_partition_find_first(int t, int st, const char *lbl) {
    printf("part_find(t=%d,st=%d,lbl=%s)\n", t, st, lbl);
    return &g_part;
}
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t sz) {
    (void)p;
    size_t n = (off < sizeof(g_flash)) ? ((off + sz > sizeof(g_flash)) ? sizeof(g_flash) - off : sz) : 0;
    if (n > 0) memset(g_flash + off, 0xFF, n);
    printf("part_erase(off=%u,sz=%u)\n", (unsigned)off, (unsigned)sz);
    return 0;
}
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t sz) {
    (void)p;
    memcpy(g_flash + off, src, sz);
    printf("part_write(off=%u,sz=%u)\n", (unsigned)off, (unsigned)sz);
    return 0;
}
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *dst, size_t sz) {
    (void)p;
    memcpy(dst, g_flash + off, sz);
    printf("part_read(off=%u,sz=%u)\n", (unsigned)off, (unsigned)sz);
    return 0;
}

// Auto FFI hooks
void po_check_ok(int32_t rc) { if (rc != 0) exit(121); }
void po_check_true(int32_t ok) { if (!ok) exit(122); }
int32_t po_find_first(int32_t t, int32_t st, const uint8_t *s, uint64_t n) {
    char lbl[32]; snprintf(lbl, sizeof(lbl), "%.*s", (int)n, (const char *)s);
    const esp_partition_t *p = esp_partition_find_first(t, st, lbl);
    return (int32_t)p->size;
}
int32_t po_erase_size(void) { return (int32_t)g_part.erase_size; }
int32_t po_erase_range(int32_t off, int32_t sz) { return esp_partition_erase_range(&g_part, (size_t)off, (size_t)sz); }
int32_t po_write_str(int32_t off, const uint8_t *s, uint64_t n) {
    char tmp[128] = {0}; memcpy(tmp, s, (size_t)n);
    return esp_partition_write(&g_part, (size_t)off, tmp, (size_t)n + 1);
}
void po_log_written(const uint8_t *s, uint64_t n) { printf("I example: Written data: %.*s\n", (int)n, (const char *)s); }
int32_t po_read_verify_str(int32_t off, const uint8_t *s, uint64_t n) {
    char exp[128] = {0}, got[128] = {0};
    memcpy(exp, s, (size_t)n);
    esp_partition_read(&g_part, (size_t)off, got, (size_t)n + 1);
    return memcmp(exp, got, (size_t)n + 1) == 0 ? 1 : 0;
}
void po_log_read(const uint8_t *s, uint64_t n) { printf("I example: Read data: %.*s\n", (int)n, (const char *)s); }
int32_t po_read_verify_ff(int32_t off, int32_t len) {
    uint8_t got[128], exp[128];
    memset(exp, 0xFF, (size_t)len);
    esp_partition_read(&g_part, (size_t)off, got, (size_t)len);
    return memcmp(exp, got, (size_t)len) == 0 ? 1 : 0;
}
void po_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t part_app_main(void);
int main(void) { (void)part_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_part_app_main(void);\nint32_t part_app_main(void) { return fn_part_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official partition_ops");
    assert_eq!(aas_out, off_out, "AA2C-std != Official partition_ops");
    assert_eq!(ra_out, off_out, "RA2C != Official partition_ops");
    assert!(
        off_out.contains("Read data: ESP-IDF Partition Operations Example (Read, Erase, Write)")
            && off_out.contains("Erased data")
            && off_out.contains("Example end")
    );

    println!(
        "[T12-61 storage/partition_ops] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 12 — EXAMPLE 62: `system/efuse/main/efuse_main.c`
// Hardware eFuse & Security Verification + RS Batch Virtual Write & Readback
// ============================================================================
#[test]
fn t12_62_espidf_efuse_security_parity() {
    let scratch = ScratchDir::new("t12_efuse");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/efuse/main/efuse_main.c");
    assert!(official_c.is_file(), "official efuse_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdlib.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_err.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(122); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_secure_boot.h"), "#pragma once\n#include <stdbool.h>\nbool esp_secure_boot_cfg_verify_release_mode(void);\n").unwrap();
    fs::write(mock_inc.join("esp_flash_encrypt.h"), "#pragma once\n#include <stdbool.h>\nbool esp_flash_encryption_cfg_verify_release_mode(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_efuse.h"),
        r#"#pragma once
#include "esp_err.h"
#include <stddef.h>
typedef enum { EFUSE_CODING_SCHEME_NONE = 0, EFUSE_CODING_SCHEME_3_4 = 1, EFUSE_CODING_SCHEME_REPEAT = 2, EFUSE_CODING_SCHEME_RS = 3 } esp_efuse_coding_scheme_t;
#define EFUSE_BLK3 3
esp_efuse_coding_scheme_t esp_efuse_get_coding_scheme(int blk);
esp_err_t esp_efuse_read_field_blob(int field, void *dst, size_t bits);
esp_err_t esp_efuse_read_field_cnt(int field, size_t *out);
esp_err_t esp_efuse_write_field_blob(int field, const void *src, size_t bits);
esp_err_t esp_efuse_write_field_cnt(int field, size_t cnt);
esp_err_t esp_efuse_batch_write_begin(void);
esp_err_t esp_efuse_batch_write_commit(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_efuse_table.h"),
        "#pragma once\n#define ESP_EFUSE_MAC_FACTORY 1\n#define ESP_EFUSE_SECURE_VERSION 2\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_efuse_custom_table.h"),
        "#pragma once\n#define ESP_EFUSE_MODULE_VERSION 10\n#define ESP_EFUSE_DEVICE_ROLE 11\n#define ESP_EFUSE_SETTING_1 12\n#define ESP_EFUSE_SETTING_2 13\n#define ESP_EFUSE_CUSTOM_SECURE_VERSION 14\n",
    ).unwrap();

    let auto_src = r#"
fn print_dev_desc(mv int, role int, s1 int, s2 int, csv int) int {
    ef_log_i_int("module_version = ", mv)
    if role == 0 {
        ef_log_i("device_role = None")
    } else if role == 1 {
        ef_log_i("device_role = Master")
    } else if role == 2 {
        ef_log_i("device_role = Slave")
    } else {
        ef_log_i("device_role = Not supported")
    }
    ef_log_i_int("setting_1 = ", s1)
    ef_log_i_int("setting_2 = ", s2)
    ef_log_i_int("custom_secure_version = ", csv)
    return 0
}

fn read_dev_desc() int {
    let mv = ef_read_blob(10, 8)
    let role = ef_read_blob(11, 3)
    let s1 = ef_read_blob(12, 6)
    let s2 = ef_read_blob(13, 5)
    let csv = ef_read_cnt(14)
    print_dev_desc(mv, role, s1, s2, csv)
    return role
}

fn write_dev_desc(mv int, role int, s1 int, s2 int, csv int, cs int) int {
    ef_log_i("write custom efuse fields")
    if cs == 3 {
        ef_log_i("In the case of 3/4 or RS coding scheme, you cannot write efuse fields separately")
        ef_log_i("You should use the batch mode of writing fields for this")
        ef_check_ok(ef_batch_begin())
    }
    ef_check_ok(ef_write_blob(10, mv, 8))
    ef_check_ok(ef_write_blob(11, role, 3))
    ef_check_ok(ef_write_blob(12, s1, 6))
    ef_check_ok(ef_write_blob(13, s2, 5))
    ef_check_ok(ef_write_cnt(14, csv))
    if cs == 3 {
        ef_check_ok(ef_batch_commit())
    }
    return 0
}

fn ef_app_main() int {
    ef_log_i("Start eFuse example")
    if ef_flash_enc_release() != 0 {
        ef_log_i("Flash Encryption is in RELEASE mode")
    } else {
        ef_log_w("Flash Encryption is NOT in RELEASE mode")
    }
    if ef_sec_boot_release() != 0 {
        ef_log_i("Secure Boot is in RELEASE mode")
    } else {
        ef_log_w("Secure Boot is NOT in RELEASE mode")
    }

    let cs = ef_get_coding_scheme(3)
    if cs == 0 {
        ef_log_i("Coding Scheme NONE")
    } else if cs == 3 {
        ef_log_i("Coding Scheme RS (Reed-Solomon coding)")
    }

    ef_log_i("read efuse fields")
    ef_read_log_mac()
    let sv = ef_read_cnt(2)
    ef_log_i_int("2. read secure_version: ", sv)
    ef_log_i("3. read custom fields")
    let role = read_dev_desc()

    ef_log_w("This example does not burn any efuse in reality only virtually")
    ef_log_w("Write operations in efuse fields are performed virtually")
    if role == 0 {
        write_dev_desc(1, 2, 3, 4, 5, cs)
        read_dev_desc()
    }
    ef_log_i("Done")
    return 0
}

fn main() int {
    ef_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_62_efuse",
        "espidf_efuse",
        &[
            EspFnSpec::pure("ef_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ef_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ef_log_w", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ef_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ef_flash_enc_release", vec![], ResOut::I32),
            EspFnSpec::pure("ef_sec_boot_release", vec![], ResOut::I32),
            EspFnSpec::pure("ef_get_coding_scheme", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ef_read_log_mac", vec![], ResOut::Void),
            EspFnSpec::pure("ef_read_blob", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ef_read_cnt", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ef_batch_begin", vec![], ResOut::I32),
            EspFnSpec::pure("ef_batch_commit", vec![], ResOut::I32),
            EspFnSpec::pure("ef_write_blob", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ef_write_cnt", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_62_efuse", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_62_efuse", &trip);

    let mock_c = scratch.path().join("mock_efuse.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_efuse.h"
#include "esp_efuse_table.h"
#include "esp_efuse_custom_table.h"
#include "esp_secure_boot.h"
#include "esp_flash_encrypt.h"

static uint8_t g_mv = 0, g_role = 0, g_s1 = 0, g_s2 = 0;
static size_t g_csv = 0;

bool esp_flash_encryption_cfg_verify_release_mode(void) { return true; }
bool esp_secure_boot_cfg_verify_release_mode(void) { return false; }
esp_efuse_coding_scheme_t esp_efuse_get_coding_scheme(int blk) {
    printf("efuse_cs(blk=%d)\n", blk);
    return EFUSE_CODING_SCHEME_RS;
}
esp_err_t esp_efuse_read_field_blob(int field, void *dst, size_t bits) {
    (void)bits;
    if (field == ESP_EFUSE_MAC_FACTORY) {
        uint8_t m[6] = { 0x30, 0xae, 0xa4, 0x12, 0x34, 0x56 };
        memcpy(dst, m, 6);
    } else if (field == ESP_EFUSE_MODULE_VERSION) { *(uint8_t *)dst = g_mv; }
    else if (field == ESP_EFUSE_DEVICE_ROLE) { *(uint8_t *)dst = g_role; }
    else if (field == ESP_EFUSE_SETTING_1) { *(uint8_t *)dst = g_s1; }
    else if (field == ESP_EFUSE_SETTING_2) { *(uint8_t *)dst = g_s2; }
    return 0;
}
esp_err_t esp_efuse_read_field_cnt(int field, size_t *out) {
    *out = (field == ESP_EFUSE_SECURE_VERSION) ? 2u : g_csv;
    return 0;
}
esp_err_t esp_efuse_batch_write_begin(void) { printf("efuse_batch_begin()\n"); return 0; }
esp_err_t esp_efuse_batch_write_commit(void) { printf("efuse_batch_commit()\n"); return 0; }
esp_err_t esp_efuse_write_field_blob(int field, const void *src, size_t bits) {
    uint8_t v = *(const uint8_t *)src;
    printf("efuse_wr_blob(f=%d,v=%u,bits=%u)\n", field, (unsigned)v, (unsigned)bits);
    if (field == ESP_EFUSE_MODULE_VERSION) g_mv = v;
    else if (field == ESP_EFUSE_DEVICE_ROLE) g_role = v;
    else if (field == ESP_EFUSE_SETTING_1) g_s1 = v;
    else if (field == ESP_EFUSE_SETTING_2) g_s2 = v;
    return 0;
}
esp_err_t esp_efuse_write_field_cnt(int field, size_t cnt) {
    printf("efuse_wr_cnt(f=%d,cnt=%u)\n", field, (unsigned)cnt);
    if (field == ESP_EFUSE_CUSTOM_SECURE_VERSION) g_csv = cnt;
    return 0;
}

// Auto FFI hooks
void ef_check_ok(int32_t rc) { if (rc != 0) exit(122); }
void ef_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); }
void ef_log_w(const uint8_t *s, uint64_t n) { printf("W example: %.*s\n", (int)n, (const char *)s); }
void ef_log_i_int(const uint8_t *s, uint64_t n, int32_t v) { printf("I example: %.*s%d\n", (int)n, (const char *)s, v); }
int32_t ef_flash_enc_release(void) { return esp_flash_encryption_cfg_verify_release_mode() ? 1 : 0; }
int32_t ef_sec_boot_release(void) { return esp_secure_boot_cfg_verify_release_mode() ? 1 : 0; }
int32_t ef_get_coding_scheme(int32_t b) { return (int32_t)esp_efuse_get_coding_scheme(b); }
void ef_read_log_mac(void) {
    uint8_t m[6] = {0};
    esp_efuse_read_field_blob(ESP_EFUSE_MAC_FACTORY, m, 48);
    printf("I example: 1. read MAC address: %02x:%02x:%02x:%02x:%02x:%02x\n", m[0], m[1], m[2], m[3], m[4], m[5]);
}
int32_t ef_read_blob(int32_t f, int32_t bits) {
    uint8_t v[8] = {0}; esp_efuse_read_field_blob(f, v, (size_t)bits); return (int32_t)v[0];
}
int32_t ef_read_cnt(int32_t f) { size_t c = 0; esp_efuse_read_field_cnt(f, &c); return (int32_t)c; }
int32_t ef_batch_begin(void) { return esp_efuse_batch_write_begin(); }
int32_t ef_batch_commit(void) { return esp_efuse_batch_write_commit(); }
int32_t ef_write_blob(int32_t f, int32_t val, int32_t bits) {
    uint8_t v = (uint8_t)val; return esp_efuse_write_field_blob(f, &v, (size_t)bits);
}
int32_t ef_write_cnt(int32_t f, int32_t cnt) { return esp_efuse_write_field_cnt(f, (size_t)cnt); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t ef_app_main(void);
int main(void) { (void)ef_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ef_app_main(void);\nint32_t ef_app_main(void) { return fn_ef_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_SECURE_FLASH_ENC_ENABLED=1", "-DCONFIG_SECURE_BOOT=1", "-DCONFIG_EFUSE_VIRTUAL=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official efuse");
    assert_eq!(aas_out, off_out, "AA2C-std != Official efuse");
    assert_eq!(ra_out, off_out, "RA2C != Official efuse");
    assert!(
        off_out.contains("Coding Scheme RS (Reed-Solomon coding)")
            && off_out.contains("device_role = None")
            && off_out.contains("efuse_batch_commit()")
            && off_out.contains("device_role = Slave")
    );

    println!(
        "[T12-62 system/efuse] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 12 — EXAMPLE 63: `protocols/mqtt/ssl/main/app_main.c`
// MQTT over TLS/SSL + Partition Mmap Binary Publish + TLS/Refused Error Paths
// ============================================================================
#[test]
fn t12_63_espidf_mqtt_ssl_parity() {
    let scratch = ScratchDir::new("t12_mqtt_ssl");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/mqtt/ssl/main/app_main.c");
    assert!(official_c.is_file(), "official mqtt/ssl app_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <inttypes.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(123); } while (0)
uint32_t esp_get_free_heap_size(void);
const char *esp_get_idf_version(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
#define ESP_LOG_VERBOSE 5
void esp_log_level_set(const char *tag, int lvl);
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, f, ...) printf("W %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, f, ...) ((void)0)
"#,
    ).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("esp_tls.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
esp_err_t esp_event_loop_create_default(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_partition.h"),
        r#"#pragma once
#include "esp_system.h"
#include <stddef.h>
typedef uint32_t esp_partition_mmap_handle_t;
#define ESP_PARTITION_MMAP_DATA 0
typedef struct { uint32_t size; } esp_partition_t;
esp_err_t esp_partition_mmap(const esp_partition_t *p, size_t off, size_t sz, int mem, const void **out_ptr, esp_partition_mmap_handle_t *out_h);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_ota_ops.h"), "#pragma once\n#include \"esp_partition.h\"\nconst esp_partition_t *esp_ota_get_running_partition(void);\n").unwrap();
    fs::write(
        mock_inc.join("mqtt_client.h"),
        r#"#pragma once
#include "esp_event.h"
typedef void *esp_mqtt_client_handle_t;
typedef enum {
    MQTT_EVENT_ERROR = 0, MQTT_EVENT_CONNECTED = 1, MQTT_EVENT_DISCONNECTED = 2,
    MQTT_EVENT_SUBSCRIBED = 3, MQTT_EVENT_UNSUBSCRIBED = 4, MQTT_EVENT_PUBLISHED = 5,
    MQTT_EVENT_DATA = 6
} esp_mqtt_event_id_t;
enum { MQTT_ERROR_TYPE_NONE = 0, MQTT_ERROR_TYPE_TCP_TRANSPORT = 1, MQTT_ERROR_TYPE_CONNECTION_REFUSED = 2 };
typedef struct {
    int error_type;
    int esp_tls_last_esp_err;
    int esp_tls_stack_err;
    int esp_transport_sock_errno;
    int connect_return_code;
} esp_mqtt_error_codes_t;
typedef struct {
    esp_mqtt_event_id_t event_id;
    esp_mqtt_client_handle_t client;
    char *data;
    int data_len;
    char *topic;
    int topic_len;
    int msg_id;
    esp_mqtt_error_codes_t *error_handle;
} esp_mqtt_event_t;
typedef esp_mqtt_event_t *esp_mqtt_event_handle_t;
typedef struct {
    struct {
        struct { const char *uri; } address;
        struct { const char *certificate; } verification;
    } broker;
} esp_mqtt_client_config_t;
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t fn, void *arg);
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos);
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain);
"#,
    ).unwrap();

    let auto_src = r#"
fn send_binary() int {
    let part_sz = mqs_running_part_mmap()
    var bsz = 256
    if part_sz < bsz { bsz = part_sz }
    let mid = mqs_pub_binary("/topic/binary", bsz)
    mqs_log_i_int("binary sent with msg_id=", mid)
    return 0
}

fn on_mqtt_event(ev_id int) int {
    if ev_id == 1 {
        mqs_log_i("MQTT_EVENT_CONNECTED")
        let m1 = mqs_subscribe("/topic/qos0", 0)
        mqs_log_i_int("sent subscribe successful, msg_id=", m1)
        let m2 = mqs_subscribe("/topic/qos1", 1)
        mqs_log_i_int("sent subscribe successful, msg_id=", m2)
        let m3 = mqs_unsubscribe("/topic/qos1")
        mqs_log_i_int("sent unsubscribe successful, msg_id=", m3)
    } else if ev_id == 2 {
        mqs_log_i("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        mqs_log_i_int("MQTT_EVENT_SUBSCRIBED, msg_id=", mqs_ev_msg_id())
        let m4 = mqs_publish("/topic/qos0", "data", 0, 0, 0)
        mqs_log_i_int("sent publish successful, msg_id=", m4)
    } else if ev_id == 4 {
        mqs_log_i_int("MQTT_EVENT_UNSUBSCRIBED, msg_id=", mqs_ev_msg_id())
    } else if ev_id == 5 {
        mqs_log_i_int("MQTT_EVENT_PUBLISHED, msg_id=", mqs_ev_msg_id())
    } else if ev_id == 6 {
        mqs_log_i("MQTT_EVENT_DATA")
        mqs_print_topic_data()
        if mqs_data_is_send_binary() != 0 {
            mqs_log_i("Sending the binary")
            send_binary()
        }
    } else if ev_id == 0 {
        mqs_log_i("MQTT_EVENT_ERROR")
        let et = mqs_err_type()
        if et == 1 {
            mqs_log_tls_err(mqs_err_tls(), mqs_err_stack(), mqs_err_errno())
        } else if et == 2 {
            mqs_log_refused(mqs_err_rc())
        } else {
            mqs_log_unk_err(et)
        }
    } else {
        mqs_log_i_int("Other event id:", ev_id)
    }
    return 0
}

fn mqs_app_main() int {
    mqs_log_i("[APP] Startup..")
    mqs_log_heap()
    mqs_log_idf()
    mqs_set_log_levels()
    mqs_check_ok(mqs_nvs_init())
    mqs_check_ok(mqs_netif_init())
    mqs_check_ok(mqs_evloop_init())
    mqs_check_ok(mqs_example_connect())

    mqs_log_heap()
    mqs_client_init_start("mqtts://mqtt.eclipseprojects.io:8883")

    var i = 0
    while i < 10 {
        let ev = mqs_next_event(i)
        on_mqtt_event(ev)
        i = i + 1
    }
    return 0
}

fn main() int {
    mqs_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_63_mqtt_ssl",
        "espidf_mqtt_ssl",
        &[
            EspFnSpec::pure("mqs_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("mqs_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("mqs_log_i_int", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("mqs_log_heap", vec![], ResOut::Void),
            EspFnSpec::pure("mqs_log_idf", vec![], ResOut::Void),
            EspFnSpec::pure("mqs_set_log_levels", vec![], ResOut::Void),
            EspFnSpec::pure("mqs_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_evloop_init", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_client_init_start", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("mqs_next_event", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mqs_ev_msg_id", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_subscribe", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mqs_unsubscribe", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("mqs_publish", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mqs_print_topic_data", vec![], ResOut::Void),
            EspFnSpec::pure("mqs_data_is_send_binary", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_running_part_mmap", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_pub_binary", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mqs_err_type", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_err_tls", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_err_stack", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_err_errno", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_err_rc", vec![], ResOut::I32),
            EspFnSpec::pure("mqs_log_tls_err", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("mqs_log_refused", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("mqs_log_unk_err", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_63_mqtt_ssl", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_63_mqtt_ssl", &trip);

    let mock_c = scratch.path().join("mock_mqtt_ssl.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_system.h"
#include "esp_log.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "esp_event.h"
#include "protocol_examples_common.h"
#include "esp_ota_ops.h"
#include "mqtt_client.h"

static esp_event_handler_t g_cb = NULL;
static int g_msg_seq = 100;
static const esp_partition_t g_running_part = { 65536u };
static uint8_t g_part_img[256];
static esp_mqtt_error_codes_t g_cur_err;
static esp_mqtt_event_t g_cur_ev;

static uint32_t fnv1a(const uint8_t *b, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 16777619u; }
    return h;
}

uint32_t esp_get_free_heap_size(void) { return 245760u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *t, int l) { printf("log_lvl(%s,%d)\n", t, l); }
esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return 0; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return 0; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop_init()\n"); return 0; }
esp_err_t example_connect(void) { printf("example_connect()\n"); return 0; }
const esp_partition_t *esp_ota_get_running_partition(void) { return &g_running_part; }
esp_err_t esp_partition_mmap(const esp_partition_t *p, size_t off, size_t sz, int mem, const void **out_ptr, esp_partition_mmap_handle_t *out_h) {
    (void)p; (void)off; (void)mem;
    for (size_t i = 0; i < sizeof(g_part_img); i++) g_part_img[i] = (uint8_t)((i * 7u + 3u) & 0xFFu);
    *out_ptr = g_part_img;
    *out_h = 1;
    printf("part_mmap(sz=%u)\n", (unsigned)sz);
    return 0;
}

static void prepare_event(int idx) {
    memset(&g_cur_ev, 0, sizeof(g_cur_ev));
    memset(&g_cur_err, 0, sizeof(g_cur_err));
    g_cur_ev.client = (void *)0xC1;
    g_cur_ev.error_handle = &g_cur_err;
    if (idx == 0) g_cur_ev.event_id = MQTT_EVENT_CONNECTED;
    else if (idx == 1) { g_cur_ev.event_id = MQTT_EVENT_SUBSCRIBED; g_cur_ev.msg_id = 101; }
    else if (idx == 2) { g_cur_ev.event_id = MQTT_EVENT_UNSUBSCRIBED; g_cur_ev.msg_id = 103; }
    else if (idx == 3) { g_cur_ev.event_id = MQTT_EVENT_PUBLISHED; g_cur_ev.msg_id = 104; }
    else if (idx == 4) {
        g_cur_ev.event_id = MQTT_EVENT_DATA;
        g_cur_ev.topic = "/topic/qos0"; g_cur_ev.topic_len = 11;
        g_cur_ev.data = "send binary please"; g_cur_ev.data_len = 18;
    } else if (idx == 5) {
        g_cur_ev.event_id = MQTT_EVENT_ERROR;
        g_cur_err.error_type = MQTT_ERROR_TYPE_TCP_TRANSPORT;
        g_cur_err.esp_tls_last_esp_err = 0x8006;
        g_cur_err.esp_tls_stack_err = 0x2700;
        g_cur_err.esp_transport_sock_errno = 110;
    } else if (idx == 6) {
        g_cur_ev.event_id = MQTT_EVENT_ERROR;
        g_cur_err.error_type = MQTT_ERROR_TYPE_CONNECTION_REFUSED;
        g_cur_err.connect_return_code = 0x05;
    } else if (idx == 7) {
        g_cur_ev.event_id = MQTT_EVENT_ERROR;
        g_cur_err.error_type = 0x42;
    } else if (idx == 8) {
        g_cur_ev.event_id = MQTT_EVENT_DISCONNECTED;
    } else {
        g_cur_ev.event_id = (esp_mqtt_event_id_t)99;
    }
}

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("mqtt_init(uri=%s,cert=%d)\n", cfg->broker.address.uri, cfg->broker.verification.certificate != NULL ? 1 : 0);
    return (void *)0xC1;
}
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int id, esp_event_handler_t fn, void *arg) {
    (void)c; (void)id; (void)arg; g_cb = fn; return 0;
}
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c) {
    (void)c;
    printf("mqtt_start()\n");
#ifdef OFFICIAL_DRIVER
    for (int i = 0; i < 10; i++) {
        prepare_event(i);
        if (g_cb) g_cb(NULL, "MQTT_EVENTS", (int32_t)g_cur_ev.event_id, &g_cur_ev);
    }
#endif
    return 0;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *t, int qos) {
    (void)c; int id = ++g_msg_seq; printf("mqtt_sub(%s,qos=%d)->%d\n", t, qos, id); return id;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *t) {
    (void)c; int id = ++g_msg_seq; printf("mqtt_unsub(%s)->%d\n", t, id); return id;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *t, const char *d, int len, int qos, int ret) {
    (void)c; int id = ++g_msg_seq;
    if (len > 0) printf("mqtt_pub_bin(%s,len=%d,fnv=%08x,q=%d,r=%d)->%d\n", t, len, fnv1a((const uint8_t *)d, (size_t)len), qos, ret, id);
    else printf("mqtt_pub(%s,'%s',q=%d,r=%d)->%d\n", t, d, qos, ret, id);
    return id;
}

// Auto FFI hooks
void mqs_check_ok(int32_t rc) { if (rc != 0) exit(123); }
void mqs_log_i(const uint8_t *s, uint64_t n) { printf("I mqtts_example: %.*s\n", (int)n, (const char *)s); }
void mqs_log_i_int(const uint8_t *s, uint64_t n, int32_t v) { printf("I mqtts_example: %.*s%d\n", (int)n, (const char *)s, v); }
void mqs_log_heap(void) { printf("I mqtts_example: [APP] Free memory: %u bytes\n", (unsigned)esp_get_free_heap_size()); }
void mqs_log_idf(void) { printf("I mqtts_example: [APP] IDF version: %s\n", esp_get_idf_version()); }
void mqs_set_log_levels(void) {
    esp_log_level_set("*", ESP_LOG_INFO);
    esp_log_level_set("esp-tls", ESP_LOG_VERBOSE);
    esp_log_level_set("mqtt_client", ESP_LOG_VERBOSE);
    esp_log_level_set("mqtt_example", ESP_LOG_VERBOSE);
    esp_log_level_set("transport_base", ESP_LOG_VERBOSE);
    esp_log_level_set("transport", ESP_LOG_VERBOSE);
    esp_log_level_set("outbox", ESP_LOG_VERBOSE);
}
int32_t mqs_nvs_init(void) { return nvs_flash_init(); }
int32_t mqs_netif_init(void) { return esp_netif_init(); }
int32_t mqs_evloop_init(void) { return esp_event_loop_create_default(); }
int32_t mqs_example_connect(void) { return example_connect(); }
void mqs_client_init_start(const uint8_t *u, uint64_t n) {
    char us[64]; snprintf(us, sizeof(us), "%.*s", (int)n, (const char *)u);
    esp_mqtt_client_config_t cfg = { .broker = { .address = { us }, .verification = { "CERT" } } };
    esp_mqtt_client_handle_t c = esp_mqtt_client_init(&cfg);
    esp_mqtt_client_start(c);
}
int32_t mqs_next_event(int32_t idx) { prepare_event(idx); return (int32_t)g_cur_ev.event_id; }
int32_t mqs_ev_msg_id(void) { return g_cur_ev.msg_id; }
int32_t mqs_subscribe(const uint8_t *t, uint64_t n, int32_t qos) {
    char ts[32]; snprintf(ts, sizeof(ts), "%.*s", (int)n, (const char *)t);
    return esp_mqtt_client_subscribe((void *)0xC1, ts, qos);
}
int32_t mqs_unsubscribe(const uint8_t *t, uint64_t n) {
    char ts[32]; snprintf(ts, sizeof(ts), "%.*s", (int)n, (const char *)t);
    return esp_mqtt_client_unsubscribe((void *)0xC1, ts);
}
int32_t mqs_publish(const uint8_t *t, uint64_t tn, const uint8_t *d, uint64_t dn, int32_t len, int32_t qos, int32_t ret) {
    char ts[32], ds[32];
    snprintf(ts, sizeof(ts), "%.*s", (int)tn, (const char *)t);
    snprintf(ds, sizeof(ds), "%.*s", (int)dn, (const char *)d);
    return esp_mqtt_client_publish((void *)0xC1, ts, ds, len, qos, ret);
}
void mqs_print_topic_data(void) {
    printf("TOPIC=%.*s\r\n", g_cur_ev.topic_len, g_cur_ev.topic);
    printf("DATA=%.*s\r\n", g_cur_ev.data_len, g_cur_ev.data);
}
int32_t mqs_data_is_send_binary(void) {
    return strncmp(g_cur_ev.data, "send binary please", (size_t)g_cur_ev.data_len) == 0 ? 1 : 0;
}
int32_t mqs_running_part_mmap(void) {
    const esp_partition_t *p = esp_ota_get_running_partition();
    const void *addr = NULL; esp_partition_mmap_handle_t h = 0;
    esp_partition_mmap(p, 0, p->size, ESP_PARTITION_MMAP_DATA, &addr, &h);
    return (int32_t)p->size;
}
int32_t mqs_pub_binary(const uint8_t *t, uint64_t tn, int32_t bsz) {
    char ts[32]; snprintf(ts, sizeof(ts), "%.*s", (int)tn, (const char *)t);
    return esp_mqtt_client_publish((void *)0xC1, ts, (const char *)g_part_img, bsz, 0, 0);
}
int32_t mqs_err_type(void) { return g_cur_err.error_type; }
int32_t mqs_err_tls(void) { return g_cur_err.esp_tls_last_esp_err; }
int32_t mqs_err_stack(void) { return g_cur_err.esp_tls_stack_err; }
int32_t mqs_err_errno(void) { return g_cur_err.esp_transport_sock_errno; }
int32_t mqs_err_rc(void) { return g_cur_err.connect_return_code; }
void mqs_log_tls_err(int32_t te, int32_t se, int32_t en) {
    printf("I mqtts_example: Last error code reported from esp-tls: 0x%x\n", (unsigned)te);
    printf("I mqtts_example: Last tls stack error number: 0x%x\n", (unsigned)se);
    printf("I mqtts_example: Last captured errno : %d (%s)\n", en, strerror(en));
}
void mqs_log_refused(int32_t rc) { printf("I mqtts_example: Connection refused error: 0x%x\n", (unsigned)rc); }
void mqs_log_unk_err(int32_t et) { printf("W mqtts_example: Unknown error type: 0x%x\n", (unsigned)et); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t mqs_app_main(void);
int main(void) { (void)mqs_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_mqs_app_main(void);\nint32_t mqs_app_main(void) { return fn_mqs_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_BROKER_CERTIFICATE_OVERRIDDEN=1",
            "-DCONFIG_BROKER_CERTIFICATE_OVERRIDE=\"TEST_CERT\"",
            "-DCONFIG_BROKER_URI=\"mqtts://mqtt.eclipseprojects.io:8883\"",
            "-DCONFIG_BROKER_BIN_SIZE_TO_SEND=256",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official mqtt_ssl");
    assert_eq!(aas_out, off_out, "AA2C-std != Official mqtt_ssl");
    assert_eq!(ra_out, off_out, "RA2C != Official mqtt_ssl");
    assert!(
        off_out.contains("mqtt_pub_bin(/topic/binary,len=256,fnv=")
            && off_out.contains("esp-tls: 0x8006")
            && off_out.contains("Connection refused error: 0x5")
            && off_out.contains("Other event id:99")
    );

    println!(
        "[T12-63 mqtt/ssl] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 12 — EXAMPLE 64: `protocols/sockets/udp_server/main/udp_server.c`
// IPv4 UDP Echo Server + SO_RCVTIMEO + Error Restart & Recovery
// ============================================================================
#[test]
fn t12_64_espidf_udp_server_parity() {
    let scratch = ScratchDir::new("t12_udp_server");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/sockets/udp_server/main/udp_server.c");
    assert!(official_c.is_file(), "official udp_server.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n#include <string.h>\n#include <sys/time.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(124); } while (0)\n#define bzero(p, n) memset((p), 0, (n))\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sys.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/netdb.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("lwip/sockets.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <sys/time.h>
#define AF_INET 2
#define AF_INET6 10
#define PF_INET 2
#define PF_INET6 10
#define SOCK_DGRAM 2
#define IPPROTO_IP 0
#define IPPROTO_IPV6 41
#define SOL_SOCKET 1
#define SO_RCVTIMEO 20
#define INADDR_ANY 0u
typedef uint32_t socklen_t;
struct in_addr { uint32_t s_addr; };
struct in6_addr { union { uint32_t u32_addr[4]; } un; };
struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; };
struct sockaddr_in6 { uint16_t sin6_family; uint16_t sin6_port; struct in6_addr sin6_addr; };
struct sockaddr_storage { uint16_t ss_family; char pad[30]; };
extern int sim_errno;
#define errno sim_errno
uint32_t sim_htonl(uint32_t v);
uint16_t sim_htons(uint16_t v);
char *sim_inet_ntoa_r(struct in_addr a, char *buf, int buflen);
char *sim_inet6_ntoa_r(struct in6_addr a, char *buf, int buflen);
int sim_socket(int d, int t, int p);
int sim_setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l);
int sim_bind(int fd, const struct sockaddr *sa, socklen_t sl);
int sim_recvfrom(int fd, void *b, size_t n, int fl, struct sockaddr *sa, socklen_t *sl);
int sim_sendto(int fd, const void *b, size_t n, int fl, const struct sockaddr *sa, socklen_t sl);
int sim_shutdown(int fd, int how);
int sim_close(int fd);
#define htonl sim_htonl
#define htons sim_htons
#define inet_ntoa_r sim_inet_ntoa_r
#define inet6_ntoa_r sim_inet6_ntoa_r
#define socket sim_socket
#define setsockopt sim_setsockopt
#define bind sim_bind
#define recvfrom sim_recvfrom
#define sendto sim_sendto
#define shutdown sim_shutdown
#define close sim_close
"#,
    ).unwrap();

    let auto_src = r#"
fn udp_server_run() int {
    let port = 3333
    var outer = 1
    while outer != 0 {
        let sock = udps_socket(2, 2, 0)
        if sock < 0 {
            udps_log_sock_err(udps_errno())
            outer = 0
        } else {
            udps_log_created()
            udps_set_rcvtimeo(sock, 10, 0)
            let berr = udps_bind(sock, port)
            if berr < 0 {
                udps_log_bind_err(udps_errno())
            }
            udps_log_bound(port)

            var inner = 1
            while inner != 0 {
                udps_log_waiting()
                let len = udps_recvfrom(sock, 127)
                if len < 0 {
                    udps_log_recv_err(udps_errno())
                    inner = 0
                } else {
                    udps_log_received(len)
                    let serr = udps_sendto(sock, len)
                    if serr < 0 {
                        udps_log_send_err(udps_errno())
                        inner = 0
                    }
                }
            }

            if sock != -1 {
                udps_log_shutdown()
                udps_shutdown(sock, 0)
                udps_close(sock)
            }
        }
    }
    udps_task_delete()
    return 0
}

fn udps_app_main() int {
    udps_check_ok(udps_nvs_init())
    udps_check_ok(udps_netif_init())
    udps_check_ok(udps_evloop_init())
    udps_check_ok(udps_example_connect())
    udps_spawn_task("udp_server", 4096, 5)
    udp_server_run()
    return 0
}

fn main() int {
    udps_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_64_udp_server",
        "espidf_udp_server",
        &[
            EspFnSpec::pure("udps_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("udps_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("udps_evloop_init", vec![], ResOut::I32),
            EspFnSpec::pure("udps_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("udps_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_socket", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("udps_errno", vec![], ResOut::I32),
            EspFnSpec::pure("udps_log_sock_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_log_created", vec![], ResOut::Void),
            EspFnSpec::pure("udps_set_rcvtimeo", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_bind", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("udps_log_bind_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_log_bound", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_log_waiting", vec![], ResOut::Void),
            EspFnSpec::pure("udps_recvfrom", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("udps_log_recv_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_log_received", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_sendto", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("udps_log_send_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_log_shutdown", vec![], ResOut::Void),
            EspFnSpec::pure("udps_shutdown", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_close", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udps_task_delete", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_64_udp_server", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_64_udp_server", &trip);

    let mock_c = scratch.path().join("mock_udp_server.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/task.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "protocol_examples_common.h"
#include "lwip/sockets.h"

int sim_errno = 0;
static int g_sock_seq = 0;
static int g_rx_seq = 0;
static int g_tx_seq = 0;
static char g_rx_buf[128];
static char g_peer_ip[32];

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return 0; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return 0; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop_init()\n"); return 0; }
esp_err_t example_connect(void) { printf("example_connect()\n"); return 0; }
void vTaskDelete(void *t) { (void)t; printf("task_delete()\n"); }
int xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o) {
    (void)o;
    printf("task_create(%s,stack=%u,prio=%d)\n", nm, (unsigned)st, pr);
#ifdef OFFICIAL_DRIVER
    if (fn) fn(arg);
#else
    (void)fn; (void)arg;
#endif
    return 1;
}

uint32_t sim_htonl(uint32_t v) { return v; }
uint16_t sim_htons(uint16_t v) { return v; }
char *sim_inet_ntoa_r(struct in_addr a, char *buf, int buflen) {
    snprintf(buf, (size_t)buflen, "192.168.1.%u", (unsigned)(a.s_addr & 0xffu));
    return buf;
}
char *sim_inet6_ntoa_r(struct in6_addr a, char *buf, int buflen) { (void)a; snprintf(buf, (size_t)buflen, "::1"); return buf; }
int sim_socket(int d, int t, int p) {
    int s = g_sock_seq++;
    if (s < 2) { printf("socket(%d,%d,%d)->%d\n", d, t, p, 6 + s); return 6 + s; }
    sim_errno = 24;
    return -1;
}
int sim_setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l) {
    (void)l;
    const struct timeval *tv = (const struct timeval *)v;
    printf("setsockopt(fd=%d,lvl=%d,opt=%d,sec=%ld)\n", fd, lvl, opt, (long)tv->tv_sec);
    return 0;
}
int sim_bind(int fd, const struct sockaddr *sa, socklen_t sl) {
    (void)sl;
    const struct sockaddr_in *s4 = (const struct sockaddr_in *)sa;
    printf("bind(fd=%d,port=%u)\n", fd, (unsigned)s4->sin_port);
    return 0;
}
int sim_recvfrom(int fd, void *b, size_t n, int fl, struct sockaddr *sa, socklen_t *sl) {
    (void)fd; (void)n; (void)fl; (void)sl;
    int s = g_rx_seq++;
    if (s == 0 || s == 1) {
        struct sockaddr_in *s4 = (struct sockaddr_in *)sa;
        s4->sin_family = PF_INET;
        s4->sin_addr.s_addr = (uint32_t)(77 + s);
        snprintf(g_peer_ip, sizeof(g_peer_ip), "192.168.1.%d", 77 + s);
        const char *msg = (s == 0) ? "Ping UDP 1" : "Ping UDP 2";
        size_t len = strlen(msg);
        memcpy(b, msg, len);
        return (int)len;
    }
    sim_errno = 11;
    return -1;
}
int sim_sendto(int fd, const void *b, size_t n, int fl, const struct sockaddr *sa, socklen_t sl) {
    (void)fl; (void)sa; (void)sl;
    int s = g_tx_seq++;
    if (s == 0) {
        printf("sendto(fd=%d,'%.*s',n=%u)\n", fd, (int)n, (const char *)b, (unsigned)n);
        return (int)n;
    }
    sim_errno = 101;
    return -1;
}
int sim_shutdown(int fd, int how) { printf("shutdown(fd=%d,how=%d)\n", fd, how); return 0; }
int sim_close(int fd) { printf("close(fd=%d)\n", fd); return 0; }

// Auto FFI hooks
void udps_check_ok(int32_t rc) { if (rc != 0) exit(124); }
int32_t udps_nvs_init(void) { return nvs_flash_init(); }
int32_t udps_netif_init(void) { return esp_netif_init(); }
int32_t udps_evloop_init(void) { return esp_event_loop_create_default(); }
int32_t udps_example_connect(void) { return example_connect(); }
void udps_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
int32_t udps_socket(int32_t d, int32_t t, int32_t p) { return sim_socket(d, t, p); }
int32_t udps_errno(void) { return sim_errno; }
void udps_log_sock_err(int32_t e) { printf("E example: Unable to create socket: errno %d\n", e); }
void udps_log_created(void) { printf("I example: Socket created\n"); }
void udps_set_rcvtimeo(int32_t fd, int32_t sec, int32_t usec) {
    struct timeval tv = { sec, usec };
    sim_setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
}
int32_t udps_bind(int32_t fd, int32_t port) {
    struct sockaddr_in sa = { .sin_family = AF_INET, .sin_port = (uint16_t)port, .sin_addr = { 0 } };
    return sim_bind(fd, (const struct sockaddr *)&sa, sizeof(sa));
}
void udps_log_bind_err(int32_t e) { printf("E example: Socket unable to bind: errno %d\n", e); }
void udps_log_bound(int32_t port) { printf("I example: Socket bound, port %d\n", port); }
void udps_log_waiting(void) { printf("I example: Waiting for data\n"); }
int32_t udps_recvfrom(int32_t fd, int32_t cap) {
    struct sockaddr_storage sa; socklen_t sl = sizeof(sa);
    int r = sim_recvfrom(fd, g_rx_buf, (size_t)cap, 0, (struct sockaddr *)&sa, &sl);
    if (r >= 0) g_rx_buf[r] = 0;
    return r;
}
void udps_log_recv_err(int32_t e) { printf("E example: recvfrom failed: errno %d\n", e); }
void udps_log_received(int32_t len) {
    printf("I example: Received %d bytes from %s:\n", len, g_peer_ip);
    printf("I example: %s\n", g_rx_buf);
}
int32_t udps_sendto(int32_t fd, int32_t len) { return sim_sendto(fd, g_rx_buf, (size_t)len, 0, NULL, 0); }
void udps_log_send_err(int32_t e) { printf("E example: Error occurred during sending: errno %d\n", e); }
void udps_log_shutdown(void) { printf("E example: Shutting down socket and restarting...\n"); }
void udps_shutdown(int32_t fd, int32_t h) { sim_shutdown(fd, h); }
void udps_close(int32_t fd) { sim_close(fd); }
void udps_task_delete(void) { vTaskDelete(NULL); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t udps_app_main(void);
int main(void) { (void)udps_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_udps_app_main(void);\nint32_t udps_app_main(void) { return fn_udps_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_IPV4=1", "-DCONFIG_EXAMPLE_PORT=3333"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official udp_server");
    assert_eq!(aas_out, off_out, "AA2C-std != Official udp_server");
    assert_eq!(ra_out, off_out, "RA2C != Official udp_server");
    assert!(
        off_out.contains("sendto(fd=6,'Ping UDP 1',n=10)")
            && off_out.contains("Error occurred during sending: errno 101")
            && off_out.contains("recvfrom failed: errno 11")
            && off_out.contains("Unable to create socket: errno 24")
    );

    println!(
        "[T12-64 sockets/udp_server] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 12 — EXAMPLE 65: `peripherals/spi_slave/sender/main/app_main.c`
// SPI Master->Slave Handshake Protocol + 1ms GPIO ISR Debounce in Pure Auto
// ============================================================================
#[test]
fn t12_65_espidf_spi_slave_sender_parity() {
    let scratch = ScratchDir::new("t12_spi_sender");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/spi_slave/sender/main/app_main.c");
    assert!(official_c.is_file(), "official spi_slave/sender app_main.c missing");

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
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *QueueHandle_t;
typedef void *SemaphoreHandle_t;
#define ESP_OK 0
#define portMAX_DELAY 0xffffffffu
#define IRAM_ATTR
#define BIT64(n) (1ULL << (n))
#define portYIELD_FROM_ISR() do { printf("yield_isr()\n"); } while (0)
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(
        mock_inc.join("freertos/semphr.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
SemaphoreHandle_t xSemaphoreCreateBinary(void);
BaseType_t xSemaphoreGive(SemaphoreHandle_t s);
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t s, BaseType_t *woken);
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t w);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n#include <stdint.h>\nint64_t esp_timer_get_time(void);\n").unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_INTR_POSEDGE 1
#define GPIO_MODE_INPUT 1
typedef struct { int intr_type; int mode; int pull_up_en; uint64_t pin_bit_mask; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *c);
esp_err_t gpio_install_isr_service(int f);
esp_err_t gpio_set_intr_type(int pin, int t);
esp_err_t gpio_isr_handler_add(int pin, void (*cb)(void *), void *arg);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/spi_master.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *spi_device_handle_t;
#define SPI2_HOST 1
#define SPI_DMA_CH_AUTO 3
typedef struct { int mosi_io_num, miso_io_num, sclk_io_num, quadwp_io_num, quadhd_io_num; } spi_bus_config_t;
typedef struct {
    uint8_t command_bits, address_bits, dummy_bits;
    int clock_speed_hz;
    uint8_t duty_cycle_pos, mode;
    int spics_io_num;
    uint8_t cs_ena_posttrans;
    int queue_size;
} spi_device_interface_config_t;
typedef struct { size_t length; const void *tx_buffer; void *rx_buffer; } spi_transaction_t;
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
esp_err_t spi_bus_add_device(int host, const spi_device_interface_config_t *cfg, spi_device_handle_t *out);
esp_err_t spi_device_transmit(spi_device_handle_t h, spi_transaction_t *t);
esp_err_t spi_bus_remove_device(spi_device_handle_t h);
"#,
    ).unwrap();

    let auto_src = r#"
fn handle_handshake_irq(last_us u32) u32 {
    let curr_us = spis_timer_us()
    let diff = curr_us - last_us
    if diff < 1000u32 {
        return last_us
    }
    spis_sem_give_isr()
    return curr_us
}

fn spis_app_main() int {
    spis_sem_create()
    spis_gpio_setup(2)
    spis_check_ok(spis_bus_init(1, 12, 13, 15, 3))
    spis_check_ok(spis_add_dev(1, 5000000, 128, 0, 14, 3, 3))
    spis_sem_give()

    var last_irq = 0u32
    var n = 0
    while n < 4 {
        let trunc = spis_fmt_sendbuf(n)
        if trunc >= 128 {
            spis_print_trunc()
        }
        if n > 0 {
            // Simulate bouncing IRQ (<1ms ignored) then valid IRQ (>1ms accepted)
            last_irq = handle_handshake_irq(last_irq)
            last_irq = handle_handshake_irq(last_irq)
        }
        spis_sem_take()
        spis_transmit(1024)
        spis_print_recv()
        n = n + 1
    }
    return 0
}

fn main() int {
    spis_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t12_65_spi_sender",
        "espidf_spi_sender",
        &[
            EspFnSpec::pure("spis_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spis_sem_create", vec![], ResOut::Void),
            EspFnSpec::pure("spis_gpio_setup", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spis_bus_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spis_add_dev", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spis_sem_give", vec![], ResOut::Void),
            EspFnSpec::pure("spis_timer_us", vec![], ResOut::U32),
            EspFnSpec::pure("spis_sem_give_isr", vec![], ResOut::Void),
            EspFnSpec::pure("spis_fmt_sendbuf", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("spis_print_trunc", vec![], ResOut::Void),
            EspFnSpec::pure("spis_sem_take", vec![], ResOut::Void),
            EspFnSpec::pure("spis_transmit", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("spis_print_recv", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t12_65_spi_sender", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t12_65_spi_sender", &trip);

    let mock_c = scratch.path().join("mock_spi_sender.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/semphr.h"
#include "driver/gpio.h"
#include "driver/spi_master.h"
#include "esp_timer.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static void (*g_hs_isr)(void *) = NULL;
static int g_tx_idx = 0;
static int g_irq_seq = 0;
static char g_sendbuf[128] = {0};
static char g_recvbuf[128] = {0};

// Timestamps: pair (400->ignored, 2000->ok), pair (2500->ignored, 4200->ok), pair (4600->ignored, 6500->ok)
int64_t esp_timer_get_time(void) {
    static const int64_t kT[6] = { 400, 2000, 2500, 4200, 4600, 6500 };
    return kT[(g_irq_seq++) % 6];
}

SemaphoreHandle_t xSemaphoreCreateBinary(void) { printf("sem_create()\n"); return (void *)0x50; }
BaseType_t xSemaphoreGive(SemaphoreHandle_t s) { (void)s; printf("sem_give()\n"); return 1; }
BaseType_t xSemaphoreGiveFromISR(SemaphoreHandle_t s, BaseType_t *woken) {
    (void)s; *woken = 1; printf("sem_give_isr()\n"); return 1;
}
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, TickType_t w) {
    (void)s; (void)w;
#ifdef OFFICIAL_DRIVER
    if (g_tx_idx >= 4) longjmp(g_done_jmp, 1);
    if (g_tx_idx > 0 && g_hs_isr) {
        g_hs_isr(NULL); // <1ms bounce -> ignored!
        g_hs_isr(NULL); // >1ms valid -> gives semaphore + yield!
    }
#endif
    printf("sem_take(tx=%d)\n", g_tx_idx);
    return 1;
}

esp_err_t gpio_config(const gpio_config_t *c) {
    printf("gpio_cfg(mask=%llu,intr=%d,mode=%d,pu=%d)\n", (unsigned long long)c->pin_bit_mask, c->intr_type, c->mode, c->pull_up_en);
    return 0;
}
esp_err_t gpio_install_isr_service(int f) { printf("gpio_isr_svc(%d)\n", f); return 0; }
esp_err_t gpio_set_intr_type(int p, int t) { printf("gpio_intr(%d,%d)\n", p, t); return 0; }
esp_err_t gpio_isr_handler_add(int p, void (*cb)(void *), void *arg) { (void)arg; g_hs_isr = cb; printf("gpio_isr_add(%d)\n", p); return 0; }
esp_err_t spi_bus_initialize(int h, const spi_bus_config_t *c, int dma) {
    printf("spi_bus(h=%d,mosi=%d,miso=%d,sclk=%d,dma=%d)\n", h, c->mosi_io_num, c->miso_io_num, c->sclk_io_num, dma);
    return 0;
}
esp_err_t spi_bus_add_device(int h, const spi_device_interface_config_t *c, spi_device_handle_t *o) {
    printf("spi_dev(h=%d,hz=%d,duty=%u,mode=%u,cs=%d,post=%u,q=%d)\n", h, c->clock_speed_hz, (unsigned)c->duty_cycle_pos, (unsigned)c->mode, c->spics_io_num, (unsigned)c->cs_ena_posttrans, c->queue_size);
    *o = (void *)0x60; return 0;
}
esp_err_t spi_device_transmit(spi_device_handle_t h, spi_transaction_t *t) {
    (void)h;
    printf("spi_tx(bits=%u,'%s')\n", (unsigned)t->length, (const char *)t->tx_buffer);
    snprintf((char *)t->rx_buffer, 128, "SLAVE_ACK_%02d", g_tx_idx);
    g_tx_idx++;
    return 0;
}
esp_err_t spi_bus_remove_device(spi_device_handle_t h) { (void)h; return 0; }

// Auto FFI hooks
void spis_check_ok(int32_t rc) { if (rc != 0) exit(125); }
void spis_sem_create(void) { (void)xSemaphoreCreateBinary(); }
void spis_gpio_setup(int32_t pin) {
    gpio_config_t c = { GPIO_INTR_POSEDGE, GPIO_MODE_INPUT, 1, BIT64(pin) };
    gpio_config(&c);
    gpio_install_isr_service(0);
    gpio_set_intr_type(pin, GPIO_INTR_POSEDGE);
    gpio_isr_handler_add(pin, NULL, NULL);
}
int32_t spis_bus_init(int32_t h, int32_t mosi, int32_t miso, int32_t sclk, int32_t dma) {
    spi_bus_config_t c = { mosi, miso, sclk, -1, -1 };
    return spi_bus_initialize(h, &c, dma);
}
int32_t spis_add_dev(int32_t h, int32_t hz, int32_t duty, int32_t mode, int32_t cs, int32_t post, int32_t q) {
    spi_device_interface_config_t c = { 0, 0, 0, hz, (uint8_t)duty, (uint8_t)mode, cs, (uint8_t)post, q };
    spi_device_handle_t o = NULL;
    return spi_bus_add_device(h, &c, &o);
}
void spis_sem_give(void) { xSemaphoreGive((void *)0x50); }
uint32_t spis_timer_us(void) { return (uint32_t)esp_timer_get_time(); }
void spis_sem_give_isr(void) {
    BaseType_t w = 0;
    xSemaphoreGiveFromISR((void *)0x50, &w);
    if (w) portYIELD_FROM_ISR();
}
int32_t spis_fmt_sendbuf(int32_t n) {
    return snprintf(g_sendbuf, sizeof(g_sendbuf),
                    "Sender, transmission no. %04i. Last time, I received: \"%s\"", n, g_recvbuf);
}
void spis_print_trunc(void) { printf("Data truncated\n"); }
void spis_sem_take(void) { xSemaphoreTake((void *)0x50, portMAX_DELAY); }
void spis_transmit(int32_t bits) {
    spi_transaction_t t = { (size_t)bits, g_sendbuf, g_recvbuf };
    spi_device_transmit((void *)0x60, &t);
}
void spis_print_recv(void) { printf("Received: %s\n", g_recvbuf); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t spis_app_main(void);
int main(void) { (void)spis_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_spis_app_main(void);\nint32_t spis_app_main(void) { return fn_spis_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official spi_slave_sender");
    assert_eq!(aas_out, off_out, "AA2C-std != Official spi_slave_sender");
    assert_eq!(ra_out, off_out, "RA2C != Official spi_slave_sender");
    assert!(
        off_out.contains("Last time, I received: \"SLAVE_ACK_02\"")
            && off_out.contains("sem_give_isr()")
            && off_out.contains("yield_isr()")
    );

    println!(
        "[T12-65 spi_slave/sender] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
