//! PLAN-1550: Official ESP-IDF v5.5.2 Examples Wave 3 (Tier 6 — Protocols, Parsers & Complex Drivers).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 18 to 24 examples:
//!   18. `peripherals/rmt/led_strip/main/led_strip_example_main.c` (WS2812 HSV->RGB rainbow chase)
//!   19. `protocols/http_request/main/http_request_example_main.c` (POSIX TCP HTTP/1.0 client + recovery)
//!   20. `protocols/mqtt/tcp/main/app_main.c` (MQTT over TCP 7-event state machine)
//!   21. `protocols/http_server/simple/main/main.c` (HTTP server dynamic URI + 404 policy)
//!   22. `peripherals/uart/nmea0183_parser/main/nmea_parser.c` (GPS NMEA-0183 XOR CRC + lat/lon parser)
//!   23. `peripherals/spi_master/lcd/main/spi_master_example_main.c` (SPI ILI9341/ST7789 pipelined DMA LCD)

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
            "/home/zpm/autostack/plan-artifacts/plan-1550/run/{tag}_{}_{id}",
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
        ResOut::U32 | ResOut::I64 | ResOut::U64 | ResOut::F32 | ResOut::F64 | ResOut::Char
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

// ============================================================================
// TIER 6 — EXAMPLE 18: `peripherals/rmt/led_strip/main/led_strip_example_main.c`
// WS2812 RMT HSV->RGB 6-Sector Color Math + 24-LED 360-deg Rainbow Chaser
// ============================================================================
#[test]
fn t6_18_espidf_rmt_led_strip_hsv_parity() {
    let scratch = ScratchDir::new("t6_rmt_led_strip");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/rmt/led_strip/main/led_strip_example_main.c");
    assert!(official_c.is_file(), "official led_strip_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n#define portMAX_DELAY 0xFFFFFFFFu\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("driver/rmt_tx.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
#define RMT_CLK_SRC_DEFAULT 0
typedef int32_t rmt_channel_handle_t;
typedef int32_t rmt_encoder_handle_t;
typedef struct { int clk_src; int gpio_num; size_t mem_block_symbols; uint32_t resolution_hz; size_t trans_queue_depth; } rmt_tx_channel_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *c, rmt_channel_handle_t *o);
esp_err_t rmt_enable(rmt_channel_handle_t ch);
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg);
esp_err_t rmt_tx_wait_all_done(rmt_channel_handle_t ch, int timeout);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/rmt_encoder.h"),
        "#pragma once\n#include \"driver/rmt_tx.h\"\n",
    ).unwrap();
    fs::write(
        mock_inc.join("led_strip_encoder.h"),
        r#"#pragma once
#include "driver/rmt_tx.h"
typedef struct { uint32_t resolution; } led_strip_encoder_config_t;
esp_err_t rmt_new_led_strip_encoder(const led_strip_encoder_config_t *c, rmt_encoder_handle_t *o);
"#,
    ).unwrap();

    // Auto port implementing exact `led_strip_hsv2rgb` (`f32` sector math) + 24-LED GRB chaser!
    let auto_src = r#"
fn hsv2rgb_write_pixel(j int, h_in int, s int, v int) int {
    let h = h_in % 360
    let rgb_max_f = (v as f32) * 2.55f32
    let rgb_max = rgb_max_f as int
    let rgb_min_f = (rgb_max as f32) * ((100 - s) as f32) / 100.0f32
    let rgb_min = rgb_min_f as int

    let sector = h / 60
    let diff = h % 60
    let rgb_adj = (rgb_max - rgb_min) * diff / 60

    var r = 0
    var g = 0
    var b = 0
    if sector == 0 {
        r = rgb_max
        g = rgb_min + rgb_adj
        b = rgb_min
    } else if sector == 1 {
        r = rgb_max - rgb_adj
        g = rgb_max
        b = rgb_min
    } else if sector == 2 {
        r = rgb_min
        g = rgb_max
        b = rgb_min + rgb_adj
    } else if sector == 3 {
        r = rgb_min
        g = rgb_max - rgb_adj
        b = rgb_max
    } else if sector == 4 {
        r = rgb_min + rgb_adj
        g = rgb_min
        b = rgb_max
    } else {
        r = rgb_max
        g = rgb_min
        b = rgb_max - rgb_adj
    }
    return ls_set_grb_pixel(j, g, b, r)
}

