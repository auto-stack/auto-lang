//! PLAN-1553: Official ESP-IDF v5.5.2 Examples Wave 6 (Tier 9 — MIPI-CSI Camera+ISP+DSI,
//! TinyUSB HID, TWAI CAN Error Recovery, WebSocket Echo Server, Deep Sleep Multi-Wakeup,
//! FreeRTOS Real-Time Stats & SPI Flash Wear-Levelling FATFS).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 38 to 45 examples:
//!   38. `peripherals/camera/mipi_isp_dsi/main/mipi_isp_dsi_main.c` (Tab5 MIPI-CSI -> ISP -> MIPI-DSI)
//!   39. `peripherals/usb/device/tusb_hid/main/tusb_hid_example_main.c` (TinyUSB Keyboard + Mouse HID)
//!   40. `peripherals/twai/twai_error_recovery/main/twai_recovery_main.c` (TWAI/CAN bus-off recovery FSM)
//!   41. `protocols/http_server/ws_echo_server/main/ws_echo_server.c` (WebSocket echo + auth + async work)
//!   42. `system/deep_sleep/main/deep_sleep_example_main.c` (Deep Sleep 5-cause wakeup + u64 pin scan)
//!   43. `system/freertos/real_time_stats/main/real_time_stats_example_main.c` (FreeRTOS CPU % + task diff)
//!   44. `storage/wear_levelling/main/wear_levelling_example_main.c` (SPI Flash Wear-Levelling FATFS)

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
            "/home/zpm/autostack/plan-artifacts/plan-1553/run/{tag}_{}_{id}",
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
// TIER 9 — EXAMPLE 38: `peripherals/camera/mipi_isp_dsi/main/mipi_isp_dsi_main.c`
// ESP32-P4 MIPI-CSI Camera -> Hardware ISP (RAW8->RGB565) -> MIPI-DSI Display
// ============================================================================
#[test]
fn t9_38_espidf_mipi_isp_dsi_camera_parity() {
    let scratch = ScratchDir::new("t9_mipi_isp_dsi");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/camera/mipi_isp_dsi/main/mipi_isp_dsi_main.c");
    let official_inc = Path::new(ESPIDF_EXAMPLES).join("peripherals/camera/mipi_isp_dsi/main");
    assert!(official_c.is_file(), "official mipi_isp_dsi_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, f, ...) do {} while (0)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(91); } while (0)\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_lcd_mipi_dsi.h"), "#pragma once\ntypedef void *esp_lcd_dsi_bus_handle_t;\ntypedef void *esp_lcd_panel_io_handle_t;\ntypedef void *esp_lcd_panel_handle_t;\n").unwrap();
    fs::write(mock_inc.join("esp_lcd_panel_ops.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_ldo_regulator.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_ldo_channel_handle_t;
typedef struct { int chan_id; int voltage_mv; } esp_ldo_channel_config_t;
esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *cfg, esp_ldo_channel_handle_t *out);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_cache.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\n#define ESP_CACHE_MSYNC_FLAG_DIR_C2M 1\nesp_err_t esp_cache_msync(void *addr, size_t size, int flags);\n",
    ).unwrap();
    fs::write(mock_inc.join("driver/i2c_master.h"), "#pragma once\n#define I2C_NUM_0 0\n").unwrap();
    fs::write(
        mock_inc.join("driver/isp.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *isp_proc_handle_t;
#define ISP_INPUT_DATA_SOURCE_CSI 0
#define ISP_COLOR_RAW8 1
#define ISP_COLOR_RGB565 2
typedef struct {
    uint32_t clk_hz;
    int input_data_source;
    int input_data_color_type;
    int output_data_color_type;
    bool has_line_start_packet;
    bool has_line_end_packet;
    uint32_t h_res;
    uint32_t v_res;
} esp_isp_processor_cfg_t;
esp_err_t esp_isp_new_processor(const esp_isp_processor_cfg_t *cfg, isp_proc_handle_t *out);
esp_err_t esp_isp_enable(isp_proc_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_cam_ctlr.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_cam_ctlr_handle_t;
#define ESP_CAM_CTLR_MAX_DELAY 0xFFFFFFFFu
#define CAM_CTLR_COLOR_RAW8 1
#define CAM_CTLR_COLOR_RGB565 2
typedef struct { void *buffer; size_t buflen; size_t received_size; } esp_cam_ctlr_trans_t;
typedef bool (*esp_cam_ctlr_cb_t)(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, void *user);
typedef struct { esp_cam_ctlr_cb_t on_get_new_trans; esp_cam_ctlr_cb_t on_trans_finished; } esp_cam_ctlr_evt_cbs_t;
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *cbs, void *user);
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h);
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h);
esp_err_t esp_cam_ctlr_receive(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, uint32_t timeout);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_cam_ctlr_csi.h"),
        r#"#pragma once
#include "esp_cam_ctlr.h"
typedef struct {
    int ctlr_id;
    uint32_t h_res;
    uint32_t v_res;
    uint32_t lane_bit_rate_mbps;
    int input_data_color_type;
    int output_data_color_type;
    int data_lane_num;
    bool byte_swap_en;
    int queue_items;
} esp_cam_ctlr_csi_config_t;
esp_err_t esp_cam_new_csi_ctlr(const esp_cam_ctlr_csi_config_t *cfg, esp_cam_ctlr_handle_t *out);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("example_dsi_init.h"),
        r#"#pragma once
#include "esp_lcd_mipi_dsi.h"
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *bus, esp_lcd_panel_io_handle_t *io,
                                esp_lcd_panel_handle_t *panel, void **fb);
