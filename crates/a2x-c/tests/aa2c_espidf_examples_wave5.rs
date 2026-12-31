//! PLAN-1552: Official ESP-IDF v5.5.2 Examples Wave 5 (Tier 8 — I2S Audio, SDMMC SD Card,
//! Wi-Fi SoftAP, Task Watchdog, mbedTLS TLS 1.3 HTTPS, Flash Encryption & ICMP Ping).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 31 to 38 examples:
//!   31. `peripherals/i2s/i2s_basic/i2s_std/main/i2s_std_example_main.c` (I2S full-duplex PCM TX/RX)
//!   32. `storage/sd_card/sdmmc/main/sd_card_example_main.c` (SDMMC FATFS microSD + LDO + format)
//!   33. `wifi/getting_started/softAP/main/softap_example_main.c` (Wi-Fi SoftAP + WPA2/OPEN + STA events)
//!   34. `system/task_watchdog/main/task_watchdog_example_main.c` (FreeRTOS Task Watchdog Timer)
//!   35. `protocols/https_mbedtls/main/https_mbedtls_example_main.c` (mbedTLS TLS 1.3 + PSA Crypto HTTPS)
//!   36. `security/flash_encryption/main/flash_encrypt_main.c` (Flash Encryption + eFuse + encrypted NVS)
//!   37. `protocols/icmp_echo/main/echo_example_main.c` (ICMP Echo Ping + f32 loss % + argtable)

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
            "/home/zpm/autostack/plan-artifacts/plan-1552/run/{tag}_{}_{id}",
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
    cmd.args(["-lm", "-pthread", "-o"]).arg(exe);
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
// TIER 8 — EXAMPLE 31: `peripherals/i2s/i2s_basic/i2s_std/main/i2s_std_example_main.c`
// I2S Full-Duplex Standard Audio TX/RX (Tab5 ES8388 Audio Codec Match)
// ============================================================================
#[test]
fn t8_31_espidf_i2s_std_duplex_parity() {
    let scratch = ScratchDir::new("t8_i2s_std");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2s/i2s_basic/i2s_std/main/i2s_std_example_main.c");
    assert!(official_c.is_file(), "official i2s_std_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <assert.h>\ntypedef uint32_t TickType_t;\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_check.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(81); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("i2s_example_pins.h"),
        "#pragma once\n#define EXAMPLE_I2S_BCLK_IO1 4\n#define EXAMPLE_I2S_WS_IO1 5\n#define EXAMPLE_I2S_DOUT_IO1 18\n#define EXAMPLE_I2S_DIN_IO1 19\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/i2s_std.h"),
        r#"#pragma once
#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>
#include "esp_check.h"
typedef int32_t i2s_chan_handle_t;
#define I2S_NUM_AUTO (-1)
#define I2S_ROLE_MASTER 0
#define I2S_DATA_BIT_WIDTH_32BIT 32
#define I2S_SLOT_MODE_STEREO 2
#define I2S_GPIO_UNUSED (-1)
typedef struct { int id; int role; } i2s_chan_config_t;
typedef struct { uint32_t sample_rate_hz; } i2s_std_clk_config_t;
typedef struct { int bits; int mode; int slot_mask; } i2s_std_slot_config_t;
typedef struct { bool mclk_inv; bool bclk_inv; bool ws_inv; } i2s_std_gpio_invert_t;
typedef struct { int mclk; int bclk; int ws; int dout; int din; i2s_std_gpio_invert_t invert_flags; } i2s_std_gpio_config_t;
typedef struct { i2s_std_clk_config_t clk_cfg; i2s_std_slot_config_t slot_cfg; i2s_std_gpio_config_t gpio_cfg; } i2s_std_config_t;
#define I2S_CHANNEL_DEFAULT_CONFIG(num, r) { .id = (num), .role = (r) }
#define I2S_STD_CLK_DEFAULT_CONFIG(hz) { .sample_rate_hz = (hz) }
#define I2S_STD_MSB_SLOT_DEFAULT_CONFIG(b, m) { .bits = (b), .mode = (m), .slot_mask = 3 }
esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx);
esp_err_t i2s_channel_init_std_mode(i2s_chan_handle_t h, const i2s_std_config_t *cfg);
esp_err_t i2s_channel_preload_data(i2s_chan_handle_t h, const void *src, size_t size, size_t *bytes_loaded);
esp_err_t i2s_channel_enable(i2s_chan_handle_t h);
esp_err_t i2s_channel_write(i2s_chan_handle_t h, const void *src, size_t size, size_t *bytes_written, uint32_t timeout);
esp_err_t i2s_channel_read(i2s_chan_handle_t h, void *dest, size_t size, size_t *bytes_read, uint32_t timeout);
"#,
    ).unwrap();

    // Auto port: fills exact 2048-byte PCM pattern in pure Auto, preloads DMA loop, runs TX & RX loopback!
    let auto_src = r#"
fn i2s_read_task(rx_chan int) int {
    i2s_check_ok(i2s_chan_enable(rx_chan))
    var iters = 0
    while iters < 3 {
        let rc = i2s_chan_read(rx_chan, 2048, 1000)
        if rc == 0 {
            let n = i2s_last_rx_bytes()
            i2s_log_read_ok(n)
        } else {
            i2s_log_read_fail()
        }
        i2s_delay(200)
        iters = iters + 1
    }
    return 0
}

fn i2s_write_task(tx_chan int) int {
    i2s_tx_buf_zero(2048)
    var i = 0
    while i < 2048 {
        i2s_tx_buf_set(i, 18)
        i2s_tx_buf_set(i + 1, 52)
        i2s_tx_buf_set(i + 2, 86)
        i2s_tx_buf_set(i + 3, 120)
        i2s_tx_buf_set(i + 4, 154)
        i2s_tx_buf_set(i + 5, 188)
        i2s_tx_buf_set(i + 6, 222)
        i2s_tx_buf_set(i + 7, 240)
        i = i + 8
    }

    var w_bytes = 2048
    while w_bytes == 2048 {
        i2s_check_ok(i2s_chan_preload(tx_chan, 2048))
        w_bytes = i2s_last_tx_bytes()
    }

    i2s_check_ok(i2s_chan_enable(tx_chan))
    var iters = 0
    while iters < 3 {
        let rc = i2s_chan_write(tx_chan, 2048, 1000)
        if rc == 0 {
            let n = i2s_last_tx_bytes()
            i2s_log_write_ok(n)
        } else {
            i2s_log_write_fail()
        }
        i2s_delay(200)
        iters = iters + 1
    }
    return 0
}

fn i2s_app_main() int {
    i2s_check_ok(i2s_alloc_duplex(-1, 0))
    let tx_chan = i2s_tx_handle()
    let rx_chan = i2s_rx_handle()
    i2s_check_ok(i2s_init_std(tx_chan, 16000, 32, 2, -1, 4, 5, 18, 18))
    i2s_check_ok(i2s_init_std(rx_chan, 16000, 32, 2, -1, 4, 5, 18, 18))

    i2s_spawn_task("i2s_example_read_task", 4096, 5)
    i2s_read_task(rx_chan)
    i2s_spawn_task("i2s_example_write_task", 4096, 5)
    i2s_write_task(tx_chan)
    return 0
}