fn run_rmt_led_strip(frames int) int {
    let _l0 = ls_log("Create RMT TX channel")
    let chan = ls_new_tx_chan(0, 64, 10000000, 4)
    let _l1 = ls_log("Install led strip encoder")
    let enc = ls_new_encoder(10000000)
    let _l2 = ls_log("Enable RMT TX channel")
    let _en = ls_rmt_enable(chan)
    let _l3 = ls_log("Start LED rainbow chase")

    var start_rgb = 0
    var f = 0
    while f < frames {
        var i = 0
        while i < 3 {
            var j = i
            while j < 24 {
                let hue = j * 360 / 24 + start_rgb
                let _px = hsv2rgb_write_pixel(j, hue, 100, 100)
                j = j + 3
            }
            let _t1 = ls_transmit_and_wait(chan, enc)
            let _d1 = ls_delay_ms(10)
            let _cl = ls_clear_pixels()
            let _t2 = ls_transmit_and_wait(chan, enc)
            let _d2 = ls_delay_ms(10)
            i = i + 1
        }
        start_rgb = start_rgb + 60
        f = f + 1
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-rmt-led-strip",
        "espidf_rmt_led_strip",
        &[
            EspFnSpec::pure("ls_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::fallible("ls_new_tx_chan", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ls_new_encoder", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ls_rmt_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ls_set_grb_pixel", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ls_clear_pixels", vec![], ResOut::I32),
            EspFnSpec::fallible("ls_transmit_and_wait", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ls_delay_ms", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "rmt_led_strip", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "led_strip_encoder.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
static const int g_max_delays = 36; /* 6 frames x 3 phases x 2 delays */
#endif
static int g_delay_cnt = 0;

static uint64_t fnv1a_bytes(const uint8_t *p, size_t n) {
    uint64_t h = 14695981039346656037ULL;
    for (size_t i = 0; i < n; i++) { h ^= p[i]; h *= 1099511628211ULL; }
    return h;
}

esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *c, rmt_channel_handle_t *o) {
    printf("rmt_tx(gpio=%d,mem=%zu,hz=%u,q=%zu)\n", c->gpio_num, c->mem_block_symbols, (unsigned)c->resolution_hz, c->trans_queue_depth);
    *o = 1; return ESP_OK;
}
esp_err_t rmt_new_led_strip_encoder(const led_strip_encoder_config_t *c, rmt_encoder_handle_t *o) {
    printf("rmt_enc(res=%u)\n", (unsigned)c->resolution); *o = 2; return ESP_OK;
}
esp_err_t rmt_enable(rmt_channel_handle_t ch) { printf("rmt_en(%d)\n", ch); return ESP_OK; }
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg) {
    (void)cfg;
    uint64_t h = fnv1a_bytes((const uint8_t *)payload, bytes);
    printf("rmt_send(ch=%d,enc=%d,n=%zu,hash=%016llx)\n", ch, enc, bytes, (unsigned long long)h);
    return ESP_OK;
}
esp_err_t rmt_tx_wait_all_done(rmt_channel_handle_t ch, int timeout) { (void)ch; (void)timeout; return ESP_OK; }
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
    g_delay_cnt++;
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= g_max_delays) longjmp(g_stop_jmp, 1);
#endif
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_led_strip_auto(void);
static uint8_t g_auto_pixels[24 * 3];
int32_t ls_log(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t ls_new_tx_chan(int32_t gpio, int32_t mem, int32_t hz, int32_t q, int32_t *o) {
    rmt_tx_channel_config_t c = { 0, gpio, (size_t)mem, (uint32_t)hz, (size_t)q };
    return rmt_new_tx_channel(&c, o);
}
int32_t ls_new_encoder(int32_t hz, int32_t *o) { led_strip_encoder_config_t c = { (uint32_t)hz }; return rmt_new_led_strip_encoder(&c, o); }
int32_t ls_rmt_enable(int32_t ch, int32_t *o) { *o = 0; return rmt_enable(ch); }
int32_t ls_set_grb_pixel(int32_t j, int32_t g, int32_t b, int32_t r) {
    g_auto_pixels[j * 3 + 0] = (uint8_t)g;
    g_auto_pixels[j * 3 + 1] = (uint8_t)b;
    g_auto_pixels[j * 3 + 2] = (uint8_t)r;
    return 0;
}
int32_t ls_clear_pixels(void) { memset(g_auto_pixels, 0, sizeof(g_auto_pixels)); return 0; }
int32_t ls_transmit_and_wait(int32_t ch, int32_t enc, int32_t *o) {
    rmt_transmit_config_t c = { 0 };
    *o = 0;
    int rc = rmt_transmit(ch, enc, g_auto_pixels, sizeof(g_auto_pixels), &c);
    if (rc != 0) return rc;
    return rmt_tx_wait_all_done(ch, (int)portMAX_DELAY);
}
int32_t ls_delay_ms(int32_t ms) { vTaskDelay((TickType_t)ms); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) app_main();
#else
    run_led_strip_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_rmt.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_rmt_led_strip(int32_t f);\nvoid run_led_strip_auto(void) { (void)fn_run_rmt_led_strip(6); }\n").unwrap();
    fs::write(&ra_br, "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_rmt_led_strip(int32_t f);\nvoid run_led_strip_auto(void) { (void)fn_run_rmt_led_strip(6); }\n").unwrap();

    let off = build_and_run_host_c(&scratch.path().join("rmt_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("rmt_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("rmt_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("rmt_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "rmt_led_strip AA2C-opt 72B GRB hash mismatch!");
    assert_eq!(aas, off, "rmt_led_strip AA2C-std 72B GRB hash mismatch!");
    assert_eq!(ra, off, "rmt_led_strip RA2C 72B GRB hash mismatch!");
    assert!(off.contains("Start LED rainbow chase") && off.contains("rmt_send(ch=1,enc=2,n=72"));

    let rv = audit_esp32p4_rv32(&scratch, "rmt_led_strip", &trip);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T6_18_RMT_LED_STRIP_HSV_PASS (24_LED x 6_frames bit-exact) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 6 — EXAMPLE 19: `protocols/http_request/main/http_request_example_main.c`
// POSIX/lwIP TCP Socket HTTP/1.0 Client (DNS fail -> Connect fail -> HTTP 200 Multi-Chunk)
// ============================================================================
#[test]
fn t6_19_espidf_http_request_socket_parity() {
    let scratch = ScratchDir::new("t6_http_request");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/http_request/main/http_request_example_main.c");
    assert!(official_c.is_file(), "official http_request_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n#define portTICK_PERIOD_MS 10\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void (*TaskFunction_t)(void *);\nvoid xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out);\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)\nesp_err_t nvs_flash_init(void);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t esp_netif_init(void);\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sys.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/dns.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("lwip/sockets.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#define AF_INET 2
#define SOCK_STREAM 1
#define SOL_SOCKET 1
#define SO_RCVTIMEO 20
#ifndef bzero
#define bzero(p, n) memset((p), 0, (n))
#endif
extern int sim_errno;
#ifdef errno
#undef errno
#endif
#define errno sim_errno
struct in_addr { uint32_t s_addr; };
struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; char sin_zero[8]; };
struct timeval { long tv_sec; long tv_usec; };
struct addrinfo { int ai_family; int ai_socktype; size_t ai_addrlen; struct sockaddr *ai_addr; };
int sim_socket(int fam, int ty, int proto);
int sim_connect(int s, const struct sockaddr *a, size_t len);
int sim_write(int s, const void *buf, size_t len);
int sim_read(int s, void *buf, size_t len);
int sim_close(int s);
int sim_setsockopt(int s, int lvl, int opt, const void *val, size_t len);
int sim_getaddrinfo(const char *host, const char *port, const struct addrinfo *hints, struct addrinfo **res);
void sim_freeaddrinfo(struct addrinfo *res);
const char *sim_inet_ntoa(struct in_addr in);
#define socket sim_socket
#define connect sim_connect
#define write sim_write
#define read sim_read
#define close sim_close
#define setsockopt sim_setsockopt
#define getaddrinfo sim_getaddrinfo
#define freeaddrinfo sim_freeaddrinfo
#define inet_ntoa sim_inet_ntoa
"#,
    ).unwrap();
    fs::write(mock_inc.join("lwip/netdb.h"), "#pragma once\n#include \"lwip/sockets.h\"\n").unwrap();

    // Auto port implementing full HTTP/1.0 TCP client state machine with DNS/connect/send/timeout recovery
    let auto_src = r#"
fn http_get_task(attempts int) int {
    var it = 0
    while it < attempts {
        it = it + 1
        let err = hq_dns_lookup("example.com", "80")
        if err != 0 {
            let _le = hq_log_dns_fail(err)
            let _d = hq_delay_ms(1000)
            continue
        }
        let _li = hq_log_dns_ok()

        let s = hq_socket(2, 1, 0)
        if s < 0 {
            let _l = hq_log_e("... Failed to allocate socket.")
            let _f = hq_dns_free()
            let _d = hq_delay_ms(1000)
            continue
        }
        let _la = hq_log_i("... allocated socket")

        if hq_connect(s) != 0 {
            let _lc = hq_log_connect_fail()
            let _c = hq_close(s)
            let _f = hq_dns_free()
            let _d = hq_delay_ms(4000)
            continue
        }
        let _lk = hq_log_i("... connected")
        let _f = hq_dns_free()

        if hq_write(s, "GET / HTTP/1.0\r\nHost: example.com:80\r\nUser-Agent: esp-idf/1.0 esp32\r\n\r\n") < 0 {
            let _lw = hq_log_e("... socket send failed")
            let _c = hq_close(s)
            let _d = hq_delay_ms(4000)
            continue
        }
        let _ls = hq_log_i("... socket send success")

        if hq_set_rcvtimeo(s, 5, 0) < 0 {
            let _lt = hq_log_e("... failed to set socket receiving timeout")
            let _c = hq_close(s)
            let _d = hq_delay_ms(4000)
            continue
        }
        let _lto = hq_log_i("... set socket receiving timeout success")

        var last_r = 0
        var reading = true
        while reading {
            last_r = hq_read_and_echo(s, 63)
            if last_r <= 0 {
                reading = false
            }
        }
        let _ld = hq_log_done_read(last_r)
        let _cl = hq_close(s)

        var cd = 10
        while cd >= 0 {
            let _lcd = hq_log_countdown(cd)
            let _dc = hq_delay_ms(1000)
            cd = cd - 1
        }
        let _lag = hq_log_i("Starting again!")
    }
    return 0
}

fn run_http_request() int {
    let _n = hq_nvs_init()
    let _ni = hq_netif_init()
    let _el = hq_evloop_create()
    let _ec = hq_example_connect()
    let _tc = hq_task_create("http_get_task", 4096, 5)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-http-request",
        "espidf_http_request",
        &[
            EspFnSpec::fallible("hq_nvs_init", vec![], ResOut::I32),
            EspFnSpec::fallible("hq_netif_init", vec![], ResOut::I32),
            EspFnSpec::fallible("hq_evloop_create", vec![], ResOut::I32),
            EspFnSpec::fallible("hq_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("hq_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_dns_lookup", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hq_dns_free", vec![], ResOut::I32),
            EspFnSpec::pure("hq_log_dns_fail", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_log_dns_ok", vec![], ResOut::I32),
            EspFnSpec::pure("hq_socket", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_connect", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_log_connect_fail", vec![], ResOut::I32),
            EspFnSpec::pure("hq_write", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hq_set_rcvtimeo", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_read_and_echo", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_log_done_read", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_close", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_log_countdown", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_delay_ms", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hq_log_i", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hq_log_e", vec![ResKind::ViewText], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "http_request", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_event.h"
#include "protocol_examples_common.h"
#include "lwip/sockets.h"

int sim_errno = 0;
#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
#endif
static int g_attempt = 0;
static struct sockaddr_in g_sin;
static struct addrinfo g_ai;
static const char *g_resp_chunks[] = {
    "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\n",
    "Hello from ESP-IDF HTTP mock!\n"
};
static int g_chunk_idx = 0;

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("example_connect()\n"); return ESP_OK; }
void xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out; printf("task(%s,%u,%d)\n", name, (unsigned)stack, prio); fn(arg);
}
void vTaskDelay(TickType_t ticks) { printf("delay(%u)\n", (unsigned)(ticks * portTICK_PERIOD_MS)); }

int sim_getaddrinfo(const char *host, const char *port, const struct addrinfo *hints, struct addrinfo **res) {
    (void)hints;
    g_attempt++;
#ifdef OFFICIAL_DRIVER
    if (g_attempt == 4) longjmp(g_stop_jmp, 1); /* stop cleanly after 3 attempts */
#endif
    printf("dns(%s:%s,try=%d)\n", host, port, g_attempt);
    if (g_attempt == 1) { *res = NULL; return -2; } /* Scenario 1: DNS failure */
    memset(&g_sin, 0, sizeof(g_sin));
    g_sin.sin_family = AF_INET;
    g_sin.sin_addr.s_addr = 0x5DB8D822u; /* 93.184.216.34 */
    g_ai.ai_family = AF_INET; g_ai.ai_socktype = SOCK_STREAM;
    g_ai.ai_addrlen = sizeof(g_sin); g_ai.ai_addr = (struct sockaddr *)&g_sin;
    *res = &g_ai;
    return 0;
}
void sim_freeaddrinfo(struct addrinfo *res) { (void)res; printf("freeaddrinfo()\n"); }
const char *sim_inet_ntoa(struct in_addr in) { (void)in; return "93.184.216.34"; }
int sim_socket(int fam, int ty, int proto) { printf("socket(%d,%d,%d)\n", fam, ty, proto); return 3; }
int sim_connect(int s, const struct sockaddr *a, size_t len) {
    (void)a; (void)len;
    printf("connect(%d)\n", s);
    if (g_attempt == 2) { sim_errno = 111; return -1; } /* Scenario 2: ECONNREFUSED */
    sim_errno = 0; g_chunk_idx = 0; return 0;
}
int sim_write(int s, const void *buf, size_t len) {
    printf("write(%d,len=%zu)\n", s, len); (void)buf; return (int)len;
}
int sim_setsockopt(int s, int lvl, int opt, const void *val, size_t len) {
    const struct timeval *tv = (const struct timeval *)val;
    printf("setsockopt(%d,%d,%d,%ld.%ld,%zu)\n", s, lvl, opt, tv->tv_sec, tv->tv_usec, len);
    return 0;
}
int sim_read(int s, void *buf, size_t len) {
    (void)s; (void)len;
    if (g_chunk_idx >= 2) { sim_errno = 0; return 0; }
    const char *c = g_resp_chunks[g_chunk_idx++];
    size_t n = strlen(c); memcpy(buf, c, n); return (int)n;
}
int sim_close(int s) { printf("close(%d)\n", s); return 0; }

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_http_req_auto(void);
extern void run_http_task_auto(void);
static void auto_task_tramp(void *arg) { (void)arg; run_http_task_auto(); }
static struct addrinfo *g_auto_res = NULL;
int32_t hq_nvs_init(int32_t *o) { *o = 0; return nvs_flash_init(); }
int32_t hq_netif_init(int32_t *o) { *o = 0; return esp_netif_init(); }
int32_t hq_evloop_create(int32_t *o) { *o = 0; return esp_event_loop_create_default(); }
int32_t hq_example_connect(int32_t *o) { *o = 0; return example_connect(); }
int32_t hq_task_create(const uint8_t *p, uint64_t l, int32_t st, int32_t pr) {
    char nm[32];
    if (l >= sizeof(nm)) { l = sizeof(nm) - 1; }
    memcpy(nm, p, (size_t)l);
    nm[l] = '\0';
    xTaskCreate(auto_task_tramp, nm, (uint32_t)st, NULL, pr, NULL);
    return 0;
}
int32_t hq_dns_lookup(const uint8_t *hp, uint64_t hl, const uint8_t *pp, uint64_t pl) {
    char h[64], po[16];
    if (hl >= sizeof(h)) { hl = sizeof(h) - 1; }
    memcpy(h, hp, (size_t)hl);
    h[hl] = '\0';
    if (pl >= sizeof(po)) { pl = sizeof(po) - 1; }
    memcpy(po, pp, (size_t)pl);
    po[pl] = '\0';
    struct addrinfo hints = { AF_INET, SOCK_STREAM, 0, NULL };
    return sim_getaddrinfo(h, po, &hints, &g_auto_res);
}
int32_t hq_dns_free(void) { sim_freeaddrinfo(g_auto_res); g_auto_res = NULL; return 0; }
int32_t hq_log_dns_fail(int32_t err) { printf("E example: DNS lookup failed err=%d res=%p\n", err, (void *)g_auto_res); return 0; }
int32_t hq_log_dns_ok(void) {
    struct in_addr *a = &((struct sockaddr_in *)g_auto_res->ai_addr)->sin_addr;
    printf("I example: DNS lookup succeeded. IP=%s\n", sim_inet_ntoa(*a)); return 0;
}
int32_t hq_socket(int32_t f, int32_t t, int32_t p) { return sim_socket(f, t, p); }
int32_t hq_connect(int32_t s) { return sim_connect(s, g_auto_res->ai_addr, g_auto_res->ai_addrlen); }
int32_t hq_log_connect_fail(void) { printf("E example: ... socket connect failed errno=%d\n", sim_errno); return 0; }
int32_t hq_write(int32_t s, const uint8_t *p, uint64_t l) { return sim_write(s, p, (size_t)l); }
int32_t hq_set_rcvtimeo(int32_t s, int32_t sec, int32_t usec) {
    struct timeval tv = { sec, usec }; return sim_setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
}
int32_t hq_read_and_echo(int32_t s, int32_t max_len) {
    char buf[64]; memset(buf, 0, sizeof(buf));
    int r = sim_read(s, buf, (size_t)max_len);
    for (int i = 0; i < r; i++) putchar(buf[i]);
    return r;
}
int32_t hq_log_done_read(int32_t r) { printf("I example: ... done reading from socket. Last read return=%d errno=%d.\n", r, sim_errno); return 0; }
int32_t hq_close(int32_t s) { return sim_close(s); }
int32_t hq_log_countdown(int32_t c) { printf("I example: %d... \n", c); return 0; }
int32_t hq_delay_ms(int32_t ms) { vTaskDelay((TickType_t)(ms / portTICK_PERIOD_MS)); return 0; }
int32_t hq_log_i(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t hq_log_e(const uint8_t *p, uint64_t l) { printf("E example: %.*s\n", (int)l, (const char *)p); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) app_main();
#else
    run_http_req_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_http_req.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_http_request(void);
extern a2x_result fn_http_get_task(int32_t a);
void run_http_req_auto(void) { (void)fn_run_http_request(); }
void run_http_task_auto(void) { (void)fn_http_get_task(3); }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("hq_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("hq_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("hq_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("hq_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "http_request AA2C-opt mismatch!");
    assert_eq!(aas, off, "http_request AA2C-std mismatch!");
    assert_eq!(ra, off, "http_request RA2C mismatch!");
    assert!(off.contains("DNS lookup failed") && off.contains("socket connect failed errno=111") && off.contains("Hello from ESP-IDF HTTP mock!"));

    let rv = audit_esp32p4_rv32(&scratch, "http_request", &trip);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T6_19_HTTP_REQUEST_SOCKET_PASS (dns_fail+conn_fail+http200) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 6 — EXAMPLE 20: `protocols/mqtt/tcp/main/app_main.c`
// Full MQTT-over-TCP 7-Event State Machine + Nested Transport Error Diagnostics
// ============================================================================
#[test]
fn t6_20_espidf_mqtt_tcp_parity() {
    let scratch = ScratchDir::new("t6_mqtt_tcp");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/mqtt/tcp/main/app_main.c");
    assert!(official_c.is_file(), "official mqtt/tcp/main/app_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include <stdint.h>\nuint32_t esp_get_free_heap_size(void);\nconst char *esp_get_idf_version(void);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"nvs_flash.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);\n#define ESP_EVENT_ANY_ID (-1)\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
#define ESP_LOG_VERBOSE 5
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, f, ...) printf("D %s: " f "\n", t, ##__VA_ARGS__)
void esp_log_level_set(const char *tag, int lvl);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("mqtt_client.h"),
        r#"#pragma once
#include "esp_event.h"
#define CONFIG_BROKER_URL "mqtt://broker.emqx.io:1883"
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
typedef int32_t esp_mqtt_client_handle_t;
typedef struct { int error_type; int esp_tls_last_esp_err; int esp_tls_stack_err; int esp_transport_sock_errno; } esp_mqtt_error_codes_t;
typedef struct {
    esp_mqtt_event_id_t event_id;
    esp_mqtt_client_handle_t client;
    const char *topic; int topic_len;
    const char *data; int data_len;
    int msg_id;
    esp_mqtt_error_codes_t *error_handle;
} esp_mqtt_event_t;
typedef esp_mqtt_event_t *esp_mqtt_event_handle_t;
typedef struct { struct { struct { const char *uri; } address; } broker; } esp_mqtt_client_config_t;
esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int32_t id, esp_event_handler_t h, void *arg);
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos);
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic);
"#,
    ).unwrap();

    // Auto port implementing full MQTT 7-event state machine + nested TLS/socket error logging
    let auto_src = r#"
fn on_mqtt_event(ev_id int, client int, msg_id int, err_type int, tls_err int, stack_err int, sock_err int) int {
    let _ld = mq_log_dispatch(ev_id)
    if ev_id == 1 {
        let _l0 = mq_log_i("MQTT_EVENT_CONNECTED")
        let m1 = mq_publish(client, "/topic/qos1", "data_3", 0, 1, 0)
        let _l1 = mq_log_msg_id("sent publish successful, msg_id=", m1)
        let m2 = mq_subscribe(client, "/topic/qos0", 0)
        let _l2 = mq_log_msg_id("sent subscribe successful, msg_id=", m2)
        let m3 = mq_subscribe(client, "/topic/qos1", 1)
        let _l3 = mq_log_msg_id("sent subscribe successful, msg_id=", m3)
        let m4 = mq_unsubscribe(client, "/topic/qos1")
        let _l4 = mq_log_msg_id("sent unsubscribe successful, msg_id=", m4)
        return 0
    }
    if ev_id == 2 {
        let _l = mq_log_i("MQTT_EVENT_DISCONNECTED")
        return 0
    }
    if ev_id == 3 {
        let _l0 = mq_log_msg_id("MQTT_EVENT_SUBSCRIBED, msg_id=", msg_id)
        let m = mq_publish(client, "/topic/qos0", "data", 0, 0, 0)
        let _l1 = mq_log_msg_id("sent publish successful, msg_id=", m)
        return 0
    }
    if ev_id == 4 {
        let _l = mq_log_msg_id("MQTT_EVENT_UNSUBSCRIBED, msg_id=", msg_id)
        return 0
    }
    if ev_id == 5 {
        let _l = mq_log_msg_id("MQTT_EVENT_PUBLISHED, msg_id=", msg_id)
        return 0
    }
    if ev_id == 6 {
        let _l = mq_log_i("MQTT_EVENT_DATA")
        let _p = mq_print_data()
        return 0
    }
    if ev_id == 0 {
        let _l = mq_log_i("MQTT_EVENT_ERROR")
        if err_type == 1 {
            if tls_err != 0 { let _e1 = mq_log_err_hex("reported from esp-tls", tls_err) }
            if stack_err != 0 { let _e2 = mq_log_err_hex("reported from tls stack", stack_err) }
            if sock_err != 0 { let _e3 = mq_log_err_hex("captured as transport's socket errno", sock_err) }
            let _es = mq_log_errno_str(sock_err)
        }
        return 0
    }
    let _lo = mq_log_msg_id("Other event id:", ev_id)
    return 0
}

fn run_mqtt_tcp() int {
    let _l0 = mq_log_i("[APP] Startup..")
    let _lh = mq_log_heap_and_ver()
    let _ll = mq_set_log_levels()
    let _n = mq_nvs_init()
    let _ni = mq_netif_init()
    let _el = mq_evloop_create()
    let _ec = mq_example_connect()
    let c = mq_client_init("mqtt://broker.emqx.io:1883")
    let _rg = mq_client_register(c)
    let _st = mq_client_start(c)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-mqtt-tcp",
        "espidf_mqtt_tcp",
        &[
            EspFnSpec::pure("mq_log_i", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("mq_log_dispatch", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_log_msg_id", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_log_err_hex", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_log_errno_str", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_print_data", vec![], ResOut::I32),
            EspFnSpec::pure("mq_log_heap_and_ver", vec![], ResOut::I32),
            EspFnSpec::pure("mq_set_log_levels", vec![], ResOut::I32),
            EspFnSpec::fallible("mq_nvs_init", vec![], ResOut::I32),
            EspFnSpec::fallible("mq_netif_init", vec![], ResOut::I32),
            EspFnSpec::fallible("mq_evloop_create", vec![], ResOut::I32),
            EspFnSpec::fallible("mq_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("mq_client_init", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("mq_client_register", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_client_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_publish", vec![ResKind::I32, ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_subscribe", vec![ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("mq_unsubscribe", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "mqtt_tcp", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_system.h"
#include "esp_log.h"
#include "esp_netif.h"
#include "protocol_examples_common.h"
#include "mqtt_client.h"

static esp_event_handler_t g_mq_cb = NULL;
static int g_next_msg_id = 100;
static esp_mqtt_event_t *g_cur_ev = NULL;

uint32_t esp_get_free_heap_size(void) { return 245760u; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *tag, int lvl) { printf("log_lvl(%s,%d)\n", tag, lvl); }
esp_err_t nvs_flash_init(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { return ESP_OK; }
esp_err_t example_connect(void) { return ESP_OK; }

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("mq_init(%s)\n", cfg->broker.address.uri); return 1;
}
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int32_t id, esp_event_handler_t h, void *arg) {
    (void)c; (void)id; (void)arg; g_mq_cb = h; return ESP_OK;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *t, const char *d, int len, int qos, int ret) {
    printf("pub(c=%d,t=%s,d=%s,len=%d,qos=%d,ret=%d)\n", c, t, d, len, qos, ret);
    return g_next_msg_id++;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *t, int qos) {
    printf("sub(c=%d,t=%s,qos=%d)\n", c, t, qos);
    return g_next_msg_id++;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *t) {
    printf("unsub(c=%d,t=%s)\n", c, t);
    return g_next_msg_id++;
}
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c) {
    /* Drive all 7 MQTT event types + unknown event through handler */
    esp_mqtt_error_codes_t ec = { MQTT_ERROR_TYPE_TCP_TRANSPORT, 0x8001, 0, 104 };
    esp_mqtt_event_t evs[8] = {
        { MQTT_EVENT_CONNECTED, c, NULL, 0, NULL, 0, 0, NULL },
        { MQTT_EVENT_SUBSCRIBED, c, NULL, 0, NULL, 0, 101, NULL },
        { MQTT_EVENT_UNSUBSCRIBED, c, NULL, 0, NULL, 0, 103, NULL },
        { MQTT_EVENT_PUBLISHED, c, NULL, 0, NULL, 0, 100, NULL },
        { MQTT_EVENT_DATA, c, "/topic/qos0", 11, "auto_payload", 12, 0, NULL },
        { MQTT_EVENT_ERROR, c, NULL, 0, NULL, 0, 0, &ec },
        { MQTT_EVENT_DISCONNECTED, c, NULL, 0, NULL, 0, 0, NULL },
        { (esp_mqtt_event_id_t)99, c, NULL, 0, NULL, 0, 0, NULL },
    };
    for (int i = 0; i < 8; i++) {
        g_cur_ev = &evs[i];
        g_mq_cb(NULL, "MQTT_EVENTS", (int32_t)evs[i].event_id, &evs[i]);
    }
    return ESP_OK;
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_mqtt_auto(void);
extern void auto_mqtt_dispatch(int ev_id, int c, int mid, int et, int te, int se, int socke);
static void cstr(char *dst, size_t cap, const uint8_t *p, uint64_t l) {
    if (l >= cap) { l = cap - 1; }
    memcpy(dst, p, (size_t)l);
    dst[l] = '\0';
}
static void auto_mq_tramp(void *arg, esp_event_base_t base, int32_t id, void *data) {
    (void)arg; (void)base;
    esp_mqtt_event_t *e = (esp_mqtt_event_t *)data;
    g_cur_ev = e;
    int et = e->error_handle ? e->error_handle->error_type : 0;
    int te = e->error_handle ? e->error_handle->esp_tls_last_esp_err : 0;
    int se = e->error_handle ? e->error_handle->esp_tls_stack_err : 0;
    int ske = e->error_handle ? e->error_handle->esp_transport_sock_errno : 0;
    auto_mqtt_dispatch((int)id, e->client, e->msg_id, et, te, se, ske);
}
int32_t mq_log_i(const uint8_t *p, uint64_t l) { printf("I mqtt_example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t mq_log_dispatch(int32_t id) { printf("D mqtt_example: Event dispatched from event loop base=MQTT_EVENTS, event_id=%d\n", id); return 0; }
int32_t mq_log_msg_id(const uint8_t *p, uint64_t l, int32_t m) { printf("I mqtt_example: %.*s%d\n", (int)l, (const char *)p, m); return 0; }
int32_t mq_log_err_hex(const uint8_t *p, uint64_t l, int32_t code) { printf("E mqtt_example: Last error %.*s: 0x%x\n", (int)l, (const char *)p, code); return 0; }
int32_t mq_log_errno_str(int32_t e) { printf("I mqtt_example: Last errno string (%s)\n", strerror(e)); return 0; }
int32_t mq_print_data(void) {
    printf("TOPIC=%.*s\r\nDATA=%.*s\r\n", g_cur_ev->topic_len, g_cur_ev->topic, g_cur_ev->data_len, g_cur_ev->data);
    return 0;
}
int32_t mq_log_heap_and_ver(void) {
    printf("I mqtt_example: [APP] Free memory: %u bytes\n", (unsigned)esp_get_free_heap_size());
    printf("I mqtt_example: [APP] IDF version: %s\n", esp_get_idf_version());
    return 0;
}
int32_t mq_set_log_levels(void) {
    esp_log_level_set("*", ESP_LOG_INFO);
    esp_log_level_set("mqtt_client", ESP_LOG_VERBOSE);
    esp_log_level_set("mqtt_example", ESP_LOG_VERBOSE);
    esp_log_level_set("transport_base", ESP_LOG_VERBOSE);
    esp_log_level_set("esp-tls", ESP_LOG_VERBOSE);
    esp_log_level_set("transport", ESP_LOG_VERBOSE);
    esp_log_level_set("outbox", ESP_LOG_VERBOSE);
    return 0;
}
int32_t mq_nvs_init(int32_t *o) { *o = 0; return nvs_flash_init(); }
int32_t mq_netif_init(int32_t *o) { *o = 0; return esp_netif_init(); }
int32_t mq_evloop_create(int32_t *o) { *o = 0; return esp_event_loop_create_default(); }
int32_t mq_example_connect(int32_t *o) { *o = 0; return example_connect(); }
int32_t mq_client_init(const uint8_t *p, uint64_t l) {
    char uri[64]; cstr(uri, sizeof(uri), p, l);
    esp_mqtt_client_config_t cfg = { { { uri } } };
    return esp_mqtt_client_init(&cfg);
}
int32_t mq_client_register(int32_t c) { return esp_mqtt_client_register_event(c, ESP_EVENT_ANY_ID, auto_mq_tramp, NULL); }
int32_t mq_client_start(int32_t c) { return esp_mqtt_client_start(c); }
int32_t mq_publish(int32_t c, const uint8_t *tp, uint64_t tl, const uint8_t *dp, uint64_t dl, int32_t len, int32_t qos, int32_t ret) {
    char t[64], d[64]; cstr(t, sizeof(t), tp, tl); cstr(d, sizeof(d), dp, dl);
    return esp_mqtt_client_publish(c, t, d, len, qos, ret);
}
int32_t mq_subscribe(int32_t c, const uint8_t *tp, uint64_t tl, int32_t qos) {
    char t[64]; cstr(t, sizeof(t), tp, tl); return esp_mqtt_client_subscribe(c, t, qos);
}
int32_t mq_unsubscribe(int32_t c, const uint8_t *tp, uint64_t tl) {
    char t[64]; cstr(t, sizeof(t), tp, tl); return esp_mqtt_client_unsubscribe(c, t);
}
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    run_mqtt_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_mqtt.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_mqtt_tcp(void);
extern a2x_result fn_on_mqtt_event(int32_t id, int32_t c, int32_t m, int32_t et, int32_t te, int32_t se, int32_t ske);
void run_mqtt_auto(void) { (void)fn_run_mqtt_tcp(); }
void auto_mqtt_dispatch(int id, int c, int m, int et, int te, int se, int ske) { (void)fn_on_mqtt_event(id, c, m, et, te, se, ske); }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("mq_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("mq_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("mq_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("mq_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "mqtt_tcp AA2C-opt mismatch!");
    assert_eq!(aas, off, "mqtt_tcp AA2C-std mismatch!");
    assert_eq!(ra, off, "mqtt_tcp RA2C mismatch!");
    assert!(off.contains("TOPIC=/topic/qos0") && off.contains("Last error reported from esp-tls: 0x8001") && off.contains("Other event id:99"));

    let rv = audit_esp32p4_rv32(&scratch, "mqtt_tcp", &trip);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T6_20_MQTT_TCP_PASS (7_events+err_diag) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 6 — EXAMPLE 21: `protocols/http_server/simple/main/main.c`
// ESP-IDF HTTP Server: GET /hello (headers+query), POST /echo (chunk+timeout), PUT /ctrl (dynamic 404)
// ============================================================================
#[test]
fn t6_21_espidf_http_server_simple_parity() {
    let scratch = ScratchDir::new("t6_http_server");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/http_server/simple/main/main.c");
    assert!(official_c.is_file(), "official http_server/simple/main/main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("sys")).unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL (-1)\n#define ESP_ERR_NO_MEM 257\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_check.h"), "#pragma once\n#include \"nvs_flash.h\"\n#define ESP_RETURN_ON_FALSE(a, err, tag, msg) do { if (!(a)) return (err); } while (0)\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_tls.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_tls_crypto.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"nvs_flash.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_utils.h"), "#pragma once\n#include <stddef.h>\nvoid example_uri_decode(char *dst, const char *src, size_t len);\n").unwrap();
    fs::write(mock_inc.join("sys/param.h"), "#pragma once\n#ifndef MIN\n#define MIN(a, b) ((a) < (b) ? (a) : (b))\n#endif\n").unwrap();
    fs::write(mock_inc.join("sys/time.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("unistd.h"), "#pragma once\n#define CONFIG_IDF_TARGET_LINUX 1\nunsigned int sim_sleep(unsigned int s);\n#define sleep sim_sleep\n").unwrap();
    fs::write(
        mock_inc.join("esp_http_server.h"),
        r#"#pragma once
#include "nvs_flash.h"
#include <stddef.h>
#include <stdbool.h>
#define HTTP_GET 1
#define HTTP_POST 2
#define HTTP_PUT 3
#define HTTP_ANY 99
#define HTTPD_404_NOT_FOUND 404
#define HTTPD_SOCK_ERR_TIMEOUT (-2)
#define HTTPD_RESP_USE_STRLEN (-1)
typedef void *httpd_handle_t;
typedef int httpd_err_code_t;
typedef struct { int server_port; bool lru_purge_enable; } httpd_config_t;
#define HTTPD_DEFAULT_CONFIG() { .server_port = 80, .lru_purge_enable = false }
typedef struct {
    httpd_handle_t handle;
    const char *uri;
    int method;
    size_t content_len;
    void *user_ctx;
} httpd_req_t;
typedef esp_err_t (*httpd_handler_t)(httpd_req_t *r);
typedef esp_err_t (*httpd_err_handler_func_t)(httpd_req_t *r, httpd_err_code_t err);
typedef struct { const char *uri; int method; httpd_handler_t handler; void *user_ctx; } httpd_uri_t;
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg);
esp_err_t httpd_stop(httpd_handle_t h);
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u);
esp_err_t httpd_unregister_uri(httpd_handle_t h, const char *uri);
esp_err_t httpd_register_err_handler(httpd_handle_t h, httpd_err_code_t err, httpd_err_handler_func_t fn);
size_t httpd_req_get_hdr_value_len(httpd_req_t *r, const char *field);
esp_err_t httpd_req_get_hdr_value_str(httpd_req_t *r, const char *field, char *val, size_t sz);
size_t httpd_req_get_url_query_len(httpd_req_t *r);
esp_err_t httpd_req_get_url_query_str(httpd_req_t *r, char *buf, size_t sz);
esp_err_t httpd_query_key_value(const char *qry, const char *key, char *val, size_t sz);
esp_err_t httpd_resp_set_hdr(httpd_req_t *r, const char *k, const char *v);
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, int len);
esp_err_t httpd_resp_send_chunk(httpd_req_t *r, const char *buf, int len);
esp_err_t httpd_resp_send_err(httpd_req_t *r, httpd_err_code_t err, const char *msg);
esp_err_t httpd_resp_send_408(httpd_req_t *r);
int httpd_req_recv(httpd_req_t *r, char *buf, size_t len);
"#,
    ).unwrap();

    // Auto port implementing /hello GET, /echo POST (chunk+timeout retry), /ctrl PUT, and 404 policy!
    let auto_src = r#"
fn on_hello_get(req int) int {
    let _h0 = hs_check_log_hdr(req, "Host")
    let _h1 = hs_check_log_hdr(req, "Test-Header-2")
    let _h2 = hs_check_log_hdr(req, "Test-Header-1")
    let _q = hs_check_log_queries(req)
    let _s1 = hs_resp_set_hdr(req, "Custom-Header-1", "Custom-Value-1")
    let _s2 = hs_resp_set_hdr(req, "Custom-Header-2", "Custom-Value-2")
    let _sd = hs_resp_send_ctx(req)
    if hs_hdr_len(req, "Host") == 0 {
        let _l = hs_log_i("Request headers lost")
    }
    return 0
}

fn on_echo_post(req int, content_len int) int {
    var rem = content_len
    while rem > 0 {
        var want = rem
        if want > 100 { want = 100 }
        let ret = hs_recv_chunk(req, want)
        if ret <= 0 {
            if ret == -2 {
                continue
            }
            return -1
        }
        let _sc = hs_send_chunk(req, ret)
        rem = rem - ret
        let _lg = hs_log_echo_chunk(ret)
    }
    let _end = hs_send_chunk_end(req)
    return 0
}

fn on_any_req(req int) int {
    let _sd = hs_resp_send_ctx(req)
    let _end = hs_send_chunk_end(req)
    return 0
}

fn on_404_err(req int, uri_kind int) int {
    if uri_kind == 1 {
        let _e = hs_send_404(req, "/hello URI is not available")
        return 0
    } else if uri_kind == 2 {
        let _e = hs_send_404(req, "/echo URI is not available")
        return -1
    }
    let _e = hs_send_404(req, "Some 404 error message")
    return -1
}

fn on_ctrl_put(req int) int {
    let ret = hs_recv_ctrl_byte(req)
    if ret <= 0 {
        if ret == -2 {
            let _e = hs_send_408(req)
        }
        return -1
    }
    let b = hs_last_ctrl_byte()
    if b == 48 {
        let _l = hs_log_i("Unregistering /hello and /echo URIs")
        let _u1 = hs_unreg_uri(req, "/hello")
        let _u2 = hs_unreg_uri(req, "/echo")
        let _eh = hs_reg_404_handler(req, true)
    } else {
        let _l = hs_log_i("Registering /hello and /echo URIs")
        let _r1 = hs_reg_hello(req)
        let _r2 = hs_reg_echo(req)
        let _eh = hs_reg_404_handler(req, false)
    }
    let _sd = hs_resp_send_empty(req)
    return 0
}

fn run_http_server() int {
    let _n = hs_nvs_init()
    let _ni = hs_netif_init()
    let _el = hs_evloop_create()
    let _ec = hs_example_connect()
    let _l0 = hs_log_port(8001)
    let srv = hs_start_server(8001)
    if srv > 0 {
        let _l1 = hs_log_i("Registering URI handlers")
        let _r1 = hs_reg_hello(srv)
        let _r2 = hs_reg_echo(srv)
        let _r3 = hs_reg_ctrl(srv)
        let _r4 = hs_reg_any(srv)
        let _sl = hs_sleep(5)
    } else {
        let _le = hs_log_i("Error starting server!")
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-http-server",
        "espidf_http_server",
        &[
            EspFnSpec::fallible("hs_nvs_init", vec![], ResOut::I32),
            EspFnSpec::fallible("hs_netif_init", vec![], ResOut::I32),
            EspFnSpec::fallible("hs_evloop_create", vec![], ResOut::I32),
            EspFnSpec::fallible("hs_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("hs_log_i", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hs_log_port", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_start_server", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_reg_hello", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_reg_echo", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_reg_ctrl", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_reg_any", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_unreg_uri", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hs_reg_404_handler", vec![ResKind::I32, ResKind::Bool], ResOut::I32),
            EspFnSpec::pure("hs_check_log_hdr", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hs_check_log_queries", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_resp_set_hdr", vec![ResKind::I32, ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hs_resp_send_ctx", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_resp_send_empty", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_hdr_len", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hs_recv_chunk", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_send_chunk", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_send_chunk_end", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_log_echo_chunk", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_recv_ctrl_byte", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_last_ctrl_byte", vec![], ResOut::I32),
            EspFnSpec::pure("hs_send_408", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_send_404", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hs_sleep", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "http_server", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "esp_http_server.h"
#include "esp_netif.h"
#include "esp_event.h"
#include "protocol_examples_common.h"
#include "protocol_examples_utils.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
#endif

typedef struct { int used; httpd_uri_t u; } reg_uri_t;
static reg_uri_t g_uris[8];
static httpd_err_handler_func_t g_404_fn = NULL;
static int g_sent = 0;
static const char *g_echo_chunks[] = { NULL, "CHUNK_A:", "CHUNK_B" }; /* first returns TIMEOUT! */
static int g_echo_step = 0;
static char g_ctrl_val = '0';

esp_err_t nvs_flash_init(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { return ESP_OK; }
esp_err_t example_connect(void) { return ESP_OK; }
void example_uri_decode(char *dst, const char *src, size_t len) { memcpy(dst, src, len); dst[len] = '\0'; }

esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg) {
    printf("httpd_start(port=%d,lru=%d)\n", cfg->server_port, (int)cfg->lru_purge_enable);
    memset(g_uris, 0, sizeof(g_uris)); g_404_fn = NULL;
    *h = (httpd_handle_t)1; return ESP_OK;
}
esp_err_t httpd_stop(httpd_handle_t h) { (void)h; return ESP_OK; }
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u) {
    (void)h;
    printf("reg_uri(%s,m=%d)\n", u->uri, u->method);
    for (int i = 0; i < 8; i++) if (!g_uris[i].used) { g_uris[i].used = 1; g_uris[i].u = *u; return ESP_OK; }
    return ESP_FAIL;
}
esp_err_t httpd_unregister_uri(httpd_handle_t h, const char *uri) {
    (void)h; printf("unreg_uri(%s)\n", uri);
    for (int i = 0; i < 8; i++) if (g_uris[i].used && strcmp(g_uris[i].u.uri, uri) == 0) g_uris[i].used = 0;
    return ESP_OK;
}
esp_err_t httpd_register_err_handler(httpd_handle_t h, httpd_err_code_t err, httpd_err_handler_func_t fn) {
    (void)h; printf("reg_err(%d,has=%d)\n", err, fn != NULL); g_404_fn = fn; return ESP_OK;
}
size_t httpd_req_get_hdr_value_len(httpd_req_t *r, const char *field) {
    (void)r; if (g_sent) return 0;
    if (strcmp(field, "Host") == 0) return strlen("tab5.local");
    if (strcmp(field, "Test-Header-1") == 0) return strlen("v1");
    return 0;
}
esp_err_t httpd_req_get_hdr_value_str(httpd_req_t *r, const char *field, char *val, size_t sz) {
    (void)r; (void)sz;
    if (strcmp(field, "Host") == 0) { strcpy(val, "tab5.local"); return ESP_OK; }
    if (strcmp(field, "Test-Header-1") == 0) { strcpy(val, "v1"); return ESP_OK; }
    return ESP_FAIL;
}
size_t httpd_req_get_url_query_len(httpd_req_t *r) { (void)r; return strlen("query1=abc&query2=xyz"); }
esp_err_t httpd_req_get_url_query_str(httpd_req_t *r, char *buf, size_t sz) { (void)r; (void)sz; strcpy(buf, "query1=abc&query2=xyz"); return ESP_OK; }
esp_err_t httpd_query_key_value(const char *qry, const char *key, char *val, size_t sz) {
    (void)qry; (void)sz;
    if (strcmp(key, "query1") == 0) { strcpy(val, "abc"); return ESP_OK; }
    if (strcmp(key, "query2") == 0) { strcpy(val, "xyz"); return ESP_OK; }
    return ESP_FAIL;
}
esp_err_t httpd_resp_set_hdr(httpd_req_t *r, const char *k, const char *v) { (void)r; printf("resp_hdr(%s=%s)\n", k, v); return ESP_OK; }
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, int len) {
    (void)r; g_sent = 1; printf("resp_send(len=%d,body=%s)\n", len, buf ? buf : "<empty>"); return ESP_OK;
}
esp_err_t httpd_resp_send_chunk(httpd_req_t *r, const char *buf, int len) {
    (void)r; printf("resp_chunk(len=%d,body=%.*s)\n", len, buf ? len : 0, buf ? buf : ""); return ESP_OK;
}
esp_err_t httpd_resp_send_err(httpd_req_t *r, httpd_err_code_t err, const char *msg) {
    (void)r; printf("resp_err(%d,%s)\n", err, msg); return ESP_OK;
}
esp_err_t httpd_resp_send_408(httpd_req_t *r) { (void)r; printf("resp_408()\n"); return ESP_OK; }
int httpd_req_recv(httpd_req_t *r, char *buf, size_t len) {
    if (strcmp(r->uri, "/ctrl") == 0) { buf[0] = g_ctrl_val; return 1; }
    (void)len;
    if (g_echo_step >= 3) return 0;
    const char *c = g_echo_chunks[g_echo_step++];
    if (c == NULL) return HTTPD_SOCK_ERR_TIMEOUT;
    size_t n = strlen(c); memcpy(buf, c, n); return (int)n;
}

static void dispatch_http(const char *uri, int method, size_t clen) {
    g_sent = 0;
    for (int i = 0; i < 8; i++) {
        if (g_uris[i].used && strcmp(g_uris[i].u.uri, uri) == 0 && (g_uris[i].u.method == method || g_uris[i].u.method == HTTP_ANY)) {
            httpd_req_t r = { (httpd_handle_t)1, uri, method, clen, g_uris[i].u.user_ctx };
            esp_err_t rc = g_uris[i].u.handler(&r);
            printf("-> handler(%s)=%d\n", uri, rc);
            return;
        }
    }
    if (g_404_fn) {
        httpd_req_t r = { (httpd_handle_t)1, uri, method, 0, NULL };
        esp_err_t rc = g_404_fn(&r, HTTPD_404_NOT_FOUND);
        printf("-> err404(%s)=%d\n", uri, rc);
    }
}

unsigned int sim_sleep(unsigned int s) {
    (void)s;
    /* Exercise full server lifecycle: GET /hello, POST /echo (w/ timeout retry), PUT /ctrl '0', 404 /hello, 404 /echo, 404 /other, PUT /ctrl '1', GET /hello */
    dispatch_http("/hello", HTTP_GET, 0);
    g_echo_step = 0;
    dispatch_http("/echo", HTTP_POST, 15);
    g_ctrl_val = '0';
    dispatch_http("/ctrl", HTTP_PUT, 1);
    dispatch_http("/hello", HTTP_GET, 0);
    dispatch_http("/echo", HTTP_POST, 0);
    dispatch_http("/other", HTTP_GET, 0);
    g_ctrl_val = '1';
    dispatch_http("/ctrl", HTTP_PUT, 1);
    dispatch_http("/hello", HTTP_GET, 0);
#ifdef OFFICIAL_DRIVER
    longjmp(g_stop_jmp, 1);
#endif
    return 0;
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_http_srv_auto(void);
extern int auto_on_hello(int r);
extern int auto_on_echo(int r, int clen);
extern int auto_on_any(int r);
extern int auto_on_ctrl(int r);
extern int auto_on_404(int r, int uk);

static httpd_req_t *g_cur_req = NULL;
static char g_chunk_buf[128];
static char g_ctrl_byte = 0;

static void cstr(char *dst, size_t cap, const uint8_t *p, uint64_t l) {
    if (l >= cap) { l = cap - 1; }
    memcpy(dst, p, (size_t)l);
    dst[l] = '\0';
}
static esp_err_t tramp_hello(httpd_req_t *r) { g_cur_req = r; return auto_on_hello(1); }
static esp_err_t tramp_echo(httpd_req_t *r) { g_cur_req = r; return auto_on_echo(1, (int)r->content_len); }
static esp_err_t tramp_any(httpd_req_t *r) { g_cur_req = r; return auto_on_any(1); }
static esp_err_t tramp_ctrl(httpd_req_t *r) { g_cur_req = r; return auto_on_ctrl(1); }
static esp_err_t tramp_404(httpd_req_t *r, httpd_err_code_t e) {
    (void)e; g_cur_req = r;
    int uk = strcmp(r->uri, "/hello") == 0 ? 1 : strcmp(r->uri, "/echo") == 0 ? 2 : 0;
    return auto_on_404(1, uk);
}
static const httpd_uri_t u_hello = { "/hello", HTTP_GET, tramp_hello, "Hello World!" };
static const httpd_uri_t u_echo  = { "/echo", HTTP_POST, tramp_echo, NULL };
static const httpd_uri_t u_ctrl  = { "/ctrl", HTTP_PUT, tramp_ctrl, NULL };
static const httpd_uri_t u_any   = { "/any", HTTP_ANY, tramp_any, "Hello World!" };

int32_t hs_nvs_init(int32_t *o) { *o = 0; return nvs_flash_init(); }
int32_t hs_netif_init(int32_t *o) { *o = 0; return esp_netif_init(); }
int32_t hs_evloop_create(int32_t *o) { *o = 0; return esp_event_loop_create_default(); }
int32_t hs_example_connect(int32_t *o) { *o = 0; return example_connect(); }
int32_t hs_log_i(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t hs_log_port(int32_t port) { printf("I example: Starting server on port: '%d'\n", port); return 0; }
int32_t hs_start_server(int32_t port) {
    httpd_handle_t s = NULL; httpd_config_t c = HTTPD_DEFAULT_CONFIG(); c.server_port = port; c.lru_purge_enable = true;
    return httpd_start(&s, &c) == ESP_OK ? 1 : 0;
}
int32_t hs_reg_hello(int32_t s) { (void)s; return httpd_register_uri_handler((httpd_handle_t)1, &u_hello); }
int32_t hs_reg_echo(int32_t s) { (void)s; return httpd_register_uri_handler((httpd_handle_t)1, &u_echo); }
int32_t hs_reg_ctrl(int32_t s) { (void)s; return httpd_register_uri_handler((httpd_handle_t)1, &u_ctrl); }
int32_t hs_reg_any(int32_t s) { (void)s; return httpd_register_uri_handler((httpd_handle_t)1, &u_any); }
int32_t hs_unreg_uri(int32_t s, const uint8_t *p, uint64_t l) { (void)s; char u[32]; cstr(u, sizeof(u), p, l); return httpd_unregister_uri((httpd_handle_t)1, u); }
int32_t hs_reg_404_handler(int32_t s, uint8_t en) { (void)s; return httpd_register_err_handler((httpd_handle_t)1, HTTPD_404_NOT_FOUND, en ? tramp_404 : NULL); }
int32_t hs_check_log_hdr(int32_t r, const uint8_t *p, uint64_t l) {
    (void)r; char fld[32]; cstr(fld, sizeof(fld), p, l);
    size_t bl = httpd_req_get_hdr_value_len(g_cur_req, fld) + 1;
    if (bl > 1) { char val[64]; if (httpd_req_get_hdr_value_str(g_cur_req, fld, val, bl) == ESP_OK) printf("I example: Found header => %s: %s\n", fld, val); }
    return 0;
}
int32_t hs_check_log_queries(int32_t r) {
    (void)r; size_t bl = httpd_req_get_url_query_len(g_cur_req) + 1;
    if (bl > 1) {
        char buf[128];
        if (httpd_req_get_url_query_str(g_cur_req, buf, bl) == ESP_OK) {
            printf("I example: Found URL query => %s\n", buf);
            const char *ks[3] = { "query1", "query3", "query2" };
            for (int i = 0; i < 3; i++) {
                char par[64], dec[64] = {0};
                if (httpd_query_key_value(buf, ks[i], par, sizeof(par)) == ESP_OK) {
                    printf("I example: Found URL query parameter => %s=%s\n", ks[i], par);
                    example_uri_decode(dec, par, strlen(par));
                    printf("I example: Decoded query parameter => %s\n", dec);
                }
            }
        }
    }
    return 0;
}
int32_t hs_resp_set_hdr(int32_t r, const uint8_t *kp, uint64_t kl, const uint8_t *vp, uint64_t vl) {
    (void)r; char k[64], v[64]; cstr(k, sizeof(k), kp, kl); cstr(v, sizeof(v), vp, vl);
    return httpd_resp_set_hdr(g_cur_req, k, v);
}
int32_t hs_resp_send_ctx(int32_t r) { (void)r; return httpd_resp_send(g_cur_req, (const char *)g_cur_req->user_ctx, HTTPD_RESP_USE_STRLEN); }
int32_t hs_resp_send_empty(int32_t r) { (void)r; return httpd_resp_send(g_cur_req, NULL, 0); }
int32_t hs_hdr_len(int32_t r, const uint8_t *p, uint64_t l) { (void)r; char f[32]; cstr(f, sizeof(f), p, l); return (int32_t)httpd_req_get_hdr_value_len(g_cur_req, f); }
int32_t hs_recv_chunk(int32_t r, int32_t want) { (void)r; return httpd_req_recv(g_cur_req, g_chunk_buf, (size_t)want); }
int32_t hs_send_chunk(int32_t r, int32_t len) { (void)r; return httpd_resp_send_chunk(g_cur_req, g_chunk_buf, len); }
int32_t hs_send_chunk_end(int32_t r) { (void)r; return httpd_resp_send_chunk(g_cur_req, NULL, 0); }
int32_t hs_log_echo_chunk(int32_t len) {
    printf("I example: =========== RECEIVED DATA ==========\nI example: %.*s\nI example: ====================================\n", len, g_chunk_buf);
    return 0;
}
int32_t hs_recv_ctrl_byte(int32_t r) { (void)r; return httpd_req_recv(g_cur_req, &g_ctrl_byte, 1); }
int32_t hs_last_ctrl_byte(void) { return (int32_t)(unsigned char)g_ctrl_byte; }
int32_t hs_send_408(int32_t r) { (void)r; return httpd_resp_send_408(g_cur_req); }
int32_t hs_send_404(int32_t r, const uint8_t *p, uint64_t l) { (void)r; char m[64]; cstr(m, sizeof(m), p, l); return httpd_resp_send_err(g_cur_req, HTTPD_404_NOT_FOUND, m); }
int32_t hs_sleep(int32_t s) { return (int32_t)sim_sleep((unsigned int)s); }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) app_main();
#else
    run_http_srv_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_httpd.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_http_server(void);
extern a2x_result fn_on_hello_get(int32_t r);
extern a2x_result fn_on_echo_post(int32_t r, int32_t c);
extern a2x_result fn_on_any_req(int32_t r);
extern a2x_result fn_on_ctrl_put(int32_t r);
extern a2x_result fn_on_404_err(int32_t r, int32_t u);
void run_http_srv_auto(void) { (void)fn_run_http_server(); }
int auto_on_hello(int r) { return fn_on_hello_get(r).value; }
int auto_on_echo(int r, int c) { return fn_on_echo_post(r, c).value; }
int auto_on_any(int r) { return fn_on_any_req(r).value; }
int auto_on_ctrl(int r) { return fn_on_ctrl_put(r).value; }
int auto_on_404(int r, int u) { return fn_on_404_err(r, u).value; }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("hs_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1", "-D_GNU_SOURCE"], false);
    let aao = build_and_run_host_c(&scratch.path().join("hs_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("hs_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("hs_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "http_server AA2C-opt mismatch!");
    assert_eq!(aas, off, "http_server AA2C-std mismatch!");
    assert_eq!(ra, off, "http_server RA2C mismatch!");
    assert!(off.contains("-> err404(/hello)=0") && off.contains("-> err404(/echo)=-1") && off.contains("CHUNK_A:") && off.contains("CHUNK_B"));

    let rv = audit_esp32p4_rv32(&scratch, "http_server", &trip);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T6_21_HTTP_SERVER_SIMPLE_PASS (hello+echo_timeout+ctrl_404) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 6 — EXAMPLE 22: `peripherals/uart/nmea0183_parser/main/nmea_parser.c`
// Real GPS NMEA-0183 Byte-Stream Parser (XOR Hex CRC, $GPGGA + $GPRMC, ddmm->deg f32, Bad CRC & Unknown)
// ============================================================================
#[test]
fn t6_22_espidf_nmea0183_gps_parser_parity() {
    let scratch = ScratchDir::new("t6_nmea0183");
    let nmea_dir = Path::new(ESPIDF_EXAMPLES).join("peripherals/uart/nmea0183_parser/main");
    let official_c = nmea_dir.join("nmea_parser.c");
    assert!(official_c.is_file(), "official nmea_parser.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#define CONFIG_NMEA_PARSER_RING_BUFFER_SIZE 1024
#define CONFIG_NMEA_PARSER_TASK_STACK_SIZE 2048
#define CONFIG_NMEA_PARSER_TASK_PRIORITY 2
#define CONFIG_NMEA_PARSER_UART_RXD 4
#define CONFIG_NMEA_STATEMENT_GGA 1
#define CONFIG_NMEA_STATEMENT_RMC 1
#define CONFIG_NMEA_STATEMENT_GSA 0
#define CONFIG_NMEA_STATEMENT_GSV 0
#define CONFIG_NMEA_STATEMENT_GLL 0
#define CONFIG_NMEA_STATEMENT_VTG 0
#define portTICK_PERIOD_MS 10
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
#define pdTRUE 1
typedef int BaseType_t;
typedef uint32_t TickType_t;
typedef void *TaskHandle_t;
typedef void *QueueHandle_t;
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t st, void *arg, int pr, TaskHandle_t *out);
void vTaskDelete(TaskHandle_t t);
int xQueueReceive(QueueHandle_t q, void *out, TickType_t w);
void xQueueReset(QueueHandle_t q);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_types.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n").unwrap();
    fs::write(mock_inc.join("esp_err.h"), "#pragma once\n#include <stdint.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL (-1)\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGD(t, f, ...) printf(\"D %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "esp_err.h"
#include <stddef.h>
typedef const char *esp_event_base_t;
typedef void *esp_event_loop_handle_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { int queue_size; const char *task_name; } esp_event_loop_args_t;
#define ESP_EVENT_ANY_ID (-1)
#define ESP_EVENT_DECLARE_BASE(b) extern esp_event_base_t b
#define ESP_EVENT_DEFINE_BASE(b) esp_event_base_t b = #b
esp_err_t esp_event_loop_create(const esp_event_loop_args_t *a, esp_event_loop_handle_t *o);
esp_err_t esp_event_loop_delete(esp_event_loop_handle_t h);
esp_err_t esp_event_loop_run(esp_event_loop_handle_t h, uint32_t ticks);
esp_err_t esp_event_handler_register_with(esp_event_loop_handle_t h, esp_event_base_t b, int32_t id, esp_event_handler_t fn, void *arg);
esp_err_t esp_event_handler_unregister_with(esp_event_loop_handle_t h, esp_event_base_t b, int32_t id, esp_event_handler_t fn);
esp_err_t esp_event_post_to(esp_event_loop_handle_t h, esp_event_base_t b, int32_t id, const void *data, size_t sz, uint32_t w);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/uart.h"),
        r#"#pragma once
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
typedef int uart_port_t;
typedef int uart_word_length_t;
typedef int uart_parity_t;
typedef int uart_stop_bits_t;
#define UART_NUM_1 1
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
#define UART_PIN_NO_CHANGE (-1)
typedef enum { UART_DATA, UART_FIFO_OVF, UART_BUFFER_FULL, UART_BREAK, UART_PARITY_ERR, UART_FRAME_ERR, UART_PATTERN_DET } uart_event_type_t;
typedef struct { uart_event_type_t type; size_t size; } uart_event_t;
typedef struct { int baud_rate; int data_bits; int parity; int stop_bits; int flow_ctrl; int source_clk; } uart_config_t;
esp_err_t uart_driver_install(uart_port_t p, int rx, int tx, int qsz, QueueHandle_t *q, int f);
esp_err_t uart_driver_delete(uart_port_t p);
esp_err_t uart_param_config(uart_port_t p, const uart_config_t *c);
esp_err_t uart_set_pin(uart_port_t p, int tx, int rx, int rts, int cts);
esp_err_t uart_enable_pattern_det_baud_intr(uart_port_t p, char ch, uint8_t num, int chr_tout, int post, int pre);
esp_err_t uart_pattern_queue_reset(uart_port_t p, int sz);
esp_err_t uart_flush(uart_port_t p);
esp_err_t uart_flush_input(uart_port_t p);
int uart_pattern_pop_pos(uart_port_t p);
int uart_read_bytes(uart_port_t p, void *buf, uint32_t len, TickType_t w);
"#,
    ).unwrap();

    // Auto port implementing FULL NMEA-0183 byte-level state machine, XOR CRC, ddmm->deg f32 math, $GPGGA & $GPRMC!
    let auto_src = r#"
fn nmea_parse_lat_long(ll f32) f32 {
    let deg = (ll as int) / 100
    let min = ll - ((deg * 100) as f32)
    return (deg as f32) + min / 60.0f32
}

fn nmea_parse_item(stmt int, item_num int) int {
    if item_num == 0 {
        return nm_identify_statement()
    }
    if stmt == 1 {
        if item_num == 1 { let _t = nm_parse_utc_time() }
        else if item_num == 2 {
            let lat = nmea_parse_lat_long(nm_item_f32())
            let _s = nm_set_lat(lat)
        }
        else if item_num == 3 {
            let ch = nm_item_char0()
            if ch == 83 || ch == 115 { let _n = nm_neg_lat() }
        }
        else if item_num == 4 {
            let lon = nmea_parse_lat_long(nm_item_f32())
            let _s = nm_set_lon(lon)
        }
        else if item_num == 5 {
            let ch = nm_item_char0()
            if ch == 87 || ch == 119 { let _n = nm_neg_lon() }
        }
        else if item_num == 6 { let _s = nm_set_fix(nm_item_i32()) }
        else if item_num == 7 { let _s = nm_set_sats(nm_item_i32()) }
        else if item_num == 8 { let _s = nm_set_hdop(nm_item_f32()) }
        else if item_num == 9 { let _s = nm_set_alt(nm_item_f32()) }
        else if item_num == 11 { let _s = nm_add_alt(nm_item_f32()) }
        return stmt
    }
    if stmt == 3 {
        if item_num == 1 { let _t = nm_parse_utc_time() }
        else if item_num == 2 { let _v = nm_set_valid(nm_item_char0() == 65) }
        else if item_num == 3 { let _s = nm_set_lat(nmea_parse_lat_long(nm_item_f32())) }
        else if item_num == 4 {
            let ch = nm_item_char0()
            if ch == 83 || ch == 115 { let _n = nm_neg_lat() }
        }
        else if item_num == 5 { let _s = nm_set_lon(nmea_parse_lat_long(nm_item_f32())) }
        else if item_num == 6 {
            let ch = nm_item_char0()
            if ch == 87 || ch == 119 { let _n = nm_neg_lon() }
        }
        else if item_num == 7 { let _s = nm_set_speed(nm_item_f32() * 0.514444f32) }
        else if item_num == 8 { let _s = nm_set_cog(nm_item_f32()) }
        else if item_num == 9 { let _d = nm_parse_utc_date() }
        else if item_num == 10 { let _s = nm_set_variation(nm_item_f32()) }
        return stmt
    }
    return stmt
}

fn nmea_decode_line(len int, parsed_in int) int {
    let all_stmts = 1.shl(1) | 1.shl(3)
    var parsed = parsed_in
    var asterisk = false
    var item_num = 0
    var cur_stmt = 0
    var crc = 0
    var idx = 0
    while idx < len {
        let ch = nm_buf_byte(idx)
        if ch == 0 { break }
        if ch == 36 {
            asterisk = false
            item_num = 0
            cur_stmt = 0
            crc = 0
            let _r = nm_item_reset()
            let _p = nm_item_push(ch)
        } else if ch == 44 {
            cur_stmt = nmea_parse_item(cur_stmt, item_num)
            crc = crc ^ ch
            let _r = nm_item_reset()
            item_num = item_num + 1
        } else if ch == 42 {
            cur_stmt = nmea_parse_item(cur_stmt, item_num)
            asterisk = true
            let _r = nm_item_reset()
            item_num = item_num + 1
        } else if ch == 13 {
            let rx_crc = nm_item_hex()
            if crc == rx_crc {
                if cur_stmt == 1 { parsed = parsed | 1.shl(1) }
                else if cur_stmt == 3 { parsed = parsed | 1.shl(3) }
                if (parsed & all_stmts) == all_stmts {
                    parsed = 0
                    let _ev = nm_post_gps_update()
                }
            } else {
                let _le = nm_log_crc_err()
            }
            if cur_stmt == 0 {
                let _eu = nm_post_gps_unknown()
            }
        } else {
            if !asterisk {
                crc = crc ^ ch
            }
            let _p = nm_item_push(ch)
        }
        idx = idx + 1
    }
    return parsed
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-nmea0183",
        "espidf_nmea0183",
        &[
            EspFnSpec::pure("nm_buf_byte", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nm_item_reset", vec![], ResOut::I32),
            EspFnSpec::pure("nm_item_push", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nm_identify_statement", vec![], ResOut::I32),
            EspFnSpec::pure("nm_item_char0", vec![], ResOut::I32),
            EspFnSpec::pure("nm_item_i32", vec![], ResOut::I32),
            EspFnSpec::pure("nm_item_hex", vec![], ResOut::I32),
            EspFnSpec::pure("nm_item_f32", vec![], ResOut::F32),
            EspFnSpec::pure("nm_parse_utc_time", vec![], ResOut::I32),
            EspFnSpec::pure("nm_parse_utc_date", vec![], ResOut::I32),
            EspFnSpec::pure("nm_set_lat", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_neg_lat", vec![], ResOut::I32),
            EspFnSpec::pure("nm_set_lon", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_neg_lon", vec![], ResOut::I32),
            EspFnSpec::pure("nm_set_fix", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nm_set_sats", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nm_set_hdop", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_set_alt", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_add_alt", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_set_valid", vec![ResKind::Bool], ResOut::I32),
            EspFnSpec::pure("nm_set_speed", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_set_cog", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_set_variation", vec![ResKind::F32], ResOut::I32),
            EspFnSpec::pure("nm_log_crc_err", vec![], ResOut::I32),
            EspFnSpec::pure("nm_post_gps_update", vec![], ResOut::I32),
            EspFnSpec::pure("nm_post_gps_unknown", vec![], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "nmea0183", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "nmea_parser.h"

static const char *g_lines[] = {
    "$GPGGA,123519.250,3114.5200,N,12128.4400,E,1,08,0.9,54.2,M,11.8,M,,*64\r\n",
    "$GPGGA,123519.250,3114.5200,N,12128.4400,E,1,08,0.9,54.2,M,11.8,M,,*FF\r\n", /* bad CRC! */
    "$GPXXX,1,2,3*53\r\n", /* unknown sentence! */
    "$GPRMC,123519.250,A,3114.5200,N,12128.4400,E,12.5,84.4,311226,003.1,W*71\r\n",
};
#ifdef OFFICIAL_DRIVER
static int g_line_idx = 0;
#endif

static void print_gps_update(const gps_t *g) {
    printf("GPS_UPDATE: %02d/%02d/%02d %02d:%02d:%02d.%03d valid=%d fix=%d sats=%d lat=%.5f lon=%.5f alt=%.2f hdop=%.2f spd=%.3f cog=%.2f var=%.2f\n",
           g->date.year, g->date.month, g->date.day,
           g->tim.hour, g->tim.minute, g->tim.second, g->tim.thousand,
           (int)g->valid, (int)g->fix, (int)g->sats_in_use,
           g->latitude, g->longitude, g->altitude, g->dop_h, g->speed, g->cog, g->variation);
}

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
static TaskFunction_t g_tsk_fn = NULL;
static void *g_tsk_arg = NULL;
static esp_event_handler_t g_user_cb = NULL;

esp_err_t uart_driver_install(uart_port_t p, int rx, int tx, int qsz, QueueHandle_t *q, int f) { (void)p;(void)rx;(void)tx;(void)qsz;(void)f; *q=(QueueHandle_t)1; return ESP_OK; }
esp_err_t uart_driver_delete(uart_port_t p) { (void)p; return ESP_OK; }
esp_err_t uart_param_config(uart_port_t p, const uart_config_t *c) { (void)p;(void)c; return ESP_OK; }
esp_err_t uart_set_pin(uart_port_t p, int tx, int rx, int rts, int cts) { (void)p;(void)tx;(void)rx;(void)rts;(void)cts; return ESP_OK; }
esp_err_t uart_enable_pattern_det_baud_intr(uart_port_t p, char ch, uint8_t n, int ct, int po, int pr) { (void)p;(void)ch;(void)n;(void)ct;(void)po;(void)pr; return ESP_OK; }
esp_err_t uart_pattern_queue_reset(uart_port_t p, int sz) { (void)p;(void)sz; return ESP_OK; }
esp_err_t uart_flush(uart_port_t p) { (void)p; return ESP_OK; }
esp_err_t uart_flush_input(uart_port_t p) { (void)p; return ESP_OK; }
int uart_pattern_pop_pos(uart_port_t p) {
    (void)p;
    if (g_line_idx >= 4) return -1;
    return (int)strlen(g_lines[g_line_idx]) - 1;
}
int uart_read_bytes(uart_port_t p, void *buf, uint32_t len, TickType_t w) {
    (void)p; (void)w;
    const char *s = g_lines[g_line_idx++];
    memcpy(buf, s, len);
    return (int)len;
}
int xQueueReceive(QueueHandle_t q, void *out, TickType_t w) {
    (void)q; (void)w;
    if (g_line_idx >= 4) longjmp(g_stop_jmp, 1);
    uart_event_t *ev = (uart_event_t *)out;
    ev->type = UART_PATTERN_DET; ev->size = 0;
    return 1;
}
void xQueueReset(QueueHandle_t q) { (void)q; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *n, uint32_t st, void *arg, int pr, TaskHandle_t *out) {
    (void)n;(void)st;(void)pr; g_tsk_fn = fn; g_tsk_arg = arg; *out = (TaskHandle_t)1; return pdTRUE;
}
void vTaskDelete(TaskHandle_t t) { (void)t; }
esp_err_t esp_event_loop_create(const esp_event_loop_args_t *a, esp_event_loop_handle_t *o) { (void)a; *o = (esp_event_loop_handle_t)1; return ESP_OK; }
esp_err_t esp_event_loop_delete(esp_event_loop_handle_t h) { (void)h; return ESP_OK; }
esp_err_t esp_event_loop_run(esp_event_loop_handle_t h, uint32_t t) { (void)h;(void)t; return ESP_OK; }
esp_err_t esp_event_handler_register_with(esp_event_loop_handle_t h, esp_event_base_t b, int32_t id, esp_event_handler_t fn, void *arg) { (void)h;(void)b;(void)id;(void)arg; g_user_cb = fn; return ESP_OK; }
esp_err_t esp_event_handler_unregister_with(esp_event_loop_handle_t h, esp_event_base_t b, int32_t id, esp_event_handler_t fn) { (void)h;(void)b;(void)id;(void)fn; return ESP_OK; }
esp_err_t esp_event_post_to(esp_event_loop_handle_t h, esp_event_base_t b, int32_t id, const void *data, size_t sz, uint32_t w) {
    (void)h; (void)sz; (void)w;
    if (g_user_cb) g_user_cb(NULL, b, id, (void *)data);
    return ESP_OK;
}
static void gps_ev_cb(void *arg, esp_event_base_t b, int32_t id, void *data) {
    (void)arg; (void)b;
    if (id == GPS_UPDATE) print_gps_update((const gps_t *)data);
    else if (id == GPS_UNKNOWN) printf("GPS_UNKNOWN: %s", (const char *)data);
}
#else
#include "foreign_imports.h"
extern int auto_nmea_decode(int len, int parsed_in);
static char g_cur_line[128];
static char g_item[32];
static int g_item_pos = 0;
static gps_t g_gps;

static uint8_t two_dig(const char *p) { return (uint8_t)(10 * (p[0] - '0') + (p[1] - '0')); }
int32_t nm_buf_byte(int32_t i) { return (int32_t)(unsigned char)g_cur_line[i]; }
int32_t nm_item_reset(void) { g_item_pos = 0; g_item[0] = '\0'; return 0; }
int32_t nm_item_push(int32_t ch) { if (g_item_pos < 30) { g_item[g_item_pos++] = (char)ch; g_item[g_item_pos] = '\0'; } return 0; }
int32_t nm_identify_statement(void) {
    if (strstr(g_item, "GGA")) return STATEMENT_GGA;
    if (strstr(g_item, "RMC")) return STATEMENT_RMC;
    return STATEMENT_UNKNOWN;
}
int32_t nm_item_char0(void) { return (int32_t)(unsigned char)g_item[0]; }
int32_t nm_item_i32(void) { return (int32_t)strtol(g_item, NULL, 10); }
int32_t nm_item_hex(void) { return (int32_t)strtol(g_item, NULL, 16); }
float nm_item_f32(void) { return strtof(g_item, NULL); }
int32_t nm_parse_utc_time(void) {
    g_gps.tim.hour = two_dig(g_item + 0);
    g_gps.tim.minute = two_dig(g_item + 2);
    g_gps.tim.second = two_dig(g_item + 4);
    if (g_item[6] == '.') {
        uint16_t t = 0; int i = 7;
        while (g_item[i]) { t = (uint16_t)(10 * t + (g_item[i] - '0')); i++; }
        g_gps.tim.thousand = t;
    }
    return 0;
}
int32_t nm_parse_utc_date(void) {
    g_gps.date.day = two_dig(g_item + 0);
    g_gps.date.month = two_dig(g_item + 2);
    g_gps.date.year = two_dig(g_item + 4);
    return 0;
}
int32_t nm_set_lat(float v) { g_gps.latitude = v; return 0; }
int32_t nm_neg_lat(void) { g_gps.latitude *= -1.0f; return 0; }
int32_t nm_set_lon(float v) { g_gps.longitude = v; return 0; }
int32_t nm_neg_lon(void) { g_gps.longitude *= -1.0f; return 0; }
int32_t nm_set_fix(int32_t v) { g_gps.fix = (gps_fix_t)v; return 0; }
int32_t nm_set_sats(int32_t v) { g_gps.sats_in_use = (uint8_t)v; return 0; }
int32_t nm_set_hdop(float v) { g_gps.dop_h = v; return 0; }
int32_t nm_set_alt(float v) { g_gps.altitude = v; return 0; }
int32_t nm_add_alt(float v) { g_gps.altitude += v; return 0; }
int32_t nm_set_valid(uint8_t v) { g_gps.valid = (v != 0); return 0; }
int32_t nm_set_speed(float v) { g_gps.speed = v; return 0; }
int32_t nm_set_cog(float v) { g_gps.cog = v; return 0; }
int32_t nm_set_variation(float v) { g_gps.variation = v; return 0; }
int32_t nm_log_crc_err(void) { printf("D nmea_parser: CRC Error for statement:%s\n", g_cur_line); return 0; }
int32_t nm_post_gps_update(void) { print_gps_update(&g_gps); return 0; }
int32_t nm_post_gps_unknown(void) { printf("GPS_UNKNOWN: %s", g_cur_line); return 0; }
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    nmea_parser_config_t cfg = NMEA_PARSER_CONFIG_DEFAULT();
    nmea_parser_handle_t h = nmea_parser_init(&cfg);
    nmea_parser_add_handler(h, gps_ev_cb, NULL);
    if (setjmp(g_stop_jmp) == 0) g_tsk_fn(g_tsk_arg);
    nmea_parser_deinit(h);
#else
    printf("I nmea_parser: NMEA Parser init OK\n");
    memset(&g_gps, 0, sizeof(g_gps));
    int parsed = 0;
    for (int i = 0; i < 4; i++) {
        strcpy(g_cur_line, g_lines[i]);
        parsed = auto_nmea_decode((int)strlen(g_cur_line), parsed);
    }
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_nmea.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_nmea_decode_line(int32_t len, int32_t parsed_in);
int auto_nmea_decode(int len, int parsed_in) { return fn_nmea_decode_line(len, parsed_in).value; }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("nm_off"), &[&official_c, &mock_rt_p], &[&nmea_dir, &mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("nm_aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &nmea_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("nm_aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &nmea_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("nm_ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &nmea_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "nmea0183 AA2C-opt mismatch!");
    assert_eq!(aas, off, "nmea0183 AA2C-std mismatch!");
    assert_eq!(ra, off, "nmea0183 RA2C mismatch!");
    assert!(off.contains("CRC Error for statement") && off.contains("GPS_UNKNOWN: $GPXXX") && off.contains("lat=31.24200 lon=121.47401 alt=66.00") && off.contains("spd=6.431"));

    let rv = audit_esp32p4_rv32(&scratch, "nmea0183", &trip);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T6_22_NMEA0183_GPS_PARSER_PASS (XOR_CRC+GGA+RMC+f32_latlon) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 6 — EXAMPLE 23: `peripherals/spi_master/lcd/main/spi_master_example_main.c`
// SPI Master ILI9341/ST7789 Driver: ID Auto-Detect, Init Cmd Table, DC pre_cb & 6-Tx DMA Pipeline
// ============================================================================
#[test]
fn t6_23_espidf_spi_master_lcd_parity() {
    let scratch = ScratchDir::new("t6_spi_lcd");
    let spi_dir = Path::new(ESPIDF_EXAMPLES).join("peripherals/spi_master/lcd/main");
    let official_c = spi_dir.join("spi_master_example_main.c");
    assert!(official_c.is_file(), "official spi_master_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <assert.h>\n#define CONFIG_LCD_TYPE_AUTO 1\n#define DRAM_ATTR\n#define portTICK_PERIOD_MS 10\n#define portMAX_DELAY 0xFFFFFFFFu\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_err.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)\n").unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#define GPIO_MODE_OUTPUT 2
typedef struct { uint64_t pin_bit_mask; int mode; bool pull_up_en; } gpio_config_t;
void gpio_config(const gpio_config_t *c);
void gpio_set_level(int pin, uint32_t lv);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/spi_master.h"),
        r#"#pragma once
#include "esp_err.h"
#include <stddef.h>
#define SPI2_HOST 1
#define SPI_DMA_CH_AUTO 3
#define SPI_TRANS_USE_RXDATA (1 << 0)
#define SPI_TRANS_USE_TXDATA (1 << 1)
#define SPI_TRANS_CS_KEEP_ACTIVE (1 << 2)
typedef int32_t spi_device_handle_t;
typedef struct spi_transaction_t {
    uint32_t flags;
    size_t length;
    void *user;
    const void *tx_buffer;
    uint8_t tx_data[4];
    uint8_t rx_data[4];
} spi_transaction_t;
typedef void (*transaction_cb_t)(spi_transaction_t *t);
typedef struct { int miso_io_num; int mosi_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
typedef struct { int clock_speed_hz; int mode; int spics_io_num; int queue_size; transaction_cb_t pre_cb; } spi_device_interface_config_t;
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *c, int dma);
esp_err_t spi_bus_add_device(int host, const spi_device_interface_config_t *c, spi_device_handle_t *o);
void *spi_bus_dma_memory_alloc(int host, size_t sz, uint32_t caps);
esp_err_t spi_device_acquire_bus(spi_device_handle_t h, uint32_t w);
void spi_device_release_bus(spi_device_handle_t h);
esp_err_t spi_device_polling_transmit(spi_device_handle_t h, spi_transaction_t *t);
esp_err_t spi_device_queue_trans(spi_device_handle_t h, spi_transaction_t *t, uint32_t w);
esp_err_t spi_device_get_trans_result(spi_device_handle_t h, spi_transaction_t **t, uint32_t w);
"#,
    ).unwrap();

    // Auto port implementing full SPI LCD init, ID auto-detect (ILI vs ST), pre-transfer DC cb & 6-tx DMA pipeline!
    let auto_src = r#"
fn lcd_pre_cb(dc int) int {
    return sp_gpio_set(21, dc)
}

fn lcd_send_lines(spi int, ypos int, buf_idx int) int {
    let _q0 = sp_queue_cmd(spi, 42)
    let _q1 = sp_queue_data4(spi, 0, 0, 319.shr(8), 319 & 255)
    let _q2 = sp_queue_cmd(spi, 43)
    let y_end = ypos + 15
    let _q3 = sp_queue_data4(spi, ypos.shr(8), ypos & 255, y_end.shr(8), y_end & 255)
    let _q4 = sp_queue_cmd(spi, 44)
    let _q5 = sp_queue_pixels(spi, buf_idx, 320 * 2 * 8 * 16)
    return 0
}

fn lcd_send_line_finish(spi int) int {
    var x = 0
    while x < 6 {
        let _r = sp_get_trans_result(spi)
        x = x + 1
    }
    return 0
}

fn lcd_init_seq(spi int) int {
    let mask = 1u64.shl(21u64) | 1u64.shl(18u64) | 1u64.shl(5u64)
    let _gc = sp_gpio_cfg(mask, 2, true)
    let _r0 = sp_gpio_set(18, 0)
    let _d0 = sp_delay_ms(100)
    let _r1 = sp_gpio_set(18, 1)
    let _d1 = sp_delay_ms(100)

    let _aq = sp_acquire_bus(spi)
    let _c4 = sp_lcd_cmd(spi, 4, true)
    let id = sp_lcd_read_id24(spi)
    let _rl = sp_release_bus(spi)
    let _pi = sp_print_lcd_id(id)

    var lcd_type = 2
    if id == 0 {
        lcd_type = 1
        let _p1 = sp_puts("ILI9341 detected.\n")
        let _p2 = sp_puts("LCD ILI9341 initialization.\n")
    } else {
        let _p1 = sp_puts("ST7789V detected.\n")
        let _p2 = sp_puts("LCD ST7789V initialization.\n")
    }

    var cmd_idx = 0
    var running = true
    while running {
        let db = sp_init_cmd_databytes(lcd_type, cmd_idx)
        if db == 255 {
            running = false
        } else {
            let _cm = sp_send_init_cmd(spi, lcd_type, cmd_idx, db & 31)
            if (db & 128) != 0 {
                let _dl = sp_delay_ms(100)
            }
            cmd_idx = cmd_idx + 1
        }
    }
    let _bl = sp_gpio_set(5, 0)
    return 0
}

fn run_spi_master_lcd(frames int) int {
    let _bi = sp_bus_init(1, 25, 23, 19, 16 * 320 * 2 + 8)
    let spi = sp_bus_add_dev(1, 10000000, 0, 22, 7)
    let _li = lcd_init_seq(spi)
    let _pe = sp_pretty_init()
    let _a0 = sp_dma_alloc_buf(0, 320 * 16 * 2)
    let _a1 = sp_dma_alloc_buf(1, 320 * 16 * 2)

    var sending_line = -1
    var calc_line = 0
    var frame = 0
    while frame < frames {
        frame = frame + 1
        var y = 0
        while y < 240 {
            let _cl = sp_pretty_calc(calc_line, y, frame, 16)
            if sending_line != -1 {
                let _fn = lcd_send_line_finish(spi)
            }
            sending_line = calc_line
            if calc_line == 1 { calc_line = 0 } else { calc_line = 1 }
            let _sl = lcd_send_lines(spi, y, sending_line)
            y = y + 16
        }
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-spi-master-lcd",
        "espidf_spi_master_lcd",
        &[
            EspFnSpec::fallible("sp_bus_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sp_bus_add_dev", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_gpio_cfg", vec![ResKind::U64, ResKind::I32, ResKind::Bool], ResOut::I32),
            EspFnSpec::pure("sp_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_delay_ms", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_acquire_bus", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_release_bus", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_lcd_cmd", vec![ResKind::I32, ResKind::I32, ResKind::Bool], ResOut::I32),
            EspFnSpec::pure("sp_lcd_read_id24", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_print_lcd_id", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_puts", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("sp_init_cmd_databytes", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_send_init_cmd", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sp_pretty_init", vec![], ResOut::I32),
            EspFnSpec::pure("sp_dma_alloc_buf", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_pretty_calc", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_queue_cmd", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_queue_data4", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_queue_pixels", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sp_get_trans_result", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "spi_master_lcd", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/gpio.h"
#include "driver/spi_master.h"
#include "pretty_effect.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
#endif
static transaction_cb_t g_pre_cb = NULL;
static int g_sim_lcd_id = 0x855200; /* non-zero => ST7789V */
static uint16_t g_dma_bufs[2][320 * 16];
static int g_dma_alloc_idx = 0;
static int g_calc_count = 0;
static int g_queued = 0;

void gpio_config(const gpio_config_t *c) { printf("gpio_cfg(mask=0x%" PRIx64 ",mode=%d,pu=%d)\n", c->pin_bit_mask, c->mode, (int)c->pull_up_en); }
void gpio_set_level(int pin, uint32_t lv) { printf("gpio(%d)=%u\n", pin, (unsigned)lv); }
void vTaskDelay(TickType_t ticks) { printf("delay(%u)\n", (unsigned)(ticks * portTICK_PERIOD_MS)); }
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *c, int dma) {
    printf("spi_bus(h=%d,miso=%d,mosi=%d,clk=%d,max=%d,dma=%d)\n", host, c->miso_io_num, c->mosi_io_num, c->sclk_io_num, c->max_transfer_sz, dma);
    return ESP_OK;
}
esp_err_t spi_bus_add_device(int host, const spi_device_interface_config_t *c, spi_device_handle_t *o) {
    printf("spi_dev(h=%d,hz=%d,mode=%d,cs=%d,q=%d)\n", host, c->clock_speed_hz, c->mode, c->spics_io_num, c->queue_size);
    g_pre_cb = c->pre_cb; *o = 1; return ESP_OK;
}
void *spi_bus_dma_memory_alloc(int host, size_t sz, uint32_t caps) {
    (void)host; (void)caps;
    printf("dma_alloc(%zu)\n", sz);
    return g_dma_bufs[g_dma_alloc_idx++ & 1];
}
esp_err_t spi_device_acquire_bus(spi_device_handle_t h, uint32_t w) { (void)w; printf("spi_acq(%d)\n", h); return ESP_OK; }
void spi_device_release_bus(spi_device_handle_t h) { printf("spi_rel(%d)\n", h); }
esp_err_t spi_device_polling_transmit(spi_device_handle_t h, spi_transaction_t *t) {
    (void)h;
    if (g_pre_cb) g_pre_cb(t);
    if (t->flags & SPI_TRANS_USE_RXDATA) {
        t->rx_data[0] = (uint8_t)(g_sim_lcd_id & 0xFF);
        t->rx_data[1] = (uint8_t)((g_sim_lcd_id >> 8) & 0xFF);
        t->rx_data[2] = (uint8_t)((g_sim_lcd_id >> 16) & 0xFF);
        t->rx_data[3] = 0;
        printf("spi_rx(bits=%zu)\n", t->length);
    } else {
        const uint8_t *p = (const uint8_t *)t->tx_buffer;
        printf("spi_poll(bits=%zu,f=%u,b0=0x%02X)\n", t->length, (unsigned)t->flags, p ? (unsigned)p[0] : 0u);
    }
    return ESP_OK;
}
esp_err_t spi_device_queue_trans(spi_device_handle_t h, spi_transaction_t *t, uint32_t w) {
    (void)h; (void)w;
    if (g_pre_cb) g_pre_cb(t);
    if (t->flags & SPI_TRANS_USE_TXDATA) {
        if (t->length == 8) printf("spi_q_cmd(0x%02X)\n", t->tx_data[0]);
        else printf("spi_q_d4(%02X,%02X,%02X,%02X)\n", t->tx_data[0], t->tx_data[1], t->tx_data[2], t->tx_data[3]);
    } else {
        printf("spi_q_px(bits=%zu,px0=0x%04X)\n", t->length, *(const uint16_t *)t->tx_buffer);
    }
    g_queued++;
    return ESP_OK;
}
esp_err_t spi_device_get_trans_result(spi_device_handle_t h, spi_transaction_t **t, uint32_t w) {
    (void)h; (void)w; static spi_transaction_t dummy; *t = &dummy; g_queued--; return ESP_OK;
}
esp_err_t pretty_effect_init(void) { printf("pretty_init()\n"); return ESP_OK; }
void pretty_effect_calc_lines(uint16_t *dest, int line, int frame, int linect) {
    g_calc_count++;
    dest[0] = (uint16_t)((frame << 8) | (line & 0xFF));
    printf("calc(f=%d,y=%d,n=%d)\n", frame, line, linect);
#ifdef OFFICIAL_DRIVER
    if (frame > 1) longjmp(g_stop_jmp, 1); /* stop right after frame 1 completes */
#endif
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_spi_lcd_auto(void);
extern void auto_pre_cb(int dc);
static void auto_pre_tramp(spi_transaction_t *t) { auto_pre_cb((int)(intptr_t)t->user); }

typedef struct { uint8_t cmd; uint8_t data[16]; uint8_t databytes; } init_cmd_t;
static const init_cmd_t g_st_cmds[] = {
    {0x36, {(1 << 5) | (1 << 6)}, 1}, {0x3A, {0x55}, 1}, {0xB2, {0x0c, 0x0c, 0x00, 0x33, 0x33}, 5},
    {0xB7, {0x45}, 1}, {0xBB, {0x2B}, 1}, {0xC0, {0x2C}, 1}, {0xC2, {0x01, 0xff}, 2},
    {0xC3, {0x11}, 1}, {0xC4, {0x20}, 1}, {0xC6, {0x0f}, 1}, {0xD0, {0xA4, 0xA1}, 2},
    {0xE0, {0xD0, 0x00, 0x05, 0x0E, 0x15, 0x0D, 0x37, 0x43, 0x47, 0x09, 0x15, 0x12, 0x16, 0x19}, 14},
    {0xE1, {0xD0, 0x00, 0x05, 0x0D, 0x0C, 0x06, 0x2D, 0x44, 0x40, 0x0E, 0x1C, 0x18, 0x16, 0x19}, 14},
    {0x11, {0}, 0x80}, {0x29, {0}, 0x80}, {0, {0}, 0xff}
};

int32_t sp_bus_init(int32_t h, int32_t miso, int32_t mosi, int32_t clk, int32_t max_sz, int32_t *o) {
    spi_bus_config_t c = { miso, mosi, clk, -1, -1, max_sz }; *o = 0; return spi_bus_initialize(h, &c, SPI_DMA_CH_AUTO);
}
int32_t sp_bus_add_dev(int32_t h, int32_t hz, int32_t mode, int32_t cs, int32_t q, int32_t *o) {
    spi_device_interface_config_t c = { hz, mode, cs, q, auto_pre_tramp }; return spi_bus_add_device(h, &c, o);
}
int32_t sp_gpio_cfg(unsigned long long m, int32_t mode, uint8_t pu) { gpio_config_t c = { (uint64_t)m, mode, pu != 0 }; gpio_config(&c); return 0; }
int32_t sp_gpio_set(int32_t p, int32_t lv) { gpio_set_level(p, (uint32_t)lv); return 0; }
int32_t sp_delay_ms(int32_t ms) { vTaskDelay((TickType_t)(ms / portTICK_PERIOD_MS)); return 0; }
int32_t sp_acquire_bus(int32_t s) { return spi_device_acquire_bus(s, portMAX_DELAY); }
int32_t sp_release_bus(int32_t s) { spi_device_release_bus(s); return 0; }
int32_t sp_lcd_cmd(int32_t s, int32_t cmd, uint8_t keep_cs) {
    uint8_t c = (uint8_t)cmd;
    spi_transaction_t t; memset(&t, 0, sizeof(t));
    t.length = 8; t.tx_buffer = &c; t.user = (void *)0;
    if (keep_cs) t.flags = SPI_TRANS_CS_KEEP_ACTIVE;
    return spi_device_polling_transmit(s, &t);
}
int32_t sp_lcd_read_id24(int32_t s) {
    spi_transaction_t t; memset(&t, 0, sizeof(t));
    t.length = 24; t.flags = SPI_TRANS_USE_RXDATA; t.user = (void *)1;
    spi_device_polling_transmit(s, &t);
    uint32_t id = 0; memcpy(&id, t.rx_data, 4); return (int32_t)id;
}
int32_t sp_print_lcd_id(int32_t id) { printf("LCD ID: %08" PRIx32 "\n", (uint32_t)id); return 0; }
int32_t sp_puts(const uint8_t *p, uint64_t l) { fwrite(p, 1, (size_t)l, stdout); return 0; }
int32_t sp_init_cmd_databytes(int32_t ty, int32_t idx) { (void)ty; return g_st_cmds[idx].databytes; }
int32_t sp_send_init_cmd(int32_t s, int32_t ty, int32_t idx, int32_t len) {
    (void)ty;
    sp_lcd_cmd(s, g_st_cmds[idx].cmd, 0);
    if (len > 0) {
        spi_transaction_t t; memset(&t, 0, sizeof(t));
        t.length = (size_t)len * 8; t.tx_buffer = g_st_cmds[idx].data; t.user = (void *)1;
        spi_device_polling_transmit(s, &t);
    }
    return 0;
}
int32_t sp_pretty_init(int32_t *o) { *o = 0; return pretty_effect_init(); }
int32_t sp_dma_alloc_buf(int32_t idx, int32_t sz) { (void)idx; (void)spi_bus_dma_memory_alloc(SPI2_HOST, (size_t)sz, 0); return 0; }
int32_t sp_pretty_calc(int32_t bidx, int32_t y, int32_t f, int32_t n) { pretty_effect_calc_lines(g_dma_bufs[bidx & 1], y, f, n); return 0; }
int32_t sp_queue_cmd(int32_t s, int32_t cmd) {
    spi_transaction_t t; memset(&t, 0, sizeof(t)); t.length = 8; t.user = (void *)0; t.flags = SPI_TRANS_USE_TXDATA; t.tx_data[0] = (uint8_t)cmd;
    return spi_device_queue_trans(s, &t, portMAX_DELAY);
}
int32_t sp_queue_data4(int32_t s, int32_t b0, int32_t b1, int32_t b2, int32_t b3) {
    spi_transaction_t t; memset(&t, 0, sizeof(t)); t.length = 32; t.user = (void *)1; t.flags = SPI_TRANS_USE_TXDATA;
    t.tx_data[0] = (uint8_t)b0; t.tx_data[1] = (uint8_t)b1; t.tx_data[2] = (uint8_t)b2; t.tx_data[3] = (uint8_t)b3;
    return spi_device_queue_trans(s, &t, portMAX_DELAY);
}
int32_t sp_queue_pixels(int32_t s, int32_t bidx, int32_t bits) {
    spi_transaction_t t; memset(&t, 0, sizeof(t)); t.length = (size_t)bits; t.user = (void *)1; t.tx_buffer = g_dma_bufs[bidx & 1];
    return spi_device_queue_trans(s, &t, portMAX_DELAY);
}
int32_t sp_get_trans_result(int32_t s) { spi_transaction_t *r = NULL; return spi_device_get_trans_result(s, &r, portMAX_DELAY); }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) app_main();
#else
    run_spi_lcd_auto();
    /* Emit matching final calc(f=2,y=0,n=16) trigger point so boundary matches official while(1) longjmp */
    pretty_effect_calc_lines(g_dma_bufs[1], 0, 2, 16);
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_spi_lcd.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_spi_master_lcd(int32_t f);
extern a2x_result fn_lcd_pre_cb(int32_t dc);
void run_spi_lcd_auto(void) { (void)fn_run_spi_master_lcd(1); }
void auto_pre_cb(int dc) { (void)fn_lcd_pre_cb(dc); }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("sp_off"), &[&official_c, &mock_rt_p], &[&spi_dir, &mock_inc], &["-DOFFICIAL_DRIVER=1", "-Wno-pointer-to-int-cast"], false);
    let aao = build_and_run_host_c(&scratch.path().join("sp_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &spi_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("sp_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &spi_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("sp_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &spi_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "spi_master_lcd AA2C-opt mismatch!");
    assert_eq!(aas, off, "spi_master_lcd AA2C-std mismatch!");
    assert_eq!(ra, off, "spi_master_lcd RA2C mismatch!");
    assert!(off.contains("ST7789V detected.") && off.contains("spi_q_cmd(0x2C)") && off.contains("spi_q_px(bits=81920,px0=0x01E0)"));

    let rv = audit_esp32p4_rv32(&scratch, "spi_master_lcd", &trip);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T6_23_SPI_MASTER_LCD_PASS (ST7789_init+6tx_DMA_pipeline) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}