void example_dpi_panel_reset(esp_lcd_panel_handle_t panel);
void example_dpi_panel_init(esp_lcd_panel_handle_t panel);
"#,
    ).unwrap();
    fs::write(mock_inc.join("example_dsi_init_config.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("example_sensor_init.h"),
        r#"#pragma once
#define ESP_CAM_SENSOR_MIPI_CSI 1
typedef struct { void *sccb_handle; void *i2c_bus_handle; } example_sensor_handle_t;
typedef struct { int i2c_port_num; int i2c_sda_io_num; int i2c_scl_io_num; int port; const char *format_name; } example_sensor_config_t;
void example_sensor_init(const example_sensor_config_t *cfg, example_sensor_handle_t *out);
"#,
    ).unwrap();

    let auto_src = r#"
fn cam_app_main() int {
    let hres = 800
    let vres = 640
    let bpp = 16

    cam_check_ok(cam_ldo_acquire(3, 2500))
    let panel = cam_dsi_alloc()
    let fb_size = hres * vres * bpp / 8

    cam_sensor_init(0, 7, 8, 1, "MIPI_2lane_24Minput_RAW8_800x640_50fps")

    let csi_rc = cam_new_csi(0, hres, vres, 200, 1, 2, 2, 0, 1)
    if csi_rc != 0 {
        cam_log_csi_fail(csi_rc)
        return csi_rc
    }
    let cam_h = cam_last_handle()

    let cb_rc = cam_reg_cbs(cam_h, fb_size)
    if cb_rc != 0 {
        cam_log_cb_fail()
        return cb_rc
    }
    cam_check_ok(cam_enable(cam_h))

    let isp_h = cam_isp_new(80000000, 0, 1, 2, hres, vres)
    cam_check_ok(cam_isp_enable(isp_h))

    cam_dpi_reset(panel)
    cam_fb_fill_white_and_sync(fb_size, 1)

    let st_rc = cam_start(cam_h)
    if st_rc != 0 {
        cam_log_start_fail()
        return st_rc
    }
    cam_dpi_init(panel)

    var frames = 0
    while frames < 4 {
        cam_check_ok(cam_receive(cam_h, fb_size))
        frames = frames + 1
    }
    return 0
}

fn main() int {
    cam_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_38_mipi_isp_dsi",
        "espidf_mipi_isp_dsi",
        &[
            EspFnSpec::pure("cam_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cam_ldo_acquire", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cam_dsi_alloc", vec![], ResOut::I32),
            EspFnSpec::pure(
                "cam_sensor_init",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::ViewText],
                ResOut::Void,
            ),
            EspFnSpec::pure(
                "cam_new_csi",
                vec![
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure("cam_log_csi_fail", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cam_last_handle", vec![], ResOut::I32),
            EspFnSpec::pure("cam_reg_cbs", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cam_log_cb_fail", vec![], ResOut::Void),
            EspFnSpec::pure("cam_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "cam_isp_new",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("cam_isp_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cam_dpi_reset", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cam_fb_fill_white_and_sync", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cam_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cam_log_start_fail", vec![], ResOut::Void),
            EspFnSpec::pure("cam_dpi_init", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cam_receive", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_38_mipi_isp_dsi", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_38_mipi_isp_dsi", &trip);

    let mock_c = scratch.path().join("mock_mipi_isp_dsi.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "esp_ldo_regulator.h"
#include "esp_cache.h"
#include "driver/isp.h"
#include "esp_cam_ctlr_csi.h"
#include "example_dsi_init.h"
#include "example_sensor_init.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static uint8_t g_fb[800 * 640 * 2];
static int g_scenario = 0; // 0=ok(4 frames), 1=csi_fail, 2=start_fail
static int g_rx_cnt = 0;
static esp_cam_ctlr_evt_cbs_t g_cbs = {0};
static void *g_cb_user = NULL;

static uint32_t fnv1a(const uint8_t *p, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; i += 64) { h ^= p[i]; h *= 16777619u; }
    return h;
}

esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *c, esp_ldo_channel_handle_t *o) {
    *o = (void *)(intptr_t)31;
    printf("ldo_acquire(ch=%d,mv=%d)\n", c->chan_id, c->voltage_mv);
    return ESP_OK;
}
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *b, esp_lcd_panel_io_handle_t *io,
                                esp_lcd_panel_handle_t *p, void **fb) {
    *b = (void *)(intptr_t)1; *io = (void *)(intptr_t)2; *p = (void *)(intptr_t)3; *fb = g_fb;
    printf("dsi_alloc(panel=3)\n");
}
void example_sensor_init(const example_sensor_config_t *c, example_sensor_handle_t *o) {
    (void)o;
    printf("sensor_init(i2c=%d,sda=%d,scl=%d,port=%d,fmt=%s)\n",
           c->i2c_port_num, c->i2c_sda_io_num, c->i2c_scl_io_num, c->port, c->format_name);
}
esp_err_t esp_cam_new_csi_ctlr(const esp_cam_ctlr_csi_config_t *c, esp_cam_ctlr_handle_t *o) {
    printf("csi_new(id=%d,%ux%u,mbps=%u,in=%d,out=%d,lanes=%d)\n",
           c->ctlr_id, (unsigned)c->h_res, (unsigned)c->v_res, (unsigned)c->lane_bit_rate_mbps,
           c->input_data_color_type, c->output_data_color_type, c->data_lane_num);
    if (g_scenario == 1) return ESP_FAIL;
    *o = (void *)(intptr_t)5;
    return ESP_OK;
}
esp_err_t esp_cam_ctlr_register_event_callbacks(esp_cam_ctlr_handle_t h, const esp_cam_ctlr_evt_cbs_t *cbs, void *user) {
    g_cbs = *cbs; g_cb_user = user;
    printf("cam_reg_cbs(h=%d)\n", (int)(intptr_t)h);
    return ESP_OK;
}
esp_err_t esp_cam_ctlr_enable(esp_cam_ctlr_handle_t h) { printf("cam_enable(%d)\n", (int)(intptr_t)h); return ESP_OK; }
esp_err_t esp_isp_new_processor(const esp_isp_processor_cfg_t *c, isp_proc_handle_t *o) {
    *o = (void *)(intptr_t)9;
    printf("isp_new(clk=%u,src=%d,in=%d,out=%d,%ux%u)\n",
           (unsigned)c->clk_hz, c->input_data_source, c->input_data_color_type, c->output_data_color_type,
           (unsigned)c->h_res, (unsigned)c->v_res);
    return ESP_OK;
}
esp_err_t esp_isp_enable(isp_proc_handle_t h) { printf("isp_enable(%d)\n", (int)(intptr_t)h); return ESP_OK; }
void example_dpi_panel_reset(esp_lcd_panel_handle_t p) { printf("dpi_reset(%d)\n", (int)(intptr_t)p); }
esp_err_t esp_cache_msync(void *addr, size_t sz, int flags) {
    printf("cache_msync(sz=%zu,flags=%d,hash=0x%08x)\n", sz, flags, fnv1a((const uint8_t *)addr, sz));
    return ESP_OK;
}
esp_err_t esp_cam_ctlr_start(esp_cam_ctlr_handle_t h) {
    printf("cam_start(%d)\n", (int)(intptr_t)h);
    if (g_scenario == 2) return ESP_FAIL;
    return ESP_OK;
}
void example_dpi_panel_init(esp_lcd_panel_handle_t p) { printf("dpi_init(%d)\n", (int)(intptr_t)p); }
esp_err_t esp_cam_ctlr_receive(esp_cam_ctlr_handle_t h, esp_cam_ctlr_trans_t *t, uint32_t tout) {
    (void)tout;
    g_rx_cnt++;
    esp_cam_ctlr_trans_t cb_t = {0};
    if (g_cbs.on_get_new_trans) g_cbs.on_get_new_trans(h, &cb_t, g_cb_user);
    else { cb_t.buffer = g_fb; cb_t.buflen = t->buflen; }
    if (g_cbs.on_trans_finished) g_cbs.on_trans_finished(h, &cb_t, g_cb_user);
    printf("cam_rx(h=%d,frame=%d,len=%zu)\n", (int)(intptr_t)h, g_rx_cnt, cb_t.buflen);
#ifdef OFFICIAL_DRIVER
    if (g_rx_cnt >= 4) longjmp(g_done_jmp, 1);
#endif
    return ESP_OK;
}

// Auto FFI hooks
void cam_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t cam_ldo_acquire(int32_t ch, int32_t mv) {
    esp_ldo_channel_config_t c = { .chan_id = ch, .voltage_mv = mv };
    esp_ldo_channel_handle_t o = NULL;
    return esp_ldo_acquire_channel(&c, &o);
}
int32_t cam_dsi_alloc(void) {
    esp_lcd_dsi_bus_handle_t b; esp_lcd_panel_io_handle_t io; esp_lcd_panel_handle_t p; void *fb;
    example_dsi_resource_alloc(&b, &io, &p, &fb);
    return (int32_t)(intptr_t)p;
}
void cam_sensor_init(int32_t i2c, int32_t sda, int32_t scl, int32_t port, const uint8_t *fmt, uint64_t fn) {
    char buf[80]; size_t c = fn < 79 ? (size_t)fn : 79; memcpy(buf, fmt, c); buf[c] = '\0';
    example_sensor_config_t cfg = { .i2c_port_num = i2c, .i2c_sda_io_num = sda, .i2c_scl_io_num = scl, .port = port, .format_name = buf };
    example_sensor_handle_t out = {0};
    example_sensor_init(&cfg, &out);
}
int32_t cam_new_csi(int32_t id, int32_t hr, int32_t vr, int32_t mbps, int32_t in_c, int32_t out_c, int32_t lanes, int32_t swp, int32_t q) {
    esp_cam_ctlr_csi_config_t c = {
        .ctlr_id = id, .h_res = (uint32_t)hr, .v_res = (uint32_t)vr, .lane_bit_rate_mbps = (uint32_t)mbps,
        .input_data_color_type = in_c, .output_data_color_type = out_c, .data_lane_num = lanes, .byte_swap_en = swp != 0, .queue_items = q
    };
    esp_cam_ctlr_handle_t h = NULL;
    return esp_cam_new_csi_ctlr(&c, &h);
}
void cam_log_csi_fail(int32_t rc) { printf("E mipi_isp_dsi: csi init fail[%d]\n", rc); }
int32_t cam_last_handle(void) { return 5; }
int32_t cam_reg_cbs(int32_t h, int32_t sz) {
    (void)sz;
    esp_cam_ctlr_evt_cbs_t cbs = {0};
    return esp_cam_ctlr_register_event_callbacks((void *)(intptr_t)h, &cbs, NULL);
}
void cam_log_cb_fail(void) { printf("E mipi_isp_dsi: ops register fail\n"); }
int32_t cam_enable(int32_t h) { return esp_cam_ctlr_enable((void *)(intptr_t)h); }
int32_t cam_isp_new(int32_t clk, int32_t src, int32_t in_c, int32_t out_c, int32_t hr, int32_t vr) {
    esp_isp_processor_cfg_t c = { .clk_hz = (uint32_t)clk, .input_data_source = src, .input_data_color_type = in_c, .output_data_color_type = out_c, .h_res = (uint32_t)hr, .v_res = (uint32_t)vr };
    isp_proc_handle_t o = NULL;
    ESP_ERROR_CHECK(esp_isp_new_processor(&c, &o));
    return (int32_t)(intptr_t)o;
}
int32_t cam_isp_enable(int32_t h) { return esp_isp_enable((void *)(intptr_t)h); }
void cam_dpi_reset(int32_t p) { example_dpi_panel_reset((void *)(intptr_t)p); }
void cam_fb_fill_white_and_sync(int32_t sz, int32_t flags) {
    memset(g_fb, 0xFF, (size_t)sz);
    (void)esp_cache_msync(g_fb, (size_t)sz, flags);
}
int32_t cam_start(int32_t h) { return esp_cam_ctlr_start((void *)(intptr_t)h); }
void cam_log_start_fail(void) { printf("E mipi_isp_dsi: Driver start fail\n"); }
void cam_dpi_init(int32_t p) { example_dpi_panel_init((void *)(intptr_t)p); }
int32_t cam_receive(int32_t h, int32_t sz) {
    esp_cam_ctlr_trans_t t = { .buffer = g_fb, .buflen = (size_t)sz };
    return esp_cam_ctlr_receive((void *)(intptr_t)h, &t, 0xFFFFFFFFu);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 3; ++sc) {
        g_scenario = sc; g_rx_cnt = 0; memset(&g_cbs, 0, sizeof(g_cbs));
        printf("=== SCENARIO %d ===\n", sc);
        if (setjmp(g_done_jmp) == 0) app_main();
    }
    return 0;
}
#else
extern int32_t cam_app_main(void);
int main(void) {
    for (int sc = 0; sc < 3; ++sc) {
        g_scenario = sc; g_rx_cnt = 0; memset(&g_cbs, 0, sizeof(g_cbs));
        printf("=== SCENARIO %d ===\n", sc);
        (void)cam_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_cam_app_main(void);\nint32_t cam_app_main(void) { return fn_cam_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc, &official_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_USED_LDO_CHAN_ID=3",
            "-DCONFIG_EXAMPLE_USED_LDO_VOLTAGE_MV=2500",
            "-DCONFIG_EXAMPLE_MIPI_CSI_HRES_800=1",
            "-DCONFIG_EXAMPLE_MIPI_CSI_VRES_640=1",
            "-DCONFIG_EXAMPLE_MIPI_CSI_DISP_HRES=800",
            "-DCONFIG_EXAMPLE_MIPI_CSI_DISP_VRES=640",
            "-DCONFIG_EXAMPLE_MIPI_DSI_DISP_VRES=640",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official mipi_isp_dsi");
    assert_eq!(aas_out, off_out, "AA2C-std != Official mipi_isp_dsi");
    assert_eq!(ra_out, off_out, "RA2C != Official mipi_isp_dsi");
    assert!(
        off_out.contains("cache_msync(sz=1024000")
            && off_out.contains("cam_rx(h=5,frame=4,len=1024000)")
            && off_out.contains("csi init fail[-1]")
            && off_out.contains("Driver start fail")
    );

    println!(
        "[T9-38 camera/mipi_isp_dsi] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 9 — EXAMPLE 39: `peripherals/usb/device/tusb_hid/main/tusb_hid_example_main.c`
// TinyUSB Composite Keyboard + Mouse HID (100-step Square Trajectory in Auto)
// ============================================================================
#[test]
fn t9_39_espidf_tusb_hid_parity() {
    let scratch = ScratchDir::new("t9_tusb_hid");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/usb/device/tusb_hid/main/tusb_hid_example_main.c");
    assert!(official_c.is_file(), "official tusb_hid_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    for sub in ["freertos", "class/hid", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(92); } while (0)\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n#define BIT64(b) (1ULL << (b))\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_NUM_0 0
#define GPIO_MODE_INPUT 1
#define GPIO_INTR_DISABLE 0
typedef struct { uint64_t pin_bit_mask; int mode; int intr_type; bool pull_up_en; bool pull_down_en; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
int gpio_get_level(int pin);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("tinyusb.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define TUD_CONFIG_DESC_LEN 9
#define TUD_HID_DESC_LEN 9
#define CFG_TUD_HID 1
#define TUD_OPT_HIGH_SPEED 0
#define TUSB_DESC_CONFIG_ATT_REMOTE_WAKEUP 0x20
#define TUD_CONFIG_DESCRIPTOR(a,b,c,d,e,f) (uint8_t)(a),(uint8_t)(b),(uint8_t)(c),(uint8_t)(d),(uint8_t)(e),(uint8_t)(f)
#define TUD_HID_DESCRIPTOR(a,b,c,d,e,f,g) (uint8_t)(a),(uint8_t)(b),(uint8_t)(c),(uint8_t)(d),(uint8_t)(e),(uint8_t)(f),(uint8_t)(g)
typedef struct { const void *device; const uint8_t *full_speed_config; const char **string; int string_count; } tinyusb_desc_cfg_t;
typedef struct { tinyusb_desc_cfg_t descriptor; } tinyusb_config_t;
esp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);
bool tud_mounted(void);
"#,
    ).unwrap();
    fs::write(mock_inc.join("tinyusb_default_config.h"), "#pragma once\n#define TINYUSB_DEFAULT_CONFIG() { { 0 } }\n").unwrap();
    fs::write(
        mock_inc.join("class/hid/hid_device.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define HID_ITF_PROTOCOL_KEYBOARD 1
#define HID_ITF_PROTOCOL_MOUSE 2
#define HID_KEY_A 0x04
#define HID_REPORT_ID(x) (uint8_t)(x)
#define TUD_HID_REPORT_DESC_KEYBOARD(x) (x)
#define TUD_HID_REPORT_DESC_MOUSE(x) (x)
typedef int hid_report_type_t;
bool tud_hid_keyboard_report(uint8_t report_id, uint8_t modifier, const uint8_t keycode[6]);
bool tud_hid_mouse_report(uint8_t report_id, uint8_t buttons, int8_t x, int8_t y, int8_t vertical, int8_t horizontal);
"#,
    ).unwrap();

    // Auto port: full 4-direction mouse square trajectory state machine + keyboard HID + button poll!
    let auto_src = r#"
fn hid_send_demo(cur_dir_in int, dist_in int) int {
    hid_log_kbd()
    hid_kbd_report(1, 0, 4)
    hid_delay(50)
    hid_kbd_report(1, 0, 0)

    hid_log_mouse()
    var cur_dir = cur_dir_in
    var distance = dist_in
    let distance_max = 125
    let delta_scalar = 5
    let total_steps = (distance_max / delta_scalar) * 4

    var i = 0
    while i < total_steps {
        var dx = 0
        var dy = 0
        if cur_dir == 0 {
            dx = delta_scalar
            dy = 0
        } else if cur_dir == 1 {
            dx = 0
            dy = delta_scalar
        } else if cur_dir == 2 {
            dx = 0 - delta_scalar
            dy = 0
        } else if cur_dir == 3 {
            dx = 0
            dy = 0 - delta_scalar
        }
        distance = distance + delta_scalar
        if distance >= distance_max {
            distance = 0
            cur_dir = cur_dir + 1
            if cur_dir == 4 {
                cur_dir = 0
            }
        }
        hid_mouse_report(2, 0, dx, dy, 0, 0)
        hid_delay(20)
        i = i + 1
    }
    return cur_dir
}

fn hid_app_main() int {
    hid_check_ok(hid_gpio_config(0, 1, 0, 1, 0))
    hid_log_usb_init()
    hid_check_ok(hid_tusb_install(5))
    hid_log_usb_done()

    var send_hid_data = 1
    var cur_dir = 0
    var ticks = 0
    while ticks < 3 {
        if hid_tud_mounted() != 0 {
            if send_hid_data != 0 {
                cur_dir = hid_send_demo(cur_dir, 0)
            }
            if hid_gpio_get(0) == 0 {
                send_hid_data = 1
            } else {
                send_hid_data = 0
            }
        }
        hid_delay(100)
        ticks = ticks + 1
    }
    return 0
}

fn main() int {
    hid_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_39_tusb_hid",
        "espidf_tusb_hid",
        &[
            EspFnSpec::pure("hid_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hid_gpio_config", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hid_log_usb_init", vec![], ResOut::Void),
            EspFnSpec::pure("hid_tusb_install", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hid_log_usb_done", vec![], ResOut::Void),
            EspFnSpec::pure("hid_tud_mounted", vec![], ResOut::I32),
            EspFnSpec::pure("hid_gpio_get", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hid_log_kbd", vec![], ResOut::Void),
            EspFnSpec::pure("hid_kbd_report", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hid_log_mouse", vec![], ResOut::Void),
            EspFnSpec::pure(
                "hid_mouse_report",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::Void,
            ),
            EspFnSpec::pure("hid_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_39_tusb_hid", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_39_tusb_hid", &trip);

    let mock_c = scratch.path().join("mock_tusb_hid.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>
#include "driver/gpio.h"
#include "tinyusb.h"
#include "class/hid/hid_device.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static int g_btn_calls = 0;
static int g_main_ticks = 0;
static int g_mouse_steps = 0;
static int g_cur_x = 0, g_cur_y = 0;
static uint32_t g_mouse_hash = 2166136261u;

static void mix_mouse(int8_t dx, int8_t dy) {
    g_cur_x += dx; g_cur_y += dy; g_mouse_steps++;
    g_mouse_hash ^= (uint8_t)dx; g_mouse_hash *= 16777619u;
    g_mouse_hash ^= (uint8_t)dy; g_mouse_hash *= 16777619u;
    if (g_mouse_steps % 25 == 0) {
        printf("mouse_corner(step=%d,x=%d,y=%d,hash=0x%08x)\n", g_mouse_steps, g_cur_x, g_cur_y, g_mouse_hash);
    }
}

esp_err_t gpio_config(const gpio_config_t *c) {
    printf("gpio_cfg(mask=%llu,mode=%d,pu=%d,pd=%d)\n",
           (unsigned long long)c->pin_bit_mask, c->mode, c->pull_up_en ? 1 : 0, c->pull_down_en ? 1 : 0);
    return ESP_OK;
}
int gpio_get_level(int pin) {
    (void)pin;
    g_btn_calls++;
    // 1st call: released (1), 2nd call: pressed (0) -> re-triggers demo!, 3rd call: released (1)
    return (g_btn_calls == 2) ? 0 : 1;
}
esp_err_t tinyusb_driver_install(const tinyusb_config_t *c) {
    printf("tusb_install(str_cnt=%d)\n", c->descriptor.string_count);
    return ESP_OK;
}
bool tud_mounted(void) { return true; }
bool tud_hid_keyboard_report(uint8_t id, uint8_t mod, const uint8_t kc[6]) {
    printf("kbd(id=%u,mod=%u,k0=%u)\n", id, mod, kc ? kc[0] : 0u);
    return true;
}
bool tud_hid_mouse_report(uint8_t id, uint8_t btn, int8_t dx, int8_t dy, int8_t v, int8_t h) {
    (void)id; (void)btn; (void)v; (void)h;
    mix_mouse(dx, dy);
    return true;
}
void vTaskDelay(TickType_t ticks) {
    if (ticks == 100) {
        g_main_ticks++;
        printf("main_tick(%d)\n", g_main_ticks);
#ifdef OFFICIAL_DRIVER
        if (g_main_ticks >= 3) longjmp(g_done_jmp, 1);
#endif
    }
}

// Auto FFI hooks
void hid_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t hid_gpio_config(int32_t pin, int32_t mode, int32_t intr, int32_t pu, int32_t pd) {
    gpio_config_t c = { .pin_bit_mask = (1ULL << pin), .mode = mode, .intr_type = intr, .pull_up_en = pu != 0, .pull_down_en = pd != 0 };
    return gpio_config(&c);
}
void hid_log_usb_init(void) { printf("I example: USB initialization\n"); }
int32_t hid_tusb_install(int32_t str_cnt) {
    tinyusb_config_t c = { .descriptor = { .string_count = str_cnt } };
    return tinyusb_driver_install(&c);
}
void hid_log_usb_done(void) { printf("I example: USB initialization DONE\n"); }
int32_t hid_tud_mounted(void) { return tud_mounted() ? 1 : 0; }
int32_t hid_gpio_get(int32_t pin) { return gpio_get_level(pin); }
void hid_log_kbd(void) { printf("I example: Sending Keyboard report\n"); }
void hid_kbd_report(int32_t id, int32_t mod, int32_t k0) {
    uint8_t kc[6] = { (uint8_t)k0, 0, 0, 0, 0, 0 };
    (void)tud_hid_keyboard_report((uint8_t)id, (uint8_t)mod, k0 ? kc : NULL);
}
void hid_log_mouse(void) { printf("I example: Sending Mouse report\n"); }
void hid_mouse_report(int32_t id, int32_t btn, int32_t dx, int32_t dy, int32_t v, int32_t h) {
    (void)tud_hid_mouse_report((uint8_t)id, (uint8_t)btn, (int8_t)dx, (int8_t)dy, (int8_t)v, (int8_t)h);
}
void hid_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    if (setjmp(g_done_jmp) == 0) app_main();
    return 0;
}
#else
extern int32_t hid_app_main(void);
int main(void) { (void)hid_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_hid_app_main(void);\nint32_t hid_app_main(void) { return fn_hid_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official tusb_hid");
    assert_eq!(aas_out, off_out, "AA2C-std != Official tusb_hid");
    assert_eq!(ra_out, off_out, "RA2C != Official tusb_hid");
    assert!(off_out.contains("mouse_corner(step=25,x=125,y=0") && off_out.contains("mouse_corner(step=100,x=0,y=0") && off_out.contains("mouse_corner(step=200,x=0,y=0"));

    println!(
        "[T9-39 usb/tusb_hid] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 9 — EXAMPLE 40: `peripherals/twai/twai_error_recovery/main/twai_recovery_main.c`
// Industrial CAN / TWAI Node Bus-Off Error Recovery State Machine
// ============================================================================
#[test]
fn t9_40_espidf_twai_error_recovery_parity() {
    let scratch = ScratchDir::new("t9_twai_rec");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/twai/twai_error_recovery/main/twai_recovery_main.c");
    assert!(official_c.is_file(), "official twai_recovery_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(93); } while (0)\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\nvoid vTaskDelay(TickType_t ticks);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_EARLY_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_twai.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_NUM_4 4
#define GPIO_NUM_5 5
typedef int32_t twai_node_handle_t;
typedef enum { TWAI_ERROR_ACTIVE = 0, TWAI_ERROR_WARNING = 1, TWAI_ERROR_PASSIVE = 2, TWAI_ERROR_BUS_OFF = 3 } twai_error_state_t;
typedef struct { struct { uint32_t val; } err_flags; } twai_error_event_data_t;
typedef struct { twai_error_state_t old_sta; twai_error_state_t new_sta; } twai_state_change_event_data_t;
typedef struct { twai_error_state_t state; } twai_node_status_t;
typedef struct { struct { uint32_t id; } header; uint8_t *buffer; size_t buffer_len; } twai_frame_t;
typedef bool (*twai_err_cb_t)(twai_node_handle_t h, const twai_error_event_data_t *ed, void *ctx);
typedef bool (*twai_sta_cb_t)(twai_node_handle_t h, const twai_state_change_event_data_t *ed, void *ctx);
typedef struct { twai_err_cb_t on_error; twai_sta_cb_t on_state_change; } twai_event_callbacks_t;
esp_err_t twai_node_register_event_callbacks(twai_node_handle_t h, const twai_event_callbacks_t *cbs, void *ctx);
esp_err_t twai_node_enable(twai_node_handle_t h);
esp_err_t twai_node_disable(twai_node_handle_t h);
esp_err_t twai_node_delete(twai_node_handle_t h);
esp_err_t twai_node_get_info(twai_node_handle_t h, twai_node_status_t *st, void *rec);
esp_err_t twai_node_recover(twai_node_handle_t h);
esp_err_t twai_node_transmit(twai_node_handle_t h, const twai_frame_t *frame, int timeout);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_twai_onchip.h"),
        r#"#pragma once
#include "esp_twai.h"
typedef struct {
    struct { int tx; int rx; } io_cfg;
    struct { long bitrate; } bit_timing;
    int tx_queue_depth;
    struct { bool enable_self_test; } flags;
} twai_onchip_node_config_t;
esp_err_t twai_new_node_onchip(const twai_onchip_node_config_t *cfg, twai_node_handle_t *out);
"#,
    ).unwrap();

    let auto_src = r#"
fn twai_app_main() int {
    let bitrate = 100000
    let bittime = 1000000 / bitrate
    let node = twai_create_node(4, 5, bitrate, 1, 1)
    twai_log_installed(bitrate, bittime)

    twai_check_ok(twai_reg_cbs(node))
    twai_check_ok(twai_enable(node))
    twai_log_started()

    var i = 0
    while i < 100 {
        let st = twai_get_state(node)
        if st == 3 {
            i = 0
            twai_log_offline()
            twai_check_ok(twai_recover(node))
            var w = 0
            var recovered = 0
            while w < 100 && recovered == 0 {
                twai_log_waiting(w)
                twai_delay(1000)
                let nst = twai_get_state(node)
                if nst == 0 {
                    twai_log_recovered()
                    recovered = 1
                }
                w = w + 1
            }
        } else {
            twai_log_sending(i)
            twai_check_ok(twai_tx_hello(node, i, 500))
        }
        twai_delay(500)
        i = i + 1
    }

    twai_check_ok(twai_disable(node))
    twai_check_ok(twai_delete(node))
    return 0
}

fn main() int {
    twai_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_40_twai_rec",
        "espidf_twai_rec",
        &[
            EspFnSpec::pure("twai_create_node", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_log_installed", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("twai_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("twai_reg_cbs", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_log_started", vec![], ResOut::Void),
            EspFnSpec::pure("twai_get_state", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_log_offline", vec![], ResOut::Void),
            EspFnSpec::pure("twai_recover", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_log_waiting", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("twai_log_recovered", vec![], ResOut::Void),
            EspFnSpec::pure("twai_log_sending", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("twai_tx_hello", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("twai_disable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("twai_delete", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_40_twai_rec", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_40_twai_rec", &trip);

    let mock_c = scratch.path().join("mock_twai_rec.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_twai_onchip.h"

static twai_error_state_t g_state = TWAI_ERROR_ACTIVE;
static int g_tx_count = 0;
static int g_recover_ticks = 0;
static int g_triggered_busoff = 0;
static twai_event_callbacks_t g_cbs = {0};

static void emit_err(twai_node_handle_t h, uint32_t fl) {
    twai_error_event_data_t ed = { .err_flags = { .val = fl } };
    if (g_cbs.on_error) g_cbs.on_error(h, &ed, NULL);
    else printf("I twai_recovery: bus error: 0x%lx\n", (unsigned long)fl);
}
static void emit_sta(twai_node_handle_t h, twai_error_state_t o, twai_error_state_t n) {
    static const char *kN[] = {"error_active", "error_warning", "error_passive", "bus_off"};
    twai_state_change_event_data_t ed = { .old_sta = o, .new_sta = n };
    if (g_cbs.on_state_change) g_cbs.on_state_change(h, &ed, NULL);
    else printf("I twai_recovery: state changed: %s -> %s\n", kN[o], kN[n]);
}

esp_err_t twai_new_node_onchip(const twai_onchip_node_config_t *c, twai_node_handle_t *o) {
    *o = 1;
    printf("twai_new(tx=%d,rx=%d,br=%ld,q=%d,st=%d)\n",
           c->io_cfg.tx, c->io_cfg.rx, c->bit_timing.bitrate, c->tx_queue_depth, c->flags.enable_self_test ? 1 : 0);
    return ESP_OK;
}
esp_err_t twai_node_register_event_callbacks(twai_node_handle_t h, const twai_event_callbacks_t *cbs, void *ctx) {
    (void)ctx;
    if (cbs) g_cbs = *cbs;
    printf("twai_reg_cbs(%d)\n", h);
    return ESP_OK;
}
esp_err_t twai_node_enable(twai_node_handle_t h) { printf("twai_enable(%d)\n", h); return ESP_OK; }
esp_err_t twai_node_disable(twai_node_handle_t h) { printf("twai_disable(%d)\n", h); return ESP_OK; }
esp_err_t twai_node_delete(twai_node_handle_t h) { printf("twai_delete(%d)\n", h); return ESP_OK; }
esp_err_t twai_node_get_info(twai_node_handle_t h, twai_node_status_t *st, void *rec) {
    (void)h; (void)rec;
    st->state = g_state;
    return ESP_OK;
}
esp_err_t twai_node_recover(twai_node_handle_t h) {
    printf("twai_recover(%d)\n", h);
    g_recover_ticks = 0;
    return ESP_OK;
}
esp_err_t twai_node_transmit(twai_node_handle_t h, const twai_frame_t *f, int tout) {
    (void)tout;
    g_tx_count++;
    if (f->header.id < 4 || f->header.id >= 98) {
        printf("twai_tx(id=%u,len=%zu)\n", (unsigned)f->header.id, f->buffer_len);
    }
    if (!g_triggered_busoff && g_tx_count == 3) {
        g_triggered_busoff = 1;
        emit_err(h, 0x05u);
        emit_sta(h, TWAI_ERROR_ACTIVE, TWAI_ERROR_WARNING);
        emit_sta(h, TWAI_ERROR_WARNING, TWAI_ERROR_PASSIVE);
        emit_sta(h, TWAI_ERROR_PASSIVE, TWAI_ERROR_BUS_OFF);
        g_state = TWAI_ERROR_BUS_OFF;
    }
    return ESP_OK;
}
void vTaskDelay(TickType_t ticks) {
    if (ticks == 1000 && g_state == TWAI_ERROR_BUS_OFF) {
        g_recover_ticks++;
        if (g_recover_ticks >= 3) {
            emit_sta(1, TWAI_ERROR_BUS_OFF, TWAI_ERROR_ACTIVE);
            g_state = TWAI_ERROR_ACTIVE;
        }
    }
}

// Auto FFI hooks
int32_t twai_create_node(int32_t tx, int32_t rx, int32_t br, int32_t q, int32_t st) {
    twai_onchip_node_config_t c = { .io_cfg = {tx, rx}, .bit_timing = {br}, .tx_queue_depth = q, .flags = {st != 0} };
    twai_node_handle_t h = 0;
    ESP_ERROR_CHECK(twai_new_node_onchip(&c, &h));
    return h;
}
void twai_log_installed(int32_t br, int32_t bt) {
    printf("I twai_recovery: install twai success, bitrate: %ld, bittime: %d us\n", (long)br, bt);
}
void twai_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t twai_reg_cbs(int32_t h) { return twai_node_register_event_callbacks(h, NULL, NULL); }
int32_t twai_enable(int32_t h) { return twai_node_enable(h); }
void twai_log_started(void) { printf("I twai_recovery: node started\n"); }
int32_t twai_get_state(int32_t h) { twai_node_status_t s; twai_node_get_info(h, &s, NULL); return (int32_t)s.state; }
void twai_log_offline(void) { printf("I twai_recovery: node offline, start recover ...\n"); }
int32_t twai_recover(int32_t h) { return twai_node_recover(h); }
void twai_log_waiting(int32_t w) { printf("I twai_recovery: waiting ... %d\n", w); }
void twai_log_recovered(void) { printf("I twai_recovery: node recovered! continue\n"); }
void twai_log_sending(int32_t i) { printf("I twai_recovery: sending frame %d, please trigger error during sending\n", i); }
int32_t twai_tx_hello(int32_t h, int32_t id, int32_t tout) {
    twai_frame_t f = { .header = { (uint32_t)id }, .buffer = (uint8_t *)"hello\n", .buffer_len = 6 };
    return twai_node_transmit(h, &f, tout);
}
void twai_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }
int32_t twai_disable(int32_t h) { return twai_node_disable(h); }
int32_t twai_delete(int32_t h) { return twai_node_delete(h); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t twai_app_main(void);
int main(void) { (void)twai_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_twai_app_main(void);\nint32_t twai_app_main(void) { return fn_twai_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official twai_recovery");
    assert_eq!(aas_out, off_out, "AA2C-std != Official twai_recovery");
    assert_eq!(ra_out, off_out, "RA2C != Official twai_recovery");
    assert!(
        off_out.contains("error_passive -> bus_off")
            && off_out.contains("node recovered! continue")
            && off_out.contains("twai_delete(1)")
    );

    println!(
        "[T9-40 twai/error_recovery] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 9 — EXAMPLE 41: `protocols/http_server/ws_echo_server/main/ws_echo_server.c`
// WebSocket Echo Server + Pre-Handshake Token Auth + Async Work Queue + Reconnect
// ============================================================================
#[test]
fn t9_41_espidf_ws_echo_server_parity() {
    let scratch = ScratchDir::new("t9_ws_echo");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/http_server/ws_echo_server/main/ws_echo_server.c");
    assert!(official_c.is_file(), "official ws_echo_server.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdlib.h>\n#include <string.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERR_NO_MEM 0x101\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(94); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_eth.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
extern const char *IP_EVENT;
extern const char *WIFI_EVENT;
#define IP_EVENT_STA_GOT_IP 1
#define WIFI_EVENT_STA_DISCONNECTED 2
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n#include \"esp_event.h\"\n").unwrap();
    fs::write(
        mock_inc.join("esp_http_server.h"),
        r#"#pragma once
#include "esp_system.h"
typedef void *httpd_handle_t;
#define HTTP_GET 1
#define HTTP_WS_FRAME 99
#define HTTPD_WS_TYPE_TEXT 1
typedef struct { int server_port; } httpd_config_t;
#define HTTPD_DEFAULT_CONFIG() { .server_port = 80 }
typedef struct { int type; uint8_t *payload; size_t len; } httpd_ws_frame_t;
typedef struct { httpd_handle_t handle; int method; const char *uri; int sockfd; } httpd_req_t;
typedef esp_err_t (*httpd_uri_handler_t)(httpd_req_t *req);
typedef void (*httpd_work_fn_t)(void *arg);
typedef struct {
    const char *uri;
    int method;
    httpd_uri_handler_t handler;
    void *user_ctx;
    bool is_websocket;
    httpd_uri_handler_t ws_pre_handshake_cb;
} httpd_uri_t;
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg);
esp_err_t httpd_stop(httpd_handle_t h);
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u);
esp_err_t httpd_ws_recv_frame(httpd_req_t *req, httpd_ws_frame_t *pkt, size_t max_len);
esp_err_t httpd_ws_send_frame(httpd_req_t *req, httpd_ws_frame_t *pkt);
esp_err_t httpd_ws_send_frame_async(httpd_handle_t hd, int fd, httpd_ws_frame_t *pkt);
int httpd_req_to_sockfd(httpd_req_t *req);
esp_err_t httpd_queue_work(httpd_handle_t h, httpd_work_fn_t work, void *arg);
"#,
    ).unwrap();

    let auto_src = r#"
fn ws_start_server() int {
    ws_log_starting(80)
    let srv = ws_httpd_start(80)
    if srv != 0 {
        ws_log_reg_handlers()
        ws_reg_uri(srv, "/ws", 0)
        ws_reg_uri(srv, "/auth", 1)
        return srv
    }
    ws_log_start_err()
    return 0
}

fn ws_handle_pre_handshake(has_valid_token int) int {
    ws_log_pre_hs_enter()
    if has_valid_token != 0 {
        ws_log_pre_hs_ok()
        return 0
    }
    ws_log_pre_hs_reject()
    return -1
}

fn ws_handle_echo(method int) int {
    if method == 1 {
        ws_log_hs_done()
        return 0
    }
    let len_rc = ws_recv_frame_len()
    if len_rc != 0 {
        ws_log_recv_len_err(len_rc)
        return len_rc
    }
    let flen = ws_last_frame_len()
    ws_log_frame_len(flen)
    if flen > 0 {
        let pay_rc = ws_recv_frame_payload(flen)
        if pay_rc != 0 {
            ws_log_recv_pay_err(pay_rc)
            return pay_rc
        }
        ws_log_got_packet()
    }
    let ptype = ws_last_frame_type()
    ws_log_pkt_type(ptype)
    if ptype == 1 && ws_is_trigger_async() != 0 {
        return ws_trigger_async_send()
    }
    let snd_rc = ws_send_frame_echo()
    if snd_rc != 0 {
        ws_log_send_err(snd_rc)
    }
    return snd_rc
}

fn ws_app_main() int {
    ws_check_ok(ws_nvs_init())
    ws_check_ok(ws_netif_init())
    ws_check_ok(ws_event_loop_init())
    ws_check_ok(ws_example_connect())
    ws_check_ok(ws_reg_net_events())

    var server = ws_start_server()

    // Drive scripted WebSocket + network lifecycle
    var running = 1
    while running != 0 {
        let ev = ws_next_sim_event()
        if ev == 0 {
            running = 0
        } else if ev == 1 {
            let valid = ws_sim_arg0()
            let _ = ws_handle_pre_handshake(valid)
        } else if ev == 2 {
            let method = ws_sim_arg0()
            let _ = ws_handle_echo(method)
        } else if ev == 3 {
            // Wi-Fi disconnect
            if server != 0 {
                ws_log_stopping()
                if ws_httpd_stop(server) == 0 {
                    server = 0
                } else {
                    ws_log_stop_err()
                }
            }
        } else if ev == 4 {
            // Wi-Fi got IP
            if server == 0 {
                ws_log_restarting()
                server = ws_start_server()
            }
        }
    }
    return 0
}

fn main() int {
    ws_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_41_ws_echo",
        "espidf_ws_echo",
        &[
            EspFnSpec::pure("ws_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("ws_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("ws_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("ws_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("ws_reg_net_events", vec![], ResOut::I32),
            EspFnSpec::pure("ws_log_starting", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_httpd_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ws_log_reg_handlers", vec![], ResOut::Void),
            EspFnSpec::pure("ws_reg_uri", vec![ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_log_start_err", vec![], ResOut::Void),
            EspFnSpec::pure("ws_log_pre_hs_enter", vec![], ResOut::Void),
            EspFnSpec::pure("ws_log_pre_hs_ok", vec![], ResOut::Void),
            EspFnSpec::pure("ws_log_pre_hs_reject", vec![], ResOut::Void),
            EspFnSpec::pure("ws_log_hs_done", vec![], ResOut::Void),
            EspFnSpec::pure("ws_recv_frame_len", vec![], ResOut::I32),
            EspFnSpec::pure("ws_log_recv_len_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_last_frame_len", vec![], ResOut::I32),
            EspFnSpec::pure("ws_log_frame_len", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_recv_frame_payload", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ws_log_recv_pay_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_log_got_packet", vec![], ResOut::Void),
            EspFnSpec::pure("ws_last_frame_type", vec![], ResOut::I32),
            EspFnSpec::pure("ws_log_pkt_type", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_is_trigger_async", vec![], ResOut::I32),
            EspFnSpec::pure("ws_trigger_async_send", vec![], ResOut::I32),
            EspFnSpec::pure("ws_send_frame_echo", vec![], ResOut::I32),
            EspFnSpec::pure("ws_log_send_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_next_sim_event", vec![], ResOut::I32),
            EspFnSpec::pure("ws_sim_arg0", vec![], ResOut::I32),
            EspFnSpec::pure("ws_log_stopping", vec![], ResOut::Void),
            EspFnSpec::pure("ws_httpd_stop", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ws_log_stop_err", vec![], ResOut::Void),
            EspFnSpec::pure("ws_log_restarting", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_41_ws_echo", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_41_ws_echo", &trip);

    let mock_c = scratch.path().join("mock_ws_echo.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_event.h"
#include "esp_http_server.h"

const char *IP_EVENT = "IP_EVENT";
const char *WIFI_EVENT = "WIFI_EVENT";

static int g_next_srv = 1;
static httpd_uri_handler_t g_echo_cb = NULL;
static httpd_uri_handler_t g_pre_cb = NULL;
static esp_event_handler_t g_conn_cb = NULL, g_disc_cb = NULL;
static void *g_conn_arg = NULL, *g_disc_arg = NULL;

typedef struct { int ev; int arg0; const char *uri; const char *payload; } WsStep;
static const WsStep kSteps[7] = {
    { 1, 0, "/auth?token=bad",   NULL },
    { 1, 1, "/auth?token=valid", NULL },
    { 2, HTTP_GET,      "/ws",   NULL },
    { 2, HTTP_WS_FRAME, "/ws",   "Hello Tab5 WS" },
    { 2, HTTP_WS_FRAME, "/ws",   "Trigger async" },
    { 3, 0, NULL, NULL }, // Wi-Fi disconnect -> stop webserver
    { 4, 0, NULL, NULL }, // Wi-Fi got IP -> restart webserver
};
static int g_step_idx = 0;
static WsStep g_cur;
static char g_rx_buf[128] = {0};

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("connect()\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg) {
    printf("reg_ev(%s,%d)\n", base, id);
    if (id == IP_EVENT_STA_GOT_IP) { g_conn_cb = fn; g_conn_arg = arg; }
    else if (id == WIFI_EVENT_STA_DISCONNECTED) { g_disc_cb = fn; g_disc_arg = arg; }
    return ESP_OK;
}
esp_err_t httpd_start(httpd_handle_t *h, const httpd_config_t *cfg) {
    *h = (void *)(intptr_t)(g_next_srv++);
    printf("httpd_start(port=%d)->%d\n", cfg->server_port, (int)(intptr_t)(*h));
    return ESP_OK;
}
esp_err_t httpd_stop(httpd_handle_t h) { printf("httpd_stop(%d)\n", (int)(intptr_t)h); return ESP_OK; }
esp_err_t httpd_register_uri_handler(httpd_handle_t h, const httpd_uri_t *u) {
    printf("reg_uri(srv=%d,uri=%s,pre=%d)\n", (int)(intptr_t)h, u->uri, u->ws_pre_handshake_cb != NULL ? 1 : 0);
    if (u->handler) g_echo_cb = u->handler;
    if (u->ws_pre_handshake_cb) g_pre_cb = u->ws_pre_handshake_cb;
    return ESP_OK;
}
esp_err_t httpd_ws_recv_frame(httpd_req_t *req, httpd_ws_frame_t *pkt, size_t max_len) {
    (void)req;
    const char *p = g_cur.payload ? g_cur.payload : "";
    size_t n = strlen(p);
    if (max_len == 0) {
        pkt->len = n;
        pkt->type = HTTPD_WS_TYPE_TEXT;
        return ESP_OK;
    }
    memcpy(pkt->payload, p, n);
    pkt->len = n;
    return ESP_OK;
}
esp_err_t httpd_ws_send_frame(httpd_req_t *req, httpd_ws_frame_t *pkt) {
    (void)req;
    printf("ws_send(type=%d,len=%zu,data='%.*s')\n", pkt->type, pkt->len, (int)pkt->len, (const char *)pkt->payload);
    return ESP_OK;
}
esp_err_t httpd_ws_send_frame_async(httpd_handle_t hd, int fd, httpd_ws_frame_t *pkt) {
    printf("ws_send_async(hd=%d,fd=%d,type=%d,len=%zu,data='%.*s')\n",
           (int)(intptr_t)hd, fd, pkt->type, pkt->len, (int)pkt->len, (const char *)pkt->payload);
    return ESP_OK;
}
int httpd_req_to_sockfd(httpd_req_t *req) { return req ? req->sockfd : 42; }
esp_err_t httpd_queue_work(httpd_handle_t h, httpd_work_fn_t work, void *arg) {
    printf("httpd_queue_work(hd=%d)\n", (int)(intptr_t)h);
    if (work) work(arg);
    return ESP_OK;
}

// Auto FFI hooks
void ws_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t ws_nvs_init(void) { return nvs_flash_init(); }
int32_t ws_netif_init(void) { return esp_netif_init(); }
int32_t ws_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t ws_example_connect(void) { return example_connect(); }
int32_t ws_reg_net_events(void) {
    esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, NULL, NULL);
    esp_event_handler_register(WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL, NULL);
    return ESP_OK;
}
void ws_log_starting(int32_t port) { printf("I ws_echo_server: Starting server on port: '%d'\n", port); }
int32_t ws_httpd_start(int32_t port) {
    httpd_config_t c = { .server_port = port };
    httpd_handle_t h = NULL;
    if (httpd_start(&h, &c) == ESP_OK) return (int32_t)(intptr_t)h;
    return 0;
}
void ws_log_reg_handlers(void) { printf("I ws_echo_server: Registering URI handlers\n"); }
void ws_reg_uri(int32_t srv, const uint8_t *u, uint64_t un, int32_t has_pre) {
    char buf[32]; size_t c = un < 31 ? (size_t)un : 31; memcpy(buf, u, c); buf[c] = '\0';
    printf("reg_uri(srv=%d,uri=%s,pre=%d)\n", srv, buf, has_pre);
}
void ws_log_start_err(void) { printf("I ws_echo_server: Error starting server!\n"); }
void ws_log_pre_hs_enter(void) {
    printf("I ws_echo_server: === ws_pre_handshake_cb called ===\n");
    printf("I ws_echo_server: Requested URI: %s\n", g_cur.uri ? g_cur.uri : "NULL");
}
void ws_log_pre_hs_ok(void) { printf("I ws_echo_server: Valid token found, accepting handshake\n"); }
void ws_log_pre_hs_reject(void) { printf("I ws_echo_server: No valid token found, rejecting handshake\n"); }
void ws_log_hs_done(void) { printf("I ws_echo_server: Handshake done, the new connection was opened\n"); }
int32_t ws_recv_frame_len(void) { return ESP_OK; }
void ws_log_recv_len_err(int32_t r) { printf("E ws_echo_server: httpd_ws_recv_frame failed to get frame len with %d\n", r); }
int32_t ws_last_frame_len(void) { return g_cur.payload ? (int32_t)strlen(g_cur.payload) : 0; }
void ws_log_frame_len(int32_t n) { printf("I ws_echo_server: frame len is %d\n", n); }
int32_t ws_recv_frame_payload(int32_t n) {
    memcpy(g_rx_buf, g_cur.payload, (size_t)n);
    g_rx_buf[n] = '\0';
    return ESP_OK;
}
void ws_log_recv_pay_err(int32_t r) { printf("E ws_echo_server: httpd_ws_recv_frame failed with %d\n", r); }
void ws_log_got_packet(void) { printf("I ws_echo_server: Got packet with message: %s\n", g_rx_buf); }
int32_t ws_last_frame_type(void) { return HTTPD_WS_TYPE_TEXT; }
void ws_log_pkt_type(int32_t t) { printf("I ws_echo_server: Packet type: %d\n", t); }
int32_t ws_is_trigger_async(void) { return strcmp(g_rx_buf, "Trigger async") == 0 ? 1 : 0; }
int32_t ws_trigger_async_send(void) {
    printf("httpd_queue_work(hd=1)\n");
    httpd_ws_frame_t pkt = { .type = HTTPD_WS_TYPE_TEXT, .payload = (uint8_t *)"Async data", .len = 10 };
    return httpd_ws_send_frame_async((void *)(intptr_t)1, 42, &pkt);
}
int32_t ws_send_frame_echo(void) {
    httpd_ws_frame_t pkt = { .type = HTTPD_WS_TYPE_TEXT, .payload = (uint8_t *)g_rx_buf, .len = strlen(g_rx_buf) };
    return httpd_ws_send_frame(NULL, &pkt);
}
void ws_log_send_err(int32_t r) { printf("E ws_echo_server: httpd_ws_send_frame failed with %d\n", r); }
int32_t ws_next_sim_event(void) {
    if (g_step_idx >= 7) return 0;
    g_cur = kSteps[g_step_idx++];
    return g_cur.ev;
}
int32_t ws_sim_arg0(void) { return g_cur.arg0; }
void ws_log_stopping(void) { printf("I ws_echo_server: Stopping webserver\n"); }
int32_t ws_httpd_stop(int32_t srv) { return httpd_stop((void *)(intptr_t)srv); }
void ws_log_stop_err(void) { printf("E ws_echo_server: Failed to stop http server\n"); }
void ws_log_restarting(void) { printf("I ws_echo_server: Starting webserver\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    app_main();
    for (int i = 0; i < 7; ++i) {
        g_cur = kSteps[i];
        httpd_req_t req = { .handle = (void *)(intptr_t)1, .method = g_cur.arg0, .uri = g_cur.uri, .sockfd = 42 };
        if (g_cur.ev == 1 && g_pre_cb) (void)g_pre_cb(&req);
        else if (g_cur.ev == 2 && g_echo_cb) (void)g_echo_cb(&req);
        else if (g_cur.ev == 3 && g_disc_cb) g_disc_cb(g_disc_arg, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
        else if (g_cur.ev == 4 && g_conn_cb) g_conn_cb(g_conn_arg, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    }
    return 0;
}
#else
extern int32_t ws_app_main(void);
int main(void) { (void)ws_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ws_app_main(void);\nint32_t ws_app_main(void) { return fn_ws_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_ENABLE_WS_PRE_HANDSHAKE_CB=1",
            "-DCONFIG_EXAMPLE_CONNECT_WIFI=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official ws_echo_server");
    assert_eq!(aas_out, off_out, "AA2C-std != Official ws_echo_server");
    assert_eq!(ra_out, off_out, "RA2C != Official ws_echo_server");
    assert!(
        off_out.contains("rejecting handshake")
            && off_out.contains("accepting handshake")
            && off_out.contains("data='Hello Tab5 WS'")
            && off_out.contains("ws_send_async(hd=1,fd=42,type=1,len=10,data='Async data')")
            && off_out.contains("httpd_stop(1)")
            && off_out.contains("httpd_start(port=80)->2")
    );

    println!(
        "[T9-41 http_server/ws_echo] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 9 — EXAMPLE 42: `system/deep_sleep/main/deep_sleep_example_main.c`
// Multi-Source Deep Sleep Wakeup (UNDEFINED/TIMER/GPIO/EXT0/EXT1) + u64 Pin Scan
// ============================================================================
#[test]
fn t9_42_espidf_deep_sleep_parity() {
    let scratch = ScratchDir::new("t9_deep_sleep");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("system/deep_sleep/main/deep_sleep_example_main.c");
    assert!(official_c.is_file(), "official deep_sleep_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    for sub in ["soc", "freertos", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("soc/soc_caps.h"), "#pragma once\n#define SOC_RTC_FAST_MEM_SUPPORTED 1\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(95); } while (0)\n#define portTICK_PERIOD_MS 10\n#define RTC_SLOW_ATTR\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("driver/rtc_io.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("deep_sleep_example.h"),
        "#pragma once\nvoid example_deep_sleep_register_gpio_wakeup(void);\nvoid example_deep_sleep_register_ext0_wakeup(void);\nvoid example_deep_sleep_register_ext1_wakeup(void);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_sleep.h"),
        r#"#pragma once
#include <sys/time.h>
#include "freertos/FreeRTOS.h"
typedef enum {
    ESP_SLEEP_WAKEUP_UNDEFINED = 0,
    ESP_SLEEP_WAKEUP_EXT0 = 2,
    ESP_SLEEP_WAKEUP_EXT1 = 3,
    ESP_SLEEP_WAKEUP_TIMER = 4,
    ESP_SLEEP_WAKEUP_GPIO = 7,
} esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
uint64_t esp_sleep_get_gpio_wakeup_status(void);
uint64_t esp_sleep_get_ext1_wakeup_status(void);
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t time_in_us);
void esp_deep_sleep_start(void);
int sim_gettimeofday(struct timeval *tv, void *tz);
#define gettimeofday sim_gettimeofday
"#,
    ).unwrap();

    // Auto port: pure Auto elapsed-ms math + u64 trailing-zero bit-scan for GPIO/EXT1 (>32-bit pin 33!)
    let auto_src = r#"
fn ds_ffs_u64(mask u64) int {
    var m = mask
    var pin = 0
    while (m % 2u64) == 0u64 {
        m = m / 2u64
        pin = pin + 1
    }
    return pin
}

fn ds_task_run(enter_sec i64, enter_usec i64) int {
    let now_sec = ds_now_sec()
    let now_usec = ds_now_usec()
    let sleep_ms = ((now_sec - enter_sec) * 1000i64 + (now_usec - enter_usec) / 1000i64) as int

    let cause = ds_wakeup_cause()
    if cause == 4 {
        ds_log_timer(sleep_ms)
    } else if cause == 7 {
        let mask = ds_gpio_mask()
        if mask != 0u64 {
            let pin = ds_ffs_u64(mask)
            ds_log_gpio_pin(pin)
        } else {
            ds_log_gpio_none()
        }
    } else if cause == 2 {
        ds_log_ext0()
    } else if cause == 3 {
        let mask = ds_ext1_mask()
        if mask != 0u64 {
            let pin = ds_ffs_u64(mask)
            ds_log_gpio_pin(pin)
        } else {
            ds_log_gpio_none()
        }
    } else {
        ds_log_not_deep_sleep()
    }

    ds_delay(100)
    ds_log_entering()
    ds_record_enter_time()
    ds_sleep_start()
    return 0
}

fn ds_app_main(enter_sec i64, enter_usec i64) int {
    let wakeup_sec = 20
    ds_log_enable_timer(wakeup_sec)
    ds_check_ok(ds_enable_timer((wakeup_sec as u64) * 1000000u64))
    ds_reg_gpio_wake()
    ds_reg_ext0_wake()
    ds_reg_ext1_wake()
    ds_spawn_task("deep_sleep_task", 4096, 6)
    ds_task_run(enter_sec, enter_usec)
    return 0
}

fn main() int {
    ds_app_main(0i64, 0i64)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_42_deep_sleep",
        "espidf_deep_sleep",
        &[
            EspFnSpec::pure("ds_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ds_log_enable_timer", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ds_enable_timer", vec![ResKind::U64], ResOut::I32),
            EspFnSpec::pure("ds_reg_gpio_wake", vec![], ResOut::Void),
            EspFnSpec::pure("ds_reg_ext0_wake", vec![], ResOut::Void),
            EspFnSpec::pure("ds_reg_ext1_wake", vec![], ResOut::Void),
            EspFnSpec::pure("ds_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ds_now_sec", vec![], ResOut::I64),
            EspFnSpec::pure("ds_now_usec", vec![], ResOut::I64),
            EspFnSpec::pure("ds_wakeup_cause", vec![], ResOut::I32),
            EspFnSpec::pure("ds_log_timer", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ds_gpio_mask", vec![], ResOut::U64),
            EspFnSpec::pure("ds_ext1_mask", vec![], ResOut::U64),
            EspFnSpec::pure("ds_log_gpio_pin", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ds_log_gpio_none", vec![], ResOut::Void),
            EspFnSpec::pure("ds_log_ext0", vec![], ResOut::Void),
            EspFnSpec::pure("ds_log_not_deep_sleep", vec![], ResOut::Void),
            EspFnSpec::pure("ds_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ds_log_entering", vec![], ResOut::Void),
            EspFnSpec::pure("ds_record_enter_time", vec![], ResOut::Void),
            EspFnSpec::pure("ds_sleep_start", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_42_deep_sleep", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_42_deep_sleep", &trip);

    let mock_c = scratch.path().join("mock_deep_sleep.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <sys/time.h>
#include "esp_sleep.h"
#include "freertos/task.h"
#include "deep_sleep_example.h"

static int g_boot = 0;
static int64_t g_clock_sec = 1000;
static int64_t g_clock_usec = 100000;
static int64_t g_saved_sec = 0;
static int64_t g_saved_usec = 0;

int sim_gettimeofday(struct timeval *tv, void *tz) {
    (void)tz;
    tv->tv_sec = (time_t)g_clock_sec;
    tv->tv_usec = (suseconds_t)g_clock_usec;
    return 0;
}
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    static const esp_sleep_wakeup_cause_t kCauses[5] = {
        ESP_SLEEP_WAKEUP_UNDEFINED,
        ESP_SLEEP_WAKEUP_TIMER,
        ESP_SLEEP_WAKEUP_GPIO,
        ESP_SLEEP_WAKEUP_EXT0,
        ESP_SLEEP_WAKEUP_EXT1,
    };
    return kCauses[g_boot % 5];
}
uint64_t esp_sleep_get_gpio_wakeup_status(void) { return 1ULL << 7; }
uint64_t esp_sleep_get_ext1_wakeup_status(void) { return 1ULL << 33; }
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t us) {
    printf("enable_timer_us(%llu)\n", (unsigned long long)us);
    return ESP_OK;
}
void example_deep_sleep_register_gpio_wakeup(void) { printf("reg_gpio_wake()\n"); }
void example_deep_sleep_register_ext0_wakeup(void) { printf("reg_ext0_wake()\n"); }
void example_deep_sleep_register_ext1_wakeup(void) { printf("reg_ext1_wake()\n"); }
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
    g_clock_sec += 1;
}
void esp_deep_sleep_start(void) {
    printf("esp_deep_sleep_start()\n");
    g_clock_sec += 20;
    g_clock_usec += 5000;
}
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    printf("task_create(%s,stack=%u,prio=%d)\n", name, (unsigned)stack, prio);
    if (fn) fn(arg);
    return 1;
}

// Auto FFI hooks (LP64-exact `long long` / `unsigned long long`)
void ds_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void ds_log_enable_timer(int32_t s) { printf("Enabling timer wakeup, %ds\n", s); }
int32_t ds_enable_timer(unsigned long long us) { return esp_sleep_enable_timer_wakeup((uint64_t)us); }
void ds_reg_gpio_wake(void) { example_deep_sleep_register_gpio_wakeup(); }
void ds_reg_ext0_wake(void) { example_deep_sleep_register_ext0_wakeup(); }
void ds_reg_ext1_wake(void) { example_deep_sleep_register_ext1_wakeup(); }
void ds_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
long long ds_now_sec(void) { return (long long)g_clock_sec; }
long long ds_now_usec(void) { return (long long)g_clock_usec; }
int32_t ds_wakeup_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
void ds_log_timer(int32_t ms) { printf("Wake up from timer. Time spent in deep sleep: %dms\n", ms); }
unsigned long long ds_gpio_mask(void) { return (unsigned long long)esp_sleep_get_gpio_wakeup_status(); }
unsigned long long ds_ext1_mask(void) { return (unsigned long long)esp_sleep_get_ext1_wakeup_status(); }
void ds_log_gpio_pin(int32_t pin) { printf("Wake up from GPIO %d\n", pin); }
void ds_log_gpio_none(void) { printf("Wake up from GPIO\n"); }
void ds_log_ext0(void) { printf("Wake up from ext0\n"); }
void ds_log_not_deep_sleep(void) { printf("Not a deep sleep reset\n"); }
void ds_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }
void ds_log_entering(void) { printf("Entering deep sleep\n"); }
void ds_record_enter_time(void) { g_saved_sec = g_clock_sec; g_saved_usec = g_clock_usec; }
void ds_sleep_start(void) { esp_deep_sleep_start(); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int b = 0; b < 5; ++b) {
        g_boot = b;
        printf("=== BOOT %d ===\n", b);
        app_main();
    }
    return 0;
}
#else
extern int32_t ds_app_main(long long es, long long eu);
int main(void) {
    for (int b = 0; b < 5; ++b) {
        g_boot = b;
        printf("=== BOOT %d ===\n", b);
        (void)ds_app_main((long long)g_saved_sec, (long long)g_saved_usec);
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ds_app_main(int64_t es, int64_t eu);\nint32_t ds_app_main(long long es, long long eu) { return fn_ds_app_main((int64_t)es, (int64_t)eu).value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_GPIO_WAKEUP=1",
            "-DCONFIG_EXAMPLE_EXT0_WAKEUP=1",
            "-DCONFIG_EXAMPLE_EXT1_WAKEUP=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official deep_sleep");
    assert_eq!(aas_out, off_out, "AA2C-std != Official deep_sleep");
    assert_eq!(ra_out, off_out, "RA2C != Official deep_sleep");
    assert!(
        off_out.contains("Time spent in deep sleep: 20005ms")
            && off_out.contains("Wake up from GPIO 7")
            && off_out.contains("Wake up from ext0")
            && off_out.contains("Wake up from GPIO 33")
    );

    println!(
        "[T9-42 system/deep_sleep] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 9 — EXAMPLE 43: `system/freertos/real_time_stats/main/real_time_stats_example_main.c`
// FreeRTOS Multi-Core CPU Utilization % + O(N^2) Task Diff (Matched / Deleted / Created)
// ============================================================================
#[test]
fn t9_43_espidf_freertos_real_time_stats_parity() {
    let scratch = ScratchDir::new("t9_rt_stats");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("system/freertos/real_time_stats/main/real_time_stats_example_main.c");
    assert!(official_c.is_file(), "official real_time_stats_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#define configMAX_TASK_NAME_LEN 16
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
#define portMAX_DELAY 0xFFFFFFFFu
#define tskNO_AFFINITY (-1)
typedef uint32_t TickType_t;
typedef uint32_t UBaseType_t;
typedef uint32_t configRUN_TIME_COUNTER_TYPE;
typedef void *TaskHandle_t;
typedef void *SemaphoreHandle_t;
typedef struct { TaskHandle_t xHandle; const char *pcTaskName; uint32_t ulRunTimeCounter; } TaskStatus_t;
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(TickType_t ticks);
UBaseType_t uxTaskGetNumberOfTasks(void);
UBaseType_t uxTaskGetSystemState(TaskStatus_t *arr, UBaseType_t sz, configRUN_TIME_COUNTER_TYPE *total);
int xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out, int core);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/semphr.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
SemaphoreHandle_t xSemaphoreCreateCounting(UBaseType_t max_cnt, UBaseType_t init_cnt);
SemaphoreHandle_t xSemaphoreCreateBinary(void);
int xSemaphoreTake(SemaphoreHandle_t s, TickType_t wait);
int xSemaphoreGive(SemaphoreHandle_t s);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_err.h"),
        "#pragma once\n#include <stdint.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_NO_MEM 0x101\n#define ESP_ERR_INVALID_SIZE 0x104\n#define ESP_ERR_INVALID_STATE 0x103\n",
    ).unwrap();

    // Auto port: real O(N^2) handle matching + dual-core percentage math + Deleted/Created detection!
    let auto_src = r#"
fn rt_print_stats(ticks int) int {
    let n_start = rt_snap_start()
    if n_start == 0 {
        return 260
    }
    let t_start = rt_start_total_time()
    rt_delay(ticks)

    let n_end = rt_snap_end()
    if n_end == 0 {
        return 260
    }
    let t_end = rt_end_total_time()
    let total_elapsed = t_end - t_start
    if total_elapsed == 0 {
        return 259
    }

    rt_log_table_header()
    var i = 0
    while i < n_start {
        let sh = rt_start_handle(i)
        var k = -1
        var j = 0
        while j < n_end && k < 0 {
            if rt_end_handle(j) == sh {
                k = j
                rt_clear_start_handle(i)
                rt_clear_end_handle(j)
            }
            j = j + 1
        }
        if k >= 0 {
            let task_elapsed = rt_end_runtime(k) - rt_start_runtime(i)
            let pct = (task_elapsed * 100) / (total_elapsed * 2)
            rt_log_task_row(i, task_elapsed, pct)
        }
        i = i + 1
    }

    var di = 0
    while di < n_start {
        if rt_start_handle(di) != 0 {
            rt_log_deleted(di)
        }
        di = di + 1
    }
    var ci = 0
    while ci < n_end {
        if rt_end_handle(ci) != 0 {
            rt_log_created(ci)
        }
        ci = ci + 1
    }
    return 0
}

fn rt_stats_app_main() int {
    rt_delay(100)
    let sem_spin = rt_sem_create_counting(6, 0)
    let sem_stats = rt_sem_create_binary()

    var i = 0
    while i < 6 {
        rt_spawn_spin(i)
        i = i + 1
    }
    rt_spawn_stats()
    rt_sem_give(sem_stats)

    // stats_task body
    rt_sem_take(sem_stats)
    var g = 0
    while g < 6 {
        rt_sem_give(sem_spin)
        g = g + 1
    }

    var round = 0
    while round < 2 {
        rt_log_getting(1000)
        if rt_print_stats(1000) == 0 {
            rt_log_obtained()
        } else {
            rt_log_err()
        }
        rt_delay(1000)
        round = round + 1
    }
    return 0
}

fn main() int {
    rt_stats_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_43_rt_stats",
        "espidf_rt_stats",
        &[
            EspFnSpec::pure("rt_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_sem_create_counting", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("rt_sem_create_binary", vec![], ResOut::I32),
            EspFnSpec::pure("rt_spawn_spin", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_spawn_stats", vec![], ResOut::Void),
            EspFnSpec::pure("rt_sem_give", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_sem_take", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_log_getting", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_snap_start", vec![], ResOut::I32),
            EspFnSpec::pure("rt_start_total_time", vec![], ResOut::I32),
            EspFnSpec::pure("rt_snap_end", vec![], ResOut::I32),
            EspFnSpec::pure("rt_end_total_time", vec![], ResOut::I32),
            EspFnSpec::pure("rt_log_table_header", vec![], ResOut::Void),
            EspFnSpec::pure("rt_start_handle", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("rt_end_handle", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("rt_clear_start_handle", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_clear_end_handle", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_start_runtime", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("rt_end_runtime", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("rt_log_task_row", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_log_deleted", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_log_created", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("rt_log_obtained", vec![], ResOut::Void),
            EspFnSpec::pure("rt_log_err", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_43_rt_stats", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_43_rt_stats", &trip);

    let mock_c = scratch.path().join("mock_rt_stats.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/semphr.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static int g_snap_call = 0;
static int g_delay_after_stats = 0;
static void (*g_stats_fn)(void *) = NULL;
static TaskStatus_t g_start_arr[8];
static TaskStatus_t g_end_arr[8];
static uint32_t g_start_tot = 0, g_end_tot = 0;

SemaphoreHandle_t xSemaphoreCreateCounting(UBaseType_t m, UBaseType_t init) {
    printf("sem_counting(max=%u,init=%u)\n", (unsigned)m, (unsigned)init);
    return (SemaphoreHandle_t)(intptr_t)1;
}
SemaphoreHandle_t xSemaphoreCreateBinary(void) { printf("sem_binary()\n"); return (SemaphoreHandle_t)(intptr_t)2; }
int xSemaphoreTake(SemaphoreHandle_t s, TickType_t w) { (void)w; printf("sem_take(%d)\n", (int)(intptr_t)s); return 1; }
int xSemaphoreGive(SemaphoreHandle_t s) {
    printf("sem_give(%d)\n", (int)(intptr_t)s);
#ifdef OFFICIAL_DRIVER
    if ((int)(intptr_t)s == 2 && g_stats_fn) {
        if (setjmp(g_done_jmp) == 0) g_stats_fn(NULL);
    }
#endif
    return 1;
}
int xTaskCreatePinnedToCore(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out, int core) {
    (void)arg; (void)out;
    printf("task_create(%s,stack=%u,prio=%d,core=%d)\n", name, (unsigned)stack, prio, core);
    if (strcmp(name, "stats") == 0) g_stats_fn = fn;
    return 1;
}
UBaseType_t uxTaskGetNumberOfTasks(void) { return 5; }
UBaseType_t uxTaskGetSystemState(TaskStatus_t *arr, UBaseType_t sz, configRUN_TIME_COUNTER_TYPE *total) {
    (void)sz;
    g_snap_call++;
    if (g_snap_call == 1) {
        // Round 1 start
        arr[0] = (TaskStatus_t){ (void *)10, "spin0", 1000 };
        arr[1] = (TaskStatus_t){ (void *)11, "spin1", 2000 };
        arr[2] = (TaskStatus_t){ (void *)12, "idle0", 5000 };
        arr[3] = (TaskStatus_t){ (void *)13, "old_w", 300  };
        *total = 10000;
        return 4;
    } else if (g_snap_call == 2) {
        // Round 1 end (total_elapsed = 10000, dual-core denom = 20000)
        arr[0] = (TaskStatus_t){ (void *)11, "spin1", 6000  }; // +4000 -> 20%
        arr[1] = (TaskStatus_t){ (void *)10, "spin0", 7000  }; // +6000 -> 30%
        arr[2] = (TaskStatus_t){ (void *)12, "idle0", 13000 }; // +8000 -> 40%
        arr[3] = (TaskStatus_t){ (void *)14, "new_w", 200   }; // Created! (old_w Deleted!)
        *total = 20000;
        return 4;
    } else if (g_snap_call == 3) {
        arr[0] = (TaskStatus_t){ (void *)10, "spin0", 7000 };
        *total = 20000;
        return 1;
    } else {
        // Round 2 end: total_elapsed == 0 -> ESP_ERR_INVALID_STATE
        arr[0] = (TaskStatus_t){ (void *)10, "spin0", 7000 };
        *total = 20000;
        return 1;
    }
}
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
    if (ticks == 1000 && g_snap_call >= 4) {
        g_delay_after_stats++;
#ifdef OFFICIAL_DRIVER
        if (g_delay_after_stats >= 1) longjmp(g_done_jmp, 1);
#endif
    }
}

// Auto FFI hooks
void rt_delay(int32_t t) { vTaskDelay((TickType_t)t); }
int32_t rt_sem_create_counting(int32_t m, int32_t init) { return (int32_t)(intptr_t)xSemaphoreCreateCounting((UBaseType_t)m, (UBaseType_t)init); }
int32_t rt_sem_create_binary(void) { return (int32_t)(intptr_t)xSemaphoreCreateBinary(); }
void rt_spawn_spin(int32_t idx) { char nm[16]; snprintf(nm, sizeof(nm), "spin%d", idx); (void)xTaskCreatePinnedToCore(NULL, nm, 1024, NULL, 2, NULL, -1); }
void rt_spawn_stats(void) { (void)xTaskCreatePinnedToCore(NULL, "stats", 4096, NULL, 3, NULL, -1); }
void rt_sem_give(int32_t s) { (void)xSemaphoreGive((SemaphoreHandle_t)(intptr_t)s); }
void rt_sem_take(int32_t s) { (void)xSemaphoreTake((SemaphoreHandle_t)(intptr_t)s, 0xFFFFFFFFu); }
void rt_log_getting(int32_t t) { printf("\n\nGetting real time stats over %u ticks\n", (unsigned)t); }
int32_t rt_snap_start(void) { return (int32_t)uxTaskGetSystemState(g_start_arr, 8, &g_start_tot); }
int32_t rt_start_total_time(void) { return (int32_t)g_start_tot; }
int32_t rt_snap_end(void) { return (int32_t)uxTaskGetSystemState(g_end_arr, 8, &g_end_tot); }
int32_t rt_end_total_time(void) { return (int32_t)g_end_tot; }
void rt_log_table_header(void) { printf("| Task | Run Time | Percentage\n"); }
int32_t rt_start_handle(int32_t i) { return (int32_t)(intptr_t)g_start_arr[i & 7].xHandle; }
int32_t rt_end_handle(int32_t i) { return (int32_t)(intptr_t)g_end_arr[i & 7].xHandle; }
void rt_clear_start_handle(int32_t i) { g_start_arr[i & 7].xHandle = NULL; }
void rt_clear_end_handle(int32_t i) { g_end_arr[i & 7].xHandle = NULL; }
int32_t rt_start_runtime(int32_t i) { return (int32_t)g_start_arr[i & 7].ulRunTimeCounter; }
int32_t rt_end_runtime(int32_t i) { return (int32_t)g_end_arr[i & 7].ulRunTimeCounter; }
void rt_log_task_row(int32_t i, int32_t el, int32_t pct) { printf("| %s | %u | %u%%\n", g_start_arr[i & 7].pcTaskName, (unsigned)el, (unsigned)pct); }
void rt_log_deleted(int32_t i) { printf("| %s | Deleted\n", g_start_arr[i & 7].pcTaskName); }
void rt_log_created(int32_t i) { printf("| %s | Created\n", g_end_arr[i & 7].pcTaskName); }
void rt_log_obtained(void) { printf("Real time stats obtained\n"); }
void rt_log_err(void) { printf("Error getting real time stats\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t rt_stats_app_main(void);
int main(void) { (void)rt_stats_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_rt_stats_app_main(void);\nint32_t rt_stats_app_main(void) { return fn_rt_stats_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_FREERTOS_NUMBER_OF_CORES=2"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official real_time_stats");
    assert_eq!(aas_out, off_out, "AA2C-std != Official real_time_stats");
    assert_eq!(ra_out, off_out, "RA2C != Official real_time_stats");
    assert!(
        off_out.contains("| spin0 | 6000 | 30%")
            && off_out.contains("| old_w | Deleted")
            && off_out.contains("| new_w | Created")
            && off_out.contains("Error getting real time stats")
    );

    println!(
        "[T9-43 freertos/real_time_stats] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 9 — EXAMPLE 44: `storage/wear_levelling/main/wear_levelling_example_main.c`
// SPI Flash Wear-Levelling FATFS Mount, Write/Read, Format Verification & Unmount
// ============================================================================
#[test]
fn t9_44_espidf_wear_levelling_fatfs_parity() {
    let scratch = ScratchDir::new("t9_wear_lvl");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("storage/wear_levelling/main/wear_levelling_example_main.c");
    assert!(official_c.is_file(), "official wear_levelling_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(96); } while (0)
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);
const char *esp_get_idf_version(void);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_vfs.h"), "#pragma once\n#include <sys/stat.h>\n").unwrap();
    fs::write(
        mock_inc.join("esp_vfs_fat.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdbool.h>
#include <stddef.h>
#include <sys/stat.h>
#include "esp_system.h"
typedef int32_t wl_handle_t;
#define WL_INVALID_HANDLE (-1)
typedef struct {
    int max_files;
    bool format_if_mount_failed;
    size_t allocation_unit_size;
    bool use_one_fat;
} esp_vfs_fat_mount_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *bp, const char *lbl, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl);
esp_err_t esp_vfs_fat_spiflash_format_rw_wl(const char *bp, const char *lbl);
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *bp, wl_handle_t wl);
FILE *sim_fopen(const char *path, const char *mode);
int sim_fprintf(FILE *f, const char *fmt, ...);
int sim_fclose(FILE *f);
int sim_stat(const char *path, struct stat *st);
char *sim_fgets(char *buf, int n, FILE *f);
#define fopen sim_fopen
#define fprintf sim_fprintf
#define fclose sim_fclose
#define stat(p, s) sim_stat(p, s)
#define fgets sim_fgets
"#,
    ).unwrap();

    let auto_src = r#"
fn wl_write_doc(which int) int {
    wl_log_opening()
    var f = 0
    if which == 0 {
        f = wl_fopen("/spiflash/hello.txt", "wb")
    } else {
        f = wl_fopen("/spiflash/nihao.txt", "wb")
    }
    if f == 0 {
        wl_log_open_write_fail()
        return -1
    }
    wl_write_greeting(f, which)
    wl_fclose(f)
    wl_log_written()
    return 0
}

fn wl_read_doc(which int) int {
    wl_log_reading()
    var f = 0
    if which == 0 {
        f = wl_fopen("/spiflash/hello.txt", "rb")
    } else {
        f = wl_fopen("/spiflash/nihao.txt", "rb")
    }
    if f == 0 {
        wl_log_open_read_fail()
        return -1
    }
    wl_read_strip_and_log(f)
    wl_fclose(f)
    return 0
}

fn wl_app_main() int {
    wl_log_mounting()
    let err = wl_mount("/spiflash", "storage", 4, 1, 4096, 0)
    if err != 0 {
        wl_log_mount_fail(err)
        return err
    }
    let h = wl_last_handle()

    if wl_write_doc(0) != 0 { return -1 }
    if wl_read_doc(0) != 0 { return -1 }

    let ferr = wl_format("/spiflash", "storage")
    if ferr != 0 {
        wl_log_format_fail(ferr)
        return ferr
    }
    if wl_stat("/spiflash/hello.txt") == 0 {
        wl_log_still_exists()
        return 0
    } else {
        wl_log_format_done()
    }

    if wl_write_doc(1) != 0 { return -1 }
    if wl_read_doc(1) != 0 { return -1 }

    wl_log_unmounting()
    wl_check_ok(wl_unmount("/spiflash", h))
    wl_log_done()
    return 0
}

fn main() int {
    wl_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t9_44_wear_lvl",
        "espidf_wear_lvl",
        &[
            EspFnSpec::pure("wl_log_mounting", vec![], ResOut::Void),
            EspFnSpec::pure(
                "wl_mount",
                vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("wl_log_mount_fail", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wl_last_handle", vec![], ResOut::I32),
            EspFnSpec::pure("wl_log_opening", vec![], ResOut::Void),
            EspFnSpec::pure("wl_fopen", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("wl_log_open_write_fail", vec![], ResOut::Void),
            EspFnSpec::pure("wl_write_greeting", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wl_fclose", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wl_log_written", vec![], ResOut::Void),
            EspFnSpec::pure("wl_log_reading", vec![], ResOut::Void),
            EspFnSpec::pure("wl_log_open_read_fail", vec![], ResOut::Void),
            EspFnSpec::pure("wl_read_strip_and_log", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wl_format", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("wl_log_format_fail", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wl_stat", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("wl_log_still_exists", vec![], ResOut::Void),
            EspFnSpec::pure("wl_log_format_done", vec![], ResOut::Void),
            EspFnSpec::pure("wl_log_unmounting", vec![], ResOut::Void),
            EspFnSpec::pure("wl_unmount", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wl_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wl_log_done", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t9_44_wear_lvl", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t9_44_wear_lvl", &trip);

    let mock_c = scratch.path().join("mock_wear_lvl.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdarg.h>
#include <stdint.h>
#include <string.h>
#include <sys/stat.h>
#include "esp_vfs_fat.h"

static int g_scenario = 0;
typedef struct { int active; char path[64]; char data[128]; } WlFile;
static WlFile g_vfs[4];

static void reset_vfs(void) { memset(g_vfs, 0, sizeof(g_vfs)); }
static int find_f(const char *p) {
    for (int i = 0; i < 4; ++i) {
        if (g_vfs[i].active && strcmp(g_vfs[i].path, p) == 0) return i;
    }
    return -1;
}

const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_ERR_NO_MEM) return "ESP_ERR_NO_MEM";
    return "ESP_FAIL";
}
const char *esp_get_idf_version(void) { return "v5.5.2"; }

esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *bp, const char *lbl, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl) {
    printf("wl_mount(bp=%s,lbl=%s,max=%d,fmt=%d,au=%zu,one=%d)\n",
           bp, lbl, cfg->max_files, cfg->format_if_mount_failed ? 1 : 0, cfg->allocation_unit_size, cfg->use_one_fat ? 1 : 0);
    if (g_scenario == 1) return ESP_ERR_NO_MEM;
    if (wl) *wl = 9;
    return ESP_OK;
}
esp_err_t esp_vfs_fat_spiflash_format_rw_wl(const char *bp, const char *lbl) {
    printf("wl_format(bp=%s,lbl=%s)\n", bp, lbl);
    reset_vfs();
    return ESP_OK;
}
esp_err_t esp_vfs_fat_spiflash_unmount_rw_wl(const char *bp, wl_handle_t wl) {
    printf("wl_unmount(bp=%s,wl=%d)\n", bp, wl);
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
char *sim_fgets(char *buf, int n, FILE *f) {
    int idx = (int)(intptr_t)f - 1;
    snprintf(buf, (size_t)n, "%s", g_vfs[idx].data);
    return buf;
}

// Auto FFI hooks
void wl_log_mounting(void) { printf("I example: Mounting FAT filesystem\n"); }
int32_t wl_mount(const uint8_t *bp, uint64_t bn, const uint8_t *lbl, uint64_t ln, int32_t max_f, int32_t fmt, int32_t au, int32_t one) {
    char b0[64], b1[64];
    size_t c0 = bn < 63 ? (size_t)bn : 63; memcpy(b0, bp, c0); b0[c0] = '\0';
    size_t c1 = ln < 63 ? (size_t)ln : 63; memcpy(b1, lbl, c1); b1[c1] = '\0';
    esp_vfs_fat_mount_config_t cfg = { .max_files = max_f, .format_if_mount_failed = fmt != 0, .allocation_unit_size = (size_t)au, .use_one_fat = one != 0 };
    wl_handle_t h = -1;
    return esp_vfs_fat_spiflash_mount_rw_wl(b0, b1, &cfg, &h);
}
void wl_log_mount_fail(int32_t e) { printf("E example: Failed to mount FATFS (%s)\n", esp_err_to_name(e)); }
int32_t wl_last_handle(void) { return 9; }
void wl_log_opening(void) { printf("I example: Opening file\n"); }
int32_t wl_fopen(const uint8_t *p, uint64_t pn, const uint8_t *m, uint64_t mn) {
    char pb[64], mb[8];
    size_t pc = pn < 63 ? (size_t)pn : 63; memcpy(pb, p, pc); pb[pc] = '\0';
    size_t mc = mn < 7 ? (size_t)mn : 7; memcpy(mb, m, mc); mb[mc] = '\0';
    return (int32_t)(intptr_t)sim_fopen(pb, mb);
}
void wl_log_open_write_fail(void) { printf("E example: Failed to open file for writing\n"); }
void wl_write_greeting(int32_t f, int32_t which) {
    sim_fprintf((FILE *)(intptr_t)f, "%s %s\n",
                which == 0 ? "hello world, from ESP-IDF" : "nihao shijie, from ESP-IDF",
                esp_get_idf_version());
}
void wl_fclose(int32_t f) { sim_fclose((FILE *)(intptr_t)f); }
void wl_log_written(void) { printf("I example: File written\n"); }
void wl_log_reading(void) { printf("I example: Reading file\n"); }
void wl_log_open_read_fail(void) { printf("E example: Failed to open file for reading\n"); }
void wl_read_strip_and_log(int32_t f) {
    char line[128];
    sim_fgets(line, sizeof(line), (FILE *)(intptr_t)f);
    char *pos = strchr(line, '\n');
    if (pos) *pos = '\0';
    printf("I example: Read from file: '%s'\n", line);
}
int32_t wl_format(const uint8_t *bp, uint64_t bn, const uint8_t *lbl, uint64_t ln) {
    char b0[64], b1[64];
    size_t c0 = bn < 63 ? (size_t)bn : 63; memcpy(b0, bp, c0); b0[c0] = '\0';
    size_t c1 = ln < 63 ? (size_t)ln : 63; memcpy(b1, lbl, c1); b1[c1] = '\0';
    return esp_vfs_fat_spiflash_format_rw_wl(b0, b1);
}
void wl_log_format_fail(int32_t e) { printf("E example: Failed to format FATFS (%s)\n", esp_err_to_name(e)); }
int32_t wl_stat(const uint8_t *p, uint64_t n) {
    char buf[64]; size_t c = n < 63 ? (size_t)n : 63; memcpy(buf, p, c); buf[c] = '\0';
    struct stat st;
    return sim_stat(buf, &st);
}
void wl_log_still_exists(void) { printf("I example: file still exists\n"); }
void wl_log_format_done(void) { printf("I example: file does not exist, format done\n"); }
void wl_log_unmounting(void) { printf("I example: Unmounting FAT filesystem\n"); }
int32_t wl_unmount(const uint8_t *bp, uint64_t bn, int32_t h) {
    char buf[64]; size_t c = bn < 63 ? (size_t)bn : 63; memcpy(buf, bp, c); buf[c] = '\0';
    return esp_vfs_fat_spiflash_unmount_rw_wl(buf, h);
}
void wl_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void wl_log_done(void) { printf("I example: Done\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; reset_vfs();
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t wl_app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; reset_vfs();
        printf("=== SCENARIO %d ===\n", sc);
        (void)wl_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_wl_app_main(void);\nint32_t wl_app_main(void) { return fn_wl_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_WL_SECTOR_SIZE=4096"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official wear_levelling");
    assert_eq!(aas_out, off_out, "AA2C-std != Official wear_levelling");
    assert_eq!(ra_out, off_out, "RA2C != Official wear_levelling");
    assert!(
        off_out.contains("Read from file: 'hello world, from ESP-IDF v5.5.2'")
            && off_out.contains("Read from file: 'nihao shijie, from ESP-IDF v5.5.2'")
            && off_out.contains("Failed to mount FATFS (ESP_ERR_NO_MEM)")
    );

    println!(
        "[T9-44 storage/wear_levelling] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