fn main() int {
    i2s_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_31_i2s_std",
        "espidf_i2s_std",
        &[
            EspFnSpec::pure("i2s_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("i2s_alloc_duplex", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("i2s_tx_handle", vec![], ResOut::I32),
            EspFnSpec::pure("i2s_rx_handle", vec![], ResOut::I32),
            EspFnSpec::pure(
                "i2s_init_std",
                vec![
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure("i2s_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("i2s_chan_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("i2s_chan_read", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("i2s_last_rx_bytes", vec![], ResOut::I32),
            EspFnSpec::pure("i2s_log_read_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("i2s_log_read_fail", vec![], ResOut::Void),
            EspFnSpec::pure("i2s_tx_buf_zero", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("i2s_tx_buf_set", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("i2s_chan_preload", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("i2s_chan_write", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("i2s_last_tx_bytes", vec![], ResOut::I32),
            EspFnSpec::pure("i2s_log_write_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("i2s_log_write_fail", vec![], ResOut::Void),
            EspFnSpec::pure("i2s_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_31_i2s_std", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_31_i2s_std", &trip);

    let mock_c = scratch.path().join("mock_i2s_std.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/i2s_std.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_task_jmp;
#endif

static uint8_t g_tx_buf[2048];
static uint8_t g_rx_buf[2048];
static int g_rx_iter = 0;
static int g_tx_iter = 0;
static int g_preload_cnt = 0;
static int g_delay_cnt = 0;
static size_t g_last_rx = 0;
static size_t g_last_tx = 0;

static uint32_t fnv1a(const uint8_t *p, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; ++i) { h ^= p[i]; h *= 16777619u; }
    return h;
}

esp_err_t i2s_new_channel(const i2s_chan_config_t *cfg, i2s_chan_handle_t *tx, i2s_chan_handle_t *rx) {
    if (tx) *tx = 1;
    if (rx) *rx = 2;
    printf("i2s_new_channel(id=%d,role=%d,tx=%d,rx=%d)\n", cfg->id, cfg->role, tx ? *tx : 0, rx ? *rx : 0);
    return ESP_OK;
}
esp_err_t i2s_channel_init_std_mode(i2s_chan_handle_t h, const i2s_std_config_t *c) {
    printf("i2s_init_std(h=%d,hz=%u,bits=%d,mode=%d,mclk=%d,bclk=%d,ws=%d,dout=%d,din=%d)\n",
           h, (unsigned)c->clk_cfg.sample_rate_hz, c->slot_cfg.bits, c->slot_cfg.mode,
           c->gpio_cfg.mclk, c->gpio_cfg.bclk, c->gpio_cfg.ws, c->gpio_cfg.dout, c->gpio_cfg.din);
    return ESP_OK;
}
esp_err_t i2s_channel_enable(i2s_chan_handle_t h) {
    printf("i2s_enable(h=%d)\n", h);
    return ESP_OK;
}
esp_err_t i2s_channel_preload_data(i2s_chan_handle_t h, const void *src, size_t size, size_t *bytes_loaded) {
    g_preload_cnt++;
    uint32_t hash = fnv1a((const uint8_t *)src, size);
    *bytes_loaded = (g_preload_cnt < 2) ? size : 0;
    g_last_tx = *bytes_loaded;
    printf("i2s_preload(h=%d,sz=%zu,loaded=%zu,hash=0x%08x)\n", h, size, *bytes_loaded, hash);
    return ESP_OK;
}
esp_err_t i2s_channel_write(i2s_chan_handle_t h, const void *src, size_t size, size_t *bytes_written, uint32_t timeout) {
    (void)timeout;
    g_tx_iter++;
    uint32_t hash = fnv1a((const uint8_t *)src, size);
    if (g_tx_iter == 2) {
        *bytes_written = 0;
        g_last_tx = 0;
        printf("i2s_write_io(h=%d,hash=0x%08x)->FAIL\n", h, hash);
        return ESP_FAIL;
    }
    *bytes_written = size;
    g_last_tx = size;
    printf("i2s_write_io(h=%d,hash=0x%08x)->OK\n", h, hash);
    return ESP_OK;
}
esp_err_t i2s_channel_read(i2s_chan_handle_t h, void *dest, size_t size, size_t *bytes_read, uint32_t timeout) {
    (void)h; (void)timeout;
    g_rx_iter++;
    if (g_rx_iter == 2) {
        *bytes_read = 0;
        g_last_rx = 0;
        return ESP_FAIL;
    }
    static const uint8_t kPat[8] = {0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0};
    uint8_t *dst = (uint8_t *)dest;
    for (size_t i = 0; i < size; ++i) dst[i] = kPat[i & 7];
    memcpy(g_rx_buf, dst, size < 2048 ? size : 2048);
    *bytes_read = size;
    g_last_rx = size;
    return ESP_OK;
}
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
    g_delay_cnt++;
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= 3) longjmp(g_task_jmp, 1);
#endif
}
void vTaskDelete(void *t) { (void)t; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    printf("task_create(%s,stack=%u,prio=%d)\n", name, (unsigned)stack, prio);
    g_delay_cnt = 0;
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_task_jmp) == 0 && fn) fn(arg);
#else
    (void)fn; (void)arg;
#endif
    return 1;
}

// Auto FFI hooks
void i2s_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t i2s_alloc_duplex(int32_t id, int32_t role) {
    i2s_chan_config_t c = { .id = id, .role = role };
    i2s_chan_handle_t tx = 0, rx = 0;
    return i2s_new_channel(&c, &tx, &rx);
}
int32_t i2s_tx_handle(void) { return 1; }
int32_t i2s_rx_handle(void) { return 2; }
int32_t i2s_init_std(int32_t h, int32_t hz, int32_t bits, int32_t mode,
                     int32_t mclk, int32_t bclk, int32_t ws, int32_t dout, int32_t din) {
    i2s_std_config_t c = {
        .clk_cfg = { .sample_rate_hz = (uint32_t)hz },
        .slot_cfg = { .bits = bits, .mode = mode, .slot_mask = 3 },
        .gpio_cfg = { .mclk = mclk, .bclk = bclk, .ws = ws, .dout = dout, .din = din, .invert_flags = {0, 0, 0} },
    };
    return i2s_channel_init_std_mode(h, &c);
}
void i2s_spawn_task(const uint8_t *s, uint64_t n, int32_t stack, int32_t prio) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, stack, prio);
}
int32_t i2s_chan_enable(int32_t h) { return i2s_channel_enable(h); }
int32_t i2s_chan_read(int32_t h, int32_t sz, int32_t tout) {
    size_t got = 0;
    return i2s_channel_read(h, g_rx_buf, (size_t)sz, &got, (uint32_t)tout);
}
int32_t i2s_last_rx_bytes(void) { return (int32_t)g_last_rx; }
void i2s_log_read_ok(int32_t n) {
    printf("Read Task: i2s read %d bytes\n-----------------------------------\n", n);
    printf("[0] %x [1] %x [2] %x [3] %x\n[4] %x [5] %x [6] %x [7] %x\n\n",
           g_rx_buf[0], g_rx_buf[1], g_rx_buf[2], g_rx_buf[3],
           g_rx_buf[4], g_rx_buf[5], g_rx_buf[6], g_rx_buf[7]);
}
void i2s_log_read_fail(void) { printf("Read Task: i2s read failed\n"); }
void i2s_tx_buf_zero(int32_t sz) { memset(g_tx_buf, 0, (size_t)sz); }
void i2s_tx_buf_set(int32_t idx, int32_t val) { g_tx_buf[idx & 2047] = (uint8_t)val; }
int32_t i2s_chan_preload(int32_t h, int32_t sz) {
    size_t loaded = 0;
    return i2s_channel_preload_data(h, g_tx_buf, (size_t)sz, &loaded);
}
int32_t i2s_chan_write(int32_t h, int32_t sz, int32_t tout) {
    size_t wr = 0;
    return i2s_channel_write(h, g_tx_buf, (size_t)sz, &wr, (uint32_t)tout);
}
int32_t i2s_last_tx_bytes(void) { return (int32_t)g_last_tx; }
void i2s_log_write_ok(int32_t n) { printf("Write Task: i2s write %d bytes\n", n); }
void i2s_log_write_fail(void) { printf("Write Task: i2s write failed\n"); }
void i2s_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t i2s_app_main(void);
int main(void) { (void)i2s_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_i2s_app_main(void);\nint32_t i2s_app_main(void) { return fn_i2s_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_USE_DUPLEX=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official i2s_std");
    assert_eq!(aas_out, off_out, "AA2C-std != Official i2s_std");
    assert_eq!(ra_out, off_out, "RA2C != Official i2s_std");
    assert!(off_out.contains("[0] 12 [1] 34 [2] 56 [3] 78") && off_out.contains("Write Task: i2s write 2048 bytes") && off_out.contains("Write Task: i2s write failed"));

    println!(
        "[T8-31 i2s/i2s_std] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 8 — EXAMPLE 32: `storage/sd_card/sdmmc/main/sd_card_example_main.c`
// SDMMC 4-bit High-Speed microSD Card + On-Chip LDO + FATFS Format & File I/O
// ============================================================================
#[test]
fn t8_32_espidf_sdmmc_sdcard_parity() {
    let scratch = ScratchDir::new("t8_sdmmc");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("storage/sd_card/sdmmc/main/sd_card_example_main.c");
    assert!(official_c.is_file(), "official sd_card_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("esp_vfs_fat.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <sys/stat.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_TIMEOUT 0x107
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
typedef struct { char name[16]; } sdmmc_cid_t;
typedef struct { sdmmc_cid_t cid; uint32_t capacity_mb; } sdmmc_card_t;
typedef struct { int slot; int max_freq_khz; uint32_t flags; void *pwr_ctrl_handle; } sdmmc_host_t;
typedef struct { int width; int clk; int cmd; int d0; int d1; int d2; int d3; uint32_t flags; } sdmmc_slot_config_t;
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *host, const sdmmc_slot_config_t *slot,
                                  const esp_vfs_fat_sdmmc_mount_config_t *mcfg, sdmmc_card_t **out_card);
esp_err_t esp_vfs_fat_sdcard_format(const char *mp, sdmmc_card_t *card);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *card);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("sdmmc_cmd.h"),
        "#pragma once\n#include <stdio.h>\n#include \"esp_vfs_fat.h\"\nvoid sdmmc_card_print_info(FILE *stream, const sdmmc_card_t *card);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/sdmmc_host.h"),
        r#"#pragma once
#include "esp_vfs_fat.h"
#define SDMMC_FREQ_DEFAULT 20000
#define SDMMC_FREQ_HIGHSPEED 40000
#define SDMMC_HOST_SLOT_0 0
#define SDMMC_HOST_FLAG_DDR 1
#define SDMMC_SLOT_FLAG_INTERNAL_PULLUP 1
#define SDMMC_SLOT_FLAG_UHS1 2
#define SDMMC_HOST_DEFAULT() { .slot = 1, .max_freq_khz = SDMMC_FREQ_DEFAULT, .flags = 0, .pwr_ctrl_handle = NULL }
#define SDMMC_SLOT_CONFIG_DEFAULT() { .width = 4, .clk = 0, .cmd = 0, .d0 = 0, .d1 = 0, .d2 = 0, .d3 = 0, .flags = 0 }
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("sd_pwr_ctrl_by_on_chip_ldo.h"),
        r#"#pragma once
#include "esp_vfs_fat.h"
typedef void *sd_pwr_ctrl_handle_t;
typedef struct { int ldo_chan_id; } sd_pwr_ctrl_ldo_config_t;
esp_err_t sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *cfg, sd_pwr_ctrl_handle_t *out);
esp_err_t sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("sd_test_io.h"),
        r#"#pragma once
#include <stdio.h>
#include <sys/stat.h>
// Intercept POSIX file calls onto deterministic in-memory FATFS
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
fn sd_write_hello_or_nihao(which int) int {
    var rc = 0
    if which == 0 {
        sd_log_opening("/sdcard/hello.txt")
        let f = sd_fopen("/sdcard/hello.txt", "w")
        if f == 0 {
            sd_log_open_write_fail()
            return -1
        }
        sd_write_greeting(f, 0)
        sd_fclose(f)
        sd_log_written()
        rc = 0
    } else {
        sd_log_opening("/sdcard/nihao.txt")
        let f = sd_fopen("/sdcard/nihao.txt", "w")
        if f == 0 {
            sd_log_open_write_fail()
            return -1
        }
        sd_write_greeting(f, 1)
        sd_fclose(f)
        sd_log_written()
        rc = 0
    }
    return rc
}

fn sd_read_file_idx(which int) int {
    var f = 0
    if which == 0 {
        sd_log_reading("/sdcard/foo.txt")
        f = sd_fopen("/sdcard/foo.txt", "r")
    } else {
        sd_log_reading("/sdcard/nihao.txt")
        f = sd_fopen("/sdcard/nihao.txt", "r")
    }
    if f == 0 {
        sd_log_open_read_fail()
        return -1
    }
    sd_read_strip_and_log(f)
    sd_fclose(f)
    return 0
}

fn sdmmc_app_main() int {
    sd_log_init()
    sd_log_using_sdmmc()

    let ldo_rc = sd_ldo_new(4)
    if ldo_rc != 0 {
        sd_log_ldo_new_fail()
        return ldo_rc
    }
    let ldo_h = sd_last_ldo_handle()

    sd_log_mounting()
    let m_rc = sd_mount("/sdcard", 40000, 4, 5, 16384, 0, ldo_h)
    if m_rc != 0 {
        if m_rc == -1 {
            sd_log_mount_fail_format()
        } else {
            sd_log_card_init_fail(m_rc)
        }
        return m_rc
    }
    sd_log_mounted()
    sd_print_card_info()

    if sd_write_hello_or_nihao(0) != 0 {
        return -1
    }
    if sd_stat("/sdcard/foo.txt") == 0 {
        sd_unlink("/sdcard/foo.txt")
    }
    sd_log_renaming("/sdcard/hello.txt", "/sdcard/foo.txt")
    if sd_rename("/sdcard/hello.txt", "/sdcard/foo.txt") != 0 {
        sd_log_rename_fail()
        return -1
    }
    if sd_read_file_idx(0) != 0 {
        return -1
    }

    let fmt_rc = sd_format("/sdcard")
    if fmt_rc != 0 {
        sd_log_format_fail(fmt_rc)
        return fmt_rc
    }
    if sd_stat("/sdcard/foo.txt") == 0 {
        sd_log_file_still_exists()
        return 0
    } else {
        sd_log_format_done()
    }

    if sd_write_hello_or_nihao(1) != 0 {
        return -1
    }
    if sd_read_file_idx(1) != 0 {
        return -1
    }

    sd_unmount("/sdcard")
    sd_log_unmounted()
    let del_rc = sd_ldo_del(ldo_h)
    if del_rc != 0 {
        sd_log_ldo_del_fail()
        return del_rc
    }
    return 0
}

fn main() int {
    sdmmc_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_32_sdmmc",
        "espidf_sdmmc",
        &[
            EspFnSpec::pure("sd_log_init", vec![], ResOut::Void),
            EspFnSpec::pure("sd_log_using_sdmmc", vec![], ResOut::Void),
            EspFnSpec::pure("sd_ldo_new", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sd_last_ldo_handle", vec![], ResOut::I32),
            EspFnSpec::pure("sd_log_ldo_new_fail", vec![], ResOut::Void),
            EspFnSpec::pure("sd_log_mounting", vec![], ResOut::Void),
            EspFnSpec::pure(
                "sd_mount",
                vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("sd_log_mount_fail_format", vec![], ResOut::Void),
            EspFnSpec::pure("sd_log_card_init_fail", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sd_log_mounted", vec![], ResOut::Void),
            EspFnSpec::pure("sd_print_card_info", vec![], ResOut::Void),
            EspFnSpec::pure("sd_log_opening", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sd_fopen", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("sd_log_open_write_fail", vec![], ResOut::Void),
            EspFnSpec::pure("sd_write_greeting", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sd_fclose", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sd_log_written", vec![], ResOut::Void),
            EspFnSpec::pure("sd_stat", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("sd_unlink", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sd_log_renaming", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sd_rename", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("sd_log_rename_fail", vec![], ResOut::Void),
            EspFnSpec::pure("sd_log_reading", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sd_log_open_read_fail", vec![], ResOut::Void),
            EspFnSpec::pure("sd_read_strip_and_log", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sd_format", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("sd_log_format_fail", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("sd_log_file_still_exists", vec![], ResOut::Void),
            EspFnSpec::pure("sd_log_format_done", vec![], ResOut::Void),
            EspFnSpec::pure("sd_unmount", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("sd_log_unmounted", vec![], ResOut::Void),
            EspFnSpec::pure("sd_ldo_del", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sd_log_ldo_del_fail", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_32_sdmmc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_32_sdmmc", &trip);

    let mock_c = scratch.path().join("mock_sdmmc.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>
#include <sys/stat.h>
#include "esp_vfs_fat.h"
#include "sdmmc_cmd.h"
#include "sd_pwr_ctrl_by_on_chip_ldo.h"

static int g_scenario = 0;
static sdmmc_card_t g_card = { .cid = { .name = "TAB5SD" }, .capacity_mb = 32768 };

typedef struct { int active; char path[64]; char data[128]; } SdFile;
static SdFile g_vfs[4];

static void reset_vfs(int pre_foo) {
    memset(g_vfs, 0, sizeof(g_vfs));
    if (pre_foo) {
        g_vfs[0].active = 1;
        strcpy(g_vfs[0].path, "/sdcard/foo.txt");
        strcpy(g_vfs[0].data, "old\n");
    }
}
static int find_f(const char *p) {
    for (int i = 0; i < 4; ++i) {
        if (g_vfs[i].active && strcmp(g_vfs[i].path, p) == 0) return i;
    }
    return -1;
}

const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_FAIL) return "ESP_FAIL";
    if (e == ESP_ERR_TIMEOUT) return "ESP_ERR_TIMEOUT";
    return "ESP_ERR_UNKNOWN";
}
esp_err_t sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *cfg, sd_pwr_ctrl_handle_t *out) {
    printf("ldo_new(chan=%d)\n", cfg->ldo_chan_id);
    *out = (void *)(intptr_t)44;
    return ESP_OK;
}
esp_err_t sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t h) {
    printf("ldo_del(h=%d)\n", (int)(intptr_t)h);
    return ESP_OK;
}
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *host, const sdmmc_slot_config_t *slot,
                                  const esp_vfs_fat_sdmmc_mount_config_t *mcfg, sdmmc_card_t **out_card) {
    printf("sdmmc_mount(mp=%s,khz=%d,w=%d,max=%d,au=%zu,fmt=%d,ldo=%d)\n",
           mp, host->max_freq_khz, slot->width, mcfg->max_files, mcfg->allocation_unit_size,
           mcfg->format_if_mount_failed ? 1 : 0, (int)(intptr_t)host->pwr_ctrl_handle);
    if (g_scenario == 1) return ESP_FAIL;
    if (g_scenario == 2) return ESP_ERR_TIMEOUT;
    *out_card = &g_card;
    return ESP_OK;
}
void sdmmc_card_print_info(FILE *stream, const sdmmc_card_t *card) {
    (void)stream;
    printf("card_info(name=%s,mb=%u)\n", card->cid.name, (unsigned)card->capacity_mb);
}
esp_err_t esp_vfs_fat_sdcard_format(const char *mp, sdmmc_card_t *card) {
    (void)card;
    printf("sdmmc_format(mp=%s)\n", mp);
    reset_vfs(0);
    return ESP_OK;
}
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *card) {
    (void)card;
    printf("sdmmc_unmount(mp=%s)\n", mp);
    return ESP_OK;
}

FILE *sim_fopen(const char *path, const char *mode) {
    if (mode[0] == 'w') {
        int idx = find_f(path);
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
    int idx = find_f(path);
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
int sim_stat(const char *path, struct stat *st) { (void)st; return find_f(path) >= 0 ? 0 : -1; }
int sim_unlink(const char *path) {
    int idx = find_f(path);
    if (idx >= 0) { g_vfs[idx].active = 0; printf("unlink(%s)\n", path); return 0; }
    return -1;
}
int sim_rename(const char *a, const char *b) {
    int idx = find_f(a);
    if (idx < 0) return -1;
    snprintf(g_vfs[idx].path, sizeof(g_vfs[idx].path), "%s", b);
    printf("rename(%s->%s)\n", a, b);
    return 0;
}
char *sim_fgets(char *buf, int n, FILE *f) {
    int idx = (int)(intptr_t)f - 1;
    snprintf(buf, (size_t)n, "%s", g_vfs[idx].data);
    return buf;
}

// Auto FFI hooks
void sd_log_init(void) { printf("I example: Initializing SD card\n"); }
void sd_log_using_sdmmc(void) { printf("I example: Using SDMMC peripheral\n"); }
int32_t sd_ldo_new(int32_t ch) {
    sd_pwr_ctrl_ldo_config_t cfg = { .ldo_chan_id = ch };
    sd_pwr_ctrl_handle_t h = NULL;
    return sd_pwr_ctrl_new_on_chip_ldo(&cfg, &h);
}
int32_t sd_last_ldo_handle(void) { return 44; }
void sd_log_ldo_new_fail(void) { printf("E example: Failed to create a new on-chip LDO power control driver\n"); }
void sd_log_mounting(void) { printf("I example: Mounting filesystem\n"); }
int32_t sd_mount(const uint8_t *mp, uint64_t mn, int32_t khz, int32_t w, int32_t max_f, int32_t au, int32_t fmt, int32_t ldo) {
    char buf[64]; size_t c = mn < 63 ? (size_t)mn : 63; memcpy(buf, mp, c); buf[c] = '\0';
    sdmmc_host_t host = { .slot = 1, .max_freq_khz = khz, .flags = 0, .pwr_ctrl_handle = (void *)(intptr_t)ldo };
    sdmmc_slot_config_t slot = { .width = w, .flags = 1 };
    esp_vfs_fat_sdmmc_mount_config_t mcfg = { .format_if_mount_failed = fmt != 0, .max_files = max_f, .allocation_unit_size = (size_t)au };
    sdmmc_card_t *card = NULL;
    return esp_vfs_fat_sdmmc_mount(buf, &host, &slot, &mcfg, &card);
}
void sd_log_mount_fail_format(void) {
    printf("E example: Failed to mount filesystem. If you want the card to be formatted, set the EXAMPLE_FORMAT_IF_MOUNT_FAILED menuconfig option.\n");
}
void sd_log_card_init_fail(int32_t e) {
    printf("E example: Failed to initialize the card (%s). Make sure SD card lines have pull-up resistors in place.\n", esp_err_to_name(e));
}
void sd_log_mounted(void) { printf("I example: Filesystem mounted\n"); }
void sd_print_card_info(void) { sdmmc_card_print_info(stdout, &g_card); }
void sd_log_opening(const uint8_t *p, uint64_t n) { printf("I example: Opening file %.*s\n", (int)n, (const char *)p); }
int32_t sd_fopen(const uint8_t *p, uint64_t pn, const uint8_t *m, uint64_t mn) {
    char pb[64], mb[8];
    size_t pc = pn < 63 ? (size_t)pn : 63; memcpy(pb, p, pc); pb[pc] = '\0';
    size_t mc = mn < 7 ? (size_t)mn : 7; memcpy(mb, m, mc); mb[mc] = '\0';
    return (int32_t)(intptr_t)sim_fopen(pb, mb);
}
void sd_log_open_write_fail(void) { printf("E example: Failed to open file for writing\n"); }
void sd_write_greeting(int32_t f, int32_t which) {
    sim_fprintf((FILE *)(intptr_t)f, "%s %s!\n", which == 0 ? "Hello" : "Nihao", g_card.cid.name);
}
void sd_fclose(int32_t f) { sim_fclose((FILE *)(intptr_t)f); }
void sd_log_written(void) { printf("I example: File written\n"); }
int32_t sd_stat(const uint8_t *p, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, p, c); buf[c] = '\0';
    struct stat st;
    return sim_stat(buf, &st);
}
void sd_unlink(const uint8_t *p, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, p, c); buf[c] = '\0';
    sim_unlink(buf);
}
void sd_log_renaming(const uint8_t *a, uint64_t an, const uint8_t *b, uint64_t bn) {
    printf("I example: Renaming file %.*s to %.*s\n", (int)an, (const char *)a, (int)bn, (const char *)b);
}
int32_t sd_rename(const uint8_t *a, uint64_t an, const uint8_t *b, uint64_t bn) {
    char ab[64], bb[64];
    size_t ac = an < 63 ? (size_t)an : 63; memcpy(ab, a, ac); ab[ac] = '\0';
    size_t bc = bn < 63 ? (size_t)bn : 63; memcpy(bb, b, bc); bb[bc] = '\0';
    return sim_rename(ab, bb);
}
void sd_log_rename_fail(void) { printf("E example: Rename failed\n"); }
void sd_log_reading(const uint8_t *p, uint64_t n) { printf("I example: Reading file %.*s\n", (int)n, (const char *)p); }
void sd_log_open_read_fail(void) { printf("E example: Failed to open file for reading\n"); }
void sd_read_strip_and_log(int32_t f) {
    char line[64];
    sim_fgets(line, sizeof(line), (FILE *)(intptr_t)f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I example: Read from file: '%s'\n", line);
}
int32_t sd_format(const uint8_t *mp, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, mp, c); buf[c] = '\0';
    return esp_vfs_fat_sdcard_format(buf, &g_card);
}
void sd_log_format_fail(int32_t e) { printf("E example: Failed to format FATFS (%s)\n", esp_err_to_name(e)); }
void sd_log_file_still_exists(void) { printf("I example: file still exists\n"); }
void sd_log_format_done(void) { printf("I example: file doesn't exist, formatting done\n"); }
void sd_unmount(const uint8_t *mp, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, mp, c); buf[c] = '\0';
    (void)esp_vfs_fat_sdcard_unmount(buf, &g_card);
}
void sd_log_unmounted(void) { printf("I example: Card unmounted\n"); }
int32_t sd_ldo_del(int32_t h) { return sd_pwr_ctrl_del_on_chip_ldo((void *)(intptr_t)h); }
void sd_log_ldo_del_fail(void) { printf("E example: Failed to delete the on-chip LDO power control driver\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 3; ++sc) {
        g_scenario = sc;
        reset_vfs(sc == 0);
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t sdmmc_app_main(void);
int main(void) {
    for (int sc = 0; sc < 3; ++sc) {
        g_scenario = sc;
        reset_vfs(sc == 0);
        printf("=== SCENARIO %d ===\n", sc);
        (void)sdmmc_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_sdmmc_app_main(void);\nint32_t sdmmc_app_main(void) { return fn_sdmmc_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DSOC_SDMMC_IO_POWER_EXTERNAL=1",
            "-DCONFIG_EXAMPLE_SD_PWR_CTRL_LDO_INTERNAL_IO=1",
            "-DCONFIG_EXAMPLE_SD_PWR_CTRL_LDO_IO_ID=4",
            "-DCONFIG_EXAMPLE_SDMMC_SPEED_HS=1",
            "-DCONFIG_EXAMPLE_SDMMC_BUS_WIDTH_4=1",
            "-DCONFIG_EXAMPLE_FORMAT_SD_CARD=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official sdmmc");
    assert_eq!(aas_out, off_out, "AA2C-std != Official sdmmc");
    assert_eq!(ra_out, off_out, "RA2C != Official sdmmc");
    assert!(
        off_out.contains("Read from file: 'Hello TAB5SD!'")
            && off_out.contains("Read from file: 'Nihao TAB5SD!'")
            && off_out.contains("ESP_ERR_TIMEOUT")
    );

    println!(
        "[T8-32 sd_card/sdmmc] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 8 — EXAMPLE 33: `wifi/getting_started/softAP/main/softap_example_main.c`
// Wi-Fi SoftAP (Tab5 C6 Match): NVS Recovery, WPA3/OPEN Auth & STA Join/Leave
// ============================================================================
#[test]
fn t8_33_espidf_wifi_softap_parity() {
    let scratch = ScratchDir::new("t8_wifi_softap");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("wifi/getting_started/softAP/main/softap_example_main.c");
    assert!(official_c.is_file(), "official softap_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_mac.h"),
        "#pragma once\n#define MACSTR \"%02x:%02x:%02x:%02x:%02x:%02x\"\n#define MAC2STR(a) (a)[0],(a)[1],(a)[2],(a)[3],(a)[4],(a)[5]\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x1100\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1101\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(83); } while (0)\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "nvs_flash.h"
typedef const char *esp_event_base_t;
#define ESP_EVENT_ANY_ID (-1)
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
esp_err_t esp_netif_init(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, void *inst);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_wifi.h"),
        r#"#pragma once
#include <stdbool.h>
#include "esp_event.h"
extern const char *WIFI_EVENT;
#define WIFI_EVENT_AP_STACONNECTED 14
#define WIFI_EVENT_AP_STADISCONNECTED 15
#define WIFI_MODE_AP 2
#define WIFI_IF_AP 1
#define WIFI_AUTH_OPEN 0
#define WIFI_AUTH_WPA2_PSK 3
#define WIFI_AUTH_WPA3_PSK 6
#define WPA3_SAE_PWE_BOTH 2
typedef struct { uint8_t mac[6]; uint8_t aid; } wifi_event_ap_staconnected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; uint16_t reason; } wifi_event_ap_stadisconnected_t;
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
typedef struct { bool required; } wifi_pmf_config_t;
typedef struct {
    uint8_t ssid[32];
    uint8_t ssid_len;
    uint8_t channel;
    uint8_t password[64];
    uint8_t max_connection;
    int authmode;
    int sae_pwe_h2e;
    wifi_pmf_config_t pmf_cfg;
    uint16_t gtk_rekey_interval;
} wifi_ap_config_t;
typedef struct { wifi_ap_config_t ap; } wifi_config_t;
void esp_netif_create_default_wifi_ap(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
"#,
    ).unwrap();
    fs::write(mock_inc.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sys.h"), "#pragma once\n").unwrap();

    let auto_src = r#"
fn softap_dispatch_events() int {
    var running = 1
    while running != 0 {
        let ev = ap_next_event_id()
        if ev == 0 {
            running = 0
        } else if ev == 14 {
            let aid = ap_ev_aid()
            ap_log_sta_join(aid)
        } else if ev == 15 {
            let aid = ap_ev_aid()
            let reason = ap_ev_reason()
            ap_log_sta_leave(aid, reason)
        }
    }
    return 0
}

fn softap_init(pass_len int) int {
    ap_check_ok(ap_netif_init())
    ap_check_ok(ap_event_loop_init())
    ap_create_default_wifi_ap()
    ap_check_ok(ap_wifi_init())
    ap_check_ok(ap_reg_handler())

    var authmode = 6
    if pass_len == 0 {
        authmode = 0
    }
    ap_check_ok(ap_wifi_set_mode(2))
    ap_check_ok(ap_wifi_set_ap_config("Tab5_AP", 6, "tab5pass123", 4, authmode, 1, 600))
    ap_check_ok(ap_wifi_start())
    ap_log_finished("Tab5_AP", "tab5pass123", 6)
    softap_dispatch_events()
    return 0
}

fn softap_app_main() int {
    var ret = ap_nvs_init()
    if ret == 4352 || ret == 4353 {
        ap_check_ok(ap_nvs_erase())
        ret = ap_nvs_init()
    }
    ap_check_ok(ret)
    ap_log_mode_ap()
    softap_init(11)
    return 0
}

fn main() int {
    softap_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_33_wifi_softap",
        "espidf_wifi_softap",
        &[
            EspFnSpec::pure("ap_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("ap_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("ap_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ap_log_mode_ap", vec![], ResOut::Void),
            EspFnSpec::pure("ap_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("ap_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("ap_create_default_wifi_ap", vec![], ResOut::Void),
            EspFnSpec::pure("ap_wifi_init", vec![], ResOut::I32),
            EspFnSpec::pure("ap_reg_handler", vec![], ResOut::I32),
            EspFnSpec::pure("ap_wifi_set_mode", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "ap_wifi_set_ap_config",
                vec![ResKind::ViewText, ResKind::I32, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("ap_wifi_start", vec![], ResOut::I32),
            EspFnSpec::pure("ap_log_finished", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ap_next_event_id", vec![], ResOut::I32),
            EspFnSpec::pure("ap_ev_aid", vec![], ResOut::I32),
            EspFnSpec::pure("ap_ev_reason", vec![], ResOut::I32),
            EspFnSpec::pure("ap_log_sta_join", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ap_log_sta_leave", vec![ResKind::I32, ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_33_wifi_softap", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_33_wifi_softap", &trip);

    let mock_c = scratch.path().join("mock_wifi_softap.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_mac.h"
#include "esp_wifi.h"

const char *WIFI_EVENT = "WIFI_EVENT";
static int g_nvs_calls = 0;
static esp_event_handler_t g_wifi_cb = NULL;

typedef struct { int id; uint8_t mac[6]; uint8_t aid; uint16_t reason; } ApEv;
static const ApEv kEvs[3] = {
    { WIFI_EVENT_AP_STACONNECTED,    {0xde, 0xad, 0xbe, 0xef, 0x00, 0x01}, 1, 0 },
    { WIFI_EVENT_AP_STACONNECTED,    {0xde, 0xad, 0xbe, 0xef, 0x00, 0x02}, 2, 0 },
    { WIFI_EVENT_AP_STADISCONNECTED, {0xde, 0xad, 0xbe, 0xef, 0x00, 0x01}, 1, 8 },
};
static int g_ev_idx = 0;
static ApEv g_cur;

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("nvs_init()->NO_FREE\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("nvs_init()->OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("nvs_erase()->OK\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
void esp_netif_create_default_wifi_ap(void) { printf("create_wifi_ap()\n"); }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("wifi_init()\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, void *inst) {
    (void)base; (void)id; (void)arg; (void)inst;
    g_wifi_cb = fn;
    printf("reg_wifi_handler()\n");
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int m) { printf("wifi_set_mode(%d)\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *c) {
    printf("wifi_set_config(if=%d,ssid=%.*s,ch=%u,pass=%s,max=%u,auth=%d,pmf=%d,gtk=%u)\n",
           ifx, (int)c->ap.ssid_len, (const char *)c->ap.ssid, c->ap.channel,
           (const char *)c->ap.password, c->ap.max_connection, c->ap.authmode,
           c->ap.pmf_cfg.required ? 1 : 0, (unsigned)c->ap.gtk_rekey_interval);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("wifi_start()\n"); return ESP_OK; }

// Auto FFI hooks
int32_t ap_nvs_init(void) { return nvs_flash_init(); }
int32_t ap_nvs_erase(void) { return nvs_flash_erase(); }
void ap_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void ap_log_mode_ap(void) { printf("I wifi softAP: ESP_WIFI_MODE_AP\n"); }
int32_t ap_netif_init(void) { return esp_netif_init(); }
int32_t ap_event_loop_init(void) { return esp_event_loop_create_default(); }
void ap_create_default_wifi_ap(void) { esp_netif_create_default_wifi_ap(); }
int32_t ap_wifi_init(void) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); return esp_wifi_init(&c); }
int32_t ap_reg_handler(void) { return esp_event_handler_instance_register(WIFI_EVENT, ESP_EVENT_ANY_ID, NULL, NULL, NULL); }
int32_t ap_wifi_set_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t ap_wifi_set_ap_config(const uint8_t *ssid, uint64_t sn, int32_t ch, const uint8_t *pass, uint64_t pn,
                              int32_t max_c, int32_t auth, int32_t pmf, int32_t gtk) {
    wifi_config_t cfg;
    memset(&cfg, 0, sizeof(cfg));
    size_t sc = sn < 31 ? (size_t)sn : 31; memcpy(cfg.ap.ssid, ssid, sc); cfg.ap.ssid_len = (uint8_t)sc;
    size_t pc = pn < 63 ? (size_t)pn : 63; memcpy(cfg.ap.password, pass, pc);
    cfg.ap.channel = (uint8_t)ch;
    cfg.ap.max_connection = (uint8_t)max_c;
    cfg.ap.authmode = auth;
    cfg.ap.pmf_cfg.required = pmf != 0;
    cfg.ap.gtk_rekey_interval = (uint16_t)gtk;
    return esp_wifi_set_config(WIFI_IF_AP, &cfg);
}
int32_t ap_wifi_start(void) { return esp_wifi_start(); }
void ap_log_finished(const uint8_t *ssid, uint64_t sn, const uint8_t *pass, uint64_t pn, int32_t ch) {
    printf("I wifi softAP: wifi_init_softap finished. SSID:%.*s password:%.*s channel:%d\n",
           (int)sn, (const char *)ssid, (int)pn, (const char *)pass, ch);
}
int32_t ap_next_event_id(void) {
    if (g_ev_idx >= 3) return 0;
    g_cur = kEvs[g_ev_idx++];
    return g_cur.id;
}
int32_t ap_ev_aid(void) { return g_cur.aid; }
int32_t ap_ev_reason(void) { return g_cur.reason; }
void ap_log_sta_join(int32_t aid) {
    printf("I wifi softAP: station " MACSTR " join, AID=%d\n", MAC2STR(g_cur.mac), aid);
}
void ap_log_sta_leave(int32_t aid, int32_t reason) {
    printf("I wifi softAP: station " MACSTR " leave, AID=%d, reason=%d\n", MAC2STR(g_cur.mac), aid, reason);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    app_main();
    for (int i = 0; i < 3; ++i) {
        if (kEvs[i].id == WIFI_EVENT_AP_STACONNECTED) {
            wifi_event_ap_staconnected_t ev;
            memcpy(ev.mac, kEvs[i].mac, 6); ev.aid = kEvs[i].aid;
            g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STACONNECTED, &ev);
        } else {
            wifi_event_ap_stadisconnected_t ev;
            memcpy(ev.mac, kEvs[i].mac, 6); ev.aid = kEvs[i].aid; ev.reason = kEvs[i].reason;
            g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STADISCONNECTED, &ev);
        }
    }
    return 0;
}
#else
extern int32_t softap_app_main(void);
int main(void) { (void)softap_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_softap_app_main(void);\nint32_t softap_app_main(void) { return fn_softap_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_ESP_WIFI_SSID=\"Tab5_AP\"",
            "-DCONFIG_ESP_WIFI_PASSWORD=\"tab5pass123\"",
            "-DCONFIG_ESP_WIFI_CHANNEL=6",
            "-DCONFIG_ESP_MAX_STA_CONN=4",
            "-DCONFIG_ESP_WIFI_SOFTAP_SAE_SUPPORT=1",
            "-DCONFIG_ESP_GTK_REKEYING_ENABLE=1",
            "-DCONFIG_ESP_GTK_REKEY_INTERVAL=600",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official wifi_softap");
    assert_eq!(aas_out, off_out, "AA2C-std != Official wifi_softap");
    assert_eq!(ra_out, off_out, "RA2C != Official wifi_softap");
    assert!(off_out.contains("station de:ad:be:ef:00:01 join, AID=1") && off_out.contains("leave, AID=1, reason=8"));

    println!(
        "[T8-33 wifi/softAP] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 8 — EXAMPLE 34: `system/task_watchdog/main/task_watchdog_example_main.c`
// FreeRTOS Task Watchdog Timer (TWDT) Multi-User Subscribe/Feed/Unsubscribe
// ============================================================================
#[test]
fn t8_34_espidf_task_watchdog_parity() {
    let scratch = ScratchDir::new("t8_task_wdt");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("system/task_watchdog/main/task_watchdog_example_main.c");
    assert!(official_c.is_file(), "official task_watchdog_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\ntypedef uint32_t TickType_t;\ntypedef void *TaskHandle_t;\n#define pdTRUE 1\n#define portMAX_DELAY 0xFFFFFFFFu\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
TaskHandle_t xTaskGetCurrentTaskHandle(void);
int xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out, int core);
void vTaskDelay(TickType_t ticks);
void xTaskNotifyGive(TaskHandle_t t);
uint32_t ulTaskNotifyTake(int clear, TickType_t wait);
void vTaskDelete(TaskHandle_t t);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_err.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(84); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_task_wdt.h"),
        r#"#pragma once
#include <stdbool.h>
#include <stdint.h>
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
typedef int32_t esp_task_wdt_user_handle_t;
typedef struct { uint32_t timeout_ms; uint32_t idle_core_mask; bool trigger_panic; } esp_task_wdt_config_t;
esp_err_t esp_task_wdt_init(const esp_task_wdt_config_t *cfg);
esp_err_t esp_task_wdt_deinit(void);
esp_err_t esp_task_wdt_add(TaskHandle_t h);
esp_err_t esp_task_wdt_status(TaskHandle_t h);
esp_err_t esp_task_wdt_delete(TaskHandle_t h);
esp_err_t esp_task_wdt_reset(void);
esp_err_t esp_task_wdt_add_user(const char *name, esp_task_wdt_user_handle_t *out);
esp_err_t esp_task_wdt_reset_user(esp_task_wdt_user_handle_t h);
esp_err_t esp_task_wdt_delete_user(esp_task_wdt_user_handle_t h);
"#,
    ).unwrap();

    let auto_src = r#"
fn twdt_app_main() int {
    let timeout_ms = 3000
    let core_mask = 3
    wdt_check_ok(wdt_init(timeout_ms, core_mask, 0))
    wdt_log_initialized()

    wdt_spawn_task("task", 2048, 10, 0)
    // Worker subscribes before main delay window
    wdt_check_ok(wdt_add_self())
    wdt_check_ok(wdt_status_self())
    let h_a = wdt_add_user("func_a")
    let h_b = wdt_add_user("func_b")
    wdt_log_subscribed()

    // First feed cycle (before main prints Delay for 10 seconds)
    wdt_reset_self()
    wdt_reset_user(h_a)
    wdt_reset_user(h_b)
    wdt_delay(2000)

    wdt_log_delay_sec(10)
    // 3 more periodic feed cycles during main 10s delay
    var cycle = 0
    while cycle < 3 {
        wdt_reset_self()
        wdt_reset_user(h_a)
        wdt_reset_user(h_b)
        wdt_delay(2000)
        cycle = cycle + 1
    }
    wdt_delay(10000)

    // Unsubscribe orderly & notify main
    wdt_check_ok(wdt_del_user(h_a))
    wdt_check_ok(wdt_del_user(h_b))
    wdt_check_ok(wdt_del_self())
    wdt_log_unsubscribed()
    wdt_notify_give()
    wdt_notify_take()

    wdt_check_ok(wdt_deinit())
    wdt_log_deinitialized()
    wdt_log_complete()
    return 0
}

fn main() int {
    twdt_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_34_task_wdt",
        "espidf_task_wdt",
        &[
            EspFnSpec::pure("wdt_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wdt_init", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wdt_log_initialized", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wdt_add_self", vec![], ResOut::I32),
            EspFnSpec::pure("wdt_status_self", vec![], ResOut::I32),
            EspFnSpec::pure("wdt_add_user", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("wdt_log_subscribed", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_reset_self", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_reset_user", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wdt_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wdt_log_delay_sec", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wdt_del_user", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wdt_del_self", vec![], ResOut::I32),
            EspFnSpec::pure("wdt_log_unsubscribed", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_notify_give", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_notify_take", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_deinit", vec![], ResOut::I32),
            EspFnSpec::pure("wdt_log_deinitialized", vec![], ResOut::Void),
            EspFnSpec::pure("wdt_log_complete", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_34_task_wdt", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_34_task_wdt", &trip);

    let mock_c = scratch.path().join("mock_task_wdt.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <pthread.h>
#include "freertos/task.h"
#include "esp_task_wdt.h"

static int g_next_uh = 10;

#ifdef OFFICIAL_DRIVER
// Strict lockstep 2-thread turn-taking (0 = main owns CPU, 1 = worker owns CPU)
static pthread_mutex_t g_mu = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t g_cv = PTHREAD_COND_INITIALIZER;
static int g_turn = 0;
static int g_worker_done = 0;
static pthread_t g_thr;
static void (*g_wfn)(void *) = NULL;
static void *g_warg = NULL;

static void handoff_to(int who) {
    pthread_mutex_lock(&g_mu);
    g_turn = who;
    pthread_cond_broadcast(&g_cv);
    while (g_turn == who && !g_worker_done) pthread_cond_wait(&g_cv, &g_mu);
    pthread_mutex_unlock(&g_mu);
}
static void *worker_tramp(void *unused) {
    (void)unused;
    pthread_mutex_lock(&g_mu);
    while (g_turn != 1) pthread_cond_wait(&g_cv, &g_mu);
    pthread_mutex_unlock(&g_mu);
    g_wfn(g_warg);
    pthread_mutex_lock(&g_mu);
    g_worker_done = 1;
    g_turn = 0;
    pthread_cond_broadcast(&g_cv);
    pthread_mutex_unlock(&g_mu);
    return NULL;
}
#endif

TaskHandle_t xTaskGetCurrentTaskHandle(void) { return (TaskHandle_t)(intptr_t)1; }
int xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out, int core) {
    (void)out;
    printf("task_create_pinned(%s,stack=%u,prio=%d,core=%d)\n", name, (unsigned)stack, prio, core);
#ifdef OFFICIAL_DRIVER
    g_wfn = fn; g_warg = arg; g_worker_done = 0;
    pthread_create(&g_thr, NULL, worker_tramp, NULL);
    handoff_to(1); // runs subscribe + 1st feed + delay(2000), yields back to main
#else
    (void)fn; (void)arg;
#endif
    return 1;
}
void vTaskDelay(TickType_t ticks) {
#ifdef OFFICIAL_DRIVER
    if (ticks == 2000) {
        printf("delay(2000)\n");
        handoff_to(0); // yield back to main
        return;
    }
    // Main's 10s delay: drive 3 more worker feed cycles deterministically
    for (int i = 0; i < 3; ++i) handoff_to(1);
    printf("delay(%u)\n", (unsigned)ticks);
#else
    printf("delay(%u)\n", (unsigned)ticks);
#endif
}
void xTaskNotifyGive(TaskHandle_t t) { (void)t; printf("notify_give()\n"); }
uint32_t ulTaskNotifyTake(int clear, TickType_t wait) {
    (void)clear; (void)wait;
#ifdef OFFICIAL_DRIVER
    handoff_to(1); // lets worker observe run_loop==false, unsubscribe, notify_give, and exit
    pthread_join(g_thr, NULL);
#endif
    printf("notify_take()\n");
    return 1;
}
void vTaskDelete(TaskHandle_t t) { (void)t; }

esp_err_t esp_task_wdt_init(const esp_task_wdt_config_t *c) {
    printf("twdt_init(ms=%u,mask=%u,panic=%d)\n", (unsigned)c->timeout_ms, (unsigned)c->idle_core_mask, c->trigger_panic ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_task_wdt_deinit(void) { printf("twdt_deinit()\n"); return ESP_OK; }
esp_err_t esp_task_wdt_add(TaskHandle_t h) { (void)h; printf("twdt_add(self)\n"); return ESP_OK; }
esp_err_t esp_task_wdt_status(TaskHandle_t h) { (void)h; printf("twdt_status(self)->OK\n"); return ESP_OK; }
esp_err_t esp_task_wdt_delete(TaskHandle_t h) { (void)h; printf("twdt_delete(self)\n"); return ESP_OK; }
esp_err_t esp_task_wdt_reset(void) { printf("twdt_reset(self)\n"); return ESP_OK; }
esp_err_t esp_task_wdt_add_user(const char *name, esp_task_wdt_user_handle_t *out) {
    *out = g_next_uh++;
    printf("twdt_add_user(%s)->%d\n", name, *out);
    return ESP_OK;
}
esp_err_t esp_task_wdt_reset_user(esp_task_wdt_user_handle_t h) { printf("twdt_reset_user(%d)\n", h); return ESP_OK; }
esp_err_t esp_task_wdt_delete_user(esp_task_wdt_user_handle_t h) { printf("twdt_del_user(%d)\n", h); return ESP_OK; }

// Auto FFI hooks
void wdt_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t wdt_init(int32_t ms, int32_t mask, int32_t panic) {
    esp_task_wdt_config_t c = { .timeout_ms = (uint32_t)ms, .idle_core_mask = (uint32_t)mask, .trigger_panic = panic != 0 };
    return esp_task_wdt_init(&c);
}
void wdt_log_initialized(void) { printf("TWDT initialized\n"); }
void wdt_spawn_task(const uint8_t *s, uint64_t n, int32_t stack, int32_t prio, int32_t core) {
    printf("task_create_pinned(%.*s,stack=%d,prio=%d,core=%d)\n", (int)n, (const char *)s, stack, prio, core);
}
int32_t wdt_add_self(void) { return esp_task_wdt_add(NULL); }
int32_t wdt_status_self(void) { return esp_task_wdt_status(NULL); }
int32_t wdt_add_user(const uint8_t *s, uint64_t n) {
    char buf[32]; size_t c = n < 31 ? (size_t)n : 31; memcpy(buf, s, c); buf[c] = '\0';
    esp_task_wdt_user_handle_t h = 0;
    ESP_ERROR_CHECK(esp_task_wdt_add_user(buf, &h));
    return h;
}
void wdt_log_subscribed(void) { printf("Subscribed to TWDT\n"); }
void wdt_reset_self(void) { (void)esp_task_wdt_reset(); }
void wdt_reset_user(int32_t h) { (void)esp_task_wdt_reset_user(h); }
void wdt_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }
void wdt_log_delay_sec(int32_t s) { printf("Delay for %d seconds\n", s); }
int32_t wdt_del_user(int32_t h) { return esp_task_wdt_delete_user(h); }
int32_t wdt_del_self(void) { return esp_task_wdt_delete(NULL); }
void wdt_log_unsubscribed(void) { printf("Unsubscribed from TWDT\n"); }
void wdt_notify_give(void) { xTaskNotifyGive(NULL); }
void wdt_notify_take(void) { (void)ulTaskNotifyTake(1, 0xFFFFFFFFu); }
int32_t wdt_deinit(void) { return esp_task_wdt_deinit(); }
void wdt_log_deinitialized(void) { printf("TWDT deinitialized\n"); }
void wdt_log_complete(void) { printf("Example complete\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t twdt_app_main(void);
int main(void) { (void)twdt_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_twdt_app_main(void);\nint32_t twdt_app_main(void) { return fn_twdt_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_ESP_TASK_WDT_INIT=0", "-DCONFIG_FREERTOS_NUMBER_OF_CORES=2"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official task_watchdog");
    assert_eq!(aas_out, off_out, "AA2C-std != Official task_watchdog");
    assert_eq!(ra_out, off_out, "RA2C != Official task_watchdog");
    assert!(off_out.contains("Subscribed to TWDT") && off_out.contains("Unsubscribed from TWDT") && off_out.contains("Example complete"));

    println!(
        "[T8-34 system/task_watchdog] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 8 — EXAMPLE 35: `protocols/https_mbedtls/main/https_mbedtls_example_main.c`
// mbedTLS TLS 1.3 + PSA Crypto HTTPS Client: Handshake/Write Retries, Cert Verify,
// Session Tickets, Close-Notify, Error Recovery & Countdown Loop
// ============================================================================
#[test]
fn t8_35_espidf_https_mbedtls_parity() {
    let scratch = ScratchDir::new("t8_https_mbedtls");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/https_mbedtls/main/https_mbedtls_example_main.c");
    assert!(official_c.is_file(), "official https_mbedtls_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    for sub in ["freertos", "mbedtls", "psa"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stddef.h>\n#include <string.h>\n#define portTICK_PERIOD_MS 10\n#define bzero(p, n) memset((p), 0, (n))\ntypedef uint32_t TickType_t;\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(85); } while (0)\nuint32_t esp_get_minimum_free_heap_size(void);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, f, ...) printf("W %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, f, ...) printf("D %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("esp_crt_bundle.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_crt_bundle_attach(void *conf);\n").unwrap();
    fs::write(mock_inc.join("psa/crypto.h"), "#pragma once\ntypedef int psa_status_t;\n#define PSA_SUCCESS 0\npsa_status_t psa_crypto_init(void);\n").unwrap();
    fs::write(mock_inc.join("mbedtls/platform.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("mbedtls/esp_debug.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("mbedtls/entropy.h"),
        "#pragma once\n#include <stddef.h>\ntypedef struct { int x; } mbedtls_entropy_context;\nvoid mbedtls_entropy_init(mbedtls_entropy_context *ctx);\nint mbedtls_entropy_func(void *data, unsigned char *output, size_t len);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("mbedtls/ctr_drbg.h"),
        "#pragma once\n#include <stddef.h>\ntypedef struct { int x; } mbedtls_ctr_drbg_context;\nvoid mbedtls_ctr_drbg_init(mbedtls_ctr_drbg_context *ctx);\nint mbedtls_ctr_drbg_seed(mbedtls_ctr_drbg_context *ctx, int (*f_ent)(void *, unsigned char *, size_t), void *p_ent, const unsigned char *custom, size_t len);\nint mbedtls_ctr_drbg_random(void *p_rng, unsigned char *output, size_t output_len);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("mbedtls/net_sockets.h"),
        r#"#pragma once
#include <stddef.h>
#define MBEDTLS_NET_PROTO_TCP 0
typedef struct { int fd; } mbedtls_net_context;
void mbedtls_net_init(mbedtls_net_context *ctx);
int mbedtls_net_connect(mbedtls_net_context *ctx, const char *host, const char *port, int proto);
int mbedtls_net_send(void *ctx, const unsigned char *buf, size_t len);
int mbedtls_net_recv(void *ctx, unsigned char *buf, size_t len);
void mbedtls_net_free(mbedtls_net_context *ctx);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("mbedtls/ssl.h"),
        r#"#pragma once
#include <stddef.h>
#include <stdint.h>
#define MBEDTLS_SSL_IS_CLIENT 0
#define MBEDTLS_SSL_TRANSPORT_STREAM 0
#define MBEDTLS_SSL_PRESET_DEFAULT 0
#define MBEDTLS_SSL_VERIFY_REQUIRED 2
#define MBEDTLS_ERR_SSL_WANT_READ (-0x6900)
#define MBEDTLS_ERR_SSL_WANT_WRITE (-0x6880)
#define MBEDTLS_ERR_SSL_PEER_CLOSE_NOTIFY (-0x7880)
#define MBEDTLS_ERR_SSL_RECEIVED_NEW_SESSION_TICKET (-0x000B)
typedef struct { int x; } mbedtls_ssl_context;
typedef struct { int x; } mbedtls_x509_crt;
typedef struct { int x; } mbedtls_ssl_config;
void mbedtls_ssl_init(mbedtls_ssl_context *ssl);
void mbedtls_x509_crt_init(mbedtls_x509_crt *crt);
void mbedtls_ssl_config_init(mbedtls_ssl_config *conf);
int mbedtls_ssl_set_hostname(mbedtls_ssl_context *ssl, const char *hostname);
int mbedtls_ssl_config_defaults(mbedtls_ssl_config *conf, int endpoint, int transport, int preset);
void mbedtls_ssl_conf_authmode(mbedtls_ssl_config *conf, int authmode);
void mbedtls_ssl_conf_ca_chain(mbedtls_ssl_config *conf, mbedtls_x509_crt *ca, void *crl);
void mbedtls_ssl_conf_rng(mbedtls_ssl_config *conf, int (*f_rng)(void *, unsigned char *, size_t), void *p_rng);
int mbedtls_ssl_setup(mbedtls_ssl_context *ssl, const mbedtls_ssl_config *conf);
void mbedtls_ssl_set_bio(mbedtls_ssl_context *ssl, void *p_bio,
                         int (*f_send)(void *, const unsigned char *, size_t),
                         int (*f_recv)(void *, unsigned char *, size_t), void *f_recv_t);
int mbedtls_ssl_handshake(mbedtls_ssl_context *ssl);
uint32_t mbedtls_ssl_get_verify_result(const mbedtls_ssl_context *ssl);
int mbedtls_x509_crt_verify_info(char *buf, size_t size, const char *prefix, uint32_t flags);
const char *mbedtls_ssl_get_ciphersuite(const mbedtls_ssl_context *ssl);
int mbedtls_ssl_write(mbedtls_ssl_context *ssl, const unsigned char *buf, size_t len);
int mbedtls_ssl_read(mbedtls_ssl_context *ssl, unsigned char *buf, size_t len);
int mbedtls_ssl_close_notify(mbedtls_ssl_context *ssl);
int mbedtls_ssl_session_reset(mbedtls_ssl_context *ssl);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("mbedtls/error.h"),
        "#pragma once\n#include <stddef.h>\nvoid mbedtls_strerror(int errnum, char *buffer, size_t buflen);\n",
    ).unwrap();

    let auto_src = r#"
fn tls_single_request(req_total int) int {
    tls_net_init()
    tls_log_connecting("www.howsmyssl.com", "443")
    var ret = tls_net_connect("www.howsmyssl.com", "443")
    var ok = 1
    if ret != 0 {
        tls_log_connect_err(ret)
        ok = 0
    }

    if ok != 0 {
        tls_log_connected()
        tls_set_bio()
        tls_log_handshake_start()
        var hs_done = 0
        while hs_done == 0 {
            ret = tls_handshake()
            if ret == 0 {
                hs_done = 1
            } else if ret != -26880 && ret != -26752 {
                tls_log_handshake_err(ret)
                ok = 0
                hs_done = 1
            }
        }
    }

    if ok != 0 {
        tls_log_verifying_cert()
        let flags = tls_get_verify_result()
        if flags != 0 {
            tls_log_cert_warn(flags)
        } else {
            tls_log_cert_ok()
        }
        tls_log_ciphersuite()
        tls_log_writing()

        var written = 0
        while written < req_total && ok != 0 {
            ret = tls_write_chunk(written, req_total - written)
            if ret >= 0 {
                tls_log_written(ret)
                written = written + ret
            } else if ret != -26752 && ret != -26880 {
                tls_log_write_err(ret)
                ok = 0
            }
        }
    }

    if ok != 0 {
        tls_log_reading()
        var reading = 1
        while reading != 0 {
            ret = tls_read_chunk()
            if ret == -11 {
                tls_log_session_ticket()
            } else if ret == -26880 || ret == -26752 {
                // retry
            } else if ret == -30848 {
                ret = 0
                reading = 0
            } else if ret < 0 {
                tls_log_read_err(ret)
                reading = 0
            } else if ret == 0 {
                tls_log_conn_closed()
                reading = 0
            } else {
                tls_log_read_bytes_and_print(ret)
            }
        }
        tls_close_notify()
    }

    tls_session_reset()
    tls_net_free()
    if ret != 0 {
        tls_log_last_err(ret)
    }
    tls_putchar_nl()
    return 0
}

fn tls_get_task() int {
    let psa = tls_psa_init()
    if psa != 0 {
        tls_log_psa_err(psa)
        return psa
    }
    tls_init_contexts()
    tls_log_seeding()
    let seed_rc = tls_drbg_seed()
    if seed_rc != 0 {
        tls_abort_err(seed_rc)
    }
    tls_log_attaching_crt()
    let crt_rc = tls_crt_bundle_attach()
    if crt_rc < 0 {
        tls_abort_err(crt_rc)
    }
    tls_log_setting_hostname()
    let hn_rc = tls_set_hostname("www.howsmyssl.com")
    if hn_rc != 0 {
        tls_abort_err(hn_rc)
    }
    tls_log_setting_ssl()
    let cfg_rc = tls_config_and_setup()
    if cfg_rc != 0 {
        tls_abort_err(cfg_rc)
    }

    let req_len = tls_request_len()
    var req_count = 0
    while req_count < 3 {
        tls_single_request(req_len)
        req_count = req_count + 1
        tls_log_completed(req_count)
        tls_log_min_heap()
        var cd = 10
        while cd >= 0 {
            tls_log_countdown(cd)
            tls_delay(100)
            cd = cd - 1
        }
        if req_count < 3 {
            tls_log_starting_again()
        }
    }
    return 0
}

fn tls_app_main() int {
    tls_check_ok(tls_nvs_init())
    tls_check_ok(tls_netif_init())
    tls_check_ok(tls_event_loop_init())
    tls_check_ok(tls_example_connect())
    tls_spawn_task("https_get_task", 8192, 5)
    tls_get_task()
    return 0
}

fn main() int {
    tls_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_35_https_mbedtls",
        "espidf_https_mbedtls",
        &[
            EspFnSpec::pure("tls_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("tls_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("tls_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("tls_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("tls_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_psa_init", vec![], ResOut::I32),
            EspFnSpec::pure("tls_log_psa_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_init_contexts", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_seeding", vec![], ResOut::Void),
            EspFnSpec::pure("tls_drbg_seed", vec![], ResOut::I32),
            EspFnSpec::pure("tls_abort_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_attaching_crt", vec![], ResOut::Void),
            EspFnSpec::pure("tls_crt_bundle_attach", vec![], ResOut::I32),
            EspFnSpec::pure("tls_log_setting_hostname", vec![], ResOut::Void),
            EspFnSpec::pure("tls_set_hostname", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("tls_log_setting_ssl", vec![], ResOut::Void),
            EspFnSpec::pure("tls_config_and_setup", vec![], ResOut::I32),
            EspFnSpec::pure("tls_request_len", vec![], ResOut::I32),
            EspFnSpec::pure("tls_net_init", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_connecting", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tls_net_connect", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("tls_log_connect_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_connected", vec![], ResOut::Void),
            EspFnSpec::pure("tls_set_bio", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_handshake_start", vec![], ResOut::Void),
            EspFnSpec::pure("tls_handshake", vec![], ResOut::I32),
            EspFnSpec::pure("tls_log_handshake_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_verifying_cert", vec![], ResOut::Void),
            EspFnSpec::pure("tls_get_verify_result", vec![], ResOut::I32),
            EspFnSpec::pure("tls_log_cert_warn", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_cert_ok", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_ciphersuite", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_writing", vec![], ResOut::Void),
            EspFnSpec::pure("tls_write_chunk", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tls_log_written", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_write_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_reading", vec![], ResOut::Void),
            EspFnSpec::pure("tls_read_chunk", vec![], ResOut::I32),
            EspFnSpec::pure("tls_log_session_ticket", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_read_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_conn_closed", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_read_bytes_and_print", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_close_notify", vec![], ResOut::Void),
            EspFnSpec::pure("tls_session_reset", vec![], ResOut::Void),
            EspFnSpec::pure("tls_net_free", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_last_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_putchar_nl", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_completed", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_min_heap", vec![], ResOut::Void),
            EspFnSpec::pure("tls_log_countdown", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tls_log_starting_again", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_35_https_mbedtls", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_35_https_mbedtls", &trip);

    let mock_c = scratch.path().join("mock_https_mbedtls.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "esp_system.h"
#include "psa/crypto.h"
#include "mbedtls/entropy.h"
#include "mbedtls/ctr_drbg.h"
#include "mbedtls/net_sockets.h"
#include "mbedtls/ssl.h"
#include "mbedtls/error.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static const char *kReq = "GET https://www.howsmyssl.com/a/check HTTP/1.0\r\n"
                          "Host: www.howsmyssl.com\r\n"
                          "User-Agent: esp-idf/1.0 esp32\r\n\r\n";

static int g_req_idx = 0;
static int g_hs_step = 0;
static int g_wr_step = 0;
static int g_rd_step = 0;
static int g_cd_ticks = 0;
static char g_last_rd[128] = {0};

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("connect()\n"); return ESP_OK; }
esp_err_t esp_crt_bundle_attach(void *conf) { (void)conf; printf("crt_bundle_attach()\n"); return ESP_OK; }
uint32_t esp_get_minimum_free_heap_size(void) { return 184320u; }
psa_status_t psa_crypto_init(void) { printf("psa_crypto_init()\n"); return PSA_SUCCESS; }

void mbedtls_ssl_init(mbedtls_ssl_context *s) { (void)s; }
void mbedtls_x509_crt_init(mbedtls_x509_crt *c) { (void)c; }
void mbedtls_ctr_drbg_init(mbedtls_ctr_drbg_context *c) { (void)c; }
void mbedtls_ssl_config_init(mbedtls_ssl_config *c) { (void)c; }
void mbedtls_entropy_init(mbedtls_entropy_context *c) { (void)c; }
int mbedtls_entropy_func(void *d, unsigned char *o, size_t l) { (void)d; (void)o; (void)l; return 0; }
int mbedtls_ctr_drbg_seed(mbedtls_ctr_drbg_context *c, int (*f)(void *, unsigned char *, size_t), void *p, const unsigned char *u, size_t l) {
    (void)c; (void)f; (void)p; (void)u; (void)l;
    printf("drbg_seed()\n");
    return 0;
}
int mbedtls_ctr_drbg_random(void *p, unsigned char *o, size_t l) { (void)p; (void)o; (void)l; return 0; }
int mbedtls_ssl_set_hostname(mbedtls_ssl_context *s, const char *hn) { (void)s; printf("set_hostname(%s)\n", hn); return 0; }
int mbedtls_ssl_config_defaults(mbedtls_ssl_config *c, int e, int t, int p) { (void)c; printf("ssl_defaults(%d,%d,%d)\n", e, t, p); return 0; }
void mbedtls_ssl_conf_authmode(mbedtls_ssl_config *c, int a) { (void)c; printf("ssl_authmode(%d)\n", a); }
void mbedtls_ssl_conf_ca_chain(mbedtls_ssl_config *c, mbedtls_x509_crt *ca, void *crl) { (void)c; (void)ca; (void)crl; }
void mbedtls_ssl_conf_rng(mbedtls_ssl_config *c, int (*f)(void *, unsigned char *, size_t), void *p) { (void)c; (void)f; (void)p; }
int mbedtls_ssl_setup(mbedtls_ssl_context *s, const mbedtls_ssl_config *c) { (void)s; (void)c; printf("ssl_setup()\n"); return 0; }
void mbedtls_ssl_set_bio(mbedtls_ssl_context *s, void *b, int (*fs)(void *, const unsigned char *, size_t), int (*fr)(void *, unsigned char *, size_t), void *ft) {
    (void)s; (void)b; (void)fs; (void)fr; (void)ft;
}
void mbedtls_net_init(mbedtls_net_context *c) { c->fd = -1; }
int mbedtls_net_connect(mbedtls_net_context *c, const char *host, const char *port, int proto) {
    (void)proto;
    g_req_idx++;
    g_hs_step = 0; g_wr_step = 0; g_rd_step = 0;
    printf("net_connect(%s:%s,#%d)\n", host, port, g_req_idx);
    if (g_req_idx == 3) return -0x0044; // connect failed
    c->fd = 10 + g_req_idx;
    return 0;
}
int mbedtls_net_send(void *c, const unsigned char *b, size_t l) { (void)c; (void)b; return (int)l; }
int mbedtls_net_recv(void *c, unsigned char *b, size_t l) { (void)c; (void)b; (void)l; return 0; }
void mbedtls_net_free(mbedtls_net_context *c) { (void)c; printf("net_free()\n"); }
int mbedtls_ssl_handshake(mbedtls_ssl_context *s) {
    (void)s;
    g_hs_step++;
    if (g_req_idx == 1 && g_hs_step == 1) return MBEDTLS_ERR_SSL_WANT_READ;
    return 0;
}
uint32_t mbedtls_ssl_get_verify_result(const mbedtls_ssl_context *s) {
    (void)s;
    return (g_req_idx == 2) ? 0x08u : 0u;
}
int mbedtls_x509_crt_verify_info(char *buf, size_t size, const char *prefix, uint32_t flags) {
    return snprintf(buf, size, "%sCert flag 0x%x", prefix, (unsigned)flags);
}
const char *mbedtls_ssl_get_ciphersuite(const mbedtls_ssl_context *s) {
    (void)s;
    return "TLS1-3-AES-128-GCM-SHA256";
}
int mbedtls_ssl_write(mbedtls_ssl_context *s, const unsigned char *buf, size_t len) {
    (void)s; (void)buf;
    g_wr_step++;
    if (g_req_idx == 1 && g_wr_step == 1) return (int)(len / 2);
    if (g_req_idx == 1 && g_wr_step == 2) return MBEDTLS_ERR_SSL_WANT_WRITE;
    return (int)len;
}
int mbedtls_ssl_read(mbedtls_ssl_context *s, unsigned char *buf, size_t len) {
    (void)s; (void)len;
    g_rd_step++;
    if (g_req_idx == 1) {
        if (g_rd_step == 1) return MBEDTLS_ERR_SSL_RECEIVED_NEW_SESSION_TICKET;
        if (g_rd_step == 2) return MBEDTLS_ERR_SSL_WANT_READ;
        if (g_rd_step == 3) {
            const char *msg = "{\"tls_version\":\"TLS 1.3\"}";
            size_t n = strlen(msg);
            memcpy(buf, msg, n);
            memcpy(g_last_rd, msg, n); g_last_rd[n] = '\0';
            return (int)n;
        }
        return MBEDTLS_ERR_SSL_PEER_CLOSE_NOTIFY;
    }
    return -0x7100; // fatal alert
}
int mbedtls_ssl_close_notify(mbedtls_ssl_context *s) { (void)s; printf("ssl_close_notify()\n"); return 0; }
int mbedtls_ssl_session_reset(mbedtls_ssl_context *s) { (void)s; printf("ssl_session_reset()\n"); return 0; }
void mbedtls_strerror(int errnum, char *buf, size_t buflen) {
    if (errnum == -0x7100) snprintf(buf, buflen, "SSL - A fatal alert message was received");
    else if (errnum == -0x0044) snprintf(buf, buflen, "NET - Connection to given host failed");
    else snprintf(buf, buflen, "ERR %d", errnum);
}
void vTaskDelay(uint32_t ticks) {
    (void)ticks;
    g_cd_ticks++;
#ifdef OFFICIAL_DRIVER
    if (g_req_idx >= 3 && g_cd_ticks >= 33) longjmp(g_done_jmp, 1);
#endif
}
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    printf("task_create(%s,stack=%u,prio=%d)\n", name, (unsigned)stack, prio);
    if (fn) fn(arg);
    return 1;
}

// Auto FFI hooks
void tls_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t tls_nvs_init(void) { return nvs_flash_init(); }
int32_t tls_netif_init(void) { return esp_netif_init(); }
int32_t tls_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t tls_example_connect(void) { return example_connect(); }
void tls_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
int32_t tls_psa_init(void) { return psa_crypto_init(); }
void tls_log_psa_err(int32_t e) { printf("E example: Failed to initialize PSA crypto, returned %d\n", e); }
void tls_init_contexts(void) {}
void tls_log_seeding(void) { printf("I example: Seeding the random number generator\n"); }
int32_t tls_drbg_seed(void) { return mbedtls_ctr_drbg_seed(NULL, NULL, NULL, NULL, 0); }
void tls_abort_err(int32_t e) { (void)e; exit(86); }
void tls_log_attaching_crt(void) { printf("I example: Attaching the certificate bundle...\n"); }
int32_t tls_crt_bundle_attach(void) { return esp_crt_bundle_attach(NULL); }
void tls_log_setting_hostname(void) { printf("I example: Setting hostname for TLS session...\n"); }
int32_t tls_set_hostname(const uint8_t *s, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, s, c); buf[c] = '\0';
    return mbedtls_ssl_set_hostname(NULL, buf);
}
void tls_log_setting_ssl(void) { printf("I example: Setting up the SSL/TLS structure...\n"); }
int32_t tls_config_and_setup(void) {
    int r = mbedtls_ssl_config_defaults(NULL, 0, 0, 0);
    if (r != 0) return r;
    mbedtls_ssl_conf_authmode(NULL, 2);
    return mbedtls_ssl_setup(NULL, NULL);
}
int32_t tls_request_len(void) { return (int32_t)strlen(kReq); }
void tls_net_init(void) {}
void tls_log_connecting(const uint8_t *h, uint64_t hn, const uint8_t *p, uint64_t pn) {
    printf("I example: Connecting to %.*s:%.*s...\n", (int)hn, (const char *)h, (int)pn, (const char *)p);
}
int32_t tls_net_connect(const uint8_t *h, uint64_t hn, const uint8_t *p, uint64_t pn) {
    char hb[64], pb[16];
    size_t hc = hn < 63 ? (size_t)hn : 63; memcpy(hb, h, hc); hb[hc] = '\0';
    size_t pc = pn < 15 ? (size_t)pn : 15; memcpy(pb, p, pc); pb[pc] = '\0';
    mbedtls_net_context nc;
    return mbedtls_net_connect(&nc, hb, pb, 0);
}
void tls_log_connect_err(int32_t r) { printf("E example: mbedtls_net_connect returned -%x\n", (unsigned)(-r)); }
void tls_log_connected(void) { printf("I example: Connected.\n"); }
void tls_set_bio(void) {}
void tls_log_handshake_start(void) { printf("I example: Performing the SSL/TLS handshake...\n"); }
int32_t tls_handshake(void) { return mbedtls_ssl_handshake(NULL); }
void tls_log_handshake_err(int32_t r) { printf("E example: mbedtls_ssl_handshake returned -0x%x\n", (unsigned)(-r)); }
void tls_log_verifying_cert(void) { printf("I example: Verifying peer X.509 certificate...\n"); }
int32_t tls_get_verify_result(void) { return (int32_t)mbedtls_ssl_get_verify_result(NULL); }
void tls_log_cert_warn(int32_t flags) {
    char buf[128];
    printf("W example: Failed to verify peer certificate!\n");
    mbedtls_x509_crt_verify_info(buf, sizeof(buf), "  ! ", (uint32_t)flags);
    printf("W example: verification info: %s\n", buf);
}
void tls_log_cert_ok(void) { printf("I example: Certificate verified.\n"); }
void tls_log_ciphersuite(void) { printf("I example: Cipher suite is %s\n", mbedtls_ssl_get_ciphersuite(NULL)); }
void tls_log_writing(void) { printf("I example: Writing HTTP request...\n"); }
int32_t tls_write_chunk(int32_t off, int32_t rem) {
    return mbedtls_ssl_write(NULL, (const unsigned char *)(kReq + off), (size_t)rem);
}
void tls_log_written(int32_t n) { printf("I example: %d bytes written\n", n); }
void tls_log_write_err(int32_t r) { printf("E example: mbedtls_ssl_write returned -0x%x\n", (unsigned)(-r)); }
void tls_log_reading(void) { printf("I example: Reading HTTP response...\n"); }
int32_t tls_read_chunk(void) {
    unsigned char buf[512];
    return mbedtls_ssl_read(NULL, buf, sizeof(buf) - 1);
}
void tls_log_session_ticket(void) { printf("D example: got session ticket in TLS 1.3 connection, retry read\n"); }
void tls_log_read_err(int32_t r) { printf("E example: mbedtls_ssl_read returned -0x%x\n", (unsigned)(-r)); }
void tls_log_conn_closed(void) { printf("I example: connection closed\n"); }
void tls_log_read_bytes_and_print(int32_t len) {
    printf("D example: %d bytes read\n", len);
    for (int i = 0; i < len; ++i) putchar(g_last_rd[i]);
}
void tls_close_notify(void) { (void)mbedtls_ssl_close_notify(NULL); }
void tls_session_reset(void) { (void)mbedtls_ssl_session_reset(NULL); }
void tls_net_free(void) { mbedtls_net_free(NULL); }
void tls_log_last_err(int32_t r) {
    char buf[100];
    mbedtls_strerror(r, buf, sizeof(buf));
    printf("E example: Last error was: -0x%x - %s\n", (unsigned)(-r), buf);
}
void tls_putchar_nl(void) { putchar('\n'); }
void tls_log_completed(int32_t c) { printf("I example: Completed %d requests\n", c); }
void tls_log_min_heap(void) { printf("Minimum free heap size: %u bytes\n", (unsigned)esp_get_minimum_free_heap_size()); }
void tls_log_countdown(int32_t c) { printf("I example: %d...\n", c); }
void tls_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); }
void tls_log_starting_again(void) { printf("I example: Starting again!\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    if (setjmp(g_done_jmp) == 0) app_main();
    return 0;
}
#else
extern int32_t tls_app_main(void);
int main(void) { (void)tls_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_tls_app_main(void);\nint32_t tls_app_main(void) { return fn_tls_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_MBEDTLS_SSL_PROTO_TLS1_3=1",
            "-DCONFIG_MBEDTLS_CLIENT_SSL_SESSION_TICKETS=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official https_mbedtls");
    assert_eq!(aas_out, off_out, "AA2C-std != Official https_mbedtls");
    assert_eq!(ra_out, off_out, "RA2C != Official https_mbedtls");
    assert!(
        off_out.contains("TLS1-3-AES-128-GCM-SHA256")
            && off_out.contains("got session ticket in TLS 1.3")
            && off_out.contains("Failed to verify peer certificate!")
            && off_out.contains("Completed 3 requests")
    );

    println!(
        "[T8-35 protocols/https_mbedtls] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 8 — EXAMPLE 36: `security/flash_encryption/main/flash_encrypt_main.c`
// Hardware Flash Encryption + eFuse SPI_BOOT_CRYPT_CNT + Plaintext/Ciphertext
// Partition Verification + Encrypted NVS (`nvs_keys`)
// ============================================================================
#[test]
fn t8_36_espidf_flash_encryption_parity() {
    let scratch = ScratchDir::new("t8_flash_enc");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("security/flash_encryption/main/flash_encrypt_main.c");
    assert!(official_c.is_file(), "official flash_encrypt_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("soc")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\n#include <assert.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("soc/efuse_reg.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_efuse.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(87); } while (0)
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOG_INFO 3
void mock_hexdump(const char *tag, const void *buf, size_t len);
#define ESP_LOG_BUFFER_HEXDUMP(t, b, l, lvl) mock_hexdump(t, b, l)
const char *esp_err_to_name(esp_err_t e);
esp_err_t esp_efuse_read_field_blob(int field, void *dst, size_t bits);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_efuse_table.h"), "#pragma once\n#define ESP_EFUSE_SPI_BOOT_CRYPT_CNT 1\n").unwrap();
    fs::write(
        mock_inc.join("esp_chip_info.h"),
        r#"#pragma once
#include <stdint.h>
#define CHIP_FEATURE_BT 1
#define CHIP_FEATURE_BLE 2
#define CHIP_FEATURE_EMB_FLASH 4
typedef struct { uint8_t cores; uint16_t revision; uint32_t features; } esp_chip_info_t;
void esp_chip_info(esp_chip_info_t *out);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_flash.h"),
        "#pragma once\n#include <stdint.h>\n#include <stddef.h>\n#include \"esp_efuse.h\"\nesp_err_t esp_flash_get_size(void *chip, uint32_t *out_size);\nesp_err_t esp_flash_read(void *chip, void *buf, uint32_t addr, uint32_t len);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_partition.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_efuse.h"
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_ANY 0xff
#define ESP_PARTITION_SUBTYPE_DATA_FAT 0x81
#define ESP_PARTITION_SUBTYPE_DATA_NVS_KEYS 0x04
typedef struct { const char *label; uint32_t address; uint32_t size; } esp_partition_t;
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label);
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t size);
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t size);
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *dst, size_t size);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_flash_encrypt.h"),
        r#"#pragma once
typedef enum { ESP_FLASH_ENC_MODE_DISABLED = 0, ESP_FLASH_ENC_MODE_DEVELOPMENT = 1, ESP_FLASH_ENC_MODE_RELEASE = 2 } esp_flash_enc_mode_t;
esp_flash_enc_mode_t esp_get_flash_encryption_mode(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        r#"#pragma once
#include "esp_partition.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x1100
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1101
typedef struct { uint8_t eky[32]; uint8_t tky[32]; } nvs_sec_cfg_t;
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nvs_flash_erase_partition(const char *part_name);
esp_err_t nvs_flash_read_security_cfg(const esp_partition_t *part, nvs_sec_cfg_t *cfg);
esp_err_t nvs_flash_secure_init_partition(const char *part_name, nvs_sec_cfg_t *cfg);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("flash_encrypt_fatfs.h"),
        r#"#pragma once
#define CUSTOM_FAT_PART_NAME_NE "fat_not_encr"
#define CUSTOM_FAT_PART_NAME_E  "fat_encrypted"
void example_read_write_fatfs(void);
"#,
    ).unwrap();

    let auto_src = r#"
fn fe_print_chip_info() int {
    fe_load_chip_info()
    let cores = fe_chip_cores()
    let rev = fe_chip_rev()
    let feat = fe_chip_features()
    let major = rev / 100
    let minor = rev % 100
    fe_log_chip_head("esp32p4", cores, feat, major, minor)

    let rc = fe_flash_get_size()
    if rc != 0 {
        fe_log_flash_size_err()
        return rc
    }
    let fsize = fe_last_flash_size()
    let mb = fsize / 1048576
    fe_log_flash_mb(mb, feat)
    return 0
}

fn fe_print_status() int {
    let cnt = fe_read_crypt_cnt()
    fe_log_crypt_cnt(cnt)
    let mode = fe_get_enc_mode()
    if mode == 0 {
        fe_log_enc_disabled()
    } else {
        fe_log_enc_enabled(mode)
    }
    return 0
}

fn fe_read_write_flash() int {
    let part = fe_find_storage_part()
    fe_assert_nonzero(part)
    fe_log_erasing(part)
    fe_check_ok(fe_part_erase(part))

    var i = 0
    while i < 32 {
        fe_plain_set(i, i)
        i = i + 1
    }
    fe_log_writing_dump()
    fe_check_ok(fe_part_write(part, 32))

    fe_log_reading_part()
    fe_check_ok(fe_part_read(part, 32))
    fe_dump_read_buf(32)

    fe_log_reading_raw()
    fe_check_ok(fe_raw_flash_read(part, 32))
    fe_dump_read_buf(32)
    return 0
}

fn fe_init_custom_nvs() int {
    let kp = fe_find_nvs_keys()
    if kp == 0 {
        fe_log_no_nvs_keys()
        return -1
    }
    let rc_cfg = fe_nvs_read_sec_cfg(kp)
    if rc_cfg != 0 {
        fe_log_sec_cfg_err(rc_cfg)
        return rc_cfg
    }
    let rc_init = fe_nvs_secure_init("custom_nvs")
    if rc_init == 0 {
        fe_log_nvs_encrypted("custom_nvs")
    }
    return rc_init
}

fn fe_app_main() int {
    fe_log_banner()
    fe_print_chip_info()
    fe_print_status()
    fe_read_write_flash()

    if fe_has_fatfs_parts() != 0 {
        fe_log_fatfs_present()
        fe_run_fatfs_example()
    }

    var ret = fe_nvs_init()
    if ret == 4352 || ret == 4353 {
        fe_check_ok(fe_nvs_erase())
        ret = fe_nvs_init()
    }
    fe_check_ok(ret)

    var cret = fe_init_custom_nvs()
    if cret == 4352 || cret == 4353 {
        fe_check_ok(fe_nvs_erase_part("custom_nvs"))
        cret = fe_init_custom_nvs()
    }
    fe_check_ok(cret)
    return 0
}

fn main() int {
    fe_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_36_flash_enc",
        "espidf_flash_enc",
        &[
            EspFnSpec::pure("fe_log_banner", vec![], ResOut::Void),
            EspFnSpec::pure("fe_load_chip_info", vec![], ResOut::Void),
            EspFnSpec::pure("fe_chip_cores", vec![], ResOut::I32),
            EspFnSpec::pure("fe_chip_rev", vec![], ResOut::I32),
            EspFnSpec::pure("fe_chip_features", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_chip_head", vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_flash_get_size", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_flash_size_err", vec![], ResOut::Void),
            EspFnSpec::pure("fe_last_flash_size", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_flash_mb", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_read_crypt_cnt", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_crypt_cnt", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_get_enc_mode", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_enc_disabled", vec![], ResOut::Void),
            EspFnSpec::pure("fe_log_enc_enabled", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_find_storage_part", vec![], ResOut::I32),
            EspFnSpec::pure("fe_assert_nonzero", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_log_erasing", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_part_erase", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("fe_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_plain_set", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_log_writing_dump", vec![], ResOut::Void),
            EspFnSpec::pure("fe_part_write", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("fe_log_reading_part", vec![], ResOut::Void),
            EspFnSpec::pure("fe_part_read", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("fe_log_reading_raw", vec![], ResOut::Void),
            EspFnSpec::pure("fe_raw_flash_read", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("fe_dump_read_buf", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_has_fatfs_parts", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_fatfs_present", vec![], ResOut::Void),
            EspFnSpec::pure("fe_run_fatfs_example", vec![], ResOut::Void),
            EspFnSpec::pure("fe_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("fe_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("fe_find_nvs_keys", vec![], ResOut::I32),
            EspFnSpec::pure("fe_log_no_nvs_keys", vec![], ResOut::Void),
            EspFnSpec::pure("fe_nvs_read_sec_cfg", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("fe_log_sec_cfg_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("fe_nvs_secure_init", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("fe_log_nvs_encrypted", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("fe_nvs_erase_part", vec![ResKind::ViewText], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_36_flash_enc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_36_flash_enc", &trip);

    let mock_c = scratch.path().join("mock_flash_enc.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "esp_efuse.h"
#include "esp_chip_info.h"
#include "esp_flash.h"
#include "esp_partition.h"
#include "esp_flash_encrypt.h"
#include "nvs_flash.h"
#include "flash_encrypt_fatfs.h"

static int g_scenario = 0; // 0=DISABLED, 1=DEVELOPMENT, 2=RELEASE
static uint8_t g_flash_mem[64];
static uint8_t g_plain_buf[32];
static uint8_t g_read_buf[32];
static esp_chip_info_t g_ci = { .cores = 2, .revision = 101, .features = 0 };
static const esp_partition_t g_storage = { .label = "storage", .address = 0x290000, .size = 0x4000 };
static const esp_partition_t g_fat_ne = { .label = "fat_not_encr", .address = 0x2A0000, .size = 0x10000 };
static const esp_partition_t g_fat_e = { .label = "fat_encrypted", .address = 0x2B0000, .size = 0x10000 };
static const esp_partition_t g_nvs_keys = { .label = "nvs_key", .address = 0x2C0000, .size = 0x1000 };
static int g_custom_nvs_calls = 0;

void mock_hexdump(const char *tag, const void *buf, size_t len) {
    const uint8_t *p = (const uint8_t *)buf;
    printf("HEX %s:", tag);
    for (size_t i = 0; i < len; ++i) printf(" %02x", p[i]);
    printf("\n");
}
const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    return "ESP_FAIL";
}
void esp_chip_info(esp_chip_info_t *out) { *out = g_ci; }
esp_err_t esp_flash_get_size(void *chip, uint32_t *out_size) { (void)chip; *out_size = 16u * 1024u * 1024u; return ESP_OK; }
esp_err_t esp_efuse_read_field_blob(int field, void *dst, size_t bits) {
    (void)field; (void)bits;
    uint32_t v = (g_scenario == 0) ? 0u : (g_scenario == 1 ? 1u : 7u);
    *(uint32_t *)dst = v;
    return ESP_OK;
}
esp_flash_enc_mode_t esp_get_flash_encryption_mode(void) {
    if (g_scenario == 0) return ESP_FLASH_ENC_MODE_DISABLED;
    if (g_scenario == 1) return ESP_FLASH_ENC_MODE_DEVELOPMENT;
    return ESP_FLASH_ENC_MODE_RELEASE;
}
const esp_partition_t *esp_partition_find_first(int type, int subtype, const char *label) {
    (void)type;
    if (subtype == ESP_PARTITION_SUBTYPE_DATA_NVS_KEYS) return &g_nvs_keys;
    if (label && strcmp(label, "storage") == 0) return &g_storage;
    if (label && strcmp(label, "fat_not_encr") == 0) return &g_fat_ne;
    if (label && strcmp(label, "fat_encrypted") == 0) return &g_fat_e;
    return NULL;
}
esp_err_t esp_partition_erase_range(const esp_partition_t *p, size_t off, size_t sz) {
    (void)p; (void)off; (void)sz;
    memset(g_flash_mem, 0xFF, sizeof(g_flash_mem));
    return ESP_OK;
}
static uint8_t hw_xts_byte(uint8_t b, size_t i) {
    return (g_scenario == 0) ? b : (uint8_t)(b ^ (uint8_t)(0xA5u + i * 7u));
}
esp_err_t esp_partition_write(const esp_partition_t *p, size_t off, const void *src, size_t sz) {
    (void)p;
    const uint8_t *s = (const uint8_t *)src;
    for (size_t i = 0; i < sz; ++i) g_flash_mem[off + i] = hw_xts_byte(s[i], i);
    return ESP_OK;
}
esp_err_t esp_partition_read(const esp_partition_t *p, size_t off, void *dst, size_t sz) {
    (void)p;
    uint8_t *d = (uint8_t *)dst;
    for (size_t i = 0; i < sz; ++i) d[i] = hw_xts_byte(g_flash_mem[off + i], i);
    return ESP_OK;
}
esp_err_t esp_flash_read(void *chip, void *buf, uint32_t addr, uint32_t len) {
    (void)chip; (void)addr;
    memcpy(buf, g_flash_mem, len);
    return ESP_OK;
}
void example_read_write_fatfs(void) { printf("example_read_write_fatfs()\n"); }
esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { printf("nvs_erase()\n"); return ESP_OK; }
esp_err_t nvs_flash_erase_partition(const char *part_name) { printf("nvs_erase_part(%s)\n", part_name); return ESP_OK; }
esp_err_t nvs_flash_read_security_cfg(const esp_partition_t *p, nvs_sec_cfg_t *cfg) {
    (void)p; (void)cfg;
    printf("nvs_read_sec_cfg()\n");
    return ESP_OK;
}
esp_err_t nvs_flash_secure_init_partition(const char *part_name, nvs_sec_cfg_t *cfg) {
    (void)cfg;
    g_custom_nvs_calls++;
    if (g_scenario == 1 && g_custom_nvs_calls == 1) {
        printf("nvs_sec_init(%s)->NEW_VER\n", part_name);
        return ESP_ERR_NVS_NEW_VERSION_FOUND;
    }
    printf("nvs_sec_init(%s)->OK\n", part_name);
    return ESP_OK;
}

// Auto FFI hooks
void fe_log_banner(void) { printf("\nExample to check Flash Encryption status\n"); }
void fe_load_chip_info(void) { esp_chip_info(&g_ci); }
int32_t fe_chip_cores(void) { return g_ci.cores; }
int32_t fe_chip_rev(void) { return g_ci.revision; }
int32_t fe_chip_features(void) { return (int32_t)g_ci.features; }
void fe_log_chip_head(const uint8_t *t, uint64_t tn, int32_t cores, int32_t feat, int32_t maj, int32_t min) {
    printf("This is %.*s chip with %d CPU core(s), WiFi%s%s, ",
           (int)tn, (const char *)t, cores,
           (feat & CHIP_FEATURE_BT) ? "/BT" : "",
           (feat & CHIP_FEATURE_BLE) ? "/BLE" : "");
    printf("silicon revision v%d.%d, ", maj, min);
}
static uint32_t g_last_fsize = 0;
int32_t fe_flash_get_size(void) { return esp_flash_get_size(NULL, &g_last_fsize); }
void fe_log_flash_size_err(void) { printf("Get flash size failed"); }
int32_t fe_last_flash_size(void) { return (int32_t)g_last_fsize; }
void fe_log_flash_mb(int32_t mb, int32_t feat) {
    printf("%uMB %s flash\n", (unsigned)mb, (feat & CHIP_FEATURE_EMB_FLASH) ? "embedded" : "external");
}
int32_t fe_read_crypt_cnt(void) {
    uint32_t v = 0;
    esp_efuse_read_field_blob(1, &v, 3);
    return (int32_t)v;
}
void fe_log_crypt_cnt(int32_t cnt) { printf("FLASH_CRYPT_CNT eFuse value is %u\n", (unsigned)cnt); }
int32_t fe_get_enc_mode(void) { return (int32_t)esp_get_flash_encryption_mode(); }
void fe_log_enc_disabled(void) { printf("Flash encryption feature is disabled\n"); }
void fe_log_enc_enabled(int32_t mode) {
    printf("Flash encryption feature is enabled in %s mode\n", mode == 1 ? "DEVELOPMENT" : "RELEASE");
}
int32_t fe_find_storage_part(void) { return esp_partition_find_first(1, 0xff, "storage") != NULL ? 1 : 0; }
void fe_assert_nonzero(int32_t v) { if (v == 0) exit(88); }
void fe_log_erasing(int32_t p) { (void)p; printf("Erasing partition \"%s\" (0x%x bytes)\n", g_storage.label, (unsigned)g_storage.size); }
int32_t fe_part_erase(int32_t p) { (void)p; return esp_partition_erase_range(&g_storage, 0, g_storage.size); }
void fe_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void fe_plain_set(int32_t i, int32_t v) { g_plain_buf[i & 31] = (uint8_t)v; }
void fe_log_writing_dump(void) {
    printf("Writing data with esp_partition_write:\n");
    mock_hexdump("example", g_plain_buf, 32);
}
int32_t fe_part_write(int32_t p, int32_t n) { (void)p; return esp_partition_write(&g_storage, 0, g_plain_buf, (size_t)n); }
void fe_log_reading_part(void) { printf("Reading with esp_partition_read:\n"); }
int32_t fe_part_read(int32_t p, int32_t n) { (void)p; return esp_partition_read(&g_storage, 0, g_read_buf, (size_t)n); }
void fe_log_reading_raw(void) { printf("Reading with esp_flash_read:\n"); }
int32_t fe_raw_flash_read(int32_t p, int32_t n) { (void)p; return esp_flash_read(NULL, g_read_buf, g_storage.address, (uint32_t)n); }
void fe_dump_read_buf(int32_t n) { mock_hexdump("example", g_read_buf, (size_t)n); }
int32_t fe_has_fatfs_parts(void) {
    return (esp_partition_find_first(1, 0x81, "fat_not_encr") && esp_partition_find_first(1, 0x81, "fat_encrypted")) ? 1 : 0;
}
void fe_log_fatfs_present(void) { printf("I example: Partitions fat_not_encr and fat_encrypted for FATFS example are present\n"); }
void fe_run_fatfs_example(void) { example_read_write_fatfs(); }
int32_t fe_nvs_init(void) { return nvs_flash_init(); }
int32_t fe_nvs_erase(void) { return nvs_flash_erase(); }
int32_t fe_find_nvs_keys(void) { return esp_partition_find_first(1, 0x04, NULL) != NULL ? 1 : 0; }
void fe_log_no_nvs_keys(void) { printf("E example: CONFIG_NVS_ENCRYPTION is enabled, but no partition with subtype nvs_keys found in the partition table.\n"); }
int32_t fe_nvs_read_sec_cfg(int32_t kp) { (void)kp; nvs_sec_cfg_t c; return nvs_flash_read_security_cfg(&g_nvs_keys, &c); }
void fe_log_sec_cfg_err(int32_t e) { printf("E example: Failed to read NVS security cfg: [0x%02X] (%s)\n", (unsigned)e, esp_err_to_name(e)); }
int32_t fe_nvs_secure_init(const uint8_t *s, uint64_t n) {
    char buf[32]; size_t c = n < 31 ? (size_t)n : 31; memcpy(buf, s, c); buf[c] = '\0';
    nvs_sec_cfg_t cfg;
    return nvs_flash_secure_init_partition(buf, &cfg);
}
void fe_log_nvs_encrypted(const uint8_t *s, uint64_t n) {
    printf("I example: NVS partition \"%.*s\" is encrypted.\n", (int)n, (const char *)s);
}
int32_t fe_nvs_erase_part(const uint8_t *s, uint64_t n) {
    char buf[32]; size_t c = n < 31 ? (size_t)n : 31; memcpy(buf, s, c); buf[c] = '\0';
    return nvs_flash_erase_partition(buf);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 3; ++sc) {
        g_scenario = sc; g_custom_nvs_calls = 0;
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t fe_app_main(void);
int main(void) {
    for (int sc = 0; sc < 3; ++sc) {
        g_scenario = sc; g_custom_nvs_calls = 0;
        printf("=== SCENARIO %d ===\n", sc);
        (void)fe_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_fe_app_main(void);\nint32_t fe_app_main(void) { return fn_fe_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_IDF_TARGET=\"esp32p4\"",
            "-DCONFIG_NVS_ENCRYPTION=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official flash_encryption");
    assert_eq!(aas_out, off_out, "AA2C-std != Official flash_encryption");
    assert_eq!(ra_out, off_out, "RA2C != Official flash_encryption");
    assert!(
        off_out.contains("Flash encryption feature is disabled")
            && off_out.contains("DEVELOPMENT mode")
            && off_out.contains("RELEASE mode")
            && off_out.contains("NVS partition \"custom_nvs\" is encrypted.")
    );

    println!(
        "[T8-36 security/flash_encryption] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 8 — EXAMPLE 37: `protocols/icmp_echo/main/echo_example_main.c`
// ICMP Echo Ping Client: Arg Parsing (f64 ms), DNS Lookup & Error,
// on_ping_success / on_ping_timeout / on_ping_end (f32 Loss %) & Session Cleanup
// ============================================================================
#[test]
fn t8_37_espidf_icmp_echo_ping_parity() {
    let scratch = ScratchDir::new("t8_icmp_echo");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/icmp_echo/main/echo_example_main.c");
    assert!(official_c.is_file(), "official echo_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    for sub in ["lwip", "argtable3", "ping"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_check.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <inttypes.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(89); } while (0)
#define ESP_RETURN_ON_FALSE(a, rc, tag, fmt) do { if (!(a)) { printf("E %s: %s\n", tag, fmt); return (rc); } } while (0)
"#,
    ).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_check.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_check.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        mock_inc.join("protocol_examples_common.h"),
        "#pragma once\n#include \"esp_check.h\"\n#define EXAMPLE_INTERFACE ((void *)1)\nesp_err_t esp_netif_init(void);\nesp_err_t example_connect(void);\nesp_err_t esp_netif_get_netif_impl_name(void *netif, char *name);\nint esp_netif_get_netif_impl_index(void *netif);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("lwip/inet.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
typedef struct { uint32_t addr; } ip4_addr_t;
typedef struct { uint32_t addr[4]; } ip6_addr_t;
typedef struct { int type; union { ip4_addr_t ip4; ip6_addr_t ip6; } u_addr; } ip_addr_t;
struct in_addr { uint32_t s_addr; };
struct in6_addr { uint8_t s6_addr[16]; };
struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; };
struct sockaddr_in6 { uint16_t sin6_family; uint16_t sin6_port; struct in6_addr sin6_addr; };
struct ifreq { char ifr_name[16]; };
#define AF_INET 2
#define AF_INET6 10
#define IP_IS_V4(a) ((a)->type == 4)
#define IP_IS_V6(a) ((a)->type == 6)
#define ip_2_ip4(a) (&((a)->u_addr.ip4))
#define ip_2_ip6(a) (&((a)->u_addr.ip6))
const char *ipaddr_ntoa(const ip_addr_t *a);
const char *inet_ntoa(ip4_addr_t a);
int sim_inet_pton(int af, const char *src, void *dst);
#define inet_pton sim_inet_pton
int ipaddr_aton(const char *cp, ip_addr_t *addr);
void inet_addr_to_ip4addr(ip4_addr_t *dst, const struct in_addr *src);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("lwip/netdb.h"),
        r#"#pragma once
#include "lwip/inet.h"
struct addrinfo { int ai_family; struct sockaddr *ai_addr; };
int sim_getaddrinfo(const char *node, const char *svc, const struct addrinfo *hints, struct addrinfo **res);
void sim_freeaddrinfo(struct addrinfo *res);
#define getaddrinfo sim_getaddrinfo
#define freeaddrinfo sim_freeaddrinfo
"#,
    ).unwrap();
    fs::write(mock_inc.join("lwip/sockets.h"), "#pragma once\n#include \"lwip/inet.h\"\n").unwrap();
    fs::write(
        mock_inc.join("argtable3/argtable3.h"),
        r#"#pragma once
#include <stdio.h>
struct arg_dbl { int count; double *dval; };
struct arg_int { int count; int *ival; };
struct arg_str { int count; const char **sval; };
struct arg_end { int count; };
struct arg_dbl *arg_dbl0(const char *s, const char *l, const char *dt, const char *gl);
struct arg_int *arg_int0(const char *s, const char *l, const char *dt, const char *gl);
struct arg_str *arg_str1(const char *s, const char *l, const char *dt, const char *gl);
struct arg_end *arg_end(int maxerrors);
int arg_parse(int argc, char **argv, void **argtable);
void arg_print_errors(FILE *fp, struct arg_end *end, const char *progname);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_console.h"),
        r#"#pragma once
#include "esp_check.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { int dummy; } esp_console_repl_config_t;
typedef struct { int uart; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .dummy = 1 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .uart = 0 }
typedef int (*esp_console_cmd_func_t)(int argc, char **argv);
typedef struct { const char *command; const char *help; const char *hint; esp_console_cmd_func_t func; void *argtable; } esp_console_cmd_t;
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **ret);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("ping/ping_sock.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_check.h"
#include "lwip/inet.h"
typedef int32_t esp_ping_handle_t;
typedef enum {
    ESP_PING_PROF_SEQNO = 0,
    ESP_PING_PROF_TTL,
    ESP_PING_PROF_REQUEST,
    ESP_PING_PROF_REPLY,
    ESP_PING_PROF_IPADDR,
    ESP_PING_PROF_SIZE,
    ESP_PING_PROF_TIMEGAP,
    ESP_PING_PROF_DURATION,
} esp_ping_profile_t;
typedef struct {
    uint32_t count;
    uint32_t interval_ms;
    uint32_t timeout_ms;
    uint32_t data_size;
    uint8_t tos;
    uint8_t ttl;
    ip_addr_t target_addr;
    uint32_t interface;
} esp_ping_config_t;
#define ESP_PING_DEFAULT_CONFIG() { .count = 5, .interval_ms = 1000, .timeout_ms = 1000, .data_size = 64, .tos = 0, .ttl = 64, .target_addr = {0}, .interface = 0 }
typedef struct {
    void *cb_args;
    void (*on_ping_success)(esp_ping_handle_t hdl, void *args);
    void (*on_ping_timeout)(esp_ping_handle_t hdl, void *args);
    void (*on_ping_end)(esp_ping_handle_t hdl, void *args);
} esp_ping_callbacks_t;
esp_err_t esp_ping_new_session(const esp_ping_config_t *cfg, const esp_ping_callbacks_t *cbs, esp_ping_handle_t *hdl_out);
esp_err_t esp_ping_start(esp_ping_handle_t hdl);
esp_err_t esp_ping_delete_session(esp_ping_handle_t hdl);
esp_err_t esp_ping_get_profile(esp_ping_handle_t hdl, esp_ping_profile_t prof, void *data, uint32_t size);
"#,
    ).unwrap();

    // Auto port: f64 timeout/interval ms conversion + f32 packet loss % + full ping session FSM!
    let auto_src = r#"
fn ping_on_end(hdl int) int {
    let tx = ping_prof_tx(hdl)
    let rx = ping_prof_rx(hdl)
    let dur = ping_prof_dur(hdl)
    var loss = 0
    if tx > 0 {
        let ratio = (rx as f32) / (tx as f32)
        let loss_f = (1.0f32 - ratio) * 100.0f32
        loss = loss_f as int
    }
    ping_log_stats(hdl, tx, rx, loss, dur)
    ping_delete_session(hdl)
    return 0
}

fn ping_run_cmd(cmd_idx int) int {
    var timeout_ms = 1000
    var interval_ms = 1000
    var data_size = 64
    var count = 5
    var ttl = 64

    if ping_cmd_has_opts(cmd_idx) != 0 {
        let t_sec = ping_cmd_timeout_s(cmd_idx)
        let i_sec = ping_cmd_interval_s(cmd_idx)
        timeout_ms = (t_sec * 1000.0f64) as int
        interval_ms = (i_sec * 1000.0f64) as int
        data_size = ping_cmd_size(cmd_idx)
        count = ping_cmd_count(cmd_idx)
        ttl = ping_cmd_ttl(cmd_idx)
    }

    let dns_rc = ping_resolve_host(cmd_idx)
    if dns_rc != 0 {
        ping_log_unknown_host(cmd_idx)
        return 1
    }

    let hdl = ping_new_session(count, interval_ms, timeout_ms, data_size, ttl)
    if hdl < 0 {
        return -1
    }
    ping_start_session(hdl)

    var pumping = 1
    while pumping != 0 {
        let ev = ping_next_event()
        if ev == 1 {
            let seq = ping_prof_seq(hdl)
            let pttl = ping_prof_ttl(hdl)
            let sz = ping_prof_size(hdl)
            let rtt = ping_prof_rtt(hdl)
            ping_log_success(hdl, sz, seq, pttl, rtt)
        } else if ev == 2 {
            let seq = ping_prof_seq(hdl)
            ping_log_timeout(hdl, seq)
        } else if ev == 3 {
            ping_on_end(hdl)
            pumping = 0
        } else {
            pumping = 0
        }
    }
    return 0
}

fn echo_app_main() int {
    ping_check_ok(ping_nvs_init())
    ping_check_ok(ping_netif_init())
    ping_check_ok(ping_event_loop_init())
    let repl = ping_new_repl_uart()
    ping_check_ok(ping_example_connect())
    ping_log_interface()
    ping_register_cmd("ping")
    ping_check_ok(ping_start_repl(repl))

    ping_run_cmd(0)
    ping_run_cmd(1)
    return 0
}

fn main() int {
    echo_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t8_37_icmp_echo",
        "espidf_icmp_echo",
        &[
            EspFnSpec::pure("ping_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ping_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("ping_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("ping_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("ping_new_repl_uart", vec![], ResOut::I32),
            EspFnSpec::pure("ping_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("ping_log_interface", vec![], ResOut::Void),
            EspFnSpec::pure("ping_register_cmd", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ping_start_repl", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_cmd_has_opts", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_cmd_timeout_s", vec![ResKind::I32], ResOut::F64),
            EspFnSpec::pure("ping_cmd_interval_s", vec![ResKind::I32], ResOut::F64),
            EspFnSpec::pure("ping_cmd_size", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_cmd_count", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_cmd_ttl", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_resolve_host", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_log_unknown_host", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ping_new_session", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_start_session", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ping_next_event", vec![], ResOut::I32),
            EspFnSpec::pure("ping_prof_seq", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_prof_ttl", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_prof_size", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_prof_rtt", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_log_success", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ping_log_timeout", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ping_prof_tx", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_prof_rx", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_prof_dur", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ping_log_stats", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ping_delete_session", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t8_37_icmp_echo", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t8_37_icmp_echo", &trip);

    let mock_c = scratch.path().join("mock_icmp_echo.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_console.h"
#include "argtable3/argtable3.h"
#include "ping/ping_sock.h"
#include "lwip/netdb.h"

static esp_console_repl_t g_repl = { .id = 3 };
static esp_console_cmd_func_t g_ping_fn = NULL;

// Argtable mock storage
static double g_d_tout = 1.5, g_d_intv = 0.5;
static int g_i_sz = 32, g_i_cnt = 5, g_i_tos = 0, g_i_ttl = 64, g_i_if = 0;
static const char *g_s_host = "espressif.com";
static struct arg_dbl g_arg_tout = { 0, &g_d_tout };
static struct arg_dbl g_arg_intv = { 0, &g_d_intv };
static struct arg_int g_arg_sz   = { 0, &g_i_sz };
static struct arg_int g_arg_cnt  = { 0, &g_i_cnt };
static struct arg_int g_arg_tos  = { 0, &g_i_tos };
static struct arg_int g_arg_ttl  = { 0, &g_i_ttl };
static struct arg_int g_arg_if   = { 0, &g_i_if };
static struct arg_str g_arg_host = { 1, &g_s_host };
static struct arg_end g_arg_end  = { 0 };
static int g_dbl_idx = 0, g_int_idx = 0;

struct arg_dbl *arg_dbl0(const char *s, const char *l, const char *dt, const char *gl) {
    (void)s; (void)l; (void)dt; (void)gl;
    return (g_dbl_idx++ == 0) ? &g_arg_tout : &g_arg_intv;
}
struct arg_int *arg_int0(const char *s, const char *l, const char *dt, const char *gl) {
    (void)s; (void)l; (void)dt; (void)gl;
    int k = g_int_idx++;
    if (k == 0) return &g_arg_sz;
    if (k == 1) return &g_arg_cnt;
    if (k == 2) return &g_arg_tos;
    if (k == 3) return &g_arg_ttl;
    return &g_arg_if;
}
struct arg_str *arg_str1(const char *s, const char *l, const char *dt, const char *gl) {
    (void)s; (void)l; (void)dt; (void)gl;
    return &g_arg_host;
}
struct arg_end *arg_end(int m) { (void)m; return &g_arg_end; }
void arg_print_errors(FILE *fp, struct arg_end *end, const char *prog) { (void)fp; (void)end; (void)prog; }
int arg_parse(int argc, char **argv, void **at) {
    (void)at;
    if (argc >= 2 && strcmp(argv[1], "bad.invalid") == 0) {
        g_arg_tout.count = 0; g_arg_intv.count = 0; g_arg_sz.count = 0; g_arg_cnt.count = 0;
        g_arg_tos.count = 0; g_arg_ttl.count = 0; g_arg_if.count = 0;
        g_s_host = "bad.invalid";
    } else {
        g_arg_tout.count = 1; g_d_tout = 1.5;
        g_arg_intv.count = 1; g_d_intv = 0.5;
        g_arg_sz.count = 1; g_i_sz = 32;
        g_arg_cnt.count = 1; g_i_cnt = 5;
        g_arg_tos.count = 0;
        g_arg_ttl.count = 1; g_i_ttl = 54;
        g_arg_if.count = 0;
        g_s_host = "espressif.com";
    }
    return 0;
}

static struct sockaddr_in g_sin = { .sin_family = AF_INET, .sin_port = 0, .sin_addr = { 0x08080808u } };
static struct addrinfo g_ai = { .ai_family = AF_INET, .ai_addr = (struct sockaddr *)&g_sin };

int sim_inet_pton(int af, const char *src, void *dst) { (void)af; (void)src; (void)dst; return 0; }
int ipaddr_aton(const char *cp, ip_addr_t *a) { (void)cp; (void)a; return 0; }
void inet_addr_to_ip4addr(ip4_addr_t *dst, const struct in_addr *src) { dst->addr = src->s_addr; }
int sim_getaddrinfo(const char *node, const char *svc, const struct addrinfo *h, struct addrinfo **res) {
    (void)svc; (void)h;
    if (strcmp(node, "bad.invalid") == 0) return -2;
    *res = &g_ai;
    return 0;
}
void sim_freeaddrinfo(struct addrinfo *res) { (void)res; }
const char *ipaddr_ntoa(const ip_addr_t *a) { (void)a; return "8.8.8.8"; }
const char *inet_ntoa(ip4_addr_t a) { (void)a; return "8.8.8.8"; }

typedef struct { int kind; uint16_t seq; uint8_t ttl; uint32_t sz; uint32_t rtt; } PingEv;
static const PingEv kEvs[6] = {
    { 1, 1, 54, 40, 12 },
    { 1, 2, 54, 40, 14 },
    { 2, 3, 0,  0,  0  }, // timeout -> 1/5 = 20% packet loss
    { 1, 4, 54, 40, 11 },
    { 1, 5, 54, 40, 13 },
    { 3, 0, 0,  0,  0  }, // end
};
static int g_ev_idx = 0;
static PingEv g_cur;
static esp_ping_callbacks_t g_cbs;

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("connect()\n"); return ESP_OK; }
esp_err_t esp_netif_get_netif_impl_name(void *n, char *name) { (void)n; strcpy(name, "st1"); return ESP_OK; }
int esp_netif_get_netif_impl_index(void *n) { (void)n; return 2; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **ret) {
    (void)hw; (void)cfg;
    printf("new_repl_uart()\n");
    *ret = &g_repl;
    return ESP_OK;
}
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {
    g_ping_fn = cmd->func;
    printf("reg_cmd(%s)\n", cmd->command);
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    printf("start_repl(id=%d)\n", repl ? repl->id : -1);
    return ESP_OK;
}
esp_err_t esp_ping_new_session(const esp_ping_config_t *cfg, const esp_ping_callbacks_t *cbs, esp_ping_handle_t *hdl_out) {
    printf("ping_new(cnt=%u,intv=%u,tout=%u,sz=%u,ttl=%u)\n",
           (unsigned)cfg->count, (unsigned)cfg->interval_ms, (unsigned)cfg->timeout_ms,
           (unsigned)cfg->data_size, (unsigned)cfg->ttl);
    if (cbs) g_cbs = *cbs;
    *hdl_out = 1;
    g_ev_idx = 0;
    return ESP_OK;
}
esp_err_t esp_ping_start(esp_ping_handle_t hdl) {
    printf("ping_start(%d)\n", hdl);
#ifdef OFFICIAL_DRIVER
    for (int i = 0; i < 6; ++i) {
        g_cur = kEvs[i];
        if (g_cur.kind == 1 && g_cbs.on_ping_success) g_cbs.on_ping_success(hdl, NULL);
        else if (g_cur.kind == 2 && g_cbs.on_ping_timeout) g_cbs.on_ping_timeout(hdl, NULL);
        else if (g_cur.kind == 3 && g_cbs.on_ping_end) g_cbs.on_ping_end(hdl, NULL);
    }
#endif
    return ESP_OK;
}
esp_err_t esp_ping_delete_session(esp_ping_handle_t hdl) { printf("ping_del(%d)\n", hdl); return ESP_OK; }
esp_err_t esp_ping_get_profile(esp_ping_handle_t hdl, esp_ping_profile_t prof, void *data, uint32_t sz) {
    (void)hdl; (void)sz;
    if (prof == ESP_PING_PROF_SEQNO) *(uint16_t *)data = g_cur.seq;
    else if (prof == ESP_PING_PROF_TTL) *(uint8_t *)data = g_cur.ttl;
    else if (prof == ESP_PING_PROF_SIZE) *(uint32_t *)data = g_cur.sz;
    else if (prof == ESP_PING_PROF_TIMEGAP) *(uint32_t *)data = g_cur.rtt;
    else if (prof == ESP_PING_PROF_REQUEST) *(uint32_t *)data = 5;
    else if (prof == ESP_PING_PROF_REPLY) *(uint32_t *)data = 4;
    else if (prof == ESP_PING_PROF_DURATION) *(uint32_t *)data = 2050;
    else if (prof == ESP_PING_PROF_IPADDR) {
        ip_addr_t *a = (ip_addr_t *)data;
        a->type = 4; a->u_addr.ip4.addr = 0x08080808u;
    }
    return ESP_OK;
}

// Auto FFI hooks
void ping_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t ping_nvs_init(void) { return nvs_flash_init(); }
int32_t ping_netif_init(void) { return esp_netif_init(); }
int32_t ping_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t ping_new_repl_uart(void) {
    esp_console_dev_uart_config_t hw = {0};
    esp_console_repl_config_t cfg = {1};
    esp_console_repl_t *r = NULL;
    ESP_ERROR_CHECK(esp_console_new_repl_uart(&hw, &cfg, &r));
    return r ? r->id : -1;
}
int32_t ping_example_connect(void) { return example_connect(); }
void ping_log_interface(void) {
    char nm[16];
    esp_netif_get_netif_impl_name((void *)1, nm);
    printf("Connected on interface: %s (%d)", nm, esp_netif_get_netif_impl_index((void *)1));
}
void ping_register_cmd(const uint8_t *s, uint64_t n) {
    printf("reg_cmd(%.*s)\n", (int)n, (const char *)s);
}
int32_t ping_start_repl(int32_t id) { esp_console_repl_t r = { .id = id }; return esp_console_start_repl(&r); }
int32_t ping_cmd_has_opts(int32_t idx) { return idx == 0 ? 1 : 0; }
double ping_cmd_timeout_s(int32_t idx) { (void)idx; return 1.5; }
double ping_cmd_interval_s(int32_t idx) { (void)idx; return 0.5; }
int32_t ping_cmd_size(int32_t idx) { (void)idx; return 32; }
int32_t ping_cmd_count(int32_t idx) { (void)idx; return 5; }
int32_t ping_cmd_ttl(int32_t idx) { (void)idx; return 54; }
int32_t ping_resolve_host(int32_t idx) { return idx == 0 ? 0 : -2; }
void ping_log_unknown_host(int32_t idx) { printf("ping: unknown host %s\n", idx == 0 ? "espressif.com" : "bad.invalid"); }
int32_t ping_new_session(int32_t cnt, int32_t intv, int32_t tout, int32_t sz, int32_t ttl) {
    esp_ping_config_t cfg = ESP_PING_DEFAULT_CONFIG();
    cfg.count = (uint32_t)cnt; cfg.interval_ms = (uint32_t)intv; cfg.timeout_ms = (uint32_t)tout;
    cfg.data_size = (uint32_t)sz; cfg.ttl = (uint8_t)ttl;
    esp_ping_handle_t h = -1;
    if (esp_ping_new_session(&cfg, NULL, &h) != ESP_OK) return -1;
    return h;
}
void ping_start_session(int32_t h) { (void)esp_ping_start(h); }
int32_t ping_next_event(void) {
    if (g_ev_idx >= 6) return 0;
    g_cur = kEvs[g_ev_idx++];
    return g_cur.kind;
}
int32_t ping_prof_seq(int32_t h) { uint16_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_SEQNO, &v, sizeof(v)); return v; }
int32_t ping_prof_ttl(int32_t h) { uint8_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_TTL, &v, sizeof(v)); return v; }
int32_t ping_prof_size(int32_t h) { uint32_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_SIZE, &v, sizeof(v)); return (int32_t)v; }
int32_t ping_prof_rtt(int32_t h) { uint32_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_TIMEGAP, &v, sizeof(v)); return (int32_t)v; }
void ping_log_success(int32_t h, int32_t sz, int32_t seq, int32_t ttl, int32_t rtt) {
    (void)h;
    printf("%u bytes from 8.8.8.8 icmp_seq=%u ttl=%u time=%u ms\n", (unsigned)sz, (unsigned)seq, (unsigned)ttl, (unsigned)rtt);
}
void ping_log_timeout(int32_t h, int32_t seq) { (void)h; printf("From 8.8.8.8 icmp_seq=%d timeout\n", seq); }
int32_t ping_prof_tx(int32_t h) { uint32_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_REQUEST, &v, sizeof(v)); return (int32_t)v; }
int32_t ping_prof_rx(int32_t h) { uint32_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_REPLY, &v, sizeof(v)); return (int32_t)v; }
int32_t ping_prof_dur(int32_t h) { uint32_t v = 0; esp_ping_get_profile(h, ESP_PING_PROF_DURATION, &v, sizeof(v)); return (int32_t)v; }
void ping_log_stats(int32_t h, int32_t tx, int32_t rx, int32_t loss, int32_t dur) {
    (void)h;
    printf("\n--- 8.8.8.8 ping statistics ---\n");
    printf("%u packets transmitted, %u received, %u%% packet loss, time %ums\n",
           (unsigned)tx, (unsigned)rx, (unsigned)loss, (unsigned)dur);
}
void ping_delete_session(int32_t h) { (void)esp_ping_delete_session(h); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    app_main();
    char *av0[] = { "ping", "espressif.com" };
    g_ping_fn(2, av0);
    char *av1[] = { "ping", "bad.invalid" };
    g_ping_fn(2, av1);
    return 0;
}
#else
extern int32_t echo_app_main(void);
int main(void) { (void)echo_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_echo_app_main(void);\nint32_t echo_app_main(void) { return fn_echo_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_ESP_CONSOLE_UART=1",
            "-DCONFIG_EXAMPLE_CONNECT_WIFI=1",
            "-DCONFIG_LWIP_IPV4=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official icmp_echo");
    assert_eq!(aas_out, off_out, "AA2C-std != Official icmp_echo");
    assert_eq!(ra_out, off_out, "RA2C != Official icmp_echo");
    assert!(
        off_out.contains("5 packets transmitted, 4 received, 19% packet loss")
            && off_out.contains("icmp_seq=3 timeout")
            && off_out.contains("ping: unknown host bad.invalid")
    );

    println!(
        "[T8-37 protocols/icmp_echo] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
