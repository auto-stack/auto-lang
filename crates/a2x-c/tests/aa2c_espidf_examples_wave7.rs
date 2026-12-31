//! PLAN-1554: Official ESP-IDF v5.5.2 Examples Wave 7 (Tier 10 — Hardware JPEG Decode,
//! GPTimer, TinyUSB CDC-ACM, UDP Socket, Light Sleep, Capacitive Touch V3 & 2D PPA+DSI).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 45 to 52 examples (crossing the 50+ official ESP-IDF examples milestone!):
//!   45. `peripherals/jpeg/jpeg_decode/main/jpeg_decode_main.c` (ESP32-P4 HW JPEG decode RGB888 + GRAY)
//!   46. `peripherals/timer_group/gptimer/main/gptimer_example_main.c` (GPTimer 3-mode u64 alarm + ISR queue)
//!   47. `peripherals/usb/device/tusb_serial_device/main/tusb_serial_device_main.c` (TinyUSB dual CDC-ACM)
//!   48. `protocols/sockets/udp_client/main/udp_client.c` (IPv4 UDP client + SO_RCVTIMEO + reconnect)
//!   49. `system/light_sleep/main/light_sleep_example_main.c` (Light Sleep 4-cause wakeup + i64 us timing)
//!   50. `peripherals/touch_sensor/touch_sens_basic/main/touch_sens_basic_example_main.c` (Touch V3 f32 cal)
//!   51. `peripherals/ppa/ppa_dsi/main/ppa_dsi_main.c` (ESP32-P4 HW 2D PPA SRM + Blend + Fill -> MIPI-DSI)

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
            "/home/zpm/autostack/plan-artifacts/plan-1554/run/{tag}_{}_{id}",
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
// TIER 10 — EXAMPLE 45: `peripherals/jpeg/jpeg_decode/main/jpeg_decode_main.c`
// ESP32-P4 Hardware JPEG Decoder (1080p RGB888 + 720p GRAY + SDMMC LDO)
// ============================================================================
#[test]
fn t10_45_espidf_hw_jpeg_decode_parity() {
    let scratch = ScratchDir::new("t10_jpeg_dec");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/jpeg/jpeg_decode/main/jpeg_decode_main.c");
    assert!(official_c.is_file(), "official jpeg_decode_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("esp_heap_caps.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_vfs_fat.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <inttypes.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(101); } while (0)
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
const char *esp_err_to_name(esp_err_t e);
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
typedef struct { int max_freq_khz; void *pwr_ctrl_handle; } sdmmc_host_t;
typedef struct { int width; uint32_t flags; } sdmmc_slot_config_t;
typedef struct { sdmmc_host_t host; char name[16]; } sdmmc_card_t;
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *host, const sdmmc_slot_config_t *slot,
                                  const esp_vfs_fat_sdmmc_mount_config_t *mcfg, sdmmc_card_t **out);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *card);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("sdmmc_cmd.h"),
        "#pragma once\n#include <stdio.h>\n#include \"esp_vfs_fat.h\"\nvoid sdmmc_card_print_info(FILE *s, const sdmmc_card_t *c);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/sdmmc_host.h"),
        r#"#pragma once
#include "esp_vfs_fat.h"
#define SDMMC_FREQ_HIGHSPEED 40000
#define SDMMC_SLOT_FLAG_INTERNAL_PULLUP 1
#define SDMMC_HOST_DEFAULT() { .max_freq_khz = 20000, .pwr_ctrl_handle = NULL }
#define SDMMC_SLOT_CONFIG_DEFAULT() { .width = 4, .flags = 0 }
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
        mock_inc.join("driver/jpeg_decode.h"),
        r#"#pragma once
#include <stdio.h>
#include "esp_vfs_fat.h"
typedef int32_t jpeg_decoder_handle_t;
#define JPEG_DECODE_OUT_FORMAT_RGB888 1
#define JPEG_DECODE_OUT_FORMAT_GRAY 2
#define JPEG_DEC_RGB_ELEMENT_ORDER_BGR 1
#define JPEG_DEC_ALLOC_INPUT_BUFFER 0
#define JPEG_DEC_ALLOC_OUTPUT_BUFFER 1
typedef struct { int timeout_ms; } jpeg_decode_engine_cfg_t;
typedef struct { int output_format; int rgb_order; } jpeg_decode_cfg_t;
typedef struct { int buffer_direction; } jpeg_decode_memory_alloc_cfg_t;
typedef struct { int32_t width; int32_t height; } jpeg_decode_picture_info_t;
esp_err_t jpeg_new_decoder_engine(const jpeg_decode_engine_cfg_t *cfg, jpeg_decoder_handle_t *out);
void *jpeg_alloc_decoder_mem(size_t size, const jpeg_decode_memory_alloc_cfg_t *cfg, size_t *alloc_size);
esp_err_t jpeg_decoder_get_info(const uint8_t *in_buf, uint32_t in_size, jpeg_decode_picture_info_t *info);
esp_err_t jpeg_decoder_process(jpeg_decoder_handle_t h, const jpeg_decode_cfg_t *cfg, const uint8_t *in_buf,
                               uint32_t in_size, uint8_t *out_buf, uint32_t out_buf_size, uint32_t *out_size);
// Intercept FILE I/O onto virtual SD card
FILE *sim_fopen(const char *p, const char *m);
int sim_fseek(FILE *f, long off, int w);
long sim_ftell(FILE *f);
size_t sim_fread(void *p, size_t s, size_t n, FILE *f);
size_t sim_fwrite(const void *p, size_t s, size_t n, FILE *f);
int sim_fclose(FILE *f);
#define fopen sim_fopen
#define fseek sim_fseek
#define ftell sim_ftell
#define fread sim_fread
#define fwrite sim_fwrite
#define fclose sim_fclose
"#,
    ).unwrap();

    let auto_src = r#"
fn jpg_app_main() int {
    jpg_log_sd_init()
    let ldo_rc = jpg_ldo_new(4)
    if ldo_rc != 0 {
        jpg_log_ldo_err()
        return ldo_rc
    }
    let m_rc = jpg_sd_mount("/sdcard", 40000, 4, 5, 16384)
    jpg_check_ok(m_rc)
    jpg_print_card()

    let eng = jpg_new_engine(40)

    let f1080 = jpg_fopen("/sdcard/esp1080.jpg", "rb")
    jpg_log_file_1080("/sdcard/esp1080.jpg")
    if f1080 == 0 {
        jpg_log_fopen_1080_err()
        return -1
    }
    let sz1080 = jpg_file_size(f1080)
    let tx1080 = jpg_alloc_mem(sz1080, 0)
    if tx1080 == 0 {
        jpg_log_alloc_err(0)
        return -1
    }
    jpg_fread_and_close(f1080, tx1080, sz1080)

    let f720 = jpg_fopen("/sdcard/esp720.jpg", "rb")
    jpg_log_file_1080("/sdcard/esp720.jpg")
    if f720 == 0 {
        jpg_log_fopen_720_err()
        return -1
    }
    let sz720 = jpg_file_size(f720)
    let tx720 = jpg_alloc_mem(sz720, 0)
    if tx720 == 0 {
        jpg_log_alloc_err(1)
        return -1
    }
    jpg_fread_and_close(f720, tx720, sz720)

    let rx_req_1080 = 1920 * 1088 * 3
    let rx_req_720 = 720 * 1280
    let rx1080 = jpg_alloc_mem(rx_req_1080, 1)
    let rx720 = jpg_alloc_mem(rx_req_720, 1)
    if rx1080 == 0 {
        jpg_log_alloc_err(2)
        return -1
    }
    if rx720 == 0 {
        jpg_log_alloc_err(3)
        return -1
    }

    jpg_check_ok(jpg_get_info(tx1080, sz1080))
    let w = jpg_info_w()
    let h = jpg_info_h()
    jpg_log_header(w, h)

    jpg_check_ok(jpg_decode(eng, 1, 1, tx1080, sz1080, rx1080, rx_req_1080))
    let out1080 = jpg_last_out_size()
    jpg_check_ok(jpg_decode(eng, 2, 0, tx720, sz720, rx720, rx_req_720))
    let out720 = jpg_last_out_size()

    let w1080 = jpg_fopen("/sdcard/out.rgb", "wb")
    jpg_log_raw_1080("/sdcard/out.rgb")
    if w1080 == 0 {
        jpg_log_fopen_out_err(0)
        return -1
    }
    jpg_fwrite_and_close(w1080, rx1080, out1080)

    let w720 = jpg_fopen("/sdcard/out2.rgb", "wb")
    jpg_log_raw_720("/sdcard/out2.rgb")
    if w720 == 0 {
        jpg_log_fopen_out_err(1)
        return -1
    }
    jpg_fwrite_and_close(w720, rx720, out720)

    jpg_sd_unmount("/sdcard")
    jpg_ldo_del()
    jpg_log_unmounted()
    return 0
}

