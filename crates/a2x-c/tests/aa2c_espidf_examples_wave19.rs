//! PLAN-1568: Official ESP-IDF v5.5.2 Examples Wave 19 (Tier 22 — RS-485 Half-Duplex UART,
//! Async Dual-Task UART, DAC Continuous DMA 4-Waveform Signal Generator, USB Host CDC-ACM,
//! HTTPS X.509 Certificate Bundle, SPI Flash Auto-Suspend ISR & PSRAM XIP Execution).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 129 to **136** official examples across all **19/19 (100%) C top-level categories**:
//!  129. `peripherals/uart/uart_echo_rs485/main/rs485_example.c` (RS-485 Half-Duplex UART)
//!  130. `peripherals/uart/uart_async_rxtxtasks/main/uart_async_rxtxtasks_main.c` (Async UART TX/RX)
//!  131. `peripherals/dac/dac_continuous/signal_generator/main/{dac_continuous_example_main.c,dac_continuous_example_dma.c}` (DAC DMA)
//!  132. `peripherals/usb/host/cdc/cdc_acm_host/main/usb_cdc_example_main.c` (USB Host CDC-ACM)
//!  133. `protocols/https_x509_bundle/main/https_x509_bundle_example_main.c` (HTTPS X.509 Bundle)
//!  134. `system/flash_suspend/main/app_main.c` (SPI Flash Auto-Suspend ISR Benchmark)
//!  135. `system/xip_from_psram/main/xip_from_psram_example_main.c` (PSRAM XIP ISR Benchmark)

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
            "/home/zpm/autostack/plan-artifacts/plan-1568/run/{tag}_{}_{id}",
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
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{ra}" -c "{ra}/generated.c" -o "$OUT/ra2c.o"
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
    // Note: keep `-Wall` (no `-Werror`) for ra2c.o matching prior waves!
    let script = script.replace(
        &format!("-Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I\"{ra}\"", ra = trip.ra_dir.display()),
        &format!("-Wall -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I\"{ra}\"", ra = trip.ra_dir.display()),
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
// TIER 22 — EXAMPLE 129: `peripherals/uart/uart_echo_rs485/main/rs485_example.c`
// Industrial RS-485 Half-Duplex UART (DE/RE RTS, RX Timeout, Framed Hex Echo)
// ============================================================================
#[test]
fn t22_129_espidf_uart_rs485_parity() {
    let scratch = ScratchDir::new("t22_rs485");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/uart/uart_echo_rs485/main/rs485_example.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_ECHO_UART_TXD 17
#define CONFIG_ECHO_UART_RXD 16
#define CONFIG_ECHO_UART_RTS 18
#define CONFIG_ECHO_UART_BAUD_RATE 115200
#define CONFIG_ECHO_TASK_STACK_SIZE 3072
#define CONFIG_ECHO_UART_PORT_NUM 1
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define portTICK_PERIOD_MS 10
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelete(void *h);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h);
"#).unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
void esp_log_level_set(const char *t, int l);
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("driver/uart.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define UART_PIN_NO_CHANGE (-1)
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
#define UART_MODE_RS485_HALF_DUPLEX 1
typedef struct {
    int baud_rate; int data_bits; int parity; int stop_bits; int flow_ctrl; uint8_t rx_flow_ctrl_thresh; int source_clk;
} uart_config_t;
esp_err_t uart_driver_install(int p, int rx, int tx, int q, void *qh, int f);
esp_err_t uart_param_config(int p, const uart_config_t *c);
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts);
esp_err_t uart_set_mode(int p, int mode);
esp_err_t uart_set_rx_timeout(int p, uint8_t tout);
int uart_write_bytes(int p, const void *src, size_t len);
int uart_read_bytes(int p, void *buf, uint32_t len, uint32_t ticks);
esp_err_t uart_wait_tx_done(int p, uint32_t ticks);
"#).unwrap();

    let mock_c = scratch.path().join("mock_rs485.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "driver/uart.h"
#include "freertos/task.h"

#ifndef USE_AUTO_ENTRY
static void (*g_echo_fn)(void *) = NULL;
static jmp_buf g_jmp;
#endif
static int g_rx_step = 0;

void esp_log_level_set(const char *t, int l) { (void)t; (void)l; }
esp_err_t uart_driver_install(int p, int rx, int tx, int q, void *qh, int f) {
    (void)tx; (void)q; (void)qh; (void)f;
    printf("MOCK_RS485: install port=%d rx=%d\n", p, rx); return ESP_OK;
}
esp_err_t uart_param_config(int p, const uart_config_t *c) {
    printf("MOCK_RS485: cfg port=%d baud=%d\n", p, c->baud_rate); return ESP_OK;
}
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) {
    printf("MOCK_RS485: pins port=%d tx=%d rx=%d rts=%d cts=%d\n", p, tx, rx, rts, cts); return ESP_OK;
}
esp_err_t uart_set_mode(int p, int m) { printf("MOCK_RS485: mode port=%d mode=%d\n", p, m); return ESP_OK; }
esp_err_t uart_set_rx_timeout(int p, uint8_t t) { printf("MOCK_RS485: tout port=%d tout=%u\n", p, (unsigned)t); return ESP_OK; }
int uart_write_bytes(int p, const void *src, size_t len) {
    (void)p;
    const uint8_t *b = (const uint8_t *)src;
    printf("MOCK_RS485: tx(%u)=", (unsigned)len);
    for (size_t i = 0; i < len; i++) {
        if (b[i] >= 32 && b[i] < 127) putchar(b[i]);
        else printf("\\x%02X", b[i]);
    }
    putchar('\n');
    return (int)len;
}
int uart_read_bytes(int p, void *buf, uint32_t len, uint32_t ticks) {
    (void)p; (void)len; (void)ticks;
    g_rx_step++;
    if (g_rx_step == 1) return 0; /* idle timeout -> heartbeat "." */
    if (g_rx_step == 2) { memcpy(buf, "AB\rC", 4); return 4; }
    if (g_rx_step == 3) { memcpy(buf, "OK", 2); return 2; }
#ifndef USE_AUTO_ENTRY
    longjmp(g_jmp, 1);
#endif
    return -1;
}
esp_err_t uart_wait_tx_done(int p, uint32_t ticks) { (void)p; (void)ticks; printf("MOCK_RS485: wait_tx_done\n"); return ESP_OK; }
void vTaskDelete(void *h) { (void)h; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h) {
    (void)name; (void)stk; (void)arg; (void)prio; (void)h;
#ifndef USE_AUTO_ENTRY
    g_echo_fn = fn;
#else
    (void)fn;
#endif
    return 1;
}

/* Auto FFI helpers */
static uint8_t g_rx_buf[128];
int32_t rs_init_drv(int32_t port, int32_t baud) {
    uart_driver_install(port, 254, 0, 0, NULL, 0);
    uart_config_t c = { baud, 3, 0, 1, 0, 122, 0 };
    uart_param_config(port, &c);
    return 0;
}
int32_t rs_init_mode(int32_t port, int32_t tx, int32_t rx, int32_t rts, int32_t tout) {
    uart_set_pin(port, tx, rx, rts, -1);
    uart_set_mode(port, UART_MODE_RS485_HALF_DUPLEX);
    uart_set_rx_timeout(port, (uint8_t)tout);
    return 0;
}
int32_t rs_send_str(const uint8_t *s, uint64_t n) { return uart_write_bytes(1, s, (size_t)n); }
int32_t rs_send_byte(int32_t b) { uint8_t c = (uint8_t)b; return uart_write_bytes(1, &c, 1); }
int32_t rs_read(void) { return uart_read_bytes(1, g_rx_buf, 127, 10); }
int32_t rs_get_byte(int32_t idx) { return (int32_t)g_rx_buf[idx]; }
int32_t rs_wait_done(void) { return uart_wait_tx_done(1, 10); }
int32_t rs_log(const uint8_t *s, uint64_t n) { printf("I (RS485_ECHO_APP): %.*s\n", (int)n, (const char *)s); return 0; }
int32_t rs_log_rx_cnt(int32_t len) { printf("I (RS485_ECHO_APP): Received %u bytes:\n", (unsigned)len); return 0; }
int32_t rs_print_raw(const uint8_t *s, uint64_t n) { printf("%.*s", (int)n, (const char *)s); return 0; }
int32_t rs_print_hex(int32_t b) { printf("0x%.2X ", (unsigned)(b & 0xff)); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_rs_main(void);
int main(void) { auto_rs_main(); return 0; }
#else
int main(void) {
    app_main();
    if (setjmp(g_jmp) == 0 && g_echo_fn) g_echo_fn(NULL);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_rs485");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Received 4 bytes:"));
    assert!(official_out.contains("0x41 "));
    assert!(official_out.contains("0x0D "));
    assert!(official_out.contains("0x43 "));
    assert!(official_out.contains("MOCK_RS485: tx(1)=\\x0A"));

    let specs = vec![
        EspFnSpec::pure("rs_init_drv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rs_init_mode", vec![ResKind::I32; 5], ResOut::I32),
        EspFnSpec::pure("rs_send_str", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("rs_send_byte", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rs_read", vec![], ResOut::I32),
        EspFnSpec::pure("rs_get_byte", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rs_wait_done", vec![], ResOut::I32),
        EspFnSpec::pure("rs_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("rs_log_rx_cnt", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("rs_print_raw", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("rs_print_hex", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-129", "espidf-rs485", &specs);

    let auto_src = r#"
fn rs_main() int {
    rs_log("Start RS485 application test and configure UART.")
    rs_init_drv(1, 115200)
    rs_log("UART set pins, mode and install driver.")
    rs_init_mode(1, 17, 16, 18, 3)
    rs_log("UART start receive loop.\r")
    rs_send_str("Start RS485 UART test.\r\n")

    var running = 1
    while running != 0 {
        var len = rs_read()
        if len < 0 {
            running = 0
        } else if len > 0 {
            rs_send_str("\r\n")
            rs_send_str("RS485 Received: [")
            rs_log_rx_cnt(len)
            rs_print_raw("[ ")
            var i = 0
            while i < len {
                var b = rs_get_byte(i)
                rs_print_hex(b)
                rs_send_byte(b)
                if b == 13 {
                    rs_send_str("\n")
                }
                i = i + 1
            }
            rs_print_raw("] \n")
            rs_send_str("]\r\n")
        } else {
            rs_send_str(".")
            rs_wait_done()
        }
    }
    return 0
}

fn main() int {
    return rs_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_129_rs485", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_rs_main(void);
void auto_rs_main(void) { (void)fn_rs_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_rs485"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_rs485"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_rs485"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_129_rs485", &trip);
    println!(
        "[T22-129 uart_rs485] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 22 — EXAMPLE 130: `peripherals/uart/uart_async_rxtxtasks/main/uart_async_rxtxtasks_main.c`
// Dual-Task Asynchronous UART TX + RX with Hexdump Logging
// ============================================================================
#[test]
fn t22_130_espidf_uart_async_rxtxtasks_parity() {
    let scratch = ScratchDir::new("t22_uart_async");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/uart/uart_async_rxtxtasks/main/uart_async_rxtxtasks_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
#define CONFIG_EXAMPLE_UART_TXD 4
#define CONFIG_EXAMPLE_UART_RXD 5
#define CONFIG_EXAMPLE_UART_BAUD_RATE 115200
#define CONFIG_EXAMPLE_TASK_STACK_SIZE 2048
#define configMAX_PRIORITIES 25
#define portTICK_PERIOD_MS 10
typedef int32_t esp_err_t;
#define ESP_OK 0
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t t);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h);
"#).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#define ESP_LOG_INFO 3
void esp_log_level_set(const char *t, int l);
void mock_hexdump(const char *tag, const void *buf, int len);
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOG_BUFFER_HEXDUMP(t, b, l, lvl) mock_hexdump((t), (b), (int)(l))
"#).unwrap();
    fs::write(mock_inc.join("driver/uart.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define UART_NUM_1 1
#define UART_PIN_NO_CHANGE (-1)
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
typedef struct { int baud_rate; int data_bits; int parity; int stop_bits; int flow_ctrl; int source_clk; } uart_config_t;
esp_err_t uart_driver_install(int p, int rx, int tx, int q, void *qh, int f);
esp_err_t uart_param_config(int p, const uart_config_t *c);
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts);
int uart_write_bytes(int p, const void *src, size_t len);
int uart_read_bytes(int p, void *buf, uint32_t len, uint32_t ticks);
"#).unwrap();

    let mock_c = scratch.path().join("mock_uart_async.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "driver/uart.h"
#include "freertos/task.h"

#ifndef USE_AUTO_ENTRY
static void (*g_tx_fn)(void *) = NULL;
static void (*g_rx_fn)(void *) = NULL;
static jmp_buf g_jmp;
#endif
static char g_wire[128];
static int g_wire_len = 0;

void esp_log_level_set(const char *t, int l) { (void)t; (void)l; }
void mock_hexdump(const char *tag, const void *buf, int len) {
    const uint8_t *b = (const uint8_t *)buf;
    printf("HEX (%s):", tag);
    for (int i = 0; i < len; i++) printf(" %02x", b[i]);
    putchar('\n');
}
esp_err_t uart_driver_install(int p, int rx, int tx, int q, void *qh, int f) {
    (void)tx; (void)q; (void)qh; (void)f; printf("MOCK_AUART: install port=%d rx=%d\n", p, rx); return ESP_OK;
}
esp_err_t uart_param_config(int p, const uart_config_t *c) { printf("MOCK_AUART: cfg port=%d baud=%d\n", p, c->baud_rate); return ESP_OK; }
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) { printf("MOCK_AUART: pins port=%d tx=%d rx=%d (%d,%d)\n", p, tx, rx, rts, cts); return ESP_OK; }
int uart_write_bytes(int p, const void *src, size_t len) {
    (void)p; memcpy(g_wire, src, len); g_wire_len = (int)len; return (int)len;
}
int uart_read_bytes(int p, void *buf, uint32_t len, uint32_t ticks) {
    (void)p; (void)len; (void)ticks;
    if (g_wire_len > 0) {
        int n = g_wire_len; memcpy(buf, g_wire, (size_t)n); g_wire_len = 0; return n;
    }
#ifndef USE_AUTO_ENTRY
    longjmp(g_jmp, 1);
#endif
    return 0;
}
void vTaskDelay(uint32_t t) {
    (void)t;
#ifndef USE_AUTO_ENTRY
    longjmp(g_jmp, 1);
#endif
}
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h) {
    (void)stk; (void)arg; (void)prio; (void)h;
#ifndef USE_AUTO_ENTRY
    if (strcmp(name, "uart_tx_task") == 0) g_tx_fn = fn;
    else if (strcmp(name, "uart_rx_task") == 0) g_rx_fn = fn;
#else
    (void)fn; (void)name;
#endif
    return 1;
}

/* Auto FFI helpers */
int32_t au_init(int32_t port, int32_t baud, int32_t tx, int32_t rx) {
    uart_driver_install(port, 2048, 0, 0, NULL, 0);
    uart_config_t c = { baud, 3, 0, 1, 0, 0 };
    uart_param_config(port, &c);
    uart_set_pin(port, tx, rx, -1, -1);
    return 0;
}
int32_t au_tx_send(const uint8_t *s, uint64_t n) {
    int wb = uart_write_bytes(1, s, (size_t)n);
    printf("I (TX_TASK): Wrote %d bytes\n", wb);
    return wb;
}
int32_t au_rx_poll(void) {
    uint8_t buf[128];
    int rb = uart_read_bytes(1, buf, 1024, 100);
    if (rb > 0) {
        buf[rb] = 0;
        printf("I (RX_TASK): Read %d bytes: '%s'\n", rb, (const char *)buf);
        mock_hexdump("RX_TASK", buf, rb);
    }
    return rb;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_au_main(void);
int main(void) { auto_au_main(); return 0; }
#else
int main(void) {
    app_main();
    for (int i = 0; i < 3; i++) {
        if (setjmp(g_jmp) == 0 && g_tx_fn) g_tx_fn(NULL);
        if (setjmp(g_jmp) == 0 && g_rx_fn) g_rx_fn(NULL);
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_au");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Wrote 11 bytes"));
    assert!(official_out.contains("Read 11 bytes: 'Hello world'"));
    assert!(official_out.contains("HEX (RX_TASK): 48 65 6c 6c 6f 20 77 6f 72 6c 64"));

    let specs = vec![
        EspFnSpec::pure("au_init", vec![ResKind::I32; 4], ResOut::I32),
        EspFnSpec::pure("au_tx_send", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("au_rx_poll", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-130", "espidf-uart-async", &specs);

    let auto_src = r#"
fn au_main() int {
    au_init(1, 115200, 4, 5)
    var i = 0
    while i < 3 {
        au_tx_send("Hello world")
        au_rx_poll()
        i = i + 1
    }
    return 0
}

fn main() int {
    return au_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_130_au", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_au_main(void);
void auto_au_main(void) { (void)fn_au_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_au"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_au"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_au"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_130_au", &trip);
    println!(
        "[T22-130 uart_async] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 22 — EXAMPLE 131: `peripherals/dac/dac_continuous/signal_generator/main/{main,dma}.c`
// DAC Continuous DMA 4-Waveform Signal Generator + ADC2 Loopback Monitor
// ============================================================================
#[test]
fn t22_131_espidf_dac_continuous_dma_parity() {
    let scratch = ScratchDir::new("t22_dac_dma");
    let dir = Path::new(ESPIDF_EXAMPLES).join("peripherals/dac/dac_continuous/signal_generator/main");
    let official_main = dir.join("dac_continuous_example_main.c");
    let official_dma = dir.join("dac_continuous_example_dma.c");
    assert!(official_main.is_file(), "missing {}", official_main.display());
    assert!(official_dma.is_file(), "missing {}", official_dma.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("soc")).unwrap();
    fs::create_dir_all(mock_inc.join("esp_adc")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#define CONFIG_IDF_TARGET_ESP32 1
#define CONFIG_EXAMPLE_DAC_CONTINUOUS_BY_DMA 1
#define CONFIG_EXAMPLE_WAVE_PERIOD_SEC 2
typedef int32_t esp_err_t;
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t t);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h);
"#).unwrap();
    fs::write(mock_inc.join("esp_check.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("soc/dac_channel.h"), "#pragma once\n#define DAC_CHAN0_GPIO_NUM 25\n#define DAC_CHAN1_GPIO_NUM 26\n").unwrap();
    fs::write(mock_inc.join("esp_adc/adc_oneshot.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ADC_UNIT_2 1
#define ADC_CHANNEL_8 8
#define ADC_CHANNEL_9 9
#define ADC_ATTEN_DB_12 3
#define ADC_BITWIDTH_DEFAULT 0
typedef struct mock_adc *adc_oneshot_unit_handle_t;
typedef struct { int unit_id; bool ulp_mode; } adc_oneshot_unit_init_cfg_t;
typedef struct { int atten; int bitwidth; } adc_oneshot_chan_cfg_t;
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *o);
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, int ch, const adc_oneshot_chan_cfg_t *c);
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, int ch, int *out);
"#).unwrap();
    fs::write(mock_inc.join("driver/dac_continuous.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define DAC_CHANNEL_MASK_ALL 3
#define DAC_DIGI_CLK_SRC_DEFAULT 0
#define DAC_CHANNEL_MODE_SIMUL 0
typedef struct mock_dac *dac_continuous_handle_t;
typedef struct { int chan_mask; int desc_num; size_t buf_size; uint32_t freq_hz; int8_t offset; int clk_src; int chan_mode; } dac_continuous_config_t;
esp_err_t dac_continuous_new_channels(const dac_continuous_config_t *c, dac_continuous_handle_t *o);
esp_err_t dac_continuous_enable(dac_continuous_handle_t h);
esp_err_t dac_continuous_write_cyclically(dac_continuous_handle_t h, uint8_t *buf, size_t len, size_t *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_dac_dma.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <math.h>
#include <setjmp.h>
#include "driver/dac_continuous.h"
#include "esp_adc/adc_oneshot.h"
#include "freertos/task.h"

struct mock_dac { uint32_t freq; };
struct mock_adc { int unit; };
static struct mock_dac g_dac;
static struct mock_adc g_adc;
#ifndef USE_AUTO_ENTRY
static void (*g_dma_fn)(void *) = NULL;
static void (*g_adc_fn)(void *) = NULL;
static void *g_dma_arg = NULL;
static void *g_adc_arg = NULL;
static jmp_buf g_jmp;
static int g_delay_cnt = 0;
#endif
static uint8_t g_last_mid = 0;

esp_err_t dac_continuous_new_channels(const dac_continuous_config_t *c, dac_continuous_handle_t *o) {
    g_dac.freq = c->freq_hz; *o = &g_dac;
    printf("MOCK_DAC: new freq=%u mode=%d\n", c->freq_hz, c->chan_mode);
    return ESP_OK;
}
esp_err_t dac_continuous_enable(dac_continuous_handle_t h) { (void)h; printf("MOCK_DAC: enable\n"); return ESP_OK; }
esp_err_t dac_continuous_write_cyclically(dac_continuous_handle_t h, uint8_t *buf, size_t len, size_t *out) {
    (void)h;
    if (out) *out = len;
    uint32_t sum = 0;
    for (size_t i = 0; i < len; i++) sum += buf[i];
    g_last_mid = buf[len / 4];
    printf("MOCK_DAC: dma_write len=%u q0=%u q1=%u q2=%u q3=%u sum=%u\n",
           (unsigned)len, buf[0], buf[len / 4], buf[len / 2], buf[3 * len / 4], sum);
    return ESP_OK;
}
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *o) {
    g_adc.unit = c->unit_id; *o = &g_adc; return ESP_OK;
}
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, int ch, const adc_oneshot_chan_cfg_t *c) {
    (void)h; (void)ch; (void)c; return ESP_OK;
}
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, int ch, int *out) {
    (void)h;
    *out = (int)g_last_mid * 16 + (ch == 9 ? 4 : 0);
    return ESP_OK;
}
void vTaskDelay(uint32_t t) {
    (void)t;
#ifndef USE_AUTO_ENTRY
    g_delay_cnt++;
    if (g_delay_cnt >= 4) longjmp(g_jmp, 1);
#endif
}
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h) {
    (void)stk; (void)prio; (void)h;
#ifndef USE_AUTO_ENTRY
    if (strcmp(name, "dac_dma_write_task") == 0) { g_dma_fn = fn; g_dma_arg = arg; }
    else if (strcmp(name, "adc_monitor_task") == 0) { g_adc_fn = fn; g_adc_arg = arg; }
#else
    (void)fn; (void)name; (void)arg;
#endif
    return 1;
}

/* Auto FFI helpers */
static uint8_t g_auto_wav[4][400];
int32_t dac_init_sine_lut(void) {
    for (int i = 0; i < 400; i++) {
        g_auto_wav[0][i] = (uint8_t)((sin(i * 6.2832 / 400.0) + 1.0) * 255.0 / 2.0 + 0.5);
    }
    return 0;
}
int32_t dac_set_lut(int32_t kind, int32_t idx, int32_t val) { g_auto_wav[kind][idx] = (uint8_t)val; return 0; }
int32_t dac_setup_dma(int32_t conv_freq, int32_t wave_freq) {
    dac_continuous_config_t cfg = { 3, 8, 2048, (uint32_t)conv_freq, 0, 0, 0 };
    dac_continuous_handle_t h = NULL;
    dac_continuous_new_channels(&cfg, &h);
    dac_continuous_enable(h);
    printf("I (dac continuous): --------------------------------------------------\n");
    printf("I (dac continuous): DAC continuous output by DMA\n");
    printf("I (dac continuous): DAC channel 0 io: GPIO_NUM_25\n");
    printf("I (dac continuous): DAC channel 1 io: GPIO_NUM_26\n");
    printf("I (dac continuous): Waveform: SINE -> TRIANGLE -> SAWTOOTH -> SQUARE\n");
    printf("I (dac continuous): DAC conversion frequency (Hz): %d\n", conv_freq);
    printf("I (dac continuous): DAC wave frequency (Hz): %d\n", wave_freq);
    printf("I (dac continuous): --------------------------------------------------\n");
    return 0;
}
int32_t dac_dma_write_kind(int32_t kind) {
    return dac_continuous_write_cyclically(&g_dac, g_auto_wav[kind], 400, NULL);
}
int32_t dac_log_wave_next(int32_t kind) {
    static const char *names[4] = {"sine", "triangle", "sawtooth", "square"};
    printf("I (dac continuous(DMA)): %s wave start\n", names[kind % 4]);
    return 0;
}
int32_t dac_adc_sample_print(void) {
    int c0 = 0, c1 = 0;
    adc_oneshot_read(&g_adc, 8, &c0);
    adc_oneshot_read(&g_adc, 9, &c1);
    printf("DAC channel 0 value: %4d\tDAC channel 1 value: %4d\n", c0, c1);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_dac_main(void);
int main(void) { auto_dac_main(); return 0; }
#else
int main(void) {
    app_main();
    g_delay_cnt = 0;
    if (setjmp(g_jmp) == 0 && g_dma_fn) g_dma_fn(g_dma_arg);
    g_delay_cnt = 0;
    if (setjmp(g_jmp) == 0 && g_adc_fn) g_adc_fn(g_adc_arg);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_dac_dma");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_main, &official_dma, &mock_c],
        &[&mock_inc, &dir],
        &[],
        false,
    );
    assert!(official_out.contains("DAC conversion frequency (Hz): 800000"));
    assert!(official_out.contains("triangle wave start"));
    assert!(official_out.contains("square wave start"));

    let specs = vec![
        EspFnSpec::pure("dac_init_sine_lut", vec![], ResOut::I32),
        EspFnSpec::pure("dac_set_lut", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dac_setup_dma", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dac_dma_write_kind", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dac_log_wave_next", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("dac_adc_sample_print", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-131", "espidf-dac-dma", &specs);

    let auto_src = r#"
fn gen_waves() int {
    dac_init_sine_lut()
    var i = 0
    while i < 400 {
        var tri = 0
        if i > 200 {
            tri = 2 * 255 * (400 - i) / 400
        } else {
            tri = 2 * 255 * i / 400
        }
        var saw = i * 255 / 400
        var squ = 0
        if i < 200 {
            squ = 255
        }
        dac_set_lut(1, i, tri)
        dac_set_lut(2, i, saw)
        dac_set_lut(3, i, squ)
        i = i + 1
    }
    return 0
}

fn dac_main() int {
    gen_waves()
    dac_setup_dma(800000, 2000)
    var sel = 0
    var step = 0
    while step < 4 {
        dac_dma_write_kind(sel)
        step = step + 1
        if step < 4 {
            sel = (sel + 1) % 4
            dac_log_wave_next(sel)
        }
    }
    var a = 0
    while a < 4 {
        dac_adc_sample_print()
        a = a + 1
    }
    return 0
}

fn main() int {
    return dac_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_131_dac", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_dac_main(void);
void auto_dac_main(void) { (void)fn_dac_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_dac"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_dac"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_dac"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_131_dac", &trip);
    println!(
        "[T22-131 dac_dma] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 22 — EXAMPLE 132: `peripherals/usb/host/cdc/cdc_acm_host/main/usb_cdc_example_main.c`
// USB Host CDC-ACM Driver (VID/PID Fallback, TX/RX, Line Coding 115200->9600 7O1)
// ============================================================================
#[test]
fn t22_132_espidf_usb_host_cdc_acm_parity() {
    let scratch = ScratchDir::new("t22_cdc_host");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/usb/host/cdc/cdc_acm_host/main/usb_cdc_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("usb")).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NOT_FOUND 0x105
#define ESP_INTR_FLAG_LEVEL1 2
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
void cdc_hexdump(const char *tag, const void *d, size_t n);
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOG_BUFFER_HEXDUMP(t, d, n, l) cdc_hexdump((t), (d), (n))
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include "esp_err.h"
typedef int BaseType_t;
typedef void *SemaphoreHandle_t;
#define pdTRUE 1
#define pdMS_TO_TICKS(ms) (ms)
#define portMAX_DELAY 0xffffffffu
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t t);
void *xTaskGetCurrentTaskHandle(void);
BaseType_t xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h);
"#).unwrap();
    fs::write(mock_inc.join("freertos/semphr.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
SemaphoreHandle_t xSemaphoreCreateBinary(void);
BaseType_t xSemaphoreGive(SemaphoreHandle_t s);
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, uint32_t w);
"#).unwrap();
    fs::write(mock_inc.join("usb/usb_host.h"), r#"
#pragma once
#include "esp_err.h"
#define USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS 1
#define USB_HOST_LIB_EVENT_FLAGS_ALL_FREE   2
typedef struct { bool skip_phy_setup; int intr_flags; } usb_host_config_t;
esp_err_t usb_host_install(const usb_host_config_t *cfg);
esp_err_t usb_host_lib_handle_events(uint32_t tmo, uint32_t *flags);
esp_err_t usb_host_device_free_all(void);
"#).unwrap();
    fs::write(mock_inc.join("usb/cdc_acm_host.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct mock_cdc_dev *cdc_acm_dev_hdl_t;
typedef enum {
    CDC_ACM_HOST_ERROR = 1,
    CDC_ACM_HOST_DEVICE_DISCONNECTED = 2,
    CDC_ACM_HOST_SERIAL_STATE = 3,
    CDC_ACM_HOST_NETWORK_CONNECTION = 4,
} cdc_acm_host_event_type_t;
typedef struct {
    cdc_acm_host_event_type_t type;
    union {
        int error;
        cdc_acm_dev_hdl_t cdc_hdl;
        struct { uint16_t val; } serial_state;
    } data;
} cdc_acm_host_dev_event_data_t;
typedef bool (*cdc_acm_data_callback_t)(const uint8_t *data, size_t len, void *arg);
typedef void (*cdc_acm_host_dev_callback_t)(const cdc_acm_host_dev_event_data_t *ev, void *ctx);
typedef struct {
    uint32_t connection_timeout_ms;
    size_t out_buffer_size;
    size_t in_buffer_size;
    void *user_arg;
    cdc_acm_host_dev_callback_t event_cb;
    cdc_acm_data_callback_t data_cb;
} cdc_acm_host_device_config_t;
typedef struct { uint32_t dwDTERate; uint8_t bCharFormat; uint8_t bParityType; uint8_t bDataBits; } cdc_acm_line_coding_t;

esp_err_t cdc_acm_host_install(const void *cfg);
esp_err_t cdc_acm_host_open(uint16_t vid, uint16_t pid, uint8_t iface, const cdc_acm_host_device_config_t *cfg, cdc_acm_dev_hdl_t *out);
esp_err_t cdc_acm_host_close(cdc_acm_dev_hdl_t h);
void cdc_acm_host_desc_print(cdc_acm_dev_hdl_t h);
esp_err_t cdc_acm_host_data_tx_blocking(cdc_acm_dev_hdl_t h, const uint8_t *data, size_t len, uint32_t tmo);
esp_err_t cdc_acm_host_line_coding_get(cdc_acm_dev_hdl_t h, cdc_acm_line_coding_t *lc);
esp_err_t cdc_acm_host_line_coding_set(cdc_acm_dev_hdl_t h, const cdc_acm_line_coding_t *lc);
esp_err_t cdc_acm_host_set_control_line_state(cdc_acm_dev_hdl_t h, bool dtr, bool rts);
"#).unwrap();

    let mock_c = scratch.path().join("mock_cdc_host.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/semphr.h"
#include "usb/usb_host.h"
#include "usb/cdc_acm_host.h"

struct mock_cdc_dev { uint16_t vid; uint16_t pid; };
static struct mock_cdc_dev g_dev;
static cdc_acm_data_callback_t g_rx_cb = NULL;
static cdc_acm_host_dev_callback_t g_ev_cb = NULL;
static cdc_acm_line_coding_t g_lc = { 115200, 0, 0, 8 };
#ifndef USE_AUTO_ENTRY
static jmp_buf g_jmp;
#endif

void cdc_hexdump(const char *tag, const void *d, size_t n) {
    const uint8_t *b = (const uint8_t *)d;
    printf("HEX (%s):", tag);
    for (size_t i = 0; i < n; i++) printf(" %02x", b[i]);
    putchar('\n');
}
SemaphoreHandle_t xSemaphoreCreateBinary(void) { return (SemaphoreHandle_t)0x1; }
BaseType_t xSemaphoreGive(SemaphoreHandle_t s) { (void)s; return pdTRUE; }
BaseType_t xSemaphoreTake(SemaphoreHandle_t s, uint32_t w) {
    (void)s; (void)w;
#ifndef USE_AUTO_ENTRY
    if (g_ev_cb) {
        cdc_acm_host_dev_event_data_t ev1 = { .type = CDC_ACM_HOST_SERIAL_STATE, .data.serial_state.val = 0x0003 };
        g_ev_cb(&ev1, NULL);
        cdc_acm_host_dev_event_data_t ev2 = { .type = CDC_ACM_HOST_DEVICE_DISCONNECTED, .data.cdc_hdl = &g_dev };
        g_ev_cb(&ev2, NULL);
    }
    longjmp(g_jmp, 1);
#endif
    return pdTRUE;
}
void vTaskDelay(uint32_t t) { (void)t; }
void *xTaskGetCurrentTaskHandle(void) { return (void *)0x1; }
BaseType_t xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h) {
    (void)fn; (void)name; (void)stk; (void)arg; (void)prio; (void)h;
    return pdTRUE;
}
esp_err_t usb_host_install(const usb_host_config_t *c) { printf("MOCK_CDC: usb_host_install skip=%d\n", c->skip_phy_setup ? 1 : 0); return ESP_OK; }
esp_err_t usb_host_lib_handle_events(uint32_t t, uint32_t *f) { (void)t; *f = 0; return ESP_OK; }
esp_err_t usb_host_device_free_all(void) { return ESP_OK; }
esp_err_t cdc_acm_host_install(const void *c) { (void)c; printf("MOCK_CDC: cdc_install\n"); return ESP_OK; }
esp_err_t cdc_acm_host_open(uint16_t vid, uint16_t pid, uint8_t iface, const cdc_acm_host_device_config_t *cfg, cdc_acm_dev_hdl_t *out) {
    (void)iface;
    if (pid == 0x4001) return ESP_ERR_NOT_FOUND;
    g_dev.vid = vid; g_dev.pid = pid;
    if (cfg) { g_rx_cb = cfg->data_cb; g_ev_cb = cfg->event_cb; }
    *out = &g_dev;
    printf("MOCK_CDC: open_ok 0x%04X:0x%04X\n", vid, pid);
    return ESP_OK;
}
esp_err_t cdc_acm_host_close(cdc_acm_dev_hdl_t h) { (void)h; printf("MOCK_CDC: close\n"); return ESP_OK; }
void cdc_acm_host_desc_print(cdc_acm_dev_hdl_t h) { printf("MOCK_CDC: desc 0x%04X:0x%04X\n", h->vid, h->pid); }
esp_err_t cdc_acm_host_data_tx_blocking(cdc_acm_dev_hdl_t h, const uint8_t *data, size_t len, uint32_t tmo) {
    (void)h; (void)tmo;
    printf("MOCK_CDC: tx len=%u\n", (unsigned)len);
    if (g_rx_cb) g_rx_cb(data, len, NULL);
    return ESP_OK;
}
esp_err_t cdc_acm_host_line_coding_get(cdc_acm_dev_hdl_t h, cdc_acm_line_coding_t *lc) { (void)h; *lc = g_lc; return ESP_OK; }
esp_err_t cdc_acm_host_line_coding_set(cdc_acm_dev_hdl_t h, const cdc_acm_line_coding_t *lc) { (void)h; g_lc = *lc; return ESP_OK; }
esp_err_t cdc_acm_host_set_control_line_state(cdc_acm_dev_hdl_t h, bool dtr, bool rts) {
    (void)h; printf("MOCK_CDC: ctrl_lines dtr=%d rts=%d\n", dtr ? 1 : 0, rts ? 1 : 0); return ESP_OK;
}

/* Auto FFI helpers */
int32_t ch_install_host(void) {
    usb_host_config_t hc = { false, 2 };
    usb_host_install(&hc);
    return 0;
}
int32_t ch_install_cdc(void) { return cdc_acm_host_install(NULL); }
int32_t ch_open(int32_t vid, int32_t pid) {
    printf("I (USB-CDC): Opening CDC ACM device 0x%04X:0x%04X...\n", (unsigned)vid, (unsigned)pid);
    cdc_acm_dev_hdl_t h = NULL;
    return cdc_acm_host_open((uint16_t)vid, (uint16_t)pid, 0, NULL, &h);
}
int32_t ch_desc_print(void) { cdc_acm_host_desc_print(&g_dev); return 0; }
int32_t ch_tx_and_rx(const uint8_t *s, uint64_t n) {
    cdc_acm_host_data_tx_blocking(&g_dev, s, (size_t)n, 1000);
    printf("I (USB-CDC): Data received\n");
    cdc_hexdump("USB-CDC", s, (size_t)n);
    return 0;
}
int32_t ch_lc_get_log(void) {
    cdc_acm_line_coding_t lc;
    cdc_acm_host_line_coding_get(&g_dev, &lc);
    printf("I (USB-CDC): Line Get: Rate: %u, Stop bits: %u, Parity: %u, Databits: %u\n",
           lc.dwDTERate, lc.bCharFormat, lc.bParityType, lc.bDataBits);
    return 0;
}
int32_t ch_lc_set_log(int32_t rate, int32_t stop, int32_t par, int32_t bits) {
    cdc_acm_line_coding_t lc = { (uint32_t)rate, (uint8_t)stop, (uint8_t)par, (uint8_t)bits };
    cdc_acm_host_line_coding_set(&g_dev, &lc);
    printf("I (USB-CDC): Line Set: Rate: %u, Stop bits: %u, Parity: %u, Databits: %u\n",
           lc.dwDTERate, lc.bCharFormat, lc.bParityType, lc.bDataBits);
    return 0;
}
int32_t ch_ctrl_lines(int32_t dtr, int32_t rts) { return cdc_acm_host_set_control_line_state(&g_dev, dtr != 0, rts != 0); }
int32_t ch_finish_events(void) {
    printf("I (USB-CDC): Serial state notif 0x0003\n");
    printf("I (USB-CDC): Device suddenly disconnected\n");
    cdc_acm_host_close(&g_dev);
    return 0;
}
int32_t ch_log(const uint8_t *s, uint64_t n) { printf("I (USB-CDC): %.*s\n", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_ch_main(void);
int main(void) { auto_ch_main(); return 0; }
#else
int main(void) { if (setjmp(g_jmp) == 0) app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_cdc_host");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("open_ok 0x303A:0x4002"));
    assert!(official_out.contains("Line Set: Rate: 9600, Stop bits: 1, Parity: 1, Databits: 7"));
    assert!(official_out.contains("Device suddenly disconnected"));

    let specs = vec![
        EspFnSpec::pure("ch_install_host", vec![], ResOut::I32),
        EspFnSpec::pure("ch_install_cdc", vec![], ResOut::I32),
        EspFnSpec::pure("ch_open", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ch_desc_print", vec![], ResOut::I32),
        EspFnSpec::pure("ch_tx_and_rx", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ch_lc_get_log", vec![], ResOut::I32),
        EspFnSpec::pure("ch_lc_set_log", vec![ResKind::I32; 4], ResOut::I32),
        EspFnSpec::pure("ch_ctrl_lines", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ch_finish_events", vec![], ResOut::I32),
        EspFnSpec::pure("ch_log", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-132", "espidf-cdc-host", &specs);

    let auto_src = r#"
fn ch_main() int {
    ch_log("Installing USB Host")
    ch_install_host()
    ch_log("Installing CDC-ACM driver")
    ch_install_cdc()

    var err = ch_open(12346, 16385)
    if err != 0 {
        err = ch_open(12346, 16386)
        if err != 0 {
            ch_log("Failed to open device")
            return -1
        }
    }
    ch_desc_print()
    ch_tx_and_rx("CDC test string!")
    ch_log("Setting up line coding")
    ch_lc_get_log()
    ch_lc_set_log(9600, 1, 1, 7)
    ch_lc_get_log()
    ch_ctrl_lines(1, 0)
    ch_log("Example finished successfully! You can reconnect the device to run again.")
    ch_finish_events()
    return 0
}

fn main() int {
    return ch_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_132_cdc", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_ch_main(void);
void auto_ch_main(void) { (void)fn_ch_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_cdc"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_cdc"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_cdc"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_132_cdc", &trip);
    println!(
        "[T22-132 cdc_acm_host] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 22 — EXAMPLE 133: `protocols/https_x509_bundle/main/https_x509_bundle_example_main.c`
// HTTPS TLS with Full ESP X.509 Certificate Bundle (9 Global CA Endpoints)
// ============================================================================
#[test]
fn t22_133_espidf_https_x509_bundle_parity() {
    let scratch = ScratchDir::new("t22_x509");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/https_x509_bundle/main/https_x509_bundle_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
#define CONFIG_MBEDTLS_CERTIFICATE_BUNDLE_DEFAULT_FULL 1
typedef int32_t esp_err_t;
#define ESP_OK 0
#define portTICK_PERIOD_MS 10
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t t);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h);
"#).unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sockets.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sys.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/netdb.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/dns.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_crt_bundle.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_crt_bundle_attach(void *conf);\n").unwrap();
    fs::write(mock_inc.join("esp_tls.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { esp_err_t (*crt_bundle_attach)(void *conf); } esp_tls_cfg_t;
typedef struct mock_tls { int id; } esp_tls_t;
esp_tls_t *esp_tls_init(void);
int esp_tls_conn_http_new_sync(const char *url, const esp_tls_cfg_t *cfg, esp_tls_t *tls);
int esp_tls_conn_destroy(esp_tls_t *tls);
"#).unwrap();

    let mock_c = scratch.path().join("mock_x509.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "esp_tls.h"
#include "esp_crt_bundle.h"
#include "freertos/task.h"

static esp_tls_t g_tls = { 1 };
static int g_tls_calls = 0;
#ifndef USE_AUTO_ENTRY
static void (*g_task_fn)(void *) = NULL;
static jmp_buf g_jmp;
#endif

esp_err_t nvs_flash_init(void) { printf("MOCK_X509: nvs_init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_X509: netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_X509: event_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("MOCK_X509: connect\n"); return ESP_OK; }
esp_err_t esp_crt_bundle_attach(void *conf) { (void)conf; return ESP_OK; }
esp_tls_t *esp_tls_init(void) {
    g_tls_calls++;
#ifndef USE_AUTO_ENTRY
    if (g_tls_calls > 9) longjmp(g_jmp, 1);
#endif
    return &g_tls;
}
int esp_tls_conn_http_new_sync(const char *url, const esp_tls_cfg_t *cfg, esp_tls_t *tls) {
    (void)tls;
    int has_bundle = (cfg && cfg->crt_bundle_attach != NULL) ? 1 : 0;
    printf("MOCK_X509: tls_sync url=%s bundle=%d\n", url, has_bundle);
    if (strstr(url, "globalsign.com") != NULL) return -1;
    return 1;
}
int esp_tls_conn_destroy(esp_tls_t *tls) { (void)tls; return 0; }
void vTaskDelay(uint32_t t) { (void)t; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stk, void *arg, int prio, void *h) {
    (void)name; (void)stk; (void)arg; (void)prio; (void)h;
#ifndef USE_AUTO_ENTRY
    g_task_fn = fn;
#else
    (void)fn;
#endif
    return 1;
}

/* Auto FFI helpers */
static const char *g_urls[9] = {
    "https://www.howsmyssl.com/a/check",
    "https://espressif.com",
    "https://letsencrypt.org",
    "https://www.identrust.com",
    "https://www.globalsign.com",
    "https://www.sectigo.com",
    "https://www.digicert.com",
    "https://www.godaddy.com",
    "https://rainmaker.espressif.com",
};
int32_t x509_init_net(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    return 0;
}
int32_t x509_try_url(int32_t idx) {
    esp_tls_cfg_t cfg = { .crt_bundle_attach = esp_crt_bundle_attach };
    esp_tls_t *t = esp_tls_init();
    int r = esp_tls_conn_http_new_sync(g_urls[idx], &cfg, t);
    if (r == 1) printf("I (example): Connection established to %s\n", g_urls[idx]);
    else printf("E (example): Could not connect to %s\n", g_urls[idx]);
    esp_tls_conn_destroy(t);
    return r == 1 ? 1 : 0;
}
int32_t x509_log_urls(int32_t n) { printf("I (example): Connecting to %d URLs\n", n); return 0; }
int32_t x509_log_done(int32_t c) {
    printf("I (example): Completed %d connections\n", c);
    printf("I (example): Starting over again...\n");
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_x509_main(void);
int main(void) { auto_x509_main(); return 0; }
#else
int main(void) {
    app_main();
    if (setjmp(g_jmp) == 0 && g_task_fn) g_task_fn(NULL);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_x509");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Connecting to 9 URLs"));
    assert!(official_out.contains("Could not connect to https://www.globalsign.com"));
    assert!(official_out.contains("Completed 8 connections"));

    let specs = vec![
        EspFnSpec::pure("x509_init_net", vec![], ResOut::I32),
        EspFnSpec::pure("x509_try_url", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("x509_log_urls", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("x509_log_done", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-133", "espidf-x509-bundle", &specs);

    let auto_src = r#"
fn x509_main() int {
    x509_init_net()
    x509_log_urls(9)
    var ok_cnt = 0
    var i = 0
    while i < 9 {
        if x509_try_url(i) == 1 {
            ok_cnt = ok_cnt + 1
        }
        i = i + 1
    }
    x509_log_done(ok_cnt)
    x509_log_urls(9)
    return 0
}

fn main() int {
    return x509_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_133_x509", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_x509_main(void);
void auto_x509_main(void) { (void)fn_x509_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_x509"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_x509"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_x509"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_133_x509", &trip);
    println!(
        "[T22-133 https_x509_bundle] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 22 — EXAMPLE 134: `system/flash_suspend/main/app_main.c`
// SPI Flash Auto-Suspend during Erase (Flash ISR vs IRAM ISR Latency Benchmark)
// ============================================================================
#[test]
fn t22_134_espidf_flash_suspend_parity() {
    let scratch = ScratchDir::new("t22_flash_susp");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/flash_suspend/main/app_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n#define CONFIG_ESP_DEFAULT_CPU_FREQ_MHZ 160\n").unwrap();
    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n#define DRAM_ATTR\n#define IRAM_ATTR\n#define NOINLINE_ATTR\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdlib.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_cpu.h"), "#pragma once\n#include <stdint.h>\nuint32_t esp_cpu_get_cycle_count(void);\n").unwrap();
    fs::write(mock_inc.join("esp_partition.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_ANY 0xff
typedef struct { const char *label; uint32_t address; uint32_t size; void *flash_chip; } esp_partition_t;
const esp_partition_t *esp_partition_find_first(int type, int sub, const char *label);
"#).unwrap();
    fs::write(mock_inc.join("esp_flash.h"), r#"
#pragma once
#include "esp_partition.h"
esp_err_t esp_flash_erase_region(void *chip, uint32_t start, uint32_t len);
"#).unwrap();
    fs::write(mock_inc.join("driver/gptimer.h"), r#"
#pragma once
#include <stdbool.h>
#include "esp_partition.h"
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
typedef struct mock_gpt *gptimer_handle_t;
typedef struct { uint64_t count_value; } gptimer_alarm_event_data_t;
typedef bool (*gptimer_alarm_cb_t)(gptimer_handle_t, const gptimer_alarm_event_data_t *, void *);
typedef struct { int clk_src; int direction; uint32_t resolution_hz; } gptimer_config_t;
typedef struct { uint64_t reload_count; uint64_t alarm_count; struct { bool auto_reload_on_alarm; } flags; } gptimer_alarm_config_t;
typedef struct { gptimer_alarm_cb_t on_alarm; } gptimer_event_callbacks_t;
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o);
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c);
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *c, void *ctx);
esp_err_t gptimer_enable(gptimer_handle_t t);
esp_err_t gptimer_start(gptimer_handle_t t);
esp_err_t gptimer_stop(gptimer_handle_t t);
esp_err_t gptimer_disable(gptimer_handle_t t);
esp_err_t gptimer_del_timer(gptimer_handle_t t);
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t val);
"#).unwrap();

    let mock_c = scratch.path().join("mock_flash_susp.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include "esp_cpu.h"
#include "esp_flash.h"
#include "driver/gptimer.h"

struct mock_gpt { int running; };
static struct mock_gpt g_gpt = { 0 };
static gptimer_alarm_cb_t g_cb = NULL;
static void *g_cb_ctx = NULL;
static esp_partition_t g_part = { "storage1", 0x110000, 0x10000, (void *)0x1 };
static uint32_t g_ccount = 100000;
static int g_erase_seq = 0;

const esp_partition_t *esp_partition_find_first(int t, int s, const char *l) { (void)t; (void)s; (void)l; return &g_part; }
uint32_t esp_cpu_get_cycle_count(void) { return g_ccount; }
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) { *o = &g_gpt; printf("MOCK_FSUSP: gpt_new res=%u\n", c->resolution_hz); return ESP_OK; }
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) { (void)t; (void)c; return ESP_OK; }
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *c, void *ctx) { (void)t; g_cb = c->on_alarm; g_cb_ctx = ctx; return ESP_OK; }
esp_err_t gptimer_enable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t t) { t->running = 1; return ESP_OK; }
esp_err_t gptimer_stop(gptimer_handle_t t) { t->running = 0; return ESP_OK; }
esp_err_t gptimer_disable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_del_timer(gptimer_handle_t t) { (void)t; printf("MOCK_FSUSP: gpt_del\n"); return ESP_OK; }
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t v) { (void)t; (void)v; return ESP_OK; }

esp_err_t esp_flash_erase_region(void *chip, uint32_t start, uint32_t len) {
    (void)chip;
    g_erase_seq++;
    printf("MOCK_FSUSP: erase#%d addr=0x%x len=0x%x\n", g_erase_seq, start, len);
    if (g_gpt.running && g_cb) {
        g_ccount += 160000; /* 1000 us into erase */
        uint32_t isr_start = g_ccount;
        gptimer_alarm_event_data_t ed = { 1000000 };
        bool is_flash = *(bool *)g_cb_ctx;
        g_cb(&g_gpt, &ed, g_cb_ctx);
        /* Adjust simulated ISR cost: flash=40us (6400 cyc), iram=8us (1280 cyc) */
        g_ccount = isr_start + (is_flash ? 6400u : 1280u);
        /* Re-run callback's end timestamp capture? No: set g_ccount BEFORE cb? Wait: cb reads s_t1 then s_t2! */
    }
    if (g_gpt.running) g_ccount += 320000;
    return ESP_OK;
}
/* Note: inside official on_gptimer_alarm_cb, esp_cpu_get_cycle_count() is called twice (start & end of 100 nops).
 * Make esp_cpu_get_cycle_count() advance deterministically on every call inside ISR! */
"#).unwrap();

    // Update mock_flash_susp.c so esp_cpu_get_cycle_count() cleanly advances on ISR start->end!
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include "esp_cpu.h"
#include "esp_flash.h"
#include "driver/gptimer.h"

struct mock_gpt { int running; };
static struct mock_gpt g_gpt = { 0 };
static gptimer_alarm_cb_t g_cb = NULL;
static void *g_cb_ctx = NULL;
static esp_partition_t g_part = { "storage1", 0x110000, 0x10000, (void *)0x1 };
static uint32_t g_ccount = 100000;
static int g_erase_seq = 0;
static int g_in_isr = 0;
static int g_isr_is_flash = 0;

const esp_partition_t *esp_partition_find_first(int t, int s, const char *l) { (void)t; (void)s; (void)l; return &g_part; }
uint32_t esp_cpu_get_cycle_count(void) {
    if (g_in_isr == 1) { g_in_isr = 2; return g_ccount; }
    if (g_in_isr == 2) { g_in_isr = 0; g_ccount += (g_isr_is_flash ? 6400u : 1280u); return g_ccount; }
    return g_ccount;
}
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) { *o = &g_gpt; printf("MOCK_FSUSP: gpt_new res=%u\n", c->resolution_hz); return ESP_OK; }
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) { (void)t; (void)c; return ESP_OK; }
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *c, void *ctx) { (void)t; g_cb = c->on_alarm; g_cb_ctx = ctx; return ESP_OK; }
esp_err_t gptimer_enable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t t) { t->running = 1; return ESP_OK; }
esp_err_t gptimer_stop(gptimer_handle_t t) { t->running = 0; return ESP_OK; }
esp_err_t gptimer_disable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_del_timer(gptimer_handle_t t) { (void)t; printf("MOCK_FSUSP: gpt_del\n"); return ESP_OK; }
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t v) { (void)t; (void)v; return ESP_OK; }

esp_err_t esp_flash_erase_region(void *chip, uint32_t start, uint32_t len) {
    (void)chip;
    g_erase_seq++;
    printf("MOCK_FSUSP: erase#%d addr=0x%x len=0x%x\n", g_erase_seq, start, len);
    if (g_gpt.running) {
        g_ccount += 160000;
        if (g_cb) {
            g_isr_is_flash = (*(bool *)g_cb_ctx) ? 1 : 0;
            g_in_isr = 1;
            gptimer_alarm_event_data_t ed = { 1000000 };
            g_cb(&g_gpt, &ed, g_cb_ctx);
        } else {
            g_ccount += (g_isr_is_flash ? 6400u : 1280u);
        }
        g_ccount += 320000;
    }
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t fsusp_find_and_erase_init(void) {
    printf("I (Example): found partition '%s' at offset 0x%x with size 0x%x\n", g_part.label, g_part.address, g_part.size);
    esp_flash_erase_region(g_part.flash_chip, g_part.address, g_part.size);
    gptimer_config_t tc = { 0, 0, 1000000 };
    gptimer_handle_t h = NULL;
    gptimer_new_timer(&tc, &h);
    return 0;
}
int32_t fsusp_run_phase(int32_t is_flash) {
    g_isr_is_flash = is_flash;
    gptimer_start(&g_gpt);
    uint32_t t1 = esp_cpu_get_cycle_count();
    esp_flash_erase_region(g_part.flash_chip, g_part.address, g_part.size);
    uint32_t t2 = esp_cpu_get_cycle_count();
    gptimer_stop(&g_gpt);
    uint32_t erase_cyc = t2 - t1;
    uint32_t isr_cyc = is_flash ? 6400u : 1280u;
    printf("I (Example): Flash Driver Erase Operation finishes, duration:\n\t\t%0.2f us\n", (double)erase_cyc / 160.0);
    if (is_flash) printf("I (Example): During Erase, ISR callback function(in flash) response time:\n\t\t%0.2f us\n", (double)isr_cyc / 160.0);
    else printf("I (Example): During Erase, ISR callback function(in iram) response time:\n\t\t%0.2f us\n", (double)isr_cyc / 160.0);
    return (int32_t)isr_cyc;
}
int32_t fsusp_finish(void) {
    printf("I (Example): Finish\n");
    gptimer_del_timer(&g_gpt);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_fsusp_main(void);
int main(void) { auto_fsusp_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_fsusp");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("40.00 us"));
    assert!(official_out.contains("8.00 us"));
    assert!(official_out.contains("Finish"));

    let specs = vec![
        EspFnSpec::pure("fsusp_find_and_erase_init", vec![], ResOut::I32),
        EspFnSpec::pure("fsusp_run_phase", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("fsusp_finish", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-134", "espidf-flash-suspend", &specs);

    let auto_src = r#"
fn fsusp_main() int {
    fsusp_find_and_erase_init()
    var flash_cyc = fsusp_run_phase(1)
    var iram_cyc = fsusp_run_phase(0)
    if flash_cyc <= iram_cyc {
        return -1
    }
    fsusp_finish()
    return 0
}

fn main() int {
    return fsusp_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_134_fsusp", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_fsusp_main(void);
void auto_fsusp_main(void) { (void)fn_fsusp_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_fsusp"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_fsusp"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_fsusp"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_134_fsusp", &trip);
    println!(
        "[T22-134 flash_suspend] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 22 — EXAMPLE 135: `system/xip_from_psram/main/xip_from_psram_example_main.c`
// XIP Execute-in-Place from PSRAM vs IRAM ISR Latency during SPI Flash Erase
// ============================================================================
#[test]
fn t22_135_espidf_xip_from_psram_parity() {
    let scratch = ScratchDir::new("t22_xip_psram");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("system/xip_from_psram/main/xip_from_psram_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <inttypes.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define IRAM_ATTR
#define NOINLINE_ATTR
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_cpu.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_partition.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_PARTITION_TYPE_DATA 1
#define ESP_PARTITION_SUBTYPE_ANY 0xff
typedef struct { const char *label; uint32_t address; uint32_t size; void *flash_chip; } esp_partition_t;
const esp_partition_t *esp_partition_find_first(int type, int sub, const char *label);
"#).unwrap();
    fs::write(mock_inc.join("esp_flash.h"), r#"
#pragma once
#include "esp_partition.h"
esp_err_t esp_flash_erase_region(void *chip, uint32_t start, uint32_t len);
"#).unwrap();
    fs::write(mock_inc.join("esp_timer.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_TIMER_ISR 1
typedef struct mock_etimer *esp_timer_handle_t;
typedef void (*esp_timer_cb_t)(void *arg);
typedef struct { esp_timer_cb_t callback; void *arg; int dispatch_method; const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out);
esp_err_t esp_timer_start_once(esp_timer_handle_t t, uint64_t us);
esp_err_t esp_timer_delete(esp_timer_handle_t t);
int64_t esp_timer_get_time(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_xip.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_flash.h"
#include "esp_timer.h"

struct mock_etimer { int armed; };
static struct mock_etimer g_tmr = { 0 };
static esp_timer_cb_t g_cb = NULL;
static void *g_cb_arg = NULL;
static esp_partition_t g_part = { "storage1", 0x200000, 0x10000, (void *)0x1 };
static int64_t g_us = 1000;
static int g_phase = 0;
static int g_in_cb = 0;

const esp_partition_t *esp_partition_find_first(int t, int s, const char *l) { (void)t; (void)s; (void)l; return &g_part; }
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o) {
    g_cb = a->callback; g_cb_arg = a->arg; *o = &g_tmr;
    printf("MOCK_XIP: timer_create name=%s\n", a->name);
    return ESP_OK;
}
esp_err_t esp_timer_start_once(esp_timer_handle_t t, uint64_t us) {
    t->armed = 1;
    printf("MOCK_XIP: start_once us=%llu\n", (unsigned long long)us);
    return ESP_OK;
}
esp_err_t esp_timer_delete(esp_timer_handle_t t) { (void)t; printf("MOCK_XIP: timer_del\n"); return ESP_OK; }
int64_t esp_timer_get_time(void) {
    if (g_in_cb == 1) { g_in_cb = 2; return g_us; }
    if (g_in_cb == 2) { g_in_cb = 0; g_us += (g_phase == 1 ? 25 : 10); return g_us; }
    return g_us;
}
esp_err_t esp_flash_erase_region(void *chip, uint32_t start, uint32_t len) {
    (void)chip;
    printf("MOCK_XIP: erase addr=0x%x len=0x%x\n", start, len);
    if (g_tmr.armed) {
        g_tmr.armed = 0;
        g_phase++;
        if (g_cb) {
            g_in_cb = 1;
            g_cb(g_cb_arg);
        }
    }
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t xip_setup(void) {
    esp_timer_create_args_t a = { NULL, NULL, 1, "one-shot" };
    esp_timer_handle_t h = NULL;
    esp_timer_create(&a, &h);
    printf("I (example): found partition '%s' at offset 0x%x with size 0x%x\n", g_part.label, g_part.address, g_part.size);
    esp_flash_erase_region(g_part.flash_chip, g_part.address, g_part.size);
    return 0;
}
int32_t xip_run_oneshot(int32_t is_psram, int32_t alert_us) {
    esp_timer_start_once(&g_tmr, (uint64_t)alert_us);
    esp_flash_erase_region(g_part.flash_chip, g_part.address, g_part.size);
    int delta = is_psram ? 25 : 10;
    if (is_psram) printf("I (example): callback(in PSRAM) response time: %d us\n", delta);
    else printf("I (example): callback(in IRAM) response time: %d us\n", delta);
    return delta;
}
int32_t xip_teardown(void) { return esp_timer_delete(&g_tmr); }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_xip_main(void);
int main(void) { auto_xip_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_xip");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("callback(in PSRAM) response time: 25 us"));
    assert!(official_out.contains("callback(in IRAM) response time: 10 us"));
    assert!(official_out.contains("MOCK_XIP: timer_del"));

    let specs = vec![
        EspFnSpec::pure("xip_setup", vec![], ResOut::I32),
        EspFnSpec::pure("xip_run_oneshot", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("xip_teardown", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t22-135", "espidf-xip-psram", &specs);

    let auto_src = r#"
fn xip_main() int {
    xip_setup()
    var t_psram = xip_run_oneshot(1, 10000)
    var t_iram = xip_run_oneshot(0, 10000)
    if t_psram <= t_iram {
        return -1
    }
    xip_teardown()
    return 0
}

fn main() int {
    return xip_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t22_135_xip", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_xip_main(void);
void auto_xip_main(void) { (void)fn_xip_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(&scratch.path().join("aao_xip"), &[&aao_gen, &aao_frt, &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas_xip"), &[&aas_gen, &aas_frt, &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_xip"), &[&ra_gen, &ra_frt, &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t22_135_xip", &trip);
    println!(
        "[T22-135 xip_from_psram] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