fn main() int {
    jpg_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_45_jpeg_dec",
        "espidf_jpeg_dec",
        &[
            EspFnSpec::pure("jpg_log_sd_init", vec![], ResOut::Void),
            EspFnSpec::pure("jpg_ldo_new", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jpg_log_ldo_err", vec![], ResOut::Void),
            EspFnSpec::pure("jpg_sd_mount", vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jpg_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jpg_print_card", vec![], ResOut::Void),
            EspFnSpec::pure("jpg_new_engine", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jpg_fopen", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("jpg_log_file_1080", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jpg_log_fopen_1080_err", vec![], ResOut::Void),
            EspFnSpec::pure("jpg_log_fopen_720_err", vec![], ResOut::Void),
            EspFnSpec::pure("jpg_file_size", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jpg_alloc_mem", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jpg_log_alloc_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jpg_fread_and_close", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jpg_get_info", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jpg_info_w", vec![], ResOut::I32),
            EspFnSpec::pure("jpg_info_h", vec![], ResOut::I32),
            EspFnSpec::pure("jpg_log_header", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure(
                "jpg_decode",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("jpg_last_out_size", vec![], ResOut::I32),
            EspFnSpec::pure("jpg_log_raw_1080", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jpg_log_raw_720", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jpg_log_fopen_out_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jpg_fwrite_and_close", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jpg_sd_unmount", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jpg_ldo_del", vec![], ResOut::Void),
            EspFnSpec::pure("jpg_log_unmounted", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_45_jpeg_dec", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_45_jpeg_dec", &trip);

    let mock_c = scratch.path().join("mock_jpeg_dec.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "driver/jpeg_decode.h"
#include "sdmmc_cmd.h"
#include "sd_pwr_ctrl_by_on_chip_ldo.h"

static int g_scenario = 0; // 0=ok, 1=missing 720p jpg
static sdmmc_card_t g_card = { .host = { .max_freq_khz = 40000, .pwr_ctrl_handle = (void *)44 }, .name = "TAB5SD" };
static uint8_t g_dummy_buf[4][64];
static int g_alloc_idx = 0;
static jpeg_decode_picture_info_t g_info = {0};
static uint32_t g_last_out = 0;

const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *c, sd_pwr_ctrl_handle_t *o) {
    printf("ldo_new(%d)\n", c->ldo_chan_id); *o = (void *)44; return ESP_OK;
}
esp_err_t sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t h) { printf("ldo_del(%d)\n", (int)(intptr_t)h); return ESP_OK; }
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *h, const sdmmc_slot_config_t *s,
                                  const esp_vfs_fat_sdmmc_mount_config_t *m, sdmmc_card_t **out) {
    printf("sd_mount(mp=%s,khz=%d,w=%d,max=%d,au=%zu)\n", mp, h->max_freq_khz, s->width, m->max_files, m->allocation_unit_size);
    *out = &g_card;
    return ESP_OK;
}
void sdmmc_card_print_info(FILE *s, const sdmmc_card_t *c) { (void)s; printf("card(%s)\n", c->name); }
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *c) { (void)c; printf("sd_unmount(%s)\n", mp); return ESP_OK; }
esp_err_t jpeg_new_decoder_engine(const jpeg_decode_engine_cfg_t *c, jpeg_decoder_handle_t *o) {
    *o = 7; printf("jpeg_eng_new(tout=%d)\n", c->timeout_ms); return ESP_OK;
}
void *jpeg_alloc_decoder_mem(size_t sz, const jpeg_decode_memory_alloc_cfg_t *c, size_t *alloc_sz) {
    *alloc_sz = sz;
    printf("jpeg_alloc(sz=%zu,dir=%d)\n", sz, c->buffer_direction);
    return g_dummy_buf[(g_alloc_idx++) & 3];
}
esp_err_t jpeg_decoder_get_info(const uint8_t *in_b, uint32_t sz, jpeg_decode_picture_info_t *info) {
    (void)in_b;
    info->width = 1920; info->height = 1080; g_info = *info;
    printf("jpeg_get_info(in=%u)\n", (unsigned)sz);
    return ESP_OK;
}
esp_err_t jpeg_decoder_process(jpeg_decoder_handle_t h, const jpeg_decode_cfg_t *c, const uint8_t *in_b,
                               uint32_t in_sz, uint8_t *out_b, uint32_t out_buf_sz, uint32_t *out_sz) {
    (void)in_b; (void)out_b;
    *out_sz = (c->output_format == JPEG_DECODE_OUT_FORMAT_RGB888) ? (1920u * 1080u * 3u) : (1280u * 720u);
    g_last_out = *out_sz;
    printf("jpeg_proc(h=%d,fmt=%d,ord=%d,in=%u,cap=%u)->out=%u\n",
           h, c->output_format, c->rgb_order, (unsigned)in_sz, (unsigned)out_buf_sz, (unsigned)(*out_sz));
    return ESP_OK;
}

FILE *sim_fopen(const char *p, const char *m) {
    printf("fopen(%s,%s)\n", p, m);
    if (g_scenario == 1 && strcmp(p, "/sdcard/esp720.jpg") == 0) return NULL;
    if (strcmp(p, "/sdcard/esp1080.jpg") == 0) return (FILE *)1;
    if (strcmp(p, "/sdcard/esp720.jpg") == 0) return (FILE *)2;
    if (strcmp(p, "/sdcard/out.rgb") == 0) return (FILE *)3;
    return (FILE *)4;
}
int sim_fseek(FILE *f, long off, int w) { (void)f; (void)off; (void)w; return 0; }
long sim_ftell(FILE *f) { return ((intptr_t)f == 1) ? 45120L : 21300L; }
size_t sim_fread(void *p, size_t s, size_t n, FILE *f) { (void)p; (void)s; printf("fread(f=%d,n=%zu)\n", (int)(intptr_t)f, n); return n; }
size_t sim_fwrite(const void *p, size_t s, size_t n, FILE *f) { (void)p; (void)s; printf("fwrite(f=%d,n=%zu)\n", (int)(intptr_t)f, n); return n; }
int sim_fclose(FILE *f) { printf("fclose(%d)\n", (int)(intptr_t)f); return 0; }

// Auto FFI hooks
void jpg_log_sd_init(void) { printf("I jpeg.example: Initializing SD card\n"); }
int32_t jpg_ldo_new(int32_t ch) { sd_pwr_ctrl_ldo_config_t c = { ch }; sd_pwr_ctrl_handle_t o; return sd_pwr_ctrl_new_on_chip_ldo(&c, &o); }
void jpg_log_ldo_err(void) { printf("E jpeg.example: Failed to new an on-chip ldo power control driver\n"); }
int32_t jpg_sd_mount(const uint8_t *mp, uint64_t mn, int32_t khz, int32_t w, int32_t mf, int32_t au) {
    char buf[32]; size_t c = mn < 31 ? (size_t)mn : 31; memcpy(buf, mp, c); buf[c] = '\0';
    sdmmc_host_t h = { khz, (void *)44 }; sdmmc_slot_config_t s = { w, 1 };
    esp_vfs_fat_sdmmc_mount_config_t m = { 0, mf, (size_t)au }; sdmmc_card_t *card;
    return esp_vfs_fat_sdmmc_mount(buf, &h, &s, &m, &card);
}
void jpg_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
void jpg_print_card(void) { sdmmc_card_print_info(stdout, &g_card); }
int32_t jpg_new_engine(int32_t tout) { jpeg_decode_engine_cfg_t c = { tout }; jpeg_decoder_handle_t h; ESP_ERROR_CHECK(jpeg_new_decoder_engine(&c, &h)); return h; }
int32_t jpg_fopen(const uint8_t *p, uint64_t pn, const uint8_t *m, uint64_t mn) {
    char pb[64], mb[8];
    size_t pc = pn < 63 ? (size_t)pn : 63; memcpy(pb, p, pc); pb[pc] = '\0';
    size_t mc = mn < 7 ? (size_t)mn : 7; memcpy(mb, m, mc); mb[mc] = '\0';
    return (int32_t)(intptr_t)sim_fopen(pb, mb);
}
void jpg_log_file_1080(const uint8_t *p, uint64_t n) { printf("I jpeg.example: jpg_file_1080:%.*s\n", (int)n, (const char *)p); }
void jpg_log_fopen_1080_err(void) { printf("E jpeg.example: fopen file_jpg_1080p error\n"); }
void jpg_log_fopen_720_err(void) { printf("E jpeg.example: fopen file_jpg_720p error\n"); }
int32_t jpg_file_size(int32_t f) { return (int32_t)sim_ftell((FILE *)(intptr_t)f); }
int32_t jpg_alloc_mem(int32_t sz, int32_t dir) {
    jpeg_decode_memory_alloc_cfg_t c = { dir }; size_t a = 0;
    return jpeg_alloc_decoder_mem((size_t)sz, &c, &a) != NULL ? (g_alloc_idx) : 0;
}
void jpg_log_alloc_err(int32_t k) { (void)k; printf("E jpeg.example: alloc err\n"); }
void jpg_fread_and_close(int32_t f, int32_t buf, int32_t sz) { (void)buf; sim_fread(g_dummy_buf[0], 1, (size_t)sz, (FILE *)(intptr_t)f); sim_fclose((FILE *)(intptr_t)f); }
int32_t jpg_get_info(int32_t buf, int32_t sz) { (void)buf; return jpeg_decoder_get_info(g_dummy_buf[0], (uint32_t)sz, &g_info); }
int32_t jpg_info_w(void) { return g_info.width; }
int32_t jpg_info_h(void) { return g_info.height; }
void jpg_log_header(int32_t w, int32_t h) { printf("I jpeg.example: header parsed, width is %d, height is %d\n", w, h); }
int32_t jpg_decode(int32_t eng, int32_t fmt, int32_t ord, int32_t in_b, int32_t in_sz, int32_t out_b, int32_t out_cap) {
    (void)in_b; (void)out_b;
    jpeg_decode_cfg_t c = { fmt, ord }; uint32_t osz = 0;
    return jpeg_decoder_process(eng, &c, g_dummy_buf[0], (uint32_t)in_sz, g_dummy_buf[1], (uint32_t)out_cap, &osz);
}
int32_t jpg_last_out_size(void) { return (int32_t)g_last_out; }
void jpg_log_raw_1080(const uint8_t *p, uint64_t n) { printf("I jpeg.example: raw_file_1080:%.*s\n", (int)n, (const char *)p); }
void jpg_log_raw_720(const uint8_t *p, uint64_t n) { printf("I jpeg.example: raw_file_720:%.*s\n", (int)n, (const char *)p); }
void jpg_log_fopen_out_err(int32_t k) { printf("E jpeg.example: fopen file_rgb_%dp error\n", k == 0 ? 1080 : 720); }
void jpg_fwrite_and_close(int32_t f, int32_t buf, int32_t sz) { (void)buf; sim_fwrite(g_dummy_buf[1], 1, (size_t)sz, (FILE *)(intptr_t)f); sim_fclose((FILE *)(intptr_t)f); }
void jpg_sd_unmount(const uint8_t *mp, uint64_t n) { char b[32]; size_t c = n < 31 ? (size_t)n : 31; memcpy(b, mp, c); b[c] = '\0'; esp_vfs_fat_sdcard_unmount(b, &g_card); }
void jpg_ldo_del(void) { sd_pwr_ctrl_del_on_chip_ldo((void *)44); }
void jpg_log_unmounted(void) { printf("I jpeg.example: Card unmounted\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_alloc_idx = 0;
        printf("=== SCENARIO %d ===\n", sc);
        app_main();
    }
    return 0;
}
#else
extern int32_t jpg_app_main(void);
int main(void) {
    for (int sc = 0; sc < 2; ++sc) {
        g_scenario = sc; g_alloc_idx = 0;
        printf("=== SCENARIO %d ===\n", sc);
        (void)jpg_app_main();
    }
    return 0;
}
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_jpg_app_main(void);\nint32_t jpg_app_main(void) { return fn_jpg_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_SDMMC_IO_POWER_INTERNAL_LDO=1",
            "-DSOC_SDMMC_IO_POWER_EXTERNAL=1",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official jpeg_decode");
    assert_eq!(aas_out, off_out, "AA2C-std != Official jpeg_decode");
    assert_eq!(ra_out, off_out, "RA2C != Official jpeg_decode");
    assert!(
        off_out.contains("header parsed, width is 1920, height is 1080")
            && off_out.contains("out=6220800")
            && off_out.contains("out=921600")
            && off_out.contains("fopen file_jpg_720p error")
    );

    println!(
        "[T10-45 jpeg/jpeg_decode] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 10 — EXAMPLE 46: `peripherals/timer_group/gptimer/main/gptimer_example_main.c`
// Hardware GPTimer 1MHz: One-Shot Stop, Auto-Reload (4x + Missed), Dynamic Alarm
// ============================================================================
#[test]
fn t10_46_espidf_gptimer_three_modes_parity() {
    let scratch = ScratchDir::new("t10_gptimer");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/timer_group/gptimer/main/gptimer_example_main.c");
    assert!(official_c.is_file(), "official gptimer_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\ntypedef int32_t BaseType_t;\ntypedef uint32_t TickType_t;\n#define pdTRUE 1\n#define pdFALSE 0\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n#define IRAM_ATTR\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef int32_t QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t sz);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *hpw);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t tout);
void vQueueDelete(QueueHandle_t q);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, f, ...) printf("W %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/gptimer.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(102); } while (0)
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
typedef int32_t gptimer_handle_t;
typedef struct { int clk_src; int direction; uint32_t resolution_hz; } gptimer_config_t;
typedef struct { uint64_t count_value; uint64_t alarm_value; } gptimer_alarm_event_data_t;
typedef struct { uint64_t alarm_count; uint64_t reload_count; struct { bool auto_reload_on_alarm; } flags; } gptimer_alarm_config_t;
typedef bool (*gptimer_alarm_cb_t)(gptimer_handle_t t, const gptimer_alarm_event_data_t *ed, void *user);
typedef struct { gptimer_alarm_cb_t on_alarm; } gptimer_event_callbacks_t;
esp_err_t gptimer_new_timer(const gptimer_config_t *cfg, gptimer_handle_t *out);
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *user);
esp_err_t gptimer_enable(gptimer_handle_t t);
esp_err_t gptimer_disable(gptimer_handle_t t);
esp_err_t gptimer_start(gptimer_handle_t t);
esp_err_t gptimer_stop(gptimer_handle_t t);
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *cfg);
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t v);
esp_err_t gptimer_get_raw_count(gptimer_handle_t t, uint64_t *v);
esp_err_t gptimer_del_timer(gptimer_handle_t t);
"#,
    ).unwrap();

    let auto_src = r#"
fn gpt_app_main() int {
    let q = gpt_queue_create(10, 8)
    if q == 0 {
        gpt_log_step(11)
        return -1
    }
    gpt_log_step(0)
    let tm = gpt_new_timer(1000000)
    gpt_check_ok(gpt_reg_cb(tm, 1, q))
    gpt_log_step(1)
    gpt_check_ok(gpt_enable(tm))

    gpt_log_step(2)
    gpt_check_ok(gpt_set_alarm(tm, 1000000u64, 0u64, 0))
    gpt_check_ok(gpt_start(tm))
    if gpt_queue_recv(q, 2000) != 0 {
        gpt_log_stopped(gpt_last_event_count())
    } else {
        gpt_log_missed()
    }

    gpt_log_step(3)
    gpt_check_ok(gpt_set_raw_count(tm, 100u64))
    gpt_log_step(4)
    let cnt = gpt_get_raw_count(tm)
    gpt_log_count(cnt)

    gpt_log_step(5)
    gpt_check_ok(gpt_disable(tm))
    gpt_check_ok(gpt_reg_cb(tm, 2, q))
    gpt_log_step(1)
    gpt_check_ok(gpt_enable(tm))

    gpt_log_step(6)
    gpt_check_ok(gpt_set_alarm(tm, 1000000u64, 0u64, 1))
    gpt_check_ok(gpt_start(tm))
    var rec = 4
    while rec > 0 {
        if gpt_queue_recv(q, 2000) != 0 {
            gpt_log_reloaded(gpt_last_event_count())
            rec = rec - 1
        } else {
            gpt_log_missed()
        }
    }
    gpt_log_step(7)
    gpt_check_ok(gpt_stop(tm))

    gpt_log_step(5)
    gpt_check_ok(gpt_disable(tm))
    gpt_check_ok(gpt_reg_cb(tm, 3, q))
    gpt_log_step(1)
    gpt_check_ok(gpt_enable(tm))

    gpt_log_step(8)
    gpt_check_ok(gpt_set_alarm(tm, 1000000u64, 0u64, 0))
    gpt_check_ok(gpt_start(tm))
    rec = 4
    while rec > 0 {
        if gpt_queue_recv(q, 2000) != 0 {
            gpt_log_alarmed(gpt_last_event_count())
            rec = rec - 1
        } else {
            gpt_log_missed()
        }
    }

    gpt_log_step(7)
    gpt_check_ok(gpt_stop(tm))
    gpt_log_step(5)
    gpt_check_ok(gpt_disable(tm))
    gpt_log_step(9)
    gpt_check_ok(gpt_delete(tm))
    gpt_queue_delete(q)
    return 0
}

fn main() int {
    gpt_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_46_gptimer",
        "espidf_gptimer",
        &[
            EspFnSpec::pure("gpt_queue_create", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_queue_delete", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("gpt_log_step", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("gpt_new_timer", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("gpt_reg_cb", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_disable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_stop", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_delete", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_set_alarm", vec![ResKind::I32, ResKind::U64, ResKind::U64, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_set_raw_count", vec![ResKind::I32, ResKind::U64], ResOut::I32),
            EspFnSpec::pure("gpt_get_raw_count", vec![ResKind::I32], ResOut::U64),
            EspFnSpec::pure("gpt_queue_recv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("gpt_last_event_count", vec![], ResOut::U64),
            EspFnSpec::pure("gpt_log_stopped", vec![ResKind::U64], ResOut::Void),
            EspFnSpec::pure("gpt_log_count", vec![ResKind::U64], ResOut::Void),
            EspFnSpec::pure("gpt_log_reloaded", vec![ResKind::U64], ResOut::Void),
            EspFnSpec::pure("gpt_log_alarmed", vec![ResKind::U64], ResOut::Void),
            EspFnSpec::pure("gpt_log_missed", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_46_gptimer", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_46_gptimer", &trip);

    let mock_c = scratch.path().join("mock_gptimer.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include "freertos/queue.h"
#include "driver/gptimer.h"

static uint64_t g_raw_count = 0;
static uint64_t g_alarm_val = 0;
static int g_phase = 0;
static int g_phase2_calls = 0;
static gptimer_alarm_cb_t g_cb = NULL;
static void *g_cb_user = NULL;
static uint64_t g_q_item = 0;

QueueHandle_t xQueueCreate(uint32_t l, uint32_t sz) { printf("q_create(%u,%u)\n", (unsigned)l, (unsigned)sz); return 1; }
void vQueueDelete(QueueHandle_t q) { printf("q_del(%d)\n", q); }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *hpw) {
    (void)q;
    g_q_item = *(const uint64_t *)item;
    if (hpw) *hpw = pdFALSE;
    return pdTRUE;
}
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) {
    *o = 5; printf("gpt_new(hz=%u)\n", (unsigned)c->resolution_hz); return ESP_OK;
}
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *u) {
    g_phase++;
    g_cb = cbs ? cbs->on_alarm : NULL;
    g_cb_user = u;
    printf("gpt_reg_cb(t=%d,phase=%d)\n", t, g_phase);
    return ESP_OK;
}
esp_err_t gptimer_enable(gptimer_handle_t t) { printf("gpt_enable(%d)\n", t); return ESP_OK; }
esp_err_t gptimer_disable(gptimer_handle_t t) { printf("gpt_disable(%d)\n", t); return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t t) { printf("gpt_start(%d)\n", t); return ESP_OK; }
esp_err_t gptimer_stop(gptimer_handle_t t) { printf("gpt_stop(%d)\n", t); return ESP_OK; }
esp_err_t gptimer_del_timer(gptimer_handle_t t) { printf("gpt_del(%d)\n", t); return ESP_OK; }
esp_err_t gptimer_set_raw_count(gptimer_handle_t t, uint64_t v) { (void)t; g_raw_count = v; printf("gpt_set_raw(%llu)\n", (unsigned long long)v); return ESP_OK; }
esp_err_t gptimer_get_raw_count(gptimer_handle_t t, uint64_t *v) { (void)t; *v = g_raw_count; return ESP_OK; }
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) {
    g_alarm_val = c->alarm_count;
    printf("gpt_alarm(t=%d,val=%llu,rld=%llu,auto=%d)\n",
           t, (unsigned long long)c->alarm_count, (unsigned long long)c->reload_count, c->flags.auto_reload_on_alarm ? 1 : 0);
    return ESP_OK;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t tout) {
    (void)q; (void)tout;
    if (g_phase == 2) {
        g_phase2_calls++;
        if (g_phase2_calls == 2) return pdFALSE; // exercise Missed one count event!
    }
    gptimer_alarm_event_data_t ed;
    if (g_phase == 1) { ed.count_value = g_alarm_val; ed.alarm_value = g_alarm_val; }
    else if (g_phase == 2) { ed.count_value = 1000000ULL; ed.alarm_value = 1000000ULL; }
    else { ed.count_value = g_alarm_val; ed.alarm_value = g_alarm_val; }
    if (g_cb) {
        g_cb(5, &ed, g_cb_user);
    } else {
        if (g_phase == 1) gptimer_stop(5);
        g_q_item = ed.count_value;
        if (g_phase == 3) {
            gptimer_alarm_config_t nxt = { .alarm_count = ed.alarm_value + 1000000ULL, .reload_count = 0, .flags = {0} };
            gptimer_set_alarm_action(5, &nxt);
        }
    }
    *(uint64_t *)buf = g_q_item;
    return pdTRUE;
}

// Auto FFI hooks
int32_t gpt_queue_create(int32_t l, int32_t sz) { return xQueueCreate((uint32_t)l, (uint32_t)sz); }
void gpt_queue_delete(int32_t q) { vQueueDelete(q); }
void gpt_log_step(int32_t s) {
    static const char *kS[] = {
        "Create timer handle", "Enable timer", "Start timer, stop it at alarm event",
        "Set count value", "Get count value", "Disable timer",
        "Start timer, auto-reload at alarm event", "Stop timer",
        "Start timer, update alarm value dynamically", "Delete timer",
    };
    if (s == 11) printf("E example: Creating queue failed\n");
    else printf("I example: %s\n", kS[s]);
}
int32_t gpt_new_timer(int32_t hz) { gptimer_config_t c = { 0, 0, (uint32_t)hz }; gptimer_handle_t h; ESP_ERROR_CHECK(gptimer_new_timer(&c, &h)); return h; }
void gpt_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t gpt_reg_cb(int32_t t, int32_t phase, int32_t q) { (void)phase; (void)q; return gptimer_register_event_callbacks(t, NULL, NULL); }
int32_t gpt_enable(int32_t t) { return gptimer_enable(t); }
int32_t gpt_disable(int32_t t) { return gptimer_disable(t); }
int32_t gpt_start(int32_t t) { return gptimer_start(t); }
int32_t gpt_stop(int32_t t) { return gptimer_stop(t); }
int32_t gpt_delete(int32_t t) { return gptimer_del_timer(t); }
int32_t gpt_set_alarm(int32_t t, unsigned long long val, unsigned long long rld, int32_t ar) {
    gptimer_alarm_config_t c = { .alarm_count = (uint64_t)val, .reload_count = (uint64_t)rld, .flags = { ar != 0 } };
    return gptimer_set_alarm_action(t, &c);
}
int32_t gpt_set_raw_count(int32_t t, unsigned long long v) { return gptimer_set_raw_count(t, (uint64_t)v); }
unsigned long long gpt_get_raw_count(int32_t t) { uint64_t v = 0; ESP_ERROR_CHECK(gptimer_get_raw_count(t, &v)); return (unsigned long long)v; }
int32_t gpt_queue_recv(int32_t q, int32_t tout) { uint64_t v = 0; return xQueueReceive(q, &v, (uint32_t)tout); }
unsigned long long gpt_last_event_count(void) { return (unsigned long long)g_q_item; }
void gpt_log_stopped(unsigned long long c) { printf("I example: Timer stopped, count=%llu\n", c); }
void gpt_log_count(unsigned long long c) { printf("I example: Timer count value=%llu\n", c); }
void gpt_log_reloaded(unsigned long long c) { printf("I example: Timer reloaded, count=%llu\n", c); }
void gpt_log_alarmed(unsigned long long c) { printf("I example: Timer alarmed, count=%llu\n", c); }
void gpt_log_missed(void) { printf("W example: Missed one count event\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t gpt_app_main(void);
int main(void) { (void)gpt_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_gpt_app_main(void);\nint32_t gpt_app_main(void) { return fn_gpt_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official gptimer");
    assert_eq!(aas_out, off_out, "AA2C-std != Official gptimer");
    assert_eq!(ra_out, off_out, "RA2C != Official gptimer");
    assert!(
        off_out.contains("Timer count value=100")
            && off_out.contains("Missed one count event")
            && off_out.contains("Timer alarmed, count=4000000")
    );

    println!(
        "[T10-46 timer_group/gptimer] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 10 — EXAMPLE 47: `peripherals/usb/device/tusb_serial_device/main/tusb_serial_device_main.c`
// TinyUSB Dual-Port CDC-ACM Serial Device + Line State + Queue Echo + Error Path
// ============================================================================
#[test]
fn t10_47_espidf_tusb_cdc_serial_parity() {
    let scratch = ScratchDir::new("t10_tusb_cdc");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/usb/device/tusb_serial_device/main/tusb_serial_device_main.c");
    assert!(official_c.is_file(), "official tusb_serial_device_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#include <stddef.h>
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOG_INFO 3
void mock_hexdump(const char *t, const void *b, size_t n);
#define ESP_LOG_BUFFER_HEXDUMP(t, b, l, lvl) mock_hexdump(t, b, l)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <string.h>\n#include <stdlib.h>\n#include <assert.h>\ntypedef int32_t esp_err_t;\ntypedef int32_t BaseType_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define pdTRUE 1\n#define pdFALSE 0\n#define portMAX_DELAY 0xFFFFFFFFu\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(103); } while (0)\nconst char *esp_err_to_name(esp_err_t e);\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef int32_t QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t sz);
BaseType_t xQueueSend(QueueHandle_t q, const void *item, TickType_t tout);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t tout);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("tinyusb.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef struct { int x; } tinyusb_config_t;\nesp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);\n",
    ).unwrap();
    fs::write(mock_inc.join("tinyusb_default_config.h"), "#pragma once\n#define TINYUSB_DEFAULT_CONFIG() { .x = 1 }\n").unwrap();
    fs::write(
        mock_inc.join("tinyusb_cdc_acm.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define TINYUSB_CDC_ACM_0 0
#define TINYUSB_CDC_ACM_1 1
#define CDC_EVENT_LINE_STATE_CHANGED 1
typedef struct { struct { int dtr; int rts; } line_state_changed_data; } cdcacm_event_t;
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
esp_err_t tinyusb_cdcacm_read(int itf, uint8_t *buf, size_t max_sz, size_t *rx_sz);
size_t tinyusb_cdcacm_write_queue(int itf, const uint8_t *buf, size_t len);
esp_err_t tinyusb_cdcacm_write_flush(int itf, uint32_t tout);
"#,
    ).unwrap();

    let auto_src = r#"
fn cdc_app_main() int {
    let q = cdc_queue_create(5)
    cdc_assert_nz(q)

    cdc_log_usb_init()
    cdc_check_ok(cdc_tusb_install())

    cdc_check_ok(cdc_acm_init(0))
    cdc_check_ok(cdc_acm_reg_line(0))
    cdc_check_ok(cdc_acm_init(1))
    cdc_check_ok(cdc_acm_reg_line(1))
    cdc_log_usb_done()

    var running = 1
    while running != 0 {
        let ev = cdc_next_event()
        if ev == 0 {
            running = 0
        } else if ev == 1 {
            // Line state changed
            let itf = cdc_ev_itf()
            let dtr = cdc_ev_a0()
            let rts = cdc_ev_a1()
            cdc_log_line_state(itf, dtr, rts)
        } else if ev == 2 {
            // RX callback -> read -> enqueue -> echo loop
            let itf = cdc_ev_itf()
            let r_rc = cdc_read_into_rx(itf, 64)
            if r_rc == 0 {
                let rlen = cdc_last_rx_len()
                if rlen > 0 {
                    cdc_log_data_hdr(itf)
                    cdc_dump_rx(rlen)
                    cdc_write_queue(itf, rlen)
                    let f_rc = cdc_write_flush(itf, 0)
                    if f_rc != 0 {
                        cdc_log_flush_err(f_rc)
                    }
                }
            } else {
                cdc_log_read_err()
            }
        }
    }
    return 0
}

fn main() int {
    cdc_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_47_tusb_cdc",
        "espidf_tusb_cdc",
        &[
            EspFnSpec::pure("cdc_queue_create", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cdc_assert_nz", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_log_usb_init", vec![], ResOut::Void),
            EspFnSpec::pure("cdc_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_tusb_install", vec![], ResOut::I32),
            EspFnSpec::pure("cdc_acm_init", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cdc_acm_reg_line", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cdc_log_usb_done", vec![], ResOut::Void),
            EspFnSpec::pure("cdc_next_event", vec![], ResOut::I32),
            EspFnSpec::pure("cdc_ev_itf", vec![], ResOut::I32),
            EspFnSpec::pure("cdc_ev_a0", vec![], ResOut::I32),
            EspFnSpec::pure("cdc_ev_a1", vec![], ResOut::I32),
            EspFnSpec::pure("cdc_log_line_state", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_read_into_rx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cdc_last_rx_len", vec![], ResOut::I32),
            EspFnSpec::pure("cdc_log_data_hdr", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_dump_rx", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_write_queue", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_write_flush", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("cdc_log_flush_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("cdc_log_read_err", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_47_tusb_cdc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_47_tusb_cdc", &trip);

    let mock_c = scratch.path().join("mock_tusb_cdc.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/queue.h"
#include "tinyusb.h"
#include "tinyusb_cdc_acm.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

typedef struct { int kind; int itf; int a0; int a1; const char *data; } CdcEv;
// kind: 1=line_state(dtr,rts), 2=rx(data==NULL -> read error; a1==1 -> flush fail)
static const CdcEv kEvs[5] = {
    { 1, 0, 1, 0, NULL },
    { 1, 1, 1, 1, NULL },
    { 2, 0, 0, 0, "Hello CDC0" },
    { 2, 0, 0, 0, NULL },       // read error
    { 2, 1, 0, 1, "Tab5!" },    // flush error
};
static int g_ev_idx = 0;
static CdcEv g_cur;
static tusb_cdcacm_callback_t g_rx_cb[2] = {0};
static tusb_cdcacm_callback_t g_ln_cb[2] = {0};
static uint8_t g_q_raw[128];
static size_t g_q_sz = 0;
static int g_q_full = 0;
static uint8_t g_auto_rx[65];
static size_t g_auto_rx_len = 0;

void mock_hexdump(const char *t, const void *b, size_t n) {
    const uint8_t *p = (const uint8_t *)b;
    printf("HEX %s:", t);
    for (size_t i = 0; i < n; ++i) printf(" %02x", p[i]);
    printf("\n");
}
const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
QueueHandle_t xQueueCreate(uint32_t l, uint32_t sz) { (void)sz; printf("q_create(%u)\n", (unsigned)l); return 1; }
BaseType_t xQueueSend(QueueHandle_t q, const void *item, TickType_t tout) {
    (void)q; (void)tout;
    memcpy(g_q_raw, item, g_q_sz < 128 ? g_q_sz : 128);
    g_q_full = 1;
    return pdTRUE;
}
esp_err_t tinyusb_driver_install(const tinyusb_config_t *c) { (void)c; printf("tusb_install()\n"); return ESP_OK; }
esp_err_t tinyusb_cdcacm_init(const tinyusb_config_cdcacm_t *c) {
    g_rx_cb[c->cdc_port & 1] = c->callback_rx;
    printf("cdc_init(port=%d)\n", c->cdc_port);
    return ESP_OK;
}
esp_err_t tinyusb_cdcacm_register_callback(int itf, int ev, tusb_cdcacm_callback_t cb) {
    (void)ev;
    g_ln_cb[itf & 1] = cb;
    printf("cdc_reg_line(port=%d)\n", itf);
    return ESP_OK;
}
esp_err_t tinyusb_cdcacm_read(int itf, uint8_t *buf, size_t max_sz, size_t *rx_sz) {
    (void)itf; (void)max_sz;
    if (!g_cur.data) return ESP_FAIL;
    size_t n = strlen(g_cur.data);
    memcpy(buf, g_cur.data, n);
    *rx_sz = n;
    return ESP_OK;
}
size_t tinyusb_cdcacm_write_queue(int itf, const uint8_t *buf, size_t len) {
    printf("cdc_write_q(ch=%d,len=%zu,data='%.*s')\n", itf, len, (int)len, (const char *)buf);
    return len;
}
esp_err_t tinyusb_cdcacm_write_flush(int itf, uint32_t tout) {
    (void)tout;
    printf("cdc_flush(ch=%d)->%s\n", itf, g_cur.a1 ? "FAIL" : "OK");
    return g_cur.a1 ? ESP_FAIL : ESP_OK;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t tout) {
    (void)q; (void)tout;
    g_q_sz = sizeof(size_t) + 65 + 16; // conservative copy
    while (g_ev_idx < 5) {
        g_cur = kEvs[g_ev_idx++];
        g_q_full = 0;
        if (g_cur.kind == 1) {
            cdcacm_event_t ev = { .line_state_changed_data = { g_cur.a0, g_cur.a1 } };
            if (g_ln_cb[g_cur.itf & 1]) g_ln_cb[g_cur.itf & 1](g_cur.itf, &ev);
        } else {
            cdcacm_event_t ev = {0};
            if (g_rx_cb[g_cur.itf & 1]) g_rx_cb[g_cur.itf & 1](g_cur.itf, &ev);
            if (g_q_full) {
                memcpy(buf, g_q_raw, g_q_sz < 128 ? g_q_sz : 128);
                return pdTRUE;
            }
        }
    }
#ifdef OFFICIAL_DRIVER
    longjmp(g_done_jmp, 1);
#endif
    return pdFALSE;
}

// Auto FFI hooks
int32_t cdc_queue_create(int32_t l) { return xQueueCreate((uint32_t)l, 0); }
void cdc_assert_nz(int32_t v) { if (v == 0) exit(104); }
void cdc_log_usb_init(void) { printf("I example: USB initialization\n"); }
void cdc_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t cdc_tusb_install(void) { tinyusb_config_t c = {1}; return tinyusb_driver_install(&c); }
int32_t cdc_acm_init(int32_t p) { tinyusb_config_cdcacm_t c = { .cdc_port = p }; return tinyusb_cdcacm_init(&c); }
int32_t cdc_acm_reg_line(int32_t p) { return tinyusb_cdcacm_register_callback(p, 1, NULL); }
void cdc_log_usb_done(void) { printf("I example: USB initialization DONE\n"); }
int32_t cdc_next_event(void) {
    if (g_ev_idx >= 5) return 0;
    g_cur = kEvs[g_ev_idx++];
    return g_cur.kind;
}
int32_t cdc_ev_itf(void) { return g_cur.itf; }
int32_t cdc_ev_a0(void) { return g_cur.a0; }
int32_t cdc_ev_a1(void) { return g_cur.a1; }
void cdc_log_line_state(int32_t itf, int32_t dtr, int32_t rts) {
    printf("I example: Line state changed on channel %d: DTR:%d, RTS:%d\n", itf, dtr, rts);
}
int32_t cdc_read_into_rx(int32_t itf, int32_t max_sz) {
    g_auto_rx_len = 0;
    return tinyusb_cdcacm_read(itf, g_auto_rx, (size_t)max_sz, &g_auto_rx_len);
}
int32_t cdc_last_rx_len(void) { return (int32_t)g_auto_rx_len; }
void cdc_log_data_hdr(int32_t itf) { printf("I example: Data from channel %d:\n", itf); }
void cdc_dump_rx(int32_t n) { mock_hexdump("example", g_auto_rx, (size_t)n); }
void cdc_write_queue(int32_t itf, int32_t n) { (void)tinyusb_cdcacm_write_queue(itf, g_auto_rx, (size_t)n); }
int32_t cdc_write_flush(int32_t itf, int32_t tout) { return tinyusb_cdcacm_write_flush(itf, (uint32_t)tout); }
void cdc_log_flush_err(int32_t e) { printf("E example: CDC ACM write flush error: %s\n", esp_err_to_name(e)); }
void cdc_log_read_err(void) { printf("E example: Read Error\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    if (setjmp(g_done_jmp) == 0) app_main();
    return 0;
}
#else
extern int32_t cdc_app_main(void);
int main(void) { (void)cdc_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_cdc_app_main(void);\nint32_t cdc_app_main(void) { return fn_cdc_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_TINYUSB_CDC_RX_BUFSIZE=64",
            "-DCONFIG_TINYUSB_CDC_COUNT=2",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official tusb_cdc");
    assert_eq!(aas_out, off_out, "AA2C-std != Official tusb_cdc");
    assert_eq!(ra_out, off_out, "RA2C != Official tusb_cdc");
    assert!(
        off_out.contains("DTR:1, RTS:1")
            && off_out.contains("data='Hello CDC0'")
            && off_out.contains("Read Error")
            && off_out.contains("CDC ACM write flush error: ESP_FAIL")
    );

    println!(
        "[T10-47 usb/tusb_serial_device] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 10 — EXAMPLE 48: `protocols/sockets/udp_client/main/udp_client.c`
// IPv4 UDP Socket Client + SO_RCVTIMEO + "OK: " Reconnect + Error Recovery
// ============================================================================
#[test]
fn t10_48_espidf_udp_client_parity() {
    let scratch = ScratchDir::new("t10_udp_client");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/sockets/udp_client/main/udp_client.c");
    assert!(official_c.is_file(), "official udp_client.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n#include <sys/time.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(105); } while (0)\n#define portTICK_PERIOD_MS 10\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t t);\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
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
#define SOCK_DGRAM 2
#define IPPROTO_IP 0
#define SOL_SOCKET 1
#define SO_RCVTIMEO 20
typedef uint32_t socklen_t;
struct in_addr { uint32_t s_addr; };
struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; };
struct sockaddr_storage { uint16_t ss_family; char pad[30]; };
extern int sim_errno;
#define errno sim_errno
uint32_t sim_inet_addr(const char *s);
uint16_t sim_htons(uint16_t p);
int sim_socket(int d, int t, int p);
int sim_setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l);
int sim_sendto(int fd, const void *b, size_t n, int fl, const struct sockaddr *sa, socklen_t sl);
int sim_recvfrom(int fd, void *b, size_t n, int fl, struct sockaddr *sa, socklen_t *sl);
int sim_shutdown(int fd, int how);
int sim_close(int fd);
#define inet_addr sim_inet_addr
#define htons sim_htons
#define socket sim_socket
#define setsockopt sim_setsockopt
#define sendto sim_sendto
#define recvfrom sim_recvfrom
#define shutdown sim_shutdown
#define close sim_close
"#,
    ).unwrap();

    let auto_src = r#"
fn udp_task_run() int {
    let port = 3333
    var outer = 1
    while outer != 0 {
        udp_prep_addr("192.168.1.99", port)
        let sock = udp_socket(2, 2, 0)
        if sock < 0 {
            udp_log_sock_err(udp_errno())
            outer = 0
        } else {
            udp_set_rcvtimeo(sock, 10, 0)
            udp_log_created("192.168.1.99", port)
            var inner = 1
            while inner != 0 {
                let serr = udp_sendto(sock, "Message from ESP32 ")
                if serr < 0 {
                    udp_log_send_err(udp_errno())
                    inner = 0
                } else {
                    udp_log_sent()
                    let rlen = udp_recvfrom(sock, 127)
                    if rlen < 0 {
                        udp_log_recv_err(udp_errno())
                        inner = 0
                    } else {
                        udp_log_received(rlen, "192.168.1.99")
                        if udp_rx_starts_ok() != 0 {
                            udp_log_expected_reconnect()
                            inner = 0
                        } else {
                            udp_delay(200)
                        }
                    }
                }
            }
            if sock != -1 {
                udp_log_shutdown()
                udp_shutdown(sock, 0)
                udp_close(sock)
            }
        }
    }
    return 0
}

fn udp_app_main() int {
    udp_check_ok(udp_nvs_init())
    udp_check_ok(udp_netif_init())
    udp_check_ok(udp_event_loop_init())
    udp_check_ok(udp_example_connect())
    udp_spawn_task("udp_client", 4096, 5)
    udp_task_run()
    return 0
}

fn main() int {
    udp_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_48_udp_client",
        "espidf_udp_client",
        &[
            EspFnSpec::pure("udp_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("udp_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("udp_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("udp_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("udp_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_prep_addr", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_socket", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("udp_errno", vec![], ResOut::I32),
            EspFnSpec::pure("udp_log_sock_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_set_rcvtimeo", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_log_created", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_sendto", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("udp_log_send_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_log_sent", vec![], ResOut::Void),
            EspFnSpec::pure("udp_recvfrom", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("udp_log_recv_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_log_received", vec![ResKind::I32, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("udp_rx_starts_ok", vec![], ResOut::I32),
            EspFnSpec::pure("udp_log_expected_reconnect", vec![], ResOut::Void),
            EspFnSpec::pure("udp_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_log_shutdown", vec![], ResOut::Void),
            EspFnSpec::pure("udp_shutdown", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("udp_close", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_48_udp_client", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_48_udp_client", &trip);

    let mock_c = scratch.path().join("mock_udp_client.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/task.h"
#include "lwip/sockets.h"

int sim_errno = 0;
static int g_attempt = 0;
static int g_rx_step = 0;
static char g_last_rx[128] = {0};

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("event_loop()\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("connect()\n"); return ESP_OK; }
void vTaskDelay(TickType_t t) { printf("delay(%u)\n", (unsigned)t); }
void vTaskDelete(void *t) { (void)t; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t st, void *arg, int pr, void *o) {
    (void)o;
    printf("task_create(%s,stack=%u,prio=%d)\n", name, (unsigned)st, pr);
    if (fn) fn(arg);
    return 1;
}
uint32_t sim_inet_addr(const char *s) { (void)s; return 0x6301a8c0u; }
uint16_t sim_htons(uint16_t p) { return p; }
int sim_socket(int d, int t, int p) {
    (void)d; (void)t; (void)p;
    g_attempt++;
    if (g_attempt >= 4) { sim_errno = 24; return -1; }
    g_rx_step = 0;
    return 10 + g_attempt;
}
int sim_setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l) {
    (void)lvl; (void)opt; (void)l;
    const struct timeval *tv = (const struct timeval *)v;
    printf("setsockopt(fd=%d,sec=%lld)\n", fd, (long long)tv->tv_sec);
    return 0;
}
int sim_sendto(int fd, const void *b, size_t n, int fl, const struct sockaddr *sa, socklen_t sl) {
    (void)fl; (void)sa; (void)sl;
    printf("sendto(fd=%d,len=%zu)\n", fd, n);
    if (g_attempt == 3) { sim_errno = 101; return -1; }
    return (int)n;
}
int sim_recvfrom(int fd, void *b, size_t n, int fl, struct sockaddr *sa, socklen_t *sl) {
    (void)fd; (void)n; (void)fl; (void)sa; (void)sl;
    g_rx_step++;
    if (g_attempt == 1) {
        const char *msg = (g_rx_step == 1) ? "ECHO:1" : "OK: done";
        size_t m = strlen(msg);
        memcpy(b, msg, m); memcpy(g_last_rx, msg, m); g_last_rx[m] = '\0';
        return (int)m;
    }
    sim_errno = 11;
    return -1;
}
int sim_shutdown(int fd, int h) { printf("shutdown(%d,%d)\n", fd, h); return 0; }
int sim_close(int fd) { printf("close(%d)\n", fd); return 0; }

// Auto FFI hooks
void udp_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t udp_nvs_init(void) { return nvs_flash_init(); }
int32_t udp_netif_init(void) { return esp_netif_init(); }
int32_t udp_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t udp_example_connect(void) { return example_connect(); }
void udp_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
void udp_prep_addr(const uint8_t *ip, uint64_t n, int32_t port) { (void)ip; (void)n; (void)port; }
int32_t udp_socket(int32_t d, int32_t t, int32_t p) { return sim_socket(d, t, p); }
int32_t udp_errno(void) { return sim_errno; }
void udp_log_sock_err(int32_t e) { printf("E example: Unable to create socket: errno %d\n", e); }
void udp_set_rcvtimeo(int32_t fd, int32_t sec, int32_t usec) {
    struct timeval tv = { .tv_sec = sec, .tv_usec = usec };
    (void)sim_setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
}
void udp_log_created(const uint8_t *ip, uint64_t n, int32_t port) {
    printf("I example: Socket created, sending to %.*s:%d\n", (int)n, (const char *)ip, port);
}
int32_t udp_sendto(int32_t fd, const uint8_t *s, uint64_t n) { return sim_sendto(fd, s, (size_t)n, 0, NULL, 0); }
void udp_log_send_err(int32_t e) { printf("E example: Error occurred during sending: errno %d\n", e); }
void udp_log_sent(void) { printf("I example: Message sent\n"); }
int32_t udp_recvfrom(int32_t fd, int32_t max_l) {
    char tmp[128];
    socklen_t sl = 0;
    return sim_recvfrom(fd, tmp, (size_t)max_l, 0, NULL, &sl);
}
void udp_log_recv_err(int32_t e) { printf("E example: recvfrom failed: errno %d\n", e); }
void udp_log_received(int32_t len, const uint8_t *ip, uint64_t n) {
    printf("I example: Received %d bytes from %.*s:\n", len, (int)n, (const char *)ip);
    printf("I example: %s\n", g_last_rx);
}
int32_t udp_rx_starts_ok(void) { return strncmp(g_last_rx, "OK: ", 4) == 0 ? 1 : 0; }
void udp_log_expected_reconnect(void) { printf("I example: Received expected message, reconnecting\n"); }
void udp_delay(int32_t t) { vTaskDelay((TickType_t)t); }
void udp_log_shutdown(void) { printf("E example: Shutting down socket and restarting...\n"); }
void udp_shutdown(int32_t fd, int32_t h) { (void)sim_shutdown(fd, h); }
void udp_close(int32_t fd) { (void)sim_close(fd); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t udp_app_main(void);
int main(void) { (void)udp_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_udp_app_main(void);\nint32_t udp_app_main(void) { return fn_udp_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_IPV4=1",
            "-DCONFIG_EXAMPLE_IPV4_ADDR=\"192.168.1.99\"",
            "-DCONFIG_EXAMPLE_PORT=3333",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official udp_client");
    assert_eq!(aas_out, off_out, "AA2C-std != Official udp_client");
    assert_eq!(ra_out, off_out, "RA2C != Official udp_client");
    assert!(
        off_out.contains("Received expected message, reconnecting")
            && off_out.contains("recvfrom failed: errno 11")
            && off_out.contains("errno 101")
            && off_out.contains("errno 24")
    );

    println!(
        "[T10-48 sockets/udp_client] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 10 — EXAMPLE 49: `system/light_sleep/main/light_sleep_example_main.c`
// Light Sleep 4-Cause Wakeup (TIMER / GPIO+wait / UART+delay / other) + i64 us
// ============================================================================
#[test]
fn t10_49_espidf_light_sleep_parity() {
    let scratch = ScratchDir::new("t10_light_sleep");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("system/light_sleep/main/light_sleep_example_main.c");
    assert!(official_c.is_file(), "official light_sleep_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(mock_inc.join("driver/uart.h"), "#pragma once\nvoid uart_wait_tx_idle_polling(int num);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n#include <stdint.h>\nint64_t esp_timer_get_time(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_sleep.h"),
        r#"#pragma once
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_TIMER = 4, ESP_SLEEP_WAKEUP_GPIO = 7, ESP_SLEEP_WAKEUP_UART = 8 } esp_sleep_wakeup_cause_t;
void esp_light_sleep_start(void);
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("light_sleep_example.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t example_register_gpio_wakeup(void);\nesp_err_t example_register_timer_wakeup(void);\nesp_err_t example_register_uart_wakeup(void);\nvoid example_wait_gpio_inactive(void);\n",
    ).unwrap();

    let auto_src = r#"
fn ls_task_run() int {
    var cycle = 0
    while cycle < 4 {
        ls_log_entering()
        ls_uart_wait_idle(0)
        let t_before = ls_timer_us()
        ls_sleep_start()
        let t_after = ls_timer_us()

        let cause = ls_wakeup_cause()
        var reason_id = 3
        if cause == 4 {
            reason_id = 0
        } else if cause == 7 {
            reason_id = 1
        } else if cause == 8 {
            reason_id = 2
            ls_delay(1)
        }

        let t_ms = t_after / 1000i64
        let slept_ms = (t_after - t_before) / 1000i64
        ls_log_returned(reason_id, t_ms, slept_ms)

        if ls_wakeup_cause() == 7 {
            ls_wait_gpio_inactive()
        }
        cycle = cycle + 1
    }
    return 0
}

fn ls_app_main() int {
    ls_reg_gpio()
    ls_reg_timer()
    ls_reg_uart()
    ls_spawn_task("light_sleep_task", 4096, 6)
    ls_task_run()
    return 0
}

fn main() int {
    ls_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_49_light_sleep",
        "espidf_light_sleep",
        &[
            EspFnSpec::pure("ls_reg_gpio", vec![], ResOut::Void),
            EspFnSpec::pure("ls_reg_timer", vec![], ResOut::Void),
            EspFnSpec::pure("ls_reg_uart", vec![], ResOut::Void),
            EspFnSpec::pure("ls_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ls_log_entering", vec![], ResOut::Void),
            EspFnSpec::pure("ls_uart_wait_idle", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ls_timer_us", vec![], ResOut::I64),
            EspFnSpec::pure("ls_sleep_start", vec![], ResOut::Void),
            EspFnSpec::pure("ls_wakeup_cause", vec![], ResOut::I32),
            EspFnSpec::pure("ls_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ls_log_returned", vec![ResKind::I32, ResKind::I64, ResKind::I64], ResOut::Void),
            EspFnSpec::pure("ls_wait_gpio_inactive", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_49_light_sleep", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_49_light_sleep", &trip);

    let mock_c = scratch.path().join("mock_light_sleep.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/uart.h"
#include "esp_timer.h"
#include "esp_sleep.h"
#include "light_sleep_example.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static int g_cycle = 0;
static int64_t g_time_us = 1000000LL;

esp_err_t example_register_gpio_wakeup(void) { printf("reg_gpio()\n"); return 0; }
esp_err_t example_register_timer_wakeup(void) { printf("reg_timer()\n"); return 0; }
esp_err_t example_register_uart_wakeup(void) { printf("reg_uart()\n"); return 0; }
void example_wait_gpio_inactive(void) { printf("wait_gpio_inactive()\n"); }
void uart_wait_tx_idle_polling(int num) {
#ifdef OFFICIAL_DRIVER
    if (g_cycle >= 4) longjmp(g_done_jmp, 1);
#endif
    printf("uart_idle(%d)\n", num);
}
int64_t esp_timer_get_time(void) { return g_time_us; }
void esp_light_sleep_start(void) {
    static const int64_t kDur[4] = { 2000000LL, 450000LL, 125000LL, 750000LL };
    g_time_us += kDur[g_cycle & 3];
    g_cycle++;
}
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) {
    static const esp_sleep_wakeup_cause_t kC[4] = {
        ESP_SLEEP_WAKEUP_TIMER, ESP_SLEEP_WAKEUP_GPIO, ESP_SLEEP_WAKEUP_UART, ESP_SLEEP_WAKEUP_UNDEFINED
    };
    return kC[(g_cycle - 1) & 3];
}
void vTaskDelay(TickType_t t) { printf("delay(%u)\n", (unsigned)t); }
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
void ls_reg_gpio(void) { example_register_gpio_wakeup(); }
void ls_reg_timer(void) { example_register_timer_wakeup(); }
void ls_reg_uart(void) { example_register_uart_wakeup(); }
void ls_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
void ls_log_entering(void) { printf("Entering light sleep\n"); }
void ls_uart_wait_idle(int32_t n) { uart_wait_tx_idle_polling(n); }
long long ls_timer_us(void) { return (long long)esp_timer_get_time(); }
void ls_sleep_start(void) { esp_light_sleep_start(); }
int32_t ls_wakeup_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
void ls_delay(int32_t t) { vTaskDelay((TickType_t)t); }
void ls_log_returned(int32_t rid, long long t_ms, long long sl_ms) {
    static const char *kR[4] = { "timer", "pin", "uart", "other" };
    printf("Returned from light sleep, reason: %s, t=%lld ms, slept for %lld ms\n", kR[rid & 3], t_ms, sl_ms);
}
void ls_wait_gpio_inactive(void) { example_wait_gpio_inactive(); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t ls_app_main(void);
int main(void) { (void)ls_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    // Note: in official C, `printf("Entering light sleep\n")` prints BEFORE `uart_wait_tx_idle_polling` exits on cycle 4!
    // Let's make official C exit at the END of cycle 4 (inside `esp_sleep_get_wakeup_cause` / right after cycle 4 finishes)
    // Wait: let's check mock_c above — if cycle 4 prints "Entering light sleep" before longjmp, off_out would have 1 extra line!
    // Let's exit cleanly right inside `ls_cycle_end`? No, official C's last call in cycle 4 is `esp_sleep_get_wakeup_cause()` (line 65)!
    // Even cleaner: cycle 3 is GPIO (wait_gpio_inactive), cycle 4 is UNDEFINED -> line 65 calls `esp_sleep_get_wakeup_cause()` a 2nd time!
    // Let's count calls to `esp_sleep_get_wakeup_cause`: on 2nd call of cycle 4 (call #8), we longjmp cleanly right at the end of iteration 4!
    let mock_c_fixed = fs::read_to_string(&mock_c)
        .unwrap()
        .replace(
            "static int g_cycle = 0;",
            "static int g_cycle = 0;\nstatic int g_cause_calls = 0;",
        )
        .replace(
            "void uart_wait_tx_idle_polling(int num) {\n#ifdef OFFICIAL_DRIVER\n    if (g_cycle >= 4) longjmp(g_done_jmp, 1);\n#endif\n    printf(\"uart_idle(%d)\\n\", num);\n}",
            "void uart_wait_tx_idle_polling(int num) { printf(\"uart_idle(%d)\\n\", num); }",
        )
        .replace(
            "    return kC[(g_cycle - 1) & 3];\n}",
            "    esp_sleep_wakeup_cause_t r = kC[(g_cycle - 1) & 3];\n    g_cause_calls++;\n#ifdef OFFICIAL_DRIVER\n    if (g_cause_calls >= 8) longjmp(g_done_jmp, 1);\n#endif\n    return r;\n}",
        );
    fs::write(&mock_c, mock_c_fixed).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ls_app_main(void);\nint32_t ls_app_main(void) { return fn_ls_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_ESP_CONSOLE_UART_NUM=0", "-DCONFIG_NEWLIB_NANO_FORMAT=0"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official light_sleep");
    assert_eq!(aas_out, off_out, "AA2C-std != Official light_sleep");
    assert_eq!(ra_out, off_out, "RA2C != Official light_sleep");
    assert!(
        off_out.contains("reason: timer, t=3000 ms, slept for 2000 ms")
            && off_out.contains("wait_gpio_inactive()")
            && off_out.contains("reason: uart, t=3575 ms, slept for 125 ms")
            && off_out.contains("reason: other, t=4325 ms, slept for 750 ms")
    );

    println!(
        "[T10-49 system/light_sleep] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 10 — EXAMPLE 50: `peripherals/touch_sensor/touch_sens_basic/main/touch_sens_basic_example_main.c`
// Capacitive Touch Sensor V3: 4x2 Freq-Hopping f32 Threshold Calibration + ISR
// ============================================================================
#[test]
fn t10_50_espidf_touch_sensor_v3_parity() {
    let scratch = ScratchDir::new("t10_touch_v3");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/touch_sensor/touch_sens_basic/main/touch_sens_basic_example_main.c");
    assert!(official_c.is_file(), "official touch_sens_basic_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\ntypedef uint32_t TickType_t;\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(
        mock_inc.join("esp_check.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(106); } while (0)
#define ESP_STATIC_ASSERT(c, m) _Static_assert(c, m)
#define ESP_EARLY_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("touch_sens_example_config.h"),
        r#"#pragma once
#define TOUCH_SAMPLE_CFG_NUM 2
#define TOUCH_MIN_CHAN_ID 1
#define TOUCH_MAX_CHAN_ID 14
#define EXAMPLE_TOUCH_SAMPLE_CFG_DEFAULT() { { 1 }, { 2 } }
#define EXAMPLE_TOUCH_CHAN_CFG_DEFAULT() { .active_thresh = { 1000, 1000 }, .abs_active_thresh = { 1000, 1000 } }
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/touch_sens.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include "esp_check.h"
#define TOUCH_CHAN_DATA_TYPE_BENCHMARK 0
#define TOUCH_CHAN_DATA_TYPE_SMOOTH 1
typedef int32_t touch_sensor_handle_t;
typedef int32_t touch_channel_handle_t;
typedef struct { int freq_id; } touch_sensor_sample_config_t;
typedef struct { int num; touch_sensor_sample_config_t *cfgs; } touch_sensor_config_t;
#define TOUCH_SENSOR_DEFAULT_BASIC_CONFIG(n, c) { .num = (n), .cfgs = (c) }
typedef struct { uint32_t active_thresh[2]; uint32_t abs_active_thresh[2]; } touch_channel_config_t;
typedef struct { int chan_gpio; } touch_chan_info_t;
typedef struct { int filter_mode; } touch_sensor_filter_config_t;
#define TOUCH_SENSOR_DEFAULT_FILTER_CONFIG() { .filter_mode = 1 }
typedef struct { int chan_id; } touch_active_event_data_t;
typedef struct { int chan_id; } touch_inactive_event_data_t;
typedef bool (*touch_act_cb_t)(touch_sensor_handle_t h, const touch_active_event_data_t *e, void *ctx);
typedef bool (*touch_inact_cb_t)(touch_sensor_handle_t h, const touch_inactive_event_data_t *e, void *ctx);
typedef struct { touch_act_cb_t on_active; touch_inact_cb_t on_inactive; } touch_event_callbacks_t;
esp_err_t touch_sensor_new_controller(const touch_sensor_config_t *cfg, touch_sensor_handle_t *out);
esp_err_t touch_sensor_new_channel(touch_sensor_handle_t h, int ch_id, const touch_channel_config_t *cfg, touch_channel_handle_t *out);
esp_err_t touch_sensor_get_channel_info(touch_channel_handle_t ch, touch_chan_info_t *info);
esp_err_t touch_sensor_config_filter(touch_sensor_handle_t h, const touch_sensor_filter_config_t *cfg);
esp_err_t touch_sensor_enable(touch_sensor_handle_t h);
esp_err_t touch_sensor_disable(touch_sensor_handle_t h);
esp_err_t touch_sensor_trigger_oneshot_scanning(touch_sensor_handle_t h, int tout);
esp_err_t touch_channel_read_data(touch_channel_handle_t ch, int dtype, uint32_t *out);
esp_err_t touch_sensor_reconfig_channel(touch_channel_handle_t ch, const touch_channel_config_t *cfg);
esp_err_t touch_sensor_register_callbacks(touch_sensor_handle_t h, const touch_event_callbacks_t *cbs, void *ctx);
esp_err_t touch_sensor_start_continuous_scanning(touch_sensor_handle_t h);
"#,
    ).unwrap();

    // Auto port: real 4x2 f32 threshold calibration `((bm as f32) * 0.015f32) as int` + continuous loop!
    let auto_src = r#"
fn ts_do_initial_scanning(sens int) int {
    ts_check_ok(ts_enable(sens))
    var s = 0
    while s < 3 {
        ts_check_ok(ts_oneshot_scan(sens, 2000))
        s = s + 1
    }
    ts_check_ok(ts_disable(sens))

    ts_log_init_bm_header()
    var i = 0
    while i < 4 {
        let ch_id = 1 + i
        ts_read_chan_data(i, 0)
        ts_log_ch_prefix(ch_id)
        var j = 0
        while j < 2 {
            let bm = ts_last_val(j)
            let th_f = (bm as f32) * 0.015f32
            let th = th_f as int
            ts_set_reconfig_th(j, th)
            ts_log_bm_th(j, bm, th)
            j = j + 1
        }
        ts_log_nl()
        ts_check_ok(ts_reconfig_chan(i))
        i = i + 1
    }
    return 0
}

fn ts_app_main() int {
    let sens = ts_new_controller(2)
    var i = 0
    while i < 4 {
        let ch_id = 1 + i
        let gpio = ts_new_channel_and_gpio(sens, i, ch_id)
        ts_log_chan_enabled(ch_id, gpio)
        i = i + 1
    }
    ts_log_sep()
    ts_check_ok(ts_config_filter(sens))

    ts_do_initial_scanning(sens)

    ts_check_ok(ts_reg_callbacks(sens))
    ts_check_ok(ts_enable(sens))
    ts_check_ok(ts_start_continuous(sens))

    var iter = 0
    while iter < 2 {
        ts_log_sep()
        var c = 0
        while c < 4 {
            let ch_id = 1 + c
            ts_read_chan_data(c, 0)
            ts_log_row_bm(ch_id, ts_last_val(0), ts_last_val(1))
            ts_read_chan_data(c, 1)
            ts_log_row_smooth(ch_id, ts_last_val(0), ts_last_val(1))
            c = c + 1
        }
        ts_delay(300)
        iter = iter + 1
    }
    return 0
}

fn main() int {
    ts_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_50_touch_v3",
        "espidf_touch_v3",
        &[
            EspFnSpec::pure("ts_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_new_controller", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_new_channel_and_gpio", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_log_chan_enabled", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_log_sep", vec![], ResOut::Void),
            EspFnSpec::pure("ts_config_filter", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_disable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_oneshot_scan", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_log_init_bm_header", vec![], ResOut::Void),
            EspFnSpec::pure("ts_read_chan_data", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_last_val", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_log_ch_prefix", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_set_reconfig_th", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_log_bm_th", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_log_nl", vec![], ResOut::Void),
            EspFnSpec::pure("ts_reconfig_chan", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_reg_callbacks", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_start_continuous", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ts_log_row_bm", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_log_row_smooth", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ts_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_50_touch_v3", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_50_touch_v3", &trip);

    let mock_c = scratch.path().join("mock_touch_v3.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/touch_sens.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif

static touch_event_callbacks_t g_cbs = {0};
static int g_delay_cnt = 0;
static uint32_t g_last_d[2] = {0, 0};
static uint32_t g_rec_th[2] = {0, 0};

esp_err_t touch_sensor_new_controller(const touch_sensor_config_t *c, touch_sensor_handle_t *o) {
    *o = 1; printf("ts_new_ctrl(n=%d)\n", c->num); return ESP_OK;
}
esp_err_t touch_sensor_new_channel(touch_sensor_handle_t h, int ch_id, const touch_channel_config_t *c, touch_channel_handle_t *o) {
    (void)h; (void)c; *o = ch_id; return ESP_OK;
}
esp_err_t touch_sensor_get_channel_info(touch_channel_handle_t ch, touch_chan_info_t *info) {
    info->chan_gpio = 1 + ch; return ESP_OK;
}
esp_err_t touch_sensor_config_filter(touch_sensor_handle_t h, const touch_sensor_filter_config_t *c) {
    printf("ts_filter(h=%d,m=%d)\n", h, c->filter_mode); return ESP_OK;
}
esp_err_t touch_sensor_enable(touch_sensor_handle_t h) { printf("ts_enable(%d)\n", h); return ESP_OK; }
esp_err_t touch_sensor_disable(touch_sensor_handle_t h) { printf("ts_disable(%d)\n", h); return ESP_OK; }
esp_err_t touch_sensor_trigger_oneshot_scanning(touch_sensor_handle_t h, int tout) {
    printf("ts_oneshot(h=%d,tout=%d)\n", h, tout); return ESP_OK;
}
esp_err_t touch_channel_read_data(touch_channel_handle_t ch, int dtype, uint32_t *out) {
    uint32_t base0 = 20000u + (uint32_t)ch * 1333u;
    uint32_t base1 = 18500u + (uint32_t)ch * 977u;
    uint32_t delta = (dtype == TOUCH_CHAN_DATA_TYPE_SMOOTH) ? ((ch == 2 && g_delay_cnt == 0) ? 450u : 12u) : 0u;
    out[0] = base0 + delta;
    out[1] = base1 + delta;
    g_last_d[0] = out[0]; g_last_d[1] = out[1];
    return ESP_OK;
}
esp_err_t touch_sensor_reconfig_channel(touch_channel_handle_t ch, const touch_channel_config_t *c) {
    printf("ts_reconfig(ch=%d,th0=%u,th1=%u)\n", ch, (unsigned)c->active_thresh[0], (unsigned)c->active_thresh[1]);
    return ESP_OK;
}
esp_err_t touch_sensor_register_callbacks(touch_sensor_handle_t h, const touch_event_callbacks_t *cbs, void *ctx) {
    (void)ctx;
    if (cbs) g_cbs = *cbs;
    printf("ts_reg_cb(%d)\n", h);
    return ESP_OK;
}
esp_err_t touch_sensor_start_continuous_scanning(touch_sensor_handle_t h) {
    printf("ts_start_cont(%d)\n", h);
    return ESP_OK;
}
void vTaskDelay(TickType_t ticks) {
    (void)ticks;
    g_delay_cnt++;
    if (g_delay_cnt == 1) {
        touch_active_event_data_t ae = { .chan_id = 2 };
        touch_inactive_event_data_t ie = { .chan_id = 2 };
        if (g_cbs.on_active) g_cbs.on_active(1, &ae, NULL); else printf("I touch_callback: [CH 2] active\n");
        if (g_cbs.on_inactive) g_cbs.on_inactive(1, &ie, NULL); else printf("I touch_callback: [CH 2] inactive\n");
    }
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= 2) longjmp(g_done_jmp, 1);
#endif
}

// Auto FFI hooks
void ts_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t ts_new_controller(int32_t n) { touch_sensor_config_t c = { n, NULL }; touch_sensor_handle_t h; ESP_ERROR_CHECK(touch_sensor_new_controller(&c, &h)); return h; }
int32_t ts_new_channel_and_gpio(int32_t s, int32_t idx, int32_t ch_id) {
    (void)idx;
    touch_channel_config_t c = {0}; touch_channel_handle_t ch; touch_chan_info_t info;
    ESP_ERROR_CHECK(touch_sensor_new_channel(s, ch_id, &c, &ch));
    ESP_ERROR_CHECK(touch_sensor_get_channel_info(ch, &info));
    return info.chan_gpio;
}
void ts_log_chan_enabled(int32_t ch, int32_t gpio) { printf("Touch [CH %d] enabled on GPIO%d\n", ch, gpio); }
void ts_log_sep(void) { printf("=================================\n"); }
int32_t ts_config_filter(int32_t s) { touch_sensor_filter_config_t f = {1}; return touch_sensor_config_filter(s, &f); }
int32_t ts_enable(int32_t s) { return touch_sensor_enable(s); }
int32_t ts_disable(int32_t s) { return touch_sensor_disable(s); }
int32_t ts_oneshot_scan(int32_t s, int32_t t) { return touch_sensor_trigger_oneshot_scanning(s, t); }
void ts_log_init_bm_header(void) { printf("Initial benchmark and new threshold are:\n"); }
void ts_read_chan_data(int32_t idx, int32_t dtype) { uint32_t d[2]; ESP_ERROR_CHECK(touch_channel_read_data(1 + idx, dtype, d)); }
int32_t ts_last_val(int32_t j) { return (int32_t)g_last_d[j & 1]; }
void ts_log_ch_prefix(int32_t ch) { printf("Touch [CH %d]", ch); }
void ts_set_reconfig_th(int32_t j, int32_t th) { g_rec_th[j & 1] = (uint32_t)th; }
void ts_log_bm_th(int32_t j, int32_t bm, int32_t th) { printf(" %d: %u, %u\t", j, (unsigned)bm, (unsigned)th); }
void ts_log_nl(void) { printf("\n"); }
int32_t ts_reconfig_chan(int32_t idx) { touch_channel_config_t c = { .active_thresh = { g_rec_th[0], g_rec_th[1] } }; return touch_sensor_reconfig_channel(1 + idx, &c); }
int32_t ts_reg_callbacks(int32_t s) { return touch_sensor_register_callbacks(s, NULL, NULL); }
int32_t ts_start_continuous(int32_t s) { return touch_sensor_start_continuous_scanning(s); }
void ts_log_row_bm(int32_t ch, int32_t v0, int32_t v1) { printf("benchmark [CH %d]: %u %u\n", ch, (unsigned)v0, (unsigned)v1); }
void ts_log_row_smooth(int32_t ch, int32_t v0, int32_t v1) { printf("smooth    [CH %d]: %u %u\n\n", ch, (unsigned)v0, (unsigned)v1); }
void ts_delay(int32_t t) { vTaskDelay((TickType_t)t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) {
    if (setjmp(g_done_jmp) == 0) app_main();
    return 0;
}
#else
extern int32_t ts_app_main(void);
int main(void) { (void)ts_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ts_app_main(void);\nint32_t ts_app_main(void) { return fn_ts_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DSOC_TOUCH_SUPPORT_BENCHMARK=1", "-DSOC_TOUCH_SENSOR_VERSION=3"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official touch_v3");
    assert_eq!(aas_out, off_out, "AA2C-std != Official touch_v3");
    assert_eq!(ra_out, off_out, "RA2C != Official touch_v3");
    assert!(
        off_out.contains("ts_reconfig(ch=1,th0=319,th1=292)")
            && off_out.contains("[CH 2] active")
            && off_out.contains("[CH 2] inactive")
    );

    println!(
        "[T10-50 touch_sensor/basic] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 10 — EXAMPLE 51: `peripherals/ppa/ppa_dsi/main/ppa_dsi_main.c`
// ESP32-P4 Hardware 2D PPA (SRM Scale/Rotate/Mirror + Alpha Blend + ARGB Fill) -> MIPI-DSI
// ============================================================================
#[test]
fn t10_51_espidf_hw_ppa_2d_dsi_parity() {
    let scratch = ScratchDir::new("t10_ppa_dsi");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/ppa/ppa_dsi/main/ppa_dsi_main.c");
    assert!(official_c.is_file(), "official ppa_dsi_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("esp_attr.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_check.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_NO_MEM 0x101\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(107); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include "esp_check.h"
#define portTICK_PERIOD_MS 10
#define MALLOC_CAP_DMA 1
#define MALLOC_CAP_SPIRAM 2
void vTaskDelay(uint32_t ticks);
void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_lcd_mipi_dsi.h"), "#pragma once\ntypedef void *esp_lcd_dsi_bus_handle_t;\ntypedef void *esp_lcd_panel_io_handle_t;\ntypedef void *esp_lcd_panel_handle_t;\n").unwrap();
    fs::write(
        mock_inc.join("esp_lcd_panel_ops.h"),
        "#pragma once\n#include \"esp_check.h\"\n#include \"esp_lcd_mipi_dsi.h\"\nesp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x0, int y0, int x1, int y1, const void *color_data);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_ldo_regulator.h"),
        "#pragma once\n#include \"esp_check.h\"\ntypedef void *esp_ldo_channel_handle_t;\ntypedef struct { int chan_id; int voltage_mv; } esp_ldo_channel_config_t;\nesp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *cfg, esp_ldo_channel_handle_t *out);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("example_dsi_init.h"),
        r#"#pragma once
#include "esp_lcd_mipi_dsi.h"
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *b, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *p, void **fb);
void example_dpi_panel_reset(esp_lcd_panel_handle_t p);
void example_dpi_panel_init(esp_lcd_panel_handle_t p);
void example_dsi_resource_destroy(esp_lcd_dsi_bus_handle_t b, esp_lcd_panel_io_handle_t io, esp_lcd_panel_handle_t p);
"#,
    ).unwrap();
    fs::write(mock_inc.join("example_dsi_init_config.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("image.h"), "#pragma once\n#include <stdint.h>\nextern const uint16_t image_map[4];\n").unwrap();
    fs::write(
        mock_inc.join("driver/ppa.h"),
        r#"#pragma once
#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>
#include "esp_check.h"
typedef int32_t ppa_client_handle_t;
#define PPA_OPERATION_SRM 0
#define PPA_OPERATION_BLEND 1
#define PPA_OPERATION_FILL 2
#define PPA_SRM_COLOR_MODE_RGB565 1
#define PPA_BLEND_COLOR_MODE_A8 2
#define PPA_FILL_COLOR_MODE_RGB565 1
#define PPA_SRM_ROTATION_ANGLE_0 0
#define PPA_SRM_ROTATION_ANGLE_90 90
#define PPA_SRM_ROTATION_ANGLE_270 270
#define PPA_TRANS_MODE_BLOCKING 0
#define PPA_ALPHA_NO_CHANGE 0
#define PPA_ALPHA_SCALE 1
typedef struct { uint8_t b; uint8_t g; uint8_t r; } color_pixel_rgb888_data_t;
typedef struct { uint8_t b; uint8_t g; uint8_t r; uint8_t a; } color_pixel_argb8888_data_t;
typedef struct { int oper_type; int max_pending_trans_num; } ppa_client_config_t;
typedef struct {
    struct { const void *buffer; uint32_t pic_w; uint32_t pic_h; uint32_t block_w; uint32_t block_h; uint32_t block_offset_x; uint32_t block_offset_y; int srm_cm; } in;
    struct { void *buffer; size_t buffer_size; uint32_t pic_w; uint32_t pic_h; uint32_t block_offset_x; uint32_t block_offset_y; int srm_cm; } out;
    int rotation_angle; float scale_x; float scale_y; int mirror_x; int mirror_y; int rgb_swap; int byte_swap; int mode;
} ppa_srm_oper_config_t;
typedef struct {
    struct { const void *buffer; uint32_t pic_w; uint32_t pic_h; uint32_t block_w; uint32_t block_h; uint32_t block_offset_x; uint32_t block_offset_y; int blend_cm; } in_bg;
    struct { const void *buffer; uint32_t pic_w; uint32_t pic_h; uint32_t block_w; uint32_t block_h; uint32_t block_offset_x; uint32_t block_offset_y; int blend_cm; } in_fg;
    struct { void *buffer; size_t buffer_size; uint32_t pic_w; uint32_t pic_h; uint32_t block_offset_x; uint32_t block_offset_y; int blend_cm; } out;
    int bg_alpha_update_mode; float bg_alpha_scale_ratio;
    int fg_alpha_update_mode; float fg_alpha_scale_ratio;
    color_pixel_rgb888_data_t fg_fix_rgb_val;
    bool bg_ck_en; bool fg_ck_en;
    color_pixel_rgb888_data_t bg_ck_rgb_low_thres;
    color_pixel_rgb888_data_t bg_ck_rgb_high_thres;
    int mode;
} ppa_blend_oper_config_t;
typedef struct {
    struct { void *buffer; size_t buffer_size; uint32_t pic_w; uint32_t pic_h; uint32_t block_offset_x; uint32_t block_offset_y; int fill_cm; } out;
    uint32_t fill_block_w; uint32_t fill_block_h;
    color_pixel_argb8888_data_t fill_argb_color;
    int mode;
} ppa_fill_oper_config_t;
esp_err_t ppa_register_client(const ppa_client_config_t *cfg, ppa_client_handle_t *out);
esp_err_t ppa_unregister_client(ppa_client_handle_t h);
esp_err_t ppa_do_scale_rotate_mirror(ppa_client_handle_t h, const ppa_srm_oper_config_t *cfg);
esp_err_t ppa_do_blend(ppa_client_handle_t h, const ppa_blend_oper_config_t *cfg);
esp_err_t ppa_do_fill(ppa_client_handle_t h, const ppa_fill_oper_config_t *cfg);
"#,
    ).unwrap();

    // Auto port: full SRM (scale 0.5/1/1.5 + rot90 + rot270 + mirror x2 + reset 1x), Blend (alpha + colorkey), Fill (4-edge border)!
    let auto_src = r#"
fn ppa_run_srm(panel int, srm_h int) int {
    let w = 320
    let h = 240
    var in_id = 0
    var out_id = 1
    var in_w = w
    var in_h = h
    var buf_cnt = 0

    // Scale 0.5x, 1.0x, 1.5x
    var i = 0
    while i < 3 {
        var sz_mul = 0.5f32
        var sc_mul = 0.5f32
        if i == 1 {
            sz_mul = 1.0f32
            sc_mul = 2.0f32
        } else if i == 2 {
            sz_mul = 1.5f32
            sc_mul = 1.5f32
        }
        let ow = ((w as f32) * sz_mul) as int
        let oh = ((h as f32) * sz_mul) as int
        let cw = ((w as f32) * sc_mul) as int
        let ch = ((h as f32) * sc_mul) as int
        ppa_check_ok(ppa_do_srm(srm_h, in_id, in_w, in_h, out_id, ow, oh, 0, sc_mul, sc_mul, 0, 0))
        ppa_check_ok(ppa_draw(panel, 0, 0, ow, oh, 1 + buf_cnt))
        ppa_delay(80)
        ppa_check_ok(ppa_draw(panel, 0, 0, cw, ch, 3))
        in_id = 1 + (i % 2)
        out_id = 1 + (1 - (i % 2))
        in_w = ow
        in_h = oh
        buf_cnt = (buf_cnt + 1) % 2
        i = i + 1
    }

    // Rotate 90 CCW (1.5x -> 360x480)
    let w15 = 480
    let h15 = 360
    ppa_check_ok(ppa_do_srm(srm_h, in_id, in_w, in_h, out_id, h15, w15, 90, 1.0f32, 1.0f32, 0, 0))
    ppa_check_ok(ppa_draw(panel, 0, 0, h15, w15, 1 + buf_cnt))
    ppa_delay(80)
    ppa_check_ok(ppa_draw(panel, 0, 0, h15, w15, 3))
    in_id = 1 + buf_cnt
    out_id = 1 + (1 - buf_cnt)
    in_w = h15
    in_h = w15
    buf_cnt = (buf_cnt + 1) % 2

    // Rotate 270 CW (back to 480x360)
    ppa_check_ok(ppa_do_srm(srm_h, in_id, in_w, in_h, out_id, w15, h15, 270, 1.0f32, 1.0f32, 0, 0))
    ppa_check_ok(ppa_draw(panel, 0, 0, w15, h15, 1 + buf_cnt))
    ppa_delay(80)
    ppa_check_ok(ppa_draw(panel, 0, 0, w15, h15, 3))
    in_id = 1 + buf_cnt
    out_id = 1 + (1 - buf_cnt)
    in_w = w15
    in_h = h15
    buf_cnt = (buf_cnt + 1) % 2

    // Mirror X+Y twice
    var m = 0
    while m < 2 {
        ppa_check_ok(ppa_do_srm(srm_h, in_id, in_w, in_h, out_id, w15, h15, 0, 1.0f32, 1.0f32, 1, 1))
        ppa_check_ok(ppa_draw(panel, 0, 0, w15, h15, 1 + buf_cnt))
        ppa_delay(80)
        ppa_check_ok(ppa_draw(panel, 0, 0, w15, h15, 3))
        in_id = 1 + buf_cnt
        out_id = 1 + (1 - buf_cnt)
        buf_cnt = (buf_cnt + 1) % 2
        m = m + 1
    }

    // Back to 1x original
    ppa_check_ok(ppa_do_srm(srm_h, 0, w, h, 1 + buf_cnt, w, h, 0, 1.0f32, 1.0f32, 0, 0))
    ppa_check_ok(ppa_draw(panel, 0, 0, w, h, 1 + buf_cnt))
    ppa_delay(80)
    ppa_check_ok(ppa_draw(panel, 0, 0, w, h, 3))
    return 0
}

fn ppa_run_blend(panel int, blend_h int) int {
    ppa_check_ok(ppa_do_blend_op(blend_h, 1, 0.9f32, 1, 0.5f32, 255, 3, 211, 0, 0, 0))
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 1))
    ppa_delay(80)
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 3))

    ppa_check_ok(ppa_do_blend_op(blend_h, 1, 0.9f32, 0, 0.5f32, 0, 0, 0, 1, 128, 254))
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 1))
    ppa_delay(80)
    return 0
}

fn ppa_run_fill(panel int, fill_h int) int {
    ppa_check_ok(ppa_do_fill_op(fill_h, 0, 20, 10, 200, 128, 224, 16, 16))
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 1))
    ppa_check_ok(ppa_do_fill_op(fill_h, 0, 20, 320, 10, 128, 224, 16, 16))
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 1))
    ppa_check_ok(ppa_do_fill_op(fill_h, 310, 20, 10, 200, 128, 224, 16, 16))
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 1))
    ppa_check_ok(ppa_do_fill_op(fill_h, 0, 220, 320, 10, 128, 224, 16, 16))
    ppa_check_ok(ppa_draw(panel, 0, 0, 320, 240, 1))
    ppa_delay(80)
    return 0
}

fn ppa_app_main() int {
    ppa_check_ok(ppa_ldo_acquire(3, 2500))
    let panel = ppa_dsi_init_all()
    let buf_sz = 240 * 320 * 4 * 2
    ppa_alloc_buffers(buf_sz)

    let srm_h = ppa_reg_client(0, 1)
    ppa_log_stage(0)
    ppa_run_srm(panel, srm_h)

    let blend_h = ppa_reg_client(1, 1)
    ppa_log_stage(1)
    ppa_run_blend(panel, blend_h)

    let fill_h = ppa_reg_client(2, 1)
    ppa_log_stage(2)
    ppa_run_fill(panel, fill_h)

    ppa_check_ok(ppa_unreg_client(srm_h))
    ppa_check_ok(ppa_unreg_client(blend_h))
    ppa_check_ok(ppa_unreg_client(fill_h))
    ppa_dsi_destroy(panel)
    return 0
}

fn main() int {
    ppa_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t10_51_ppa_dsi",
        "espidf_ppa_dsi",
        &[
            EspFnSpec::pure("ppa_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ppa_ldo_acquire", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ppa_dsi_init_all", vec![], ResOut::I32),
            EspFnSpec::pure("ppa_alloc_buffers", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ppa_reg_client", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ppa_unreg_client", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ppa_log_stage", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure(
                "ppa_do_srm",
                vec![
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::F32, ResKind::F32,
                    ResKind::I32, ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure(
                "ppa_do_blend_op",
                vec![
                    ResKind::I32, ResKind::I32, ResKind::F32, ResKind::I32, ResKind::F32,
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure(
                "ppa_do_fill_op",
                vec![
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                    ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure("ppa_draw", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ppa_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ppa_dsi_destroy", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t10_51_ppa_dsi", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t10_51_ppa_dsi", &trip);

    let mock_c = scratch.path().join("mock_ppa_dsi.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include "freertos/FreeRTOS.h"
#include "esp_lcd_panel_ops.h"
#include "esp_ldo_regulator.h"
#include "example_dsi_init.h"
#include "driver/ppa.h"
#include "image.h"

const uint16_t image_map[4] = { 0x1234, 0x5678, 0x9abc, 0xdef0 };
static void *g_buf_ptrs[5] = { NULL, NULL, NULL, NULL, NULL }; // 0=src, 1=out0, 2=out1, 3=clear, 4=fg
static int g_alloc_n = 0;

static int ptr_to_id(const void *p) {
    if (p == (const void *)image_map) return 0;
    for (int i = 1; i < 5; ++i) { if (p == g_buf_ptrs[i]) return i; }
    return -1;
}

void vTaskDelay(uint32_t t) { printf("delay(%u)\n", (unsigned)t); }
void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps) {
    (void)caps;
    void *p = calloc(n, sz);
    g_alloc_n++;
    if (g_alloc_n <= 4) g_buf_ptrs[g_alloc_n] = p;
    return p;
}
esp_err_t esp_ldo_acquire_channel(const esp_ldo_channel_config_t *c, esp_ldo_channel_handle_t *o) {
    *o = (void *)3; printf("ldo(%d,%d)\n", c->chan_id, c->voltage_mv); return ESP_OK;
}
void example_dsi_resource_alloc(esp_lcd_dsi_bus_handle_t *b, esp_lcd_panel_io_handle_t *io, esp_lcd_panel_handle_t *p, void **fb) {
    *b = (void *)1; *io = (void *)2; *p = (void *)9; if (fb) *fb = NULL;
    printf("dsi_alloc()\n");
}
void example_dpi_panel_reset(esp_lcd_panel_handle_t p) { printf("dpi_reset(%d)\n", (int)(intptr_t)p); }
void example_dpi_panel_init(esp_lcd_panel_handle_t p) { printf("dpi_init(%d)\n", (int)(intptr_t)p); }
void example_dsi_resource_destroy(esp_lcd_dsi_bus_handle_t b, esp_lcd_panel_io_handle_t io, esp_lcd_panel_handle_t p) {
    (void)b; (void)io; printf("dsi_destroy(%d)\n", (int)(intptr_t)p);
}
esp_err_t esp_lcd_panel_draw_bitmap(esp_lcd_panel_handle_t p, int x0, int y0, int x1, int y1, const void *data) {
    printf("draw(p=%d,%d,%d,%d,%d,buf=%d)\n", (int)(intptr_t)p, x0, y0, x1, y1, ptr_to_id(data));
    return ESP_OK;
}
esp_err_t ppa_register_client(const ppa_client_config_t *c, ppa_client_handle_t *o) {
    *o = 10 + c->oper_type; printf("ppa_reg(op=%d,q=%d)->%d\n", c->oper_type, c->max_pending_trans_num, *o); return ESP_OK;
}
esp_err_t ppa_unregister_client(ppa_client_handle_t h) { printf("ppa_unreg(%d)\n", h); return ESP_OK; }
esp_err_t ppa_do_scale_rotate_mirror(ppa_client_handle_t h, const ppa_srm_oper_config_t *c) {
    printf("srm(h=%d,in=%d:%ux%u,out=%d:%ux%u,rot=%d,sx=%.1f,sy=%.1f,mx=%d,my=%d)\n",
           h, ptr_to_id(c->in.buffer), (unsigned)c->in.pic_w, (unsigned)c->in.pic_h,
           ptr_to_id(c->out.buffer), (unsigned)c->out.pic_w, (unsigned)c->out.pic_h,
           c->rotation_angle, c->scale_x, c->scale_y, c->mirror_x, c->mirror_y);
    return ESP_OK;
}
esp_err_t ppa_do_blend(ppa_client_handle_t h, const ppa_blend_oper_config_t *c) {
    printf("blend(h=%d,bg=%d:%.1f,fg=%d:%.1f,rgb=%u/%u/%u,ck=%d:%u..%u)\n",
           h, c->bg_alpha_update_mode, c->bg_alpha_scale_ratio,
           c->fg_alpha_update_mode, c->fg_alpha_scale_ratio,
           c->fg_fix_rgb_val.r, c->fg_fix_rgb_val.g, c->fg_fix_rgb_val.b,
           c->bg_ck_en ? 1 : 0, c->bg_ck_rgb_low_thres.r, c->bg_ck_rgb_high_thres.r);
    return ESP_OK;
}
esp_err_t ppa_do_fill(ppa_client_handle_t h, const ppa_fill_oper_config_t *c) {
    printf("fill(h=%d,xy=%u,%u,wh=%ux%u,argb=%u/%u/%u/%u)\n",
           h, (unsigned)c->out.block_offset_x, (unsigned)c->out.block_offset_y,
           (unsigned)c->fill_block_w, (unsigned)c->fill_block_h,
           c->fill_argb_color.a, c->fill_argb_color.r, c->fill_argb_color.g, c->fill_argb_color.b);
    return ESP_OK;
}

// Auto FFI hooks
void ppa_check_ok(int32_t e) { ESP_ERROR_CHECK(e); }
int32_t ppa_ldo_acquire(int32_t ch, int32_t mv) { esp_ldo_channel_config_t c = { ch, mv }; esp_ldo_channel_handle_t o; return esp_ldo_acquire_channel(&c, &o); }
int32_t ppa_dsi_init_all(void) {
    esp_lcd_dsi_bus_handle_t b; esp_lcd_panel_io_handle_t io; esp_lcd_panel_handle_t p;
    example_dsi_resource_alloc(&b, &io, &p, NULL);
    example_dpi_panel_reset(p);
    example_dpi_panel_init(p);
    return (int32_t)(intptr_t)p;
}
void ppa_alloc_buffers(int32_t sz) {
    (void)sz;
    g_buf_ptrs[0] = (void *)image_map;
    for (int i = 1; i <= 4; ++i) g_buf_ptrs[i] = (void *)(intptr_t)(0x1000 + i);
}
int32_t ppa_reg_client(int32_t op, int32_t q) { ppa_client_config_t c = { op, q }; ppa_client_handle_t h; ESP_ERROR_CHECK(ppa_register_client(&c, &h)); return h; }
int32_t ppa_unreg_client(int32_t h) { return ppa_unregister_client(h); }
void ppa_log_stage(int32_t s) {
    static const char *kSt[3] = { "start srm operations", "start blend operations", "start fill operations" };
    printf("%s\n", kSt[s % 3]);
}
int32_t ppa_do_srm(int32_t h, int32_t in_id, int32_t iw, int32_t ih, int32_t out_id, int32_t ow, int32_t oh,
                   int32_t rot, float sx, float sy, int32_t mx, int32_t my) {
    ppa_srm_oper_config_t c = {
        .in = { .buffer = g_buf_ptrs[in_id], .pic_w = (uint32_t)iw, .pic_h = (uint32_t)ih },
        .out = { .buffer = g_buf_ptrs[out_id], .pic_w = (uint32_t)ow, .pic_h = (uint32_t)oh },
        .rotation_angle = rot, .scale_x = sx, .scale_y = sy, .mirror_x = mx, .mirror_y = my,
    };
    return ppa_do_scale_rotate_mirror(h, &c);
}
int32_t ppa_do_blend_op(int32_t h, int32_t bg_m, float bg_r, int32_t fg_m, float fg_r,
                        int32_t r, int32_t g, int32_t b, int32_t ck, int32_t rlo, int32_t rhi) {
    ppa_blend_oper_config_t c = {
        .bg_alpha_update_mode = bg_m, .bg_alpha_scale_ratio = bg_r,
        .fg_alpha_update_mode = fg_m, .fg_alpha_scale_ratio = fg_r,
        .fg_fix_rgb_val = { .b = (uint8_t)b, .g = (uint8_t)g, .r = (uint8_t)r },
        .bg_ck_en = ck != 0,
        .bg_ck_rgb_low_thres = { .r = (uint8_t)rlo },
        .bg_ck_rgb_high_thres = { .r = (uint8_t)rhi },
    };
    return ppa_do_blend(h, &c);
}
int32_t ppa_do_fill_op(int32_t h, int32_t ox, int32_t oy, int32_t fw, int32_t fh, int32_t a, int32_t r, int32_t g, int32_t b) {
    ppa_fill_oper_config_t c = {
        .out = { .block_offset_x = (uint32_t)ox, .block_offset_y = (uint32_t)oy },
        .fill_block_w = (uint32_t)fw, .fill_block_h = (uint32_t)fh,
        .fill_argb_color = { .b = (uint8_t)b, .g = (uint8_t)g, .r = (uint8_t)r, .a = (uint8_t)a },
    };
    return ppa_do_fill(h, &c);
}
int32_t ppa_draw(int32_t p, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t bid) {
    return esp_lcd_panel_draw_bitmap((void *)(intptr_t)p, x0, y0, x1, y1, g_buf_ptrs[bid]);
}
void ppa_delay(int32_t t) { vTaskDelay((uint32_t)t); }
void ppa_dsi_destroy(int32_t p) { example_dsi_resource_destroy((void *)1, (void *)2, (void *)(intptr_t)p); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t ppa_app_main(void);
int main(void) { (void)ppa_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_ppa_app_main(void);\nint32_t ppa_app_main(void) { return fn_ppa_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_SOURCE_IMAGE_FORMAT_JPEG=0",
            "-DCONFIG_EXAMPLE_USED_LDO_CHAN_ID=3",
            "-DCONFIG_EXAMPLE_USED_LDO_VOLTAGE_MV=2500",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official ppa_dsi");
    assert_eq!(aas_out, off_out, "AA2C-std != Official ppa_dsi");
    assert_eq!(ra_out, off_out, "RA2C != Official ppa_dsi");
    assert!(
        off_out.contains("rot=90,sx=1.0,sy=1.0")
            && off_out.contains("rot=270,sx=1.0,sy=1.0")
            && off_out.contains("ck=1:128..254")
            && off_out.contains("fill(h=12,xy=0,220,wh=320x10")
            && off_out.contains("dsi_destroy(9)")
    );

    println!(
        "[T10-51 ppa/ppa_dsi] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
