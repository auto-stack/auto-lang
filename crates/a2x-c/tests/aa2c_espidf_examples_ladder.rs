//! PLAN-1548: Official ESP-IDF v5.5.2 Examples Progressive Parity Ladder (AA2C + RA2C).
//!
//! Verifies 3-way parity across:
//!   1. Official ESP-IDF v5.5.2 C source (compiled directly from SDK examples)
//!   2. Pure-Auto AA2C (`aa2c emit-lib` & `aa2c emit-lib-opt`)
//!   3. Rust RA2C (`ace-a2x-c::foreign::ForeignTargetProvider`)
//!
//! Across 3 progressive tiers (9 new official examples + `spi_lcd_touch` baseline):
//!   - Tier 1 (`get-started`): `hello_world`, `blink` (GPIO + RGB LED strip)
//!   - Tier 2 (`peripherals` / `system`): `ledc_basic`, `temp_sensor`, `generic_gpio`, `esp_timer`
//!   - Tier 3 (`peripherals/lcd` + real LVGL v9.2.2): `i2c_oled`, `mipi_dsi`, `parlio_simulate`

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
const LVGL_INC: &str =
    "/home/zpm/autostack/plan-artifacts/plan-126/third_party/lvgl-9.2.2";
const LVGL_FULL_DIR: &str =
    "/home/zpm/autostack/plan-artifacts/plan-1548/lvgl_full";

fn aa2c_bin() -> PathBuf {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN missing: {}", pb.display());
        return pb;
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1548/aa2c-bin/aa2c");
    assert!(
        default_pb.is_file(),
        "prepared PLAN-1548 pure-Auto aa2c binary not found at {}",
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
            "/home/zpm/autostack/plan-artifacts/plan-1548/run/{tag}_{}_{id}",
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
        Self {
            name,
            params,
            ret,
            fallible: false,
        }
    }
    fn fallible(name: &'static str, params: Vec<ResKind>, ret: ResOut) -> Self {
        Self {
            name,
            params,
            ret,
            fallible: true,
        }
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
            ResourceForm::Fallible {
                ctx: None,
                out,
            }
        } else {
            ResourceForm::Pure {
                ret: spec.ret.clone(),
            }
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
            source: FactsSource::Typed {
                id: review_id.into(),
            },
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
    let runtime = provider
        .runtime_source(&view, family)
        .expect("RA2C runtime_source");
    let seed = provider
        .capture_prelude_seed(&view, family)
        .expect("RA2C capture_prelude_seed");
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
    ra_family: Family,
) -> EmittedTriplet {
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let compiled = compile_language_source_with_foreign(
        auto_src,
        &format!("{tag}.at"),
        &caps,
        foreign,
    )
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
    assemble_ra2c_library(
        &compiled.checked,
        foreign,
        &compiled.input_hash,
        ra_family,
        &ra_dir,
    );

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

/// Cross-compile AA2C-opt, AA2C-std, and RA2C to ESP32-P4 RV32 (`-Os -ffreestanding -Wall -Werror`),
/// audit `aa2c_opt.o` for ZERO hosted libc/FreeRTOS symbol leaks, and return `riscv32-esp-elf-size` output.
fn audit_esp32p4_rv32(
    scratch: &ScratchDir,
    tag: &str,
    trip: &EmittedTriplet,
    extra_official: Option<(&Path, &[&str])>,
) -> String {
    let out_dir = scratch.path().join(format!("{tag}_rv32"));
    let off_compile = if let Some((off_c, inc_flags)) = extra_official {
        let flags = inc_flags.join(" ");
        format!(
            r#"riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall {flags} -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -c "{}" -o "$OUT/official.o"
OFF_OBJ="$OUT/official.o""#,
            off_c.display()
        )
    } else {
        "OFF_OBJ=\"\"".to_string()
    };

    let script = format!(
        r#"set -euo pipefail
source "{ACTIVATE_RV32}"
OUT="{out}"
mkdir -p "$OUT"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{aao}" -c "{aao}/generated.c" -o "$OUT/aa2c_opt.o"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{aas}" -c "{aas}/generated.c" -o "$OUT/aa2c_std.o"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{ra}" -c "{ra}/generated.c" -o "$OUT/ra2c.o"
{off_compile}
if riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" | grep -E ' (malloc|free|printf|fprintf|getenv|exit|vTask|xTask|pvPort)$'; then
    echo "SYMBOL_LEAK_IN_AA2C_OPT" >&2
    riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" >&2
    exit 1
fi
riscv32-esp-elf-size $OFF_OBJ "$OUT/aa2c_opt.o" "$OUT/aa2c_std.o" "$OUT/ra2c.o"
"#,
        out = out_dir.display(),
        aao = trip.aa_opt_dir.display(),
        aas = trip.aa_std_dir.display(),
        ra = trip.ra_dir.display(),
    );

    let out = Command::new("bash")
        .args(["-lc", &script])
        .output()
        .expect("run rv32 audit");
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
    extra_libs: &[&str],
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
    for lib in extra_libs {
        cmd.arg(lib);
    }
    cmd.arg("-lm").arg("-o").arg(exe);
    let cc = cmd.output().expect("gcc host");
    assert!(
        cc.status.success(),
        "gcc failed for {}:\n{}",
        exe.display(),
        String::from_utf8_lossy(&cc.stderr)
    );
    let run = Command::new(exe).output().expect("run host exe");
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
// TIER 1 — EXAMPLE 1: `get-started/hello_world/main/hello_world_main.c`
// ============================================================================
#[test]
fn t1_01_espidf_hello_world_parity() {
    let scratch = ScratchDir::new("t1_hello_world");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("get-started/hello_world/main/hello_world_main.c");
    assert!(official_c.is_file(), "official hello_world_main.c missing");

    // Mock ESP-IDF headers so the UNMODIFIED official `hello_world_main.c` compiles & executes directly!
    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(
        mock_inc.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_IDF_TARGET \"esp32p4\"\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#define portTICK_PERIOD_MS 10\ntypedef uint32_t TickType_t;\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_chip_info.h"),
        r#"#pragma once
#include <stdint.h>
#define CHIP_FEATURE_EMB_FLASH  (1u << 0)
#define CHIP_FEATURE_WIFI_BGN   (1u << 1)
#define CHIP_FEATURE_BLE        (1u << 4)
#define CHIP_FEATURE_BT         (1u << 5)
#define CHIP_FEATURE_IEEE802154 (1u << 6)
typedef struct {
    uint8_t cores;
    uint16_t revision;
    uint32_t features;
} esp_chip_info_t;
void esp_chip_info(esp_chip_info_t *out_info);
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_flash.h"),
        "#pragma once\n#include <stdint.h>\n#define ESP_OK 0\n#define ESP_FAIL -1\ntypedef int32_t esp_err_t;\nesp_err_t esp_flash_get_size(void *chip, uint32_t *out_size);\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\nuint32_t esp_get_minimum_free_heap_size(void);\nvoid esp_restart(void);\n",
    )
    .unwrap();

    // Auto port mirroring `hello_world_main.c` 1-to-1
    let auto_src = r#"
fn run_hello_world() int {
    let _p0 = hw_puts("Hello world!\n")

    let cores = hw_chip_cores()
    let rev = hw_chip_revision()
    let feat = hw_chip_features()

    let has_wifi = (feat & 2) != 0
    let has_bt = (feat & 32) != 0
    let has_ble = (feat & 16) != 0
    let has_154 = (feat & 64) != 0
    let emb_flash = (feat & 1) != 0

    let _p1 = hw_print_chip_hdr(cores, has_wifi, has_bt, has_ble, has_154)

    let major_rev = rev / 100
    let minor_rev = rev % 100
    let _p2 = hw_print_rev(major_rev, minor_rev)

    if hw_flash_get_status() != 0 {
        let _pe = hw_puts("Get flash size failed")
        return 0
    }
    let flash_mb = hw_flash_size_bytes() / (1024 * 1024)
    let _p3 = hw_print_flash(flash_mb, emb_flash)

    let min_heap = hw_min_free_heap()
    let _p4 = hw_print_heap(min_heap)

    var i = 10
    while i >= 0 {
        let _pc = hw_print_countdown(i)
        let _d = hw_delay_ms(1000)
        i = i - 1
    }
    let _p5 = hw_puts("Restarting now.\n")
    let _r = hw_restart()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-hello-world",
        "espidf_hello_world",
        &[
            EspFnSpec::pure("hw_puts", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("hw_chip_cores", vec![], ResOut::I32),
            EspFnSpec::pure("hw_chip_revision", vec![], ResOut::I32),
            EspFnSpec::pure("hw_chip_features", vec![], ResOut::I32),
            EspFnSpec::pure(
                "hw_print_chip_hdr",
                vec![ResKind::I32, ResKind::Bool, ResKind::Bool, ResKind::Bool, ResKind::Bool],
                ResOut::I32,
            ),
            EspFnSpec::pure("hw_print_rev", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hw_flash_get_status", vec![], ResOut::I32),
            EspFnSpec::pure("hw_flash_size_bytes", vec![], ResOut::I32),
            EspFnSpec::pure("hw_print_flash", vec![ResKind::I32, ResKind::Bool], ResOut::I32),
            EspFnSpec::pure("hw_min_free_heap", vec![], ResOut::I32),
            EspFnSpec::pure("hw_print_heap", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hw_print_countdown", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hw_delay_ms", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hw_restart", vec![], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "hello_world", auto_src, &foreign, Family::Collections);

    // Shared mock runtime executing BOTH normal boot & flash-error boot
    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include "sdkconfig.h"
#include "freertos/task.h"
#include "esp_chip_info.h"
#include "esp_flash.h"
#include "esp_system.h"

static int g_flash_fail = 0;
static esp_chip_info_t g_chip = {
    .cores = 2,
    .revision = 301,
    .features = CHIP_FEATURE_WIFI_BGN | CHIP_FEATURE_BT | CHIP_FEATURE_BLE | CHIP_FEATURE_IEEE802154
};
static uint32_t g_flash_bytes = 16u * 1024u * 1024u;
static uint32_t g_min_heap = 262144u;

void esp_chip_info(esp_chip_info_t *out_info) { *out_info = g_chip; }
esp_err_t esp_flash_get_size(void *chip, uint32_t *out_size) {
    (void)chip;
    if (g_flash_fail) return ESP_FAIL;
    *out_size = g_flash_bytes;
    return ESP_OK;
}
uint32_t esp_get_minimum_free_heap_size(void) { return g_min_heap; }
void vTaskDelay(TickType_t ticks) { printf("[delay:%u]\n", (unsigned)(ticks * portTICK_PERIOD_MS)); }
void esp_restart(void) { printf("[esp_restart]\n"); }

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void app_main_auto(void);
int32_t hw_puts(const uint8_t *p, uint64_t len) { fwrite(p, 1, (size_t)len, stdout); return 0; }
int32_t hw_chip_cores(void) { return (int32_t)g_chip.cores; }
int32_t hw_chip_revision(void) { return (int32_t)g_chip.revision; }
int32_t hw_chip_features(void) { return (int32_t)g_chip.features; }
int32_t hw_print_chip_hdr(int32_t cores, uint8_t wifi, uint8_t bt, uint8_t ble, uint8_t z154) {
    printf("This is %s chip with %d CPU core(s), %s%s%s%s, ",
           CONFIG_IDF_TARGET, cores,
           wifi ? "WiFi/" : "", bt ? "BT" : "", ble ? "BLE" : "",
           z154 ? ", 802.15.4 (Zigbee/Thread)" : "");
    return 0;
}
int32_t hw_print_rev(int32_t maj, int32_t min) { printf("silicon revision v%d.%d, ", maj, min); return 0; }
int32_t hw_flash_get_status(void) { uint32_t sz = 0; return esp_flash_get_size(NULL, &sz); }
int32_t hw_flash_size_bytes(void) { return (int32_t)g_flash_bytes; }
int32_t hw_print_flash(int32_t mb, uint8_t emb) {
    printf("%" PRIu32 "MB %s flash\n", (uint32_t)mb, emb ? "embedded" : "external");
    return 0;
}
int32_t hw_min_free_heap(void) { return (int32_t)esp_get_minimum_free_heap_size(); }
int32_t hw_print_heap(int32_t h) { printf("Minimum free heap size: %" PRIu32 " bytes\n", (uint32_t)h); return 0; }
int32_t hw_print_countdown(int32_t i) { printf("Restarting in %d seconds...\n", i); return 0; }
int32_t hw_delay_ms(int32_t ms) { vTaskDelay((TickType_t)(ms / portTICK_PERIOD_MS)); return 0; }
int32_t hw_restart(void) { fflush(stdout); esp_restart(); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
    printf("=== CASE_OK ===\n");
    g_flash_fail = 0;
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    app_main_auto();
#endif
    printf("\n=== CASE_FLASH_ERR ===\n");
    g_flash_fail = 1;
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    app_main_auto();
#endif
    printf("\n");
    return 0;
}
"#;
    let mock_rt_path = scratch.path().join("mock_rt.c");
    fs::write(&mock_rt_path, mock_rt_c).unwrap();

    // Auto bridge entry (works identically for both AA2C & RA2C!)
    let aa_bridge_c = r#"
#include "a2x_c_rt_runtime.h"
extern a2x_result fn_run_hello_world(void);
void app_main_auto(void) { (void)fn_run_hello_world(); }
"#;
    let ra_bridge_c = r#"
#include "a2x_c_runtime.h"
extern a2x_result fn_run_hello_world(void);
void app_main_auto(void) { (void)fn_run_hello_world(); }
"#;
    let aa_bridge = scratch.path().join("aa_bridge.c");
    let ra_bridge = scratch.path().join("ra_bridge.c");
    fs::write(&aa_bridge, aa_bridge_c).unwrap();
    fs::write(&ra_bridge, ra_bridge_c).unwrap();

    let off_out = build_and_run_host_c(
        &scratch.path().join("hello_off"),
        &[&official_c, &mock_rt_path],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER=1"],
        &[],
        false,
    );
    let aao_out = build_and_run_host_c(
        &scratch.path().join("hello_aao"),
        &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path],
        &[&trip.aa_opt_dir, &mock_inc],
        &[],
        &[],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("hello_aas"),
        &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path],
        &[&trip.aa_std_dir, &mock_inc],
        &[],
        &[],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("hello_ra"),
        &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_bridge, &mock_rt_path],
        &[&trip.ra_dir, &mock_inc],
        &[],
        &[],
        false,
    );

    assert_eq!(aao_out, off_out, "hello_world AA2C-opt vs Official C mismatch!");
    assert_eq!(aas_out, off_out, "hello_world AA2C-std vs Official C mismatch!");
    assert_eq!(ra_out, off_out, "hello_world RA2C vs Official C mismatch!");
    assert!(off_out.contains("This is esp32p4 chip with 2 CPU core(s), WiFi/BTBLE, 802.15.4 (Zigbee/Thread), silicon revision v3.1, 16MB external flash"));
    assert!(off_out.contains("Restarting in 0 seconds..."));
    assert!(off_out.contains("Get flash size failed"));

    let rv_sz = audit_esp32p4_rv32(&scratch, "hello_world", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T1_01_HELLO_WORLD_PASS off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 1 — EXAMPLE 2: `get-started/blink/main/blink_example_main.c`
// ============================================================================
#[test]
fn t1_02_espidf_blink_parity() {
    let scratch = ScratchDir::new("t1_blink");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("get-started/blink/main/blink_example_main.c");
    assert!(official_c.is_file(), "official blink_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_BLINK_GPIO 8\n#define CONFIG_BLINK_PERIOD 500\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define portTICK_PERIOD_MS 10\ntypedef uint32_t TickType_t;\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include <stdint.h>
#define GPIO_MODE_OUTPUT 2
void gpio_reset_pin(int gpio_num);
void gpio_set_direction(int gpio_num, int mode);
void gpio_set_level(int gpio_num, uint32_t level);
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("led_strip.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { int _e = (x); if (_e != 0) printf("ERR=%d\n", _e); } while (0)
typedef void *led_strip_handle_t;
typedef struct { int strip_gpio_num; uint32_t max_leds; } led_strip_config_t;
typedef struct { uint32_t resolution_hz; struct { bool with_dma; } flags; } led_strip_rmt_config_t;
int led_strip_new_rmt_device(const led_strip_config_t *sc, const led_strip_rmt_config_t *rc, led_strip_handle_t *out);
void led_strip_set_pixel(led_strip_handle_t h, uint32_t idx, uint32_t r, uint32_t g, uint32_t b);
void led_strip_refresh(led_strip_handle_t h);
void led_strip_clear(led_strip_handle_t h);
"#,
    )
    .unwrap();

    // Auto port supporting BOTH official blink backends (mode 0 = GPIO LED, mode 1 = RGB LED Strip RMT)
    let auto_src = r#"
fn configure_led(mode int, gpio_num int) int {
    if mode == 1 {
        let _l = blk_log("Example configured to blink addressable LED!")
        let _n = blk_strip_init_rmt(gpio_num, 1, 10000000)
        let _c = blk_strip_clear()
        return 0
    }
    let _l2 = blk_log("Example configured to blink GPIO LED!")
    let _r = blk_gpio_reset(gpio_num)
    let _d = blk_gpio_dir_out(gpio_num)
    return 0
}

fn blink_led(mode int, gpio_num int, led_on bool) int {
    if mode == 1 {
        if led_on {
            let _p = blk_strip_set_pixel(0, 16, 16, 16)
            let _rf = blk_strip_refresh()
        } else {
            let _cl = blk_strip_clear()
        }
        return 0
    }
    var lvl = 0
    if led_on { lvl = 1 }
    let _g = blk_gpio_set_level(gpio_num, lvl)
    return 0
}

fn run_blink(mode int, gpio_num int, period_ms int, cycles int) int {
    let _cfg = configure_led(mode, gpio_num)
    var led_state = false
    var i = 0
    while i < cycles {
        if led_state {
            let _lo = blk_log("Turning the LED ON!")
        } else {
            let _lf = blk_log("Turning the LED OFF!")
        }
        let _b = blink_led(mode, gpio_num, led_state)
        led_state = !led_state
        let _d = blk_delay_ms(period_ms)
        i = i + 1
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-blink",
        "espidf_blink",
        &[
            EspFnSpec::pure("blk_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("blk_gpio_reset", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("blk_gpio_dir_out", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("blk_gpio_set_level", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible(
                "blk_strip_init_rmt",
                vec![ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure(
                "blk_strip_set_pixel",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("blk_strip_refresh", vec![], ResOut::I32),
            EspFnSpec::pure("blk_strip_clear", vec![], ResOut::I32),
            EspFnSpec::pure("blk_delay_ms", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "blink", auto_src, &foreign, Family::Collections);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "sdkconfig.h"
#include "freertos/task.h"
#include "driver/gpio.h"
#include "led_strip.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
static const int g_max_cycles = 6;
#endif
static int g_delay_cnt = 0;
static int g_dummy_strip = 1;

void gpio_reset_pin(int gpio_num) { printf("gpio_reset(%d)\n", gpio_num); }
void gpio_set_direction(int gpio_num, int mode) { printf("gpio_dir(%d,%d)\n", gpio_num, mode); }
void gpio_set_level(int gpio_num, uint32_t level) { printf("gpio_level(%d,%u)\n", gpio_num, (unsigned)level); }

int led_strip_new_rmt_device(const led_strip_config_t *sc, const led_strip_rmt_config_t *rc, led_strip_handle_t *out) {
    printf("strip_rmt_init(gpio=%d,max=%u,res=%u)\n", sc->strip_gpio_num, (unsigned)sc->max_leds, (unsigned)rc->resolution_hz);
    *out = &g_dummy_strip;
    return ESP_OK;
}
void led_strip_set_pixel(led_strip_handle_t h, uint32_t idx, uint32_t r, uint32_t g, uint32_t b) {
    (void)h;
    printf("strip_pixel(%u,%u,%u,%u)\n", (unsigned)idx, (unsigned)r, (unsigned)g, (unsigned)b);
}
void led_strip_refresh(led_strip_handle_t h) { (void)h; printf("strip_refresh()\n"); }
void led_strip_clear(led_strip_handle_t h) { (void)h; printf("strip_clear()\n"); }

void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)(ticks * portTICK_PERIOD_MS));
    g_delay_cnt++;
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= g_max_cycles) longjmp(g_stop_jmp, 1);
#endif
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_blink_auto(int mode);
int32_t blk_log(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t blk_gpio_reset(int32_t g) { gpio_reset_pin(g); return 0; }
int32_t blk_gpio_dir_out(int32_t g) { gpio_set_direction(g, GPIO_MODE_OUTPUT); return 0; }
int32_t blk_gpio_set_level(int32_t g, int32_t lv) { gpio_set_level(g, (uint32_t)lv); return 0; }
int32_t blk_strip_init_rmt(int32_t g, int32_t max_leds, int32_t res_hz, int32_t *out) {
    led_strip_config_t sc = { .strip_gpio_num = g, .max_leds = (uint32_t)max_leds };
    led_strip_rmt_config_t rc = { .resolution_hz = (uint32_t)res_hz, .flags.with_dma = false };
    led_strip_handle_t h = NULL;
    int rc_err = led_strip_new_rmt_device(&sc, &rc, &h);
    *out = 0;
    return rc_err;
}
int32_t blk_strip_set_pixel(int32_t idx, int32_t r, int32_t g, int32_t b) {
    led_strip_set_pixel(&g_dummy_strip, (uint32_t)idx, (uint32_t)r, (uint32_t)g, (uint32_t)b);
    return 0;
}
int32_t blk_strip_refresh(void) { led_strip_refresh(&g_dummy_strip); return 0; }
int32_t blk_strip_clear(void) { led_strip_clear(&g_dummy_strip); return 0; }
int32_t blk_delay_ms(int32_t ms) { vTaskDelay((TickType_t)(ms / portTICK_PERIOD_MS)); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
    g_delay_cnt = 0;
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) { app_main(); }
#else
    run_blink_auto(BLINK_MODE);
#endif
    return 0;
}
"#;
    let mock_rt_path = scratch.path().join("mock_blink_rt.c");
    fs::write(&mock_rt_path, mock_rt_c).unwrap();

    let aa_bridge = scratch.path().join("aa_bridge.c");
    let ra_bridge = scratch.path().join("ra_bridge.c");
    fs::write(
        &aa_bridge,
        "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_blink(int32_t m, int32_t g, int32_t p, int32_t c);\nvoid run_blink_auto(int mode) { (void)fn_run_blink(mode, 8, 500, 6); }\n",
    )
    .unwrap();
    fs::write(
        &ra_bridge,
        "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_blink(int32_t m, int32_t g, int32_t p, int32_t c);\nvoid run_blink_auto(int mode) { (void)fn_run_blink(mode, 8, 500, 6); }\n",
    )
    .unwrap();

    // Verify BOTH GPIO mode (0) and RMT RGB LED Strip mode (1)!
    for (mode_name, mode_id, off_defs) in [
        ("gpio", 0, vec!["-DOFFICIAL_DRIVER=1", "-DCONFIG_BLINK_LED_GPIO=1"]),
        (
            "strip",
            1,
            vec![
                "-DOFFICIAL_DRIVER=1",
                "-DCONFIG_BLINK_LED_STRIP=1",
                "-DCONFIG_BLINK_LED_STRIP_BACKEND_RMT=1",
            ],
        ),
    ] {
        let mode_def = format!("-DBLINK_MODE={mode_id}");
        let off_out = build_and_run_host_c(
            &scratch.path().join(format!("blink_off_{mode_name}")),
            &[&official_c, &mock_rt_path],
            &[&mock_inc],
            &off_defs,
            &[],
            false,
        );
        let aao_out = build_and_run_host_c(
            &scratch.path().join(format!("blink_aao_{mode_name}")),
            &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path],
            &[&trip.aa_opt_dir, &mock_inc],
            &[&mode_def],
            &[],
            true,
        );
        let aas_out = build_and_run_host_c(
            &scratch.path().join(format!("blink_aas_{mode_name}")),
            &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path],
            &[&trip.aa_std_dir, &mock_inc],
            &[&mode_def],
            &[],
            true,
        );
        let ra_out = build_and_run_host_c(
            &scratch.path().join(format!("blink_ra_{mode_name}")),
            &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_bridge, &mock_rt_path],
            &[&trip.ra_dir, &mock_inc],
            &[&mode_def],
            &[],
            false,
        );
        assert_eq!(aao_out, off_out, "blink({mode_name}) AA2C-opt vs Official C mismatch!");
        assert_eq!(aas_out, off_out, "blink({mode_name}) AA2C-std vs Official C mismatch!");
        assert_eq!(ra_out, off_out, "blink({mode_name}) RA2C vs Official C mismatch!");
    }

    let rv_sz = audit_esp32p4_rv32(&scratch, "blink", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T1_02_BLINK_PASS (gpio+strip) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 2 — EXAMPLE 3: `peripherals/ledc/ledc_basic/main/ledc_basic_example_main.c`
// ============================================================================
#[test]
fn t2_03_espidf_ledc_basic_parity() {
    let scratch = ScratchDir::new("t2_ledc_basic");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/ledc/ledc_basic/main/ledc_basic_example_main.c");
    assert!(official_c.is_file(), "official ledc_basic_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("esp_err.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_INVALID_ARG (-258)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) { fprintf(stderr, "foreign.status=%ld\n", (long)_e); fflush(stderr); exit(70); } } while (0)
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("driver/ledc.h"),
        r#"#pragma once
#include "esp_err.h"
#define LEDC_TIMER_0 0
#define LEDC_LOW_SPEED_MODE 0
#define LEDC_CHANNEL_0 0
#define LEDC_TIMER_13_BIT 13
#define LEDC_AUTO_CLK 0
#define LEDC_INTR_DISABLE 0
typedef struct {
    int speed_mode;
    int duty_resolution;
    int timer_num;
    uint32_t freq_hz;
    int clk_cfg;
} ledc_timer_config_t;
typedef struct {
    int speed_mode;
    int channel;
    int timer_sel;
    int intr_type;
    int gpio_num;
    uint32_t duty;
    int hpoint;
} ledc_channel_config_t;
esp_err_t ledc_timer_config(const ledc_timer_config_t *cfg);
esp_err_t ledc_channel_config(const ledc_channel_config_t *cfg);
esp_err_t ledc_set_duty(int speed_mode, int channel, uint32_t duty);
esp_err_t ledc_update_duty(int speed_mode, int channel);
"#,
    )
    .unwrap();

    // Auto port mirroring `ledc_basic_example_main.c` with fallible ESP_ERROR_CHECK FFI
    let auto_src = r#"
fn example_ledc_init() int {
    let _t = esp_ledc_timer_cfg(0, 13, 0, 4000, 0)
    let _c = esp_ledc_channel_cfg(0, 0, 0, 0, 5, 0, 0)
    return 0
}

fn run_ledc_basic() int {
    let _i = example_ledc_init()
    let _d = esp_ledc_set_duty(0, 0, 4096)
    let _u = esp_ledc_update_duty(0, 0)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-ledc-basic",
        "espidf_ledc_basic",
        &[
            EspFnSpec::fallible(
                "esp_ledc_timer_cfg",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible(
                "esp_ledc_channel_cfg",
                vec![
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::fallible(
                "esp_ledc_set_duty",
                vec![ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible(
                "esp_ledc_update_duty",
                vec![ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "ledc_basic", auto_src, &foreign, Family::Collections);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdlib.h>
#include "driver/ledc.h"

static int g_inject_err = 0;

esp_err_t ledc_timer_config(const ledc_timer_config_t *cfg) {
    printf("ledc_timer(mode=%d,res=%d,tmr=%d,freq=%u,clk=%d)\n",
           cfg->speed_mode, cfg->duty_resolution, cfg->timer_num, (unsigned)cfg->freq_hz, cfg->clk_cfg);
    return ESP_OK;
}
esp_err_t ledc_channel_config(const ledc_channel_config_t *cfg) {
    printf("ledc_chan(mode=%d,ch=%d,tmr=%d,intr=%d,gpio=%d,duty=%u,hp=%d)\n",
           cfg->speed_mode, cfg->channel, cfg->timer_sel, cfg->intr_type, cfg->gpio_num, (unsigned)cfg->duty, cfg->hpoint);
    return ESP_OK;
}
esp_err_t ledc_set_duty(int speed_mode, int channel, uint32_t duty) {
    printf("ledc_set_duty(mode=%d,ch=%d,duty=%u)\n", speed_mode, channel, (unsigned)duty);
    if (g_inject_err) return ESP_ERR_INVALID_ARG;
    return ESP_OK;
}
esp_err_t ledc_update_duty(int speed_mode, int channel) {
    printf("ledc_update_duty(mode=%d,ch=%d)\n", speed_mode, channel);
    return ESP_OK;
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_ledc_auto(void);
int32_t esp_ledc_timer_cfg(int32_t mode, int32_t res, int32_t tmr, int32_t freq, int32_t clk, int32_t *out) {
    ledc_timer_config_t c = { mode, res, tmr, (uint32_t)freq, clk };
    *out = 0;
    return ledc_timer_config(&c);
}
int32_t esp_ledc_channel_cfg(int32_t mode, int32_t ch, int32_t tmr, int32_t intr, int32_t gpio, int32_t duty, int32_t hp, int32_t *out) {
    ledc_channel_config_t c = { mode, ch, tmr, intr, gpio, (uint32_t)duty, hp };
    *out = 0;
    return ledc_channel_config(&c);
}
int32_t esp_ledc_set_duty(int32_t mode, int32_t ch, int32_t duty, int32_t *out) {
    *out = 0;
    return ledc_set_duty(mode, ch, (uint32_t)duty);
}
int32_t esp_ledc_update_duty(int32_t mode, int32_t ch, int32_t *out) {
    *out = 0;
    return ledc_update_duty(mode, ch);
}
#else
extern void app_main(void);
#endif

int main(void) {
    const char *e = getenv("LEDC_INJECT_ERR");
    if (e != NULL && e[0] == '1') g_inject_err = 1;
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    run_ledc_auto();
#endif
    return 0;
}
"#;
    let mock_rt_path = scratch.path().join("mock_ledc_rt.c");
    fs::write(&mock_rt_path, mock_rt_c).unwrap();

    let aa_bridge = scratch.path().join("aa_bridge.c");
    let ra_bridge = scratch.path().join("ra_bridge.c");
    fs::write(
        &aa_bridge,
        "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_ledc_basic(void);\nvoid run_ledc_auto(void) { (void)fn_run_ledc_basic(); }\n",
    )
    .unwrap();
    fs::write(
        &ra_bridge,
        "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_ledc_basic(void);\nvoid run_ledc_auto(void) { (void)fn_run_ledc_basic(); }\n",
    )
    .unwrap();

    let off_exe = scratch.path().join("ledc_off");
    let aao_exe = scratch.path().join("ledc_aao");
    let aas_exe = scratch.path().join("ledc_aas");
    let ra_exe = scratch.path().join("ledc_ra");

    let off_out = build_and_run_host_c(&off_exe, &[&official_c, &mock_rt_path], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], &[], false);
    let aao_out = build_and_run_host_c(&aao_exe, &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_opt_dir, &mock_inc], &[], &[], true);
    let aas_out = build_and_run_host_c(&aas_exe, &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_std_dir, &mock_inc], &[], &[], true);
    let ra_out = build_and_run_host_c(&ra_exe, &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_bridge, &mock_rt_path], &[&trip.ra_dir, &mock_inc], &[], &[], false);

    assert_eq!(aao_out, off_out, "ledc_basic AA2C-opt vs Official C mismatch!");
    assert_eq!(aas_out, off_out, "ledc_basic AA2C-std vs Official C mismatch!");
    assert_eq!(ra_out, off_out, "ledc_basic RA2C vs Official C mismatch!");

    // Also verify ESP_ERROR_CHECK fault-injection parity (all 4 exit 70 with foreign.status=258!)
    let mut err_results = Vec::new();
    for exe in [&off_exe, &aao_exe, &aas_exe, &ra_exe] {
        let r = Command::new(exe)
            .env("LEDC_INJECT_ERR", "1")
            .output()
            .expect("run err inject");
        assert_eq!(r.status.code(), Some(70), "expected exit 70 for {}", exe.display());
        err_results.push((
            String::from_utf8_lossy(&r.stdout).to_string(),
            String::from_utf8_lossy(&r.stderr).to_string(),
        ));
    }
    assert_eq!(err_results[1], err_results[0], "ledc err-inject AA2C-opt mismatch!");
    assert_eq!(err_results[2], err_results[0], "ledc err-inject AA2C-std mismatch!");
    assert_eq!(err_results[3], err_results[0], "ledc err-inject RA2C mismatch!");

    let rv_sz = audit_esp32p4_rv32(&scratch, "ledc_basic", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T2_03_LEDC_BASIC_PASS (ok+err_inject) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 2 — EXAMPLE 4: `peripherals/temperature_sensor/temp_sensor/main/temp_sensor_main.c`
// ============================================================================
#[test]
fn t2_04_espidf_temp_sensor_parity() {
    let scratch = ScratchDir::new("t2_temp_sensor");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/temperature_sensor/temp_sensor/main/temp_sensor_main.c");
    assert!(official_c.is_file(), "official temp_sensor_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\ntypedef uint32_t TickType_t;\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("driver/temperature_sensor.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { int _e = (x); if (_e != 0) exit(70); } while (0)
typedef int32_t temperature_sensor_handle_t;
typedef struct { int range_min; int range_max; } temperature_sensor_config_t;
#define TEMPERATURE_SENSOR_CONFIG_DEFAULT(lo, hi) { .range_min = (lo), .range_max = (hi) }
int temperature_sensor_install(const temperature_sensor_config_t *cfg, temperature_sensor_handle_t *out);
int temperature_sensor_enable(temperature_sensor_handle_t h);
int temperature_sensor_get_celsius(temperature_sensor_handle_t h, float *out);
"#,
    )
    .unwrap();

    // Auto port exercising handle lifecycle + `f64` floating-point telemetry + fallible FFI
    let auto_src = r#"
fn run_temp_sensor() int {
    let _l0 = ts_log("Install temperature sensor, expected temp ranger range: 10~50 ℃")
    let sensor = ts_install(10, 50)
    let _l1 = ts_log("Enable temperature sensor")
    let _e = ts_enable(sensor)
    let _l2 = ts_log("Read temperature")
    var cnt = 20
    while cnt > 0 {
        cnt = cnt - 1
        let c = ts_get_celsius(sensor)
        let _lc = ts_log_celsius(c)
        let _d = ts_delay_ms(1000)
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-temp-sensor",
        "espidf_temp_sensor",
        &[
            EspFnSpec::pure("ts_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::fallible("ts_install", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ts_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ts_get_celsius", vec![ResKind::I32], ResOut::F64),
            EspFnSpec::pure("ts_log_celsius", vec![ResKind::F64], ResOut::I32),
            EspFnSpec::pure("ts_delay_ms", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "temp_sensor", auto_src, &foreign, Family::Collections);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "freertos/task.h"
#include "driver/temperature_sensor.h"

static int g_sample = 0;

int temperature_sensor_install(const temperature_sensor_config_t *cfg, temperature_sensor_handle_t *out) {
    printf("ts_install(%d..%d)\n", cfg->range_min, cfg->range_max);
    *out = 7;
    return ESP_OK;
}
int temperature_sensor_enable(temperature_sensor_handle_t h) {
    printf("ts_enable(%d)\n", (int)h);
    return ESP_OK;
}
int temperature_sensor_get_celsius(temperature_sensor_handle_t h, float *out) {
    (void)h;
    *out = 24.50f + (float)g_sample * 0.25f;
    g_sample++;
    return ESP_OK;
}
void vTaskDelay(TickType_t ticks) { printf("delay(%u)\n", (unsigned)ticks); }

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_ts_auto(void);
int32_t ts_log(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ts_install(int32_t lo, int32_t hi, int32_t *out) {
    temperature_sensor_config_t cfg = TEMPERATURE_SENSOR_CONFIG_DEFAULT(lo, hi);
    return temperature_sensor_install(&cfg, out);
}
int32_t ts_enable(int32_t h, int32_t *out) { *out = 0; return temperature_sensor_enable(h); }
int32_t ts_get_celsius(int32_t h, double *out) {
    float v = 0.0f;
    int rc = temperature_sensor_get_celsius(h, &v);
    *out = (double)v;
    return rc;
}
int32_t ts_log_celsius(double v) { printf("I example: Temperature value %.02f ℃\n", v); return 0; }
int32_t ts_delay_ms(int32_t ms) { vTaskDelay((TickType_t)ms); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    run_ts_auto();
#endif
    return 0;
}
"#;
    let mock_rt_path = scratch.path().join("mock_ts_rt.c");
    fs::write(&mock_rt_path, mock_rt_c).unwrap();

    let aa_bridge = scratch.path().join("aa_bridge.c");
    let ra_bridge = scratch.path().join("ra_bridge.c");
    fs::write(
        &aa_bridge,
        "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_temp_sensor(void);\nvoid run_ts_auto(void) { (void)fn_run_temp_sensor(); }\n",
    )
    .unwrap();
    fs::write(
        &ra_bridge,
        "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_temp_sensor(void);\nvoid run_ts_auto(void) { (void)fn_run_temp_sensor(); }\n",
    )
    .unwrap();

    let off_out = build_and_run_host_c(&scratch.path().join("ts_off"), &[&official_c, &mock_rt_path], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], &[], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("ts_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_opt_dir, &mock_inc], &[], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("ts_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_std_dir, &mock_inc], &[], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ts_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_bridge, &mock_rt_path], &[&trip.ra_dir, &mock_inc], &[], &[], false);

    assert_eq!(aao_out, off_out, "temp_sensor AA2C-opt vs Official C mismatch!");
    assert_eq!(aas_out, off_out, "temp_sensor AA2C-std vs Official C mismatch!");
    assert_eq!(ra_out, off_out, "temp_sensor RA2C vs Official C mismatch!");
    assert!(off_out.contains("Temperature value 24.50 ℃"));
    assert!(off_out.contains("Temperature value 29.25 ℃"));

    let rv_sz = audit_esp32p4_rv32(&scratch, "temp_sensor", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T2_04_TEMP_SENSOR_PASS (f64+fallible) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 2 — EXAMPLE 5: `peripherals/gpio/generic_gpio/main/gpio_example_main.c`
// ============================================================================
#[test]
fn t2_05_espidf_generic_gpio_parity() {
    let scratch = ScratchDir::new("t2_generic_gpio");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/gpio/generic_gpio/main/gpio_example_main.c");
    assert!(official_c.is_file(), "official gpio_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#define CONFIG_GPIO_OUTPUT_0 18
#define CONFIG_GPIO_OUTPUT_1 19
#define CONFIG_GPIO_INPUT_0 4
#define CONFIG_GPIO_INPUT_1 5
#define portTICK_PERIOD_MS 10
#define portMAX_DELAY 0xFFFFFFFFu
#define IRAM_ATTR
typedef uint32_t TickType_t;
uint32_t esp_get_minimum_free_heap_size(void);
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
void xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out);
void vTaskDelay(TickType_t ticks);
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *QueueHandle_t;
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
int xQueueSendFromISR(QueueHandle_t q, const void *item, void *woken);
int xQueueReceive(QueueHandle_t q, void *out, TickType_t wait);
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include <stdint.h>
#define GPIO_INTR_DISABLE 0
#define GPIO_INTR_POSEDGE 1
#define GPIO_INTR_ANYEDGE 3
#define GPIO_MODE_INPUT 1
#define GPIO_MODE_OUTPUT 2
typedef struct {
    uint64_t pin_bit_mask;
    int mode;
    int pull_up_en;
    int pull_down_en;
    int intr_type;
} gpio_config_t;
typedef void (*gpio_isr_t)(void *);
void gpio_config(const gpio_config_t *cfg);
void gpio_set_intr_type(int gpio_num, int intr_type);
void gpio_install_isr_service(int flags);
void gpio_isr_handler_add(int gpio_num, gpio_isr_t fn, void *arg);
void gpio_isr_handler_remove(int gpio_num);
void gpio_set_level(int gpio_num, uint32_t level);
int gpio_get_level(int gpio_num);
"#,
    )
    .unwrap();

    // Auto port exercising 64-bit unsigned pin bitmasks (`u64`), ISR lifecycle, queue dispatch & toggle loop
    let auto_src = r#"
fn gpio_isr_cb(io_num int) int {
    let _q = g_queue_send_isr(io_num)
    return 0
}

fn gpio_task_step() int {
    let io_num = g_queue_recv()
    if io_num >= 0 {
        let lvl = g_gpio_get_level(io_num)
        let _p = g_print_intr(io_num, lvl)
        return 1
    }
    return 0
}

fn run_generic_gpio(iters int) int {
    let out_mask = 1u64.shl(18u64) | 1u64.shl(19u64)
    let _c1 = g_gpio_config(out_mask, 2, 0, 0, 0)

    let in_mask = 1u64.shl(4u64) | 1u64.shl(5u64)
    let _c2 = g_gpio_config(in_mask, 1, 1, 0, 1)

    let _it = g_gpio_set_intr_type(4, 3)
    let _qc = g_queue_create(10)
    let _tc = g_task_create("gpio_task_example", 2048, 10)
    let _is = g_install_isr_service(0)
    let _a0 = g_isr_add(4)
    let _a1 = g_isr_add(5)
    let _rm = g_isr_remove(4)
    let _a2 = g_isr_add(4)

    let heap = g_min_free_heap()
    let _ph = g_print_heap(heap)

    var cnt = 0
    while cnt < iters {
        let _pc = g_print_cnt(cnt)
        cnt = cnt + 1
        let _d = g_delay_ms(1000)
        let _s0 = g_gpio_set_level(18, cnt % 2)
        let _s1 = g_gpio_set_level(19, cnt % 2)
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-generic-gpio",
        "espidf_generic_gpio",
        &[
            EspFnSpec::pure(
                "g_gpio_config",
                vec![ResKind::U64, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("g_gpio_set_intr_type", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_queue_create", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_queue_send_isr", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_queue_recv", vec![], ResOut::I32),
            EspFnSpec::pure(
                "g_task_create",
                vec![ResKind::ViewText, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("g_install_isr_service", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_isr_add", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_isr_remove", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_min_free_heap", vec![], ResOut::I32),
            EspFnSpec::pure("g_print_heap", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_print_cnt", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_delay_ms", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_gpio_set_level", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_gpio_get_level", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("g_print_intr", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "generic_gpio", auto_src, &foreign, Family::Collections);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "freertos/queue.h"
#include "driver/gpio.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
#endif
static jmp_buf g_task_yield;
static int g_delay_cnt = 0;
static int g_levels[32];
static int g_intr_type[32];
static gpio_isr_t g_isr_fn[32];
static void *g_isr_arg[32];
static TaskFunction_t g_task_fn = NULL;
static uint32_t g_q_buf[32];
static int g_q_head = 0, g_q_tail = 0;

uint32_t esp_get_minimum_free_heap_size(void) { return 196608u; }
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {
    printf("q_create(%u,%u)\n", (unsigned)len, (unsigned)item_sz);
    g_q_head = g_q_tail = 0;
    return (QueueHandle_t)1;
}
int xQueueSendFromISR(QueueHandle_t q, const void *item, void *woken) {
    (void)q; (void)woken;
    g_q_buf[g_q_tail++ & 31] = *(const uint32_t *)item;
    return 1;
}
int xQueueReceive(QueueHandle_t q, void *out, TickType_t wait) {
    (void)q; (void)wait;
    if (g_q_head == g_q_tail) longjmp(g_task_yield, 1);
    *(uint32_t *)out = g_q_buf[g_q_head++ & 31];
    return 1;
}
void xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg; (void)out;
    printf("task_create(%s,%u,%d)\n", name, (unsigned)stack, prio);
    g_task_fn = fn;
}
void gpio_config(const gpio_config_t *cfg) {
    printf("gpio_config(mask=0x%016" PRIx64 ",mode=%d,pu=%d,pd=%d,intr=%d)\n",
           cfg->pin_bit_mask, cfg->mode, cfg->pull_up_en, cfg->pull_down_en, cfg->intr_type);
    for (int p = 0; p < 32; p++) {
        if ((cfg->pin_bit_mask >> p) & 1ULL) g_intr_type[p] = cfg->intr_type;
    }
}
void gpio_set_intr_type(int gpio_num, int intr_type) {
    printf("gpio_intr_type(%d,%d)\n", gpio_num, intr_type);
    g_intr_type[gpio_num] = intr_type;
}
void gpio_install_isr_service(int flags) { printf("gpio_isr_service(%d)\n", flags); }
void gpio_isr_handler_add(int gpio_num, gpio_isr_t fn, void *arg) {
    printf("gpio_isr_add(%d)\n", gpio_num);
    g_isr_fn[gpio_num] = fn; g_isr_arg[gpio_num] = arg;
}
void gpio_isr_handler_remove(int gpio_num) {
    printf("gpio_isr_remove(%d)\n", gpio_num);
    g_isr_fn[gpio_num] = NULL;
}
static void drain_task(void) {
    if (g_task_fn != NULL) {
        if (setjmp(g_task_yield) == 0) g_task_fn(NULL);
    }
}
void gpio_set_level(int gpio_num, uint32_t level) {
    g_levels[gpio_num] = (int)level;
    printf("gpio_set(%d,%u)\n", gpio_num, (unsigned)level);
    /* Physical jumper loopback from official doc comment: GPIO18->GPIO4, GPIO19->GPIO5 */
    int target = (gpio_num == 18) ? 4 : (gpio_num == 19) ? 5 : -1;
    if (target >= 0) {
        int prev = g_levels[target];
        g_levels[target] = (int)level;
        int it = g_intr_type[target];
        int fire = (it == GPIO_INTR_ANYEDGE && prev != (int)level)
                || (it == GPIO_INTR_POSEDGE && prev == 0 && level == 1);
        if (fire && g_isr_fn[target] != NULL) {
            g_isr_fn[target](g_isr_arg[target]);
            drain_task();
        }
    }
}
int gpio_get_level(int gpio_num) { return g_levels[gpio_num]; }
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)(ticks * portTICK_PERIOD_MS));
    g_delay_cnt++;
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_gpio_auto(void);
extern void auto_isr_dispatch(int io_num);
extern int auto_task_step(void);
static void auto_isr_trampoline(void *arg) { auto_isr_dispatch((int)(intptr_t)arg); }
static void auto_task_trampoline(void *arg) {
    (void)arg;
    while (auto_task_step() != 0) {}
    longjmp(g_task_yield, 1);
}
int32_t g_gpio_config(unsigned long long mask, int32_t mode, int32_t pu, int32_t pd, int32_t intr) {
    gpio_config_t c = { .pin_bit_mask = (uint64_t)mask, .mode = mode, .pull_up_en = pu, .pull_down_en = pd, .intr_type = intr };
    gpio_config(&c); return 0;
}
int32_t g_gpio_set_intr_type(int32_t pin, int32_t it) { gpio_set_intr_type(pin, it); return 0; }
int32_t g_queue_create(int32_t len) { (void)xQueueCreate((uint32_t)len, sizeof(uint32_t)); return 0; }
int32_t g_queue_send_isr(int32_t pin) { uint32_t v = (uint32_t)pin; xQueueSendFromISR((QueueHandle_t)1, &v, NULL); return 0; }
int32_t g_queue_recv(void) {
    if (g_q_head == g_q_tail) return -1;
    return (int32_t)g_q_buf[g_q_head++ & 31];
}
int32_t g_task_create(const uint8_t *p, uint64_t len, int32_t stack, int32_t prio) {
    char buf[64];
    if (len >= sizeof(buf)) len = sizeof(buf) - 1;
    for (uint64_t i = 0; i < len; i++) buf[i] = (char)p[i];
    buf[len] = '\0';
    xTaskCreate(auto_task_trampoline, buf, (uint32_t)stack, NULL, prio, NULL);
    return 0;
}
int32_t g_install_isr_service(int32_t f) { gpio_install_isr_service(f); return 0; }
int32_t g_isr_add(int32_t pin) { gpio_isr_handler_add(pin, auto_isr_trampoline, (void *)(intptr_t)pin); return 0; }
int32_t g_isr_remove(int32_t pin) { gpio_isr_handler_remove(pin); return 0; }
int32_t g_min_free_heap(void) { return (int32_t)esp_get_minimum_free_heap_size(); }
int32_t g_print_heap(int32_t h) { printf("Minimum free heap size: %" PRIu32 " bytes\n", (uint32_t)h); return 0; }
int32_t g_print_cnt(int32_t c) { printf("cnt: %d\n", c); return 0; }
int32_t g_delay_ms(int32_t ms) { vTaskDelay((TickType_t)(ms / portTICK_PERIOD_MS)); return 0; }
int32_t g_gpio_set_level(int32_t pin, int32_t lv) { gpio_set_level(pin, (uint32_t)lv); return 0; }
int32_t g_gpio_get_level(int32_t pin) { return gpio_get_level(pin); }
int32_t g_print_intr(int32_t pin, int32_t lv) { printf("GPIO[%" PRIu32 "] intr, val: %d\n", (uint32_t)pin, lv); return 0; }
#else
extern void app_main(void);
static int g_orig_printf_wrap = 0;
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    /* Official loop runs forever; stop cleanly after 4 iterations inside gpio_set_level(19, ...) */
    (void)g_orig_printf_wrap;
    if (setjmp(g_stop_jmp) == 0) {
        app_main();
    }
#else
    run_gpio_auto();
#endif
    return 0;
}
"#;
    // Patch official mock_rt_c to stop right after 4th iteration's second gpio_set_level(19, ...)
    let mock_rt_c_fixed = mock_rt_c.replace(
        "int gpio_get_level(int gpio_num) { return g_levels[gpio_num]; }",
        "int gpio_get_level(int gpio_num) { return g_levels[gpio_num]; }\n",
    ).replace(
        "            drain_task();\n        }\n    }\n}",
        "            drain_task();\n        }\n    }\n#ifdef OFFICIAL_DRIVER\n    if (gpio_num == 19 && g_delay_cnt >= 4) longjmp(g_stop_jmp, 1);\n#endif\n}",
    );
    let mock_rt_path = scratch.path().join("mock_gpio_rt.c");
    fs::write(&mock_rt_path, mock_rt_c_fixed).unwrap();

    let aa_bridge = scratch.path().join("aa_bridge.c");
    let ra_bridge = scratch.path().join("ra_bridge.c");
    let bridge_body = r#"
extern a2x_result fn_run_generic_gpio(int32_t iters);
extern a2x_result fn_gpio_isr_cb(int32_t io_num);
extern a2x_result fn_gpio_task_step(void);
void run_gpio_auto(void) { (void)fn_run_generic_gpio(4); }
void auto_isr_dispatch(int io_num) { (void)fn_gpio_isr_cb(io_num); }
int auto_task_step(void) { return fn_gpio_task_step().value; }
"#;
    fs::write(&aa_bridge, format!("#include \"a2x_c_rt_runtime.h\"\n{bridge_body}")).unwrap();
    fs::write(&ra_bridge, format!("#include \"a2x_c_runtime.h\"\n{bridge_body}")).unwrap();

    let off_out = build_and_run_host_c(&scratch.path().join("gpio_off"), &[&official_c, &mock_rt_path], &[&mock_inc], &["-DOFFICIAL_DRIVER=1", "-Wno-int-to-pointer-cast", "-Wno-pointer-to-int-cast"], &[], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("gpio_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_opt_dir, &mock_inc], &[], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("gpio_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_std_dir, &mock_inc], &[], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("gpio_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_bridge, &mock_rt_path], &[&trip.ra_dir, &mock_inc], &[], &[], false);

    assert_eq!(aao_out, off_out, "generic_gpio AA2C-opt vs Official C mismatch!");
    assert_eq!(aas_out, off_out, "generic_gpio AA2C-std vs Official C mismatch!");
    assert_eq!(ra_out, off_out, "generic_gpio RA2C vs Official C mismatch!");
    assert!(off_out.contains("mask=0x00000000000c0000"));
    assert!(off_out.contains("GPIO[4] intr, val: 1"));
    assert!(off_out.contains("GPIO[5] intr, val: 1"));
    assert!(off_out.contains("GPIO[4] intr, val: 0"));

    let rv_sz = audit_esp32p4_rv32(&scratch, "generic_gpio", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T2_05_GENERIC_GPIO_PASS (u64_mask+ISR+loopback) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 2 — EXAMPLE 6: `system/esp_timer/main/esp_timer_example_main.c`
// ============================================================================
#[test]
fn t2_06_espidf_esp_timer_parity() {
    let scratch = ScratchDir::new("t2_esp_timer");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("system/esp_timer/main/esp_timer_example_main.c");
    assert!(official_c.is_file(), "official esp_timer_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(
        mock_inc.join("sdkconfig.h"),
        "#pragma once\n#define SOC_LIGHT_SLEEP_SUPPORTED 1\n#include <assert.h>\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("unistd.h"),
        "#pragma once\n#include <stdint.h>\nint sim_usleep(uint64_t usec);\n#define usleep(u) sim_usleep((uint64_t)(u))\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_sleep.h"),
        r#"#pragma once
#include <stdint.h>
int esp_sleep_enable_timer_wakeup(uint64_t time_in_us);
void esp_light_sleep_start(void);
"#,
    )
    .unwrap();
    fs::write(
        mock_inc.join("esp_timer.h"),
        r#"#pragma once
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { int _e = (x); if (_e != 0) exit(70); } while (0)
typedef int32_t esp_timer_handle_t;
typedef void (*esp_timer_cb_t)(void *arg);
typedef struct {
    esp_timer_cb_t callback;
    void *arg;
    const char *name;
} esp_timer_create_args_t;
int esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out);
int esp_timer_start_periodic(esp_timer_handle_t h, uint64_t period_us);
int esp_timer_start_once(esp_timer_handle_t h, uint64_t timeout_us);
int esp_timer_stop(esp_timer_handle_t h);
int esp_timer_delete(esp_timer_handle_t h);
int esp_timer_dump(FILE *stream);
int64_t esp_timer_get_time(void);
"#,
    )
    .unwrap();

    // Auto port exercising `i64` microsecond timestamps, dual callbacks, periodic reconfiguration, light sleep check
    let auto_src = r#"
fn periodic_cb() int {
    let t = et_get_time()
    let _l = et_log_i64("Periodic timer called, time since boot: ", t, " us")
    return 0
}

fn oneshot_cb(periodic_handle int) int {
    let t0 = et_get_time()
    let _l0 = et_log_i64("One-shot timer called, time since boot: ", t0, " us")
    let _s = et_stop(periodic_handle)
    let _r = et_start_periodic(periodic_handle, 1000000i64)
    let t1 = et_get_time()
    let _l1 = et_log_i64("Restarted periodic timer with 1s period, time since boot: ", t1, " us")
    return 0
}

fn run_esp_timer() int {
    let periodic = et_create("periodic", 1, 0)
    let oneshot = et_create("one-shot", 2, periodic)

    let _sp = et_start_periodic(periodic, 500000i64)
    let _so = et_start_once(oneshot, 5000000i64)
    let t0 = et_get_time()
    let _l0 = et_log_i64("Started timers, time since boot: ", t0, " us")

    var i = 0
    while i < 5 {
        let _dm = et_dump()
        let _sl = et_usleep(2000000i64)
        i = i + 1
    }

    let t1 = et_get_time()
    let _ls1 = et_log_i64("Entering light sleep for 0.5s, time since boot: ", t1, " us")
    let _wu = et_sleep_enable_wakeup(500000i64)
    let _slp = et_light_sleep_start()
    let t2 = et_get_time()
    let _ls2 = et_log_i64("Woke up from light sleep, time since boot: ", t2, " us")

    let drift = t2 - t1 - 500000i64
    if drift >= 1000i64 || drift <= -2000i64 {
        return -1
    }

    let _sl2 = et_usleep(2000000i64)
    let _st = et_stop(periodic)
    let _dp = et_delete(periodic)
    let _do = et_delete(oneshot)
    let _lf = et_log("Stopped and deleted timers")
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-esp-timer",
        "espidf_esp_timer",
        &[
            EspFnSpec::fallible(
                "et_create",
                vec![ResKind::ViewText, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible("et_start_periodic", vec![ResKind::I32, ResKind::I64], ResOut::I32),
            EspFnSpec::fallible("et_start_once", vec![ResKind::I32, ResKind::I64], ResOut::I32),
            EspFnSpec::fallible("et_stop", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("et_delete", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("et_dump", vec![], ResOut::I32),
            EspFnSpec::pure("et_get_time", vec![], ResOut::I64),
            EspFnSpec::pure("et_usleep", vec![ResKind::I64], ResOut::I32),
            EspFnSpec::fallible("et_sleep_enable_wakeup", vec![ResKind::I64], ResOut::I32),
            EspFnSpec::pure("et_light_sleep_start", vec![], ResOut::I32),
            EspFnSpec::pure("et_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure(
                "et_log_i64",
                vec![ResKind::ViewText, ResKind::I64, ResKind::ViewText],
                ResOut::I32,
            ),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "esp_timer", auto_src, &foreign, Family::Collections);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include <string.h>
#include "esp_timer.h"
#include "esp_sleep.h"

typedef struct {
    int used;
    int active;
    int periodic;
    uint64_t period_us;
    int64_t next_fire_us;
    esp_timer_cb_t cb;
    void *arg;
    char name[32];
} sim_timer_t;

static sim_timer_t g_timers[8];
static int64_t g_now_us = 1000;
static uint64_t g_sleep_wakeup_us = 0;

int64_t esp_timer_get_time(void) { return g_now_us; }

int esp_timer_create(const esp_timer_create_args_t *args, esp_timer_handle_t *out) {
    for (int i = 0; i < 8; i++) {
        if (!g_timers[i].used) {
            memset(&g_timers[i], 0, sizeof(g_timers[i]));
            g_timers[i].used = 1;
            g_timers[i].cb = args->callback;
            g_timers[i].arg = args->arg;
            strncpy(g_timers[i].name, args->name ? args->name : "", sizeof(g_timers[i].name) - 1);
            *out = i + 1;
            return ESP_OK;
        }
    }
    return -1;
}
int esp_timer_start_periodic(esp_timer_handle_t h, uint64_t period_us) {
    sim_timer_t *t = &g_timers[h - 1];
    t->active = 1; t->periodic = 1; t->period_us = period_us;
    t->next_fire_us = g_now_us + (int64_t)period_us;
    return ESP_OK;
}
int esp_timer_start_once(esp_timer_handle_t h, uint64_t timeout_us) {
    sim_timer_t *t = &g_timers[h - 1];
    t->active = 1; t->periodic = 0; t->period_us = 0;
    t->next_fire_us = g_now_us + (int64_t)timeout_us;
    return ESP_OK;
}
int esp_timer_stop(esp_timer_handle_t h) {
    g_timers[h - 1].active = 0;
    return ESP_OK;
}
int esp_timer_delete(esp_timer_handle_t h) {
    g_timers[h - 1].used = 0; g_timers[h - 1].active = 0;
    return ESP_OK;
}
int esp_timer_dump(FILE *stream) {
    for (int i = 0; i < 8; i++) {
        if (g_timers[i].used) {
            fprintf(stream, "dump:%s:active=%d:period=%" PRIu64 ":next=%" PRId64 "\n",
                    g_timers[i].name, g_timers[i].active, g_timers[i].period_us, g_timers[i].next_fire_us);
        }
    }
    return ESP_OK;
}

static void advance_to(int64_t target_us) {
    for (;;) {
        int pick = -1;
        int64_t earliest = target_us + 1;
        for (int i = 0; i < 8; i++) {
            if (g_timers[i].used && g_timers[i].active && g_timers[i].next_fire_us <= target_us) {
                if (g_timers[i].next_fire_us < earliest) {
                    earliest = g_timers[i].next_fire_us;
                    pick = i;
                }
            }
        }
        if (pick < 0) break;
        g_now_us = earliest;
        sim_timer_t *t = &g_timers[pick];
        if (t->periodic) {
            t->next_fire_us = g_now_us + (int64_t)t->period_us;
        } else {
            t->active = 0;
        }
        t->cb(t->arg);
    }
    g_now_us = target_us;
}

int sim_usleep(uint64_t usec) {
    advance_to(g_now_us + (int64_t)usec);
    return 0;
}
int esp_sleep_enable_timer_wakeup(uint64_t time_in_us) {
    g_sleep_wakeup_us = time_in_us;
    return ESP_OK;
}
void esp_light_sleep_start(void) {
    advance_to(g_now_us + (int64_t)g_sleep_wakeup_us);
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern int run_esp_timer_auto(void);
extern void auto_periodic_cb(void);
extern void auto_oneshot_cb(int h);
static void cb_periodic_tramp(void *arg) { (void)arg; auto_periodic_cb(); }
static void cb_oneshot_tramp(void *arg) { auto_oneshot_cb((int)(intptr_t)arg); }

int32_t et_create(const uint8_t *p, uint64_t len, int32_t cb_kind, int32_t arg_h, int32_t *out) {
    char name[32];
    if (len >= sizeof(name)) len = sizeof(name) - 1;
    memcpy(name, p, (size_t)len); name[len] = '\0';
    esp_timer_create_args_t a = {
        .callback = (cb_kind == 1) ? cb_periodic_tramp : cb_oneshot_tramp,
        .arg = (void *)(intptr_t)arg_h,
        .name = name,
    };
    return esp_timer_create(&a, out);
}
int32_t et_start_periodic(int32_t h, long long period_us, int32_t *out) { *out = 0; return esp_timer_start_periodic(h, (uint64_t)period_us); }
int32_t et_start_once(int32_t h, long long timeout_us, int32_t *out) { *out = 0; return esp_timer_start_once(h, (uint64_t)timeout_us); }
int32_t et_stop(int32_t h, int32_t *out) { *out = 0; return esp_timer_stop(h); }
int32_t et_delete(int32_t h, int32_t *out) { *out = 0; return esp_timer_delete(h); }
int32_t et_dump(int32_t *out) { *out = 0; return esp_timer_dump(stdout); }
long long et_get_time(void) { return (long long)esp_timer_get_time(); }
int32_t et_usleep(long long us) { return sim_usleep((uint64_t)us); }
int32_t et_sleep_enable_wakeup(long long us, int32_t *out) { *out = 0; return esp_sleep_enable_timer_wakeup((uint64_t)us); }
int32_t et_light_sleep_start(void) { esp_light_sleep_start(); return 0; }
int32_t et_log(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t et_log_i64(const uint8_t *p1, uint64_t l1, long long v, const uint8_t *p2, uint64_t l2) {
    printf("I example: %.*s%lld%.*s\n", (int)l1, (const char *)p1, v, (int)l2, (const char *)p2);
    return 0;
}
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    if (run_esp_timer_auto() != 0) return 1;
#endif
    return 0;
}
"#;
    let mock_rt_path = scratch.path().join("mock_timer_rt.c");
    fs::write(&mock_rt_path, mock_rt_c).unwrap();

    let aa_bridge = scratch.path().join("aa_bridge.c");
    let ra_bridge = scratch.path().join("ra_bridge.c");
    let bridge_body = r#"
extern a2x_result fn_run_esp_timer(void);
extern a2x_result fn_periodic_cb(void);
extern a2x_result fn_oneshot_cb(int32_t h);
int run_esp_timer_auto(void) { return fn_run_esp_timer().value; }
void auto_periodic_cb(void) { (void)fn_periodic_cb(); }
void auto_oneshot_cb(int h) { (void)fn_oneshot_cb(h); }
"#;
    fs::write(&aa_bridge, format!("#include \"a2x_c_rt_runtime.h\"\n{bridge_body}")).unwrap();
    fs::write(&ra_bridge, format!("#include \"a2x_c_runtime.h\"\n{bridge_body}")).unwrap();

    let off_out = build_and_run_host_c(&scratch.path().join("tmr_off"), &[&official_c, &mock_rt_path], &[&mock_inc], &["-DOFFICIAL_DRIVER=1", "-Wno-int-to-pointer-cast", "-Wno-pointer-to-int-cast"], &[], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("tmr_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_opt_dir, &mock_inc], &[], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("tmr_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_bridge, &mock_rt_path], &[&trip.aa_std_dir, &mock_inc], &[], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("tmr_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_bridge, &mock_rt_path], &[&trip.ra_dir, &mock_inc], &[], &[], false);

    assert_eq!(aao_out, off_out, "esp_timer AA2C-opt vs Official C mismatch!");
    assert_eq!(aas_out, off_out, "esp_timer AA2C-std vs Official C mismatch!");
    assert_eq!(ra_out, off_out, "esp_timer RA2C vs Official C mismatch!");
    assert!(off_out.contains("Restarted periodic timer with 1s period, time since boot: 5001000 us"));
    assert!(off_out.contains("Woke up from light sleep, time since boot: 10501000 us"));
    assert!(off_out.contains("Stopped and deleted timers"));

    let rv_sz = audit_esp32p4_rv32(&scratch, "esp_timer", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T2_06_ESP_TIMER_PASS (i64+dual_cb+sleep) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 3 — EXAMPLE 7: `peripherals/lcd/i2c_oled/main/lvgl_demo_ui.c`
// Real LVGL v9.2.2 (128x64) pixel-for-pixel RGB565 framebuffer parity!
// ============================================================================
#[test]
fn t3_07_espidf_lvgl_i2c_oled_parity() {
    let scratch = ScratchDir::new("t3_i2c_oled");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/lcd/i2c_oled/main/lvgl_demo_ui.c");
    let liblvgl = Path::new(LVGL_FULL_DIR).join("liblvgl_full.a");
    assert!(official_c.is_file(), "official i2c_oled/main/lvgl_demo_ui.c missing");
    assert!(liblvgl.is_file(), "liblvgl_full.a missing");

    // Auto port mirroring `i2c_oled/main/lvgl_demo_ui.c` 1-to-1 with ViewText FFI
    let auto_src = r#"
fn ui_oled_build(disp int) int {
    let scr = oled_get_active_scr(disp)
    let lbl = oled_label_create(scr)
    let _m = oled_label_set_scroll_circular(lbl)
    let _t = oled_label_set_text(lbl, "Hello Espressif, Hello LVGL.")
    let w = oled_disp_get_hor_res(disp)
    let _w = oled_obj_set_width(lbl, w)
    let _a = oled_obj_align_top_mid(lbl, 0, 0)
    return lbl
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-lvgl-i2c-oled",
        "espidf_lvgl_i2c_oled",
        &[
            EspFnSpec::pure("oled_get_active_scr", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("oled_label_create", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("oled_label_set_scroll_circular", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("oled_label_set_text", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("oled_disp_get_hor_res", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("oled_obj_set_width", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "oled_obj_align_top_mid",
                vec![ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "i2c_oled", auto_src, &foreign, Family::Collections);

    let harness_c = r#"
#include "lvgl.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern void example_lvgl_demo_ui(lv_display_t *disp);

#define W 128
#define H 64
static uint16_t g_fb[W * H];
static uint16_t g_draw_buf[W * H];

static void sw_flush(lv_display_t *disp, const lv_area_t *area, uint8_t *px_map) {
    const uint16_t *src = (const uint16_t *)px_map;
    int32_t w = area->x2 - area->x1 + 1;
    for (int32_t y = area->y1; y <= area->y2; y++) {
        if (y >= 0 && y < H && area->x1 >= 0 && area->x1 + w <= W) {
            memcpy(&g_fb[y * W + area->x1], src, (size_t)w * sizeof(uint16_t));
        }
        src += w;
    }
    lv_display_flush_ready(disp);
}

static uint64_t fnv1a_fb(void) {
    uint64_t h = 14695981039346656037ULL;
    const uint8_t *p = (const uint8_t *)g_fb;
    for (size_t i = 0; i < sizeof(g_fb); i++) { h ^= p[i]; h *= 1099511628211ULL; }
    return h;
}

static int count_non_uniform(void) {
    uint16_t first = g_fb[0]; int d = 0;
    for (int i = 1; i < W * H; i++) if (g_fb[i] != first) d++;
    return d;
}

int main(void) {
    lv_init();
    lv_display_t *disp = lv_display_create(W, H);
    lv_display_set_flush_cb(disp, sw_flush);
    lv_display_set_buffers(disp, g_draw_buf, NULL, sizeof(g_draw_buf), LV_DISPLAY_RENDER_MODE_FULL);
    memset(g_fb, 0, sizeof(g_fb));

    example_lvgl_demo_ui(disp);
    lv_timer_handler();
    uint64_t h0 = fnv1a_fb();
    int nb = count_non_uniform();

    lv_tick_inc(400); lv_timer_handler();
    uint64_t h1 = fnv1a_fb();

    lv_tick_inc(800); lv_timer_handler();
    uint64_t h2 = fnv1a_fb();

    printf("H0=%016llx H1=%016llx H2=%016llx NONBLANK=%d\n",
           (unsigned long long)h0, (unsigned long long)h1, (unsigned long long)h2, nb);
    return 0;
}
"#;
    let bridge_body = r#"
#include "lvgl.h"
#include "foreign_imports.h"
#include <stdint.h>
#include <string.h>

extern a2x_result fn_ui_oled_build(int32_t disp);

static lv_obj_t *g_objs[16];
static int32_t g_nobj = 1;
static lv_display_t *g_disp = NULL;

static int32_t reg_obj(lv_obj_t *o) { int32_t id = g_nobj++; g_objs[id] = o; return id; }

int32_t oled_get_active_scr(int32_t d) { (void)d; return reg_obj(lv_display_get_screen_active(g_disp)); }
int32_t oled_label_create(int32_t scr) { return reg_obj(lv_label_create(g_objs[scr])); }
int32_t oled_label_set_scroll_circular(int32_t l) { lv_label_set_long_mode(g_objs[l], LV_LABEL_LONG_SCROLL_CIRCULAR); return 0; }
int32_t oled_label_set_text(int32_t l, const uint8_t *p, uint64_t len) {
    char buf[128];
    if (len >= sizeof(buf)) len = sizeof(buf) - 1;
    memcpy(buf, p, (size_t)len); buf[len] = '\0';
    lv_label_set_text(g_objs[l], buf);
    return 0;
}
int32_t oled_disp_get_hor_res(int32_t d) { (void)d; return lv_display_get_horizontal_resolution(g_disp); }
int32_t oled_obj_set_width(int32_t l, int32_t w) { lv_obj_set_width(g_objs[l], w); return 0; }
int32_t oled_obj_align_top_mid(int32_t l, int32_t x, int32_t y) { lv_obj_align(g_objs[l], LV_ALIGN_TOP_MID, x, y); return 0; }

void example_lvgl_demo_ui(lv_display_t *disp) {
    g_disp = disp; g_nobj = 1;
    (void)fn_ui_oled_build(1);
}
"#;
    let harness_p = scratch.path().join("harness.c");
    let aa_bridge_p = scratch.path().join("aa_bridge.c");
    let ra_bridge_p = scratch.path().join("ra_bridge.c");
    fs::write(&harness_p, harness_c).unwrap();
    fs::write(&aa_bridge_p, format!("#include \"a2x_c_rt_runtime.h\"\n{bridge_body}")).unwrap();
    fs::write(&ra_bridge_p, format!("#include \"a2x_c_runtime.h\"\n{bridge_body}")).unwrap();

    let lv_conf_dir = Path::new(LVGL_FULL_DIR);
    let lv_inc = Path::new(LVGL_INC);
    let lib_s = liblvgl.to_str().unwrap();

    let off_out = build_and_run_host_c(&scratch.path().join("oled_off"), &[&harness_p, &official_c], &[lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("oled_aao"), &[&harness_p, &trip.aa_opt_dir.join("generated.c"), &aa_bridge_p], &[&trip.aa_opt_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("oled_aas"), &[&harness_p, &trip.aa_std_dir.join("generated.c"), &aa_bridge_p], &[&trip.aa_std_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("oled_ra"), &[&harness_p, &trip.ra_dir.join("generated.c"), &ra_bridge_p], &[&trip.ra_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], false);

    assert_eq!(aao_out, off_out, "i2c_oled AA2C-opt vs Official LVGL pixel mismatch!");
    assert_eq!(aas_out, off_out, "i2c_oled AA2C-std vs Official LVGL pixel mismatch!");
    assert_eq!(ra_out, off_out, "i2c_oled RA2C vs Official LVGL pixel mismatch!");
    assert!(!off_out.contains("NONBLANK=0"), "i2c_oled framebuffer must be non-blank: {off_out}");

    let i1 = format!("-I{LVGL_FULL_DIR}");
    let i2 = format!("-I{LVGL_INC}");
    let rv_sz = audit_esp32p4_rv32(
        &scratch,
        "i2c_oled",
        &trip,
        Some((&official_c, &["-DLV_CONF_INCLUDE_SIMPLE", &i1, &i2])),
    );
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T3_07_LVGL_I2C_OLED_PASS (128x64 pixel-identical) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n  {}\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps, off_out.trim()
    );
}

// ============================================================================
// TIER 3 — EXAMPLE 8: `peripherals/lcd/mipi_dsi/main/lvgl_demo_ui.c`
// M5Stack Tab5 ESP32-P4 MIPI-DSI match! Real LVGL v9.2.2 (640x720) 4D parity!
// ============================================================================
#[test]
fn t3_08_espidf_lvgl_mipi_dsi_parity() {
    let scratch = ScratchDir::new("t3_mipi_dsi");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/lcd/mipi_dsi/main/lvgl_demo_ui.c");
    let liblvgl = Path::new(LVGL_FULL_DIR).join("liblvgl_full.a");
    assert!(official_c.is_file(), "official mipi_dsi/main/lvgl_demo_ui.c missing");
    assert!(liblvgl.is_file(), "liblvgl_full.a missing");

    // Auto port mirroring `mipi_dsi/main/lvgl_demo_ui.c` (dark theme, scale, CSS Grid, 3 concentric arcs + 3 anim callbacks)
    let auto_src = r#"
fn dsi_create_bullet(parent int, palette int) int {
    let b = dsi_obj_create(parent)
    let _s = dsi_obj_set_size(b, 13, 13)
    let _rm = dsi_obj_remove_scrollbar(b)
    let _st = dsi_obj_add_bullet_style(b)
    let _bg = dsi_obj_set_bg_palette(b, palette)
    return b
}

fn dsi_create_scale_box(parent int) int {
    let scale = dsi_scale_create(parent)
    let _c = dsi_obj_center(scale)
    let _sz = dsi_obj_set_size(scale, 600, 600)
    let _cf = dsi_scale_configure_round_outer(scale, 30)

    let b1 = dsi_create_bullet(parent, 0)
    let l1 = dsi_label_create(parent, "Revenue")

    let b2 = dsi_create_bullet(parent, 1)
    let l2 = dsi_label_create(parent, "Sales")

    let b3 = dsi_create_bullet(parent, 2)
    let l3 = dsi_label_create(parent, "Costs")

    let _g0 = dsi_parent_set_grid(parent)
    let _g1 = dsi_grid_cell(scale, 0, 0, 2, 0, 1, 1)
    let _g2 = dsi_grid_cell(b1, 0, 0, 1, 0, 2, 1)
    let _g3 = dsi_grid_cell(b2, 0, 0, 1, 0, 3, 1)
    let _g4 = dsi_grid_cell(b3, 0, 0, 1, 0, 4, 1)
    let _g5 = dsi_grid_cell(l1, 1, 1, 1, 0, 2, 1)
    let _g6 = dsi_grid_cell(l2, 1, 1, 1, 0, 3, 1)
    let _g7 = dsi_grid_cell(l3, 1, 1, 1, 0, 4, 1)
    return scale
}

fn dsi_on_indic1_anim(arc int, v int) int {
    let _a = dsi_arc_set_value(arc, v)
    let _u = dsi_update_legend_label(-5, "Revenue", v)
    return v
}

fn dsi_on_indic2_anim(arc int, v int) int {
    let _a = dsi_arc_set_value(arc, v)
    let _u = dsi_update_legend_label(-3, "Sales", v)
    return v
}

fn dsi_on_indic3_anim(arc int, v int) int {
    let _a = dsi_arc_set_value(arc, v)
    let _u = dsi_update_legend_label(-1, "Costs", v)
    return v
}

fn dsi_add_indicator(scale int, is_first bool, margin int, palette int, cb_id int, dur int, pb_dur int) int {
    let arc = dsi_arc_create_indic(scale, is_first, margin, palette)
    let _an = dsi_arc_start_playback_anim(arc, cb_id, 20, 100, dur, pb_dur)
    return arc
}

fn ui_mipi_dsi_build(disp int) int {
    let _th = dsi_theme_init_dark(disp)
    let _bs = dsi_init_bullet_style()
    let parent = dsi_get_active_scr(disp)
    let scale = dsi_create_scale_box(parent)
    let _sv = dsi_set_scale1(scale)

    let _i1 = dsi_add_indicator(scale, true, 0, 1, 1, 4100, 2700)
    let _i2 = dsi_add_indicator(scale, false, 20, 0, 2, 2600, 3200)
    let _i3 = dsi_add_indicator(scale, false, 40, 2, 3, 2800, 1800)
    return scale
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-lvgl-mipi-dsi",
        "espidf_lvgl_mipi_dsi",
        &[
            EspFnSpec::pure("dsi_theme_init_dark", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_init_bullet_style", vec![], ResOut::I32),
            EspFnSpec::pure("dsi_get_active_scr", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_set_scale1", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_scale_create", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_obj_center", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_obj_set_size", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_scale_configure_round_outer", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_obj_create", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_obj_remove_scrollbar", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_obj_add_bullet_style", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_obj_set_bg_palette", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("dsi_label_create", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("dsi_parent_set_grid", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "dsi_grid_cell",
                vec![
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                    ResKind::I32,
                ],
                ResOut::I32,
            ),
            EspFnSpec::pure("dsi_arc_set_value", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure(
                "dsi_update_legend_label",
                vec![ResKind::I32, ResKind::ViewText, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure(
                "dsi_arc_create_indic",
                vec![ResKind::I32, ResKind::Bool, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure(
                "dsi_arc_start_playback_anim",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "mipi_dsi", auto_src, &foreign, Family::Collections);

    let harness_c = r#"
#define _POSIX_C_SOURCE 199309L
#include "lvgl.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

extern void example_lvgl_demo_ui(lv_display_t *disp);

#define W 640
#define H 720
static uint16_t g_fb[W * H];
static uint16_t g_draw_buf[W * H];

static void sw_flush(lv_display_t *disp, const lv_area_t *area, uint8_t *px_map) {
    const uint16_t *src = (const uint16_t *)px_map;
    int32_t w = area->x2 - area->x1 + 1;
    for (int32_t y = area->y1; y <= area->y2; y++) {
        if (y >= 0 && y < H && area->x1 >= 0 && area->x1 + w <= W) {
            memcpy(&g_fb[y * W + area->x1], src, (size_t)w * sizeof(uint16_t));
        }
        src += w;
    }
    lv_display_flush_ready(disp);
}

static uint64_t fnv1a_fb(void) {
    uint64_t h = 14695981039346656037ULL;
    const uint8_t *p = (const uint8_t *)g_fb;
    for (size_t i = 0; i < sizeof(g_fb); i++) { h ^= p[i]; h *= 1099511628211ULL; }
    return h;
}

static int count_non_uniform(void) {
    uint16_t first = g_fb[0]; int d = 0;
    for (int i = 1; i < W * H; i++) if (g_fb[i] != first) d++;
    return d;
}

int main(void) {
    lv_init();
    lv_display_t *disp = lv_display_create(W, H);
    lv_display_set_flush_cb(disp, sw_flush);
    lv_display_set_buffers(disp, g_draw_buf, NULL, sizeof(g_draw_buf), LV_DISPLAY_RENDER_MODE_FULL);
    memset(g_fb, 0, sizeof(g_fb));

    example_lvgl_demo_ui(disp);
    lv_timer_handler();
    uint64_t h0 = fnv1a_fb();
    int nb = count_non_uniform();

    lv_tick_inc(1000); lv_timer_handler();
    uint64_t h1 = fnv1a_fb();

    lv_tick_inc(1500); lv_timer_handler();
    uint64_t h2 = fnv1a_fb();

    lv_tick_inc(2500); lv_timer_handler();
    uint64_t h3 = fnv1a_fb();

    struct timespec t0, t1;
    clock_gettime(CLOCK_MONOTONIC, &t0);
    for (int i = 0; i < 40; i++) { lv_tick_inc(33); lv_timer_handler(); }
    clock_gettime(CLOCK_MONOTONIC, &t1);
    double us = ((double)(t1.tv_sec - t0.tv_sec) * 1e6 + (double)(t1.tv_nsec - t0.tv_nsec) / 1e3) / 40.0;

    printf("H0=%016llx H1=%016llx H2=%016llx H3=%016llx NONBLANK=%d US=%.1f\n",
           (unsigned long long)h0, (unsigned long long)h1, (unsigned long long)h2, (unsigned long long)h3, nb, us);
    return 0;
}
"#;
    let bridge_body = r#"
#include "lvgl.h"
#include "foreign_imports.h"
#include <stdint.h>
#include <string.h>

extern a2x_result fn_ui_mipi_dsi_build(int32_t disp);
extern a2x_result fn_dsi_on_indic1_anim(int32_t arc, int32_t v);
extern a2x_result fn_dsi_on_indic2_anim(int32_t arc, int32_t v);
extern a2x_result fn_dsi_on_indic3_anim(int32_t arc, int32_t v);

static lv_obj_t *g_objs[32];
static int32_t g_nobj = 1;
static lv_display_t *g_disp = NULL;
static lv_style_t g_style_bullet;
static lv_obj_t *g_scale1 = NULL;
static const lv_font_t *g_font_normal = &lv_font_montserrat_16;
static int32_t g_col_dsc[] = { LV_GRID_CONTENT, LV_GRID_FR(1), LV_GRID_TEMPLATE_LAST };
static int32_t g_row_dsc[] = { LV_GRID_CONTENT, LV_GRID_CONTENT, LV_GRID_CONTENT, LV_GRID_CONTENT, LV_GRID_CONTENT, LV_GRID_TEMPLATE_LAST };

static int32_t reg_obj(lv_obj_t *o) { int32_t id = g_nobj++; g_objs[id] = o; return id; }
static lv_palette_t to_pal(int32_t p) { return (p == 0) ? LV_PALETTE_RED : (p == 1) ? LV_PALETTE_BLUE : LV_PALETTE_GREEN; }

static void cb_indic1(void *var, int32_t v) { (void)fn_dsi_on_indic1_anim((int32_t)(intptr_t)var, v); }
static void cb_indic2(void *var, int32_t v) { (void)fn_dsi_on_indic2_anim((int32_t)(intptr_t)var, v); }
static void cb_indic3(void *var, int32_t v) { (void)fn_dsi_on_indic3_anim((int32_t)(intptr_t)var, v); }

int32_t dsi_theme_init_dark(int32_t d) {
    (void)d;
    lv_theme_default_init(g_disp, lv_palette_main(LV_PALETTE_BLUE), lv_palette_main(LV_PALETTE_RED), LV_THEME_DEFAULT_DARK, g_font_normal);
    return 0;
}
int32_t dsi_init_bullet_style(void) {
    lv_style_init(&g_style_bullet);
    lv_style_set_border_width(&g_style_bullet, 0);
    lv_style_set_radius(&g_style_bullet, LV_RADIUS_CIRCLE);
    return 0;
}
int32_t dsi_get_active_scr(int32_t d) { (void)d; return reg_obj(lv_display_get_screen_active(g_disp)); }
int32_t dsi_set_scale1(int32_t s) { g_scale1 = g_objs[s]; return 0; }
int32_t dsi_scale_create(int32_t p) { return reg_obj(lv_scale_create(g_objs[p])); }
int32_t dsi_obj_center(int32_t o) { lv_obj_center(g_objs[o]); return 0; }
int32_t dsi_obj_set_size(int32_t o, int32_t w, int32_t h) { lv_obj_set_size(g_objs[o], w, h); return 0; }
int32_t dsi_scale_configure_round_outer(int32_t s, int32_t pad) {
    lv_obj_t *sc = g_objs[s];
    lv_scale_set_mode(sc, LV_SCALE_MODE_ROUND_OUTER);
    lv_scale_set_label_show(sc, false);
    lv_scale_set_post_draw(sc, true);
    lv_obj_set_width(sc, LV_PCT(100));
    lv_obj_set_style_pad_all(sc, pad, 0);
    return 0;
}
int32_t dsi_obj_create(int32_t p) { return reg_obj(lv_obj_create(g_objs[p])); }
int32_t dsi_obj_remove_scrollbar(int32_t o) { lv_obj_remove_style(g_objs[o], NULL, LV_PART_SCROLLBAR); return 0; }
int32_t dsi_obj_add_bullet_style(int32_t o) { lv_obj_add_style(g_objs[o], &g_style_bullet, 0); return 0; }
int32_t dsi_obj_set_bg_palette(int32_t o, int32_t pal) { lv_obj_set_style_bg_color(g_objs[o], lv_palette_main(to_pal(pal)), 0); return 0; }
int32_t dsi_label_create(int32_t p, const uint8_t *txt, uint64_t len) {
    char buf[64];
    if (len >= sizeof(buf)) len = sizeof(buf) - 1;
    memcpy(buf, txt, (size_t)len); buf[len] = '\0';
    lv_obj_t *l = lv_label_create(g_objs[p]);
    lv_label_set_text(l, buf);
    return reg_obj(l);
}
int32_t dsi_parent_set_grid(int32_t p) { lv_obj_set_grid_dsc_array(g_objs[p], g_col_dsc, g_row_dsc); return 0; }
int32_t dsi_grid_cell(int32_t o, int32_t xa, int32_t cp, int32_t cs, int32_t ya, int32_t rp, int32_t rs) {
    lv_grid_align_t gx = (xa == 0) ? LV_GRID_ALIGN_START : LV_GRID_ALIGN_STRETCH;
    lv_grid_align_t gy = (ya == 0) ? LV_GRID_ALIGN_START : LV_GRID_ALIGN_STRETCH;
    lv_obj_set_grid_cell(g_objs[o], gx, cp, cs, gy, rp, rs);
    return 0;
}
int32_t dsi_arc_set_value(int32_t arc, int32_t v) { lv_arc_set_value(g_objs[arc], v); return 0; }
int32_t dsi_update_legend_label(int32_t child_idx, const uint8_t *pfx, uint64_t len, int32_t v) {
    char buf[64];
    if (len >= sizeof(buf)) len = sizeof(buf) - 1;
    memcpy(buf, pfx, (size_t)len); buf[len] = '\0';
    lv_obj_t *card = lv_obj_get_parent(g_scale1);
    lv_obj_t *label = lv_obj_get_child(card, child_idx);
    lv_label_set_text_fmt(label, "%s: %" LV_PRId32 " %%", buf, v);
    return 0;
}
int32_t dsi_arc_create_indic(int32_t scale, uint8_t is_first, int32_t margin, int32_t pal) {
    lv_obj_t *arc = lv_arc_create(g_objs[scale]);
    lv_obj_remove_style(arc, NULL, LV_PART_KNOB);
    if (is_first) {
        lv_obj_remove_style(arc, NULL, LV_PART_MAIN);
    }
    lv_obj_set_size(arc, lv_pct(100), lv_pct(100));
    if (!is_first) {
        lv_obj_set_style_margin_all(arc, margin, 0);
    }
    lv_obj_set_style_arc_opa(arc, 0, 0);
    lv_obj_set_style_arc_width(arc, 15, LV_PART_INDICATOR);
    lv_obj_set_style_arc_color(arc, lv_palette_main(to_pal(pal)), LV_PART_INDICATOR);
    lv_obj_remove_flag(arc, LV_OBJ_FLAG_CLICKABLE);
    if (!is_first) {
        lv_obj_center(arc);
    }
    return reg_obj(arc);
}
int32_t dsi_arc_start_playback_anim(int32_t arc, int32_t cb_id, int32_t v0, int32_t v1, int32_t dur, int32_t pb_dur) {
    lv_anim_t a;
    lv_anim_init(&a);
    lv_anim_set_values(&a, v0, v1);
    lv_anim_set_repeat_count(&a, LV_ANIM_REPEAT_INFINITE);
    lv_anim_set_exec_cb(&a, (cb_id == 1) ? cb_indic1 : (cb_id == 2) ? cb_indic2 : cb_indic3);
    lv_anim_set_var(&a, (void *)(intptr_t)arc);
    lv_anim_set_duration(&a, (uint32_t)dur);
    lv_anim_set_playback_duration(&a, (uint32_t)pb_dur);
    lv_anim_start(&a);
    return 0;
}

void example_lvgl_demo_ui(lv_display_t *disp) {
    g_disp = disp; g_nobj = 1; g_scale1 = NULL;
    (void)fn_ui_mipi_dsi_build(1);
}
"#;
    let harness_p = scratch.path().join("harness.c");
    let aa_bridge_p = scratch.path().join("aa_bridge.c");
    let ra_bridge_p = scratch.path().join("ra_bridge.c");
    fs::write(&harness_p, harness_c).unwrap();
    fs::write(&aa_bridge_p, format!("#include \"a2x_c_rt_runtime.h\"\n{bridge_body}")).unwrap();
    fs::write(&ra_bridge_p, format!("#include \"a2x_c_runtime.h\"\n{bridge_body}")).unwrap();

    let lv_conf_dir = Path::new(LVGL_FULL_DIR);
    let lv_inc = Path::new(LVGL_INC);
    let lib_s = liblvgl.to_str().unwrap();

    let split_line = |s: String| -> (String, String) {
        let mut it = s.trim().split(" US=");
        (it.next().unwrap().to_string(), it.next().unwrap_or("0").to_string())
    };
    let (off_h, off_us) = split_line(build_and_run_host_c(&scratch.path().join("dsi_off"), &[&harness_p, &official_c], &[lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], false));
    let (aao_h, aao_us) = split_line(build_and_run_host_c(&scratch.path().join("dsi_aao"), &[&harness_p, &trip.aa_opt_dir.join("generated.c"), &aa_bridge_p], &[&trip.aa_opt_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], true));
    let (aas_h, aas_us) = split_line(build_and_run_host_c(&scratch.path().join("dsi_aas"), &[&harness_p, &trip.aa_std_dir.join("generated.c"), &aa_bridge_p], &[&trip.aa_std_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], true));
    let (ra_h, ra_us) = split_line(build_and_run_host_c(&scratch.path().join("dsi_ra"), &[&harness_p, &trip.ra_dir.join("generated.c"), &ra_bridge_p], &[&trip.ra_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], false));

    assert_eq!(aao_h, off_h, "mipi_dsi AA2C-opt vs Official LVGL pixel mismatch!");
    assert_eq!(aas_h, off_h, "mipi_dsi AA2C-std vs Official LVGL pixel mismatch!");
    assert_eq!(ra_h, off_h, "mipi_dsi RA2C vs Official LVGL pixel mismatch!");
    assert!(!off_h.contains("NONBLANK=0"), "mipi_dsi framebuffer must be non-blank: {off_h}");

    let i1 = format!("-I{LVGL_FULL_DIR}");
    let i2 = format!("-I{LVGL_INC}");
    let rv_sz = audit_esp32p4_rv32(
        &scratch,
        "mipi_dsi",
        &trip,
        Some((&official_c, &["-DLV_CONF_INCLUDE_SIMPLE", &i1, &i2])),
    );
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T3_08_LVGL_MIPI_DSI_PASS (640x720 Tab5 match, pixel-identical) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n  {off_h}\n  perf(us/frame): off={off_us} aao={aao_us} aas={aas_us} ra={ra_us}\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps
    );
}

// ============================================================================
// TIER 3 — EXAMPLE 9: `peripherals/lcd/parlio_simulate/main/lvgl_demo_ui.c`
// Real LVGL v9.2.2 + `esp_logo.c` & `esp_text.c` + `f32` trig multi-stage splash!
// ============================================================================
#[test]
fn t3_09_espidf_lvgl_parlio_splash_parity() {
    let scratch = ScratchDir::new("t3_parlio_splash");
    let parlio_dir = Path::new(ESPIDF_EXAMPLES).join("peripherals/lcd/parlio_simulate/main");
    let official_c = parlio_dir.join("lvgl_demo_ui.c");
    let esp_logo_c = parlio_dir.join("images/esp_logo.c");
    let esp_text_c = parlio_dir.join("images/esp_text.c");
    let liblvgl = Path::new(LVGL_FULL_DIR).join("liblvgl_full.a");
    assert!(official_c.is_file(), "official parlio_simulate/main/lvgl_demo_ui.c missing");
    assert!(esp_logo_c.is_file() && esp_text_c.is_file(), "esp_logo/esp_text assets missing");
    assert!(liblvgl.is_file(), "liblvgl_full.a missing");

    // Empty mock `sdkconfig.h` required by `parlio_simulate/main/lvgl_demo_ui.c`
    fs::write(scratch.path().join("sdkconfig.h"), "#pragma once\n").unwrap();

    // Auto port using `f32` single-precision trig (matches ESP32-P4 rv32imafc FPU & official C float bit-for-bit!)
    let auto_src = r#"
fn parlio_anim_timer_cb(timer int, scr int, count_in int) int {
    var count = count_in
    let pi = 3.14159f32

    if count < 90 {
        let cf = count as f32
        var arc_start = 0
        if count > 0 {
            let s_f = (1.0f32 - pl_cosf(cf / 180.0f32 * pi)) * 270.0f32
            arc_start = s_f as int
        }
        let len_f = (pl_sinf(cf / 180.0f32 * pi) + 1.0f32) * 135.0f32
        let arc_len = len_f as int

        var i = 0
        while i < 3 {
            let _bg = pl_arc_set_bg_angles(i, arc_start, arc_len)
            let rot = (count + 120 * (i + 1)) % 360
            let _rt = pl_arc_set_rotation(i, rot)
            i = i + 1
        }
    }

    if count == 90 {
        var i = 0
        while i < 3 {
            let _del = pl_arc_delete(i)
            i = i + 1
        }
        let _cr = pl_create_img_text(scr)
    }

    if count >= 100 && count <= 180 {
        let df = (count - 140) as f32
        let off_f = (pl_sinf(df * 2.25f32 / 90.0f32) + 1.0f32) * 20.0f32
        let offset = off_f as int
        let _al1 = pl_align_img_logo(0, 0 - offset)
        let _al2 = pl_align_img_text(0, 2 * offset)
        let opa_f = (offset as f32) / 40.0f32 * 255.0f32
        let opa = opa_f as int
        let _op = pl_set_img_text_opa(opa)
    }

    count = count + 5
    if count == 220 {
        let _td = pl_timer_delete(timer)
        return 220
    }
    return count
}

fn parlio_start_animation(scr int) int {
    let _c = pl_center_img_logo()
    var i = 0
    while i < 3 {
        let sz = 220 - 30 * i
        let _ar = pl_create_arc(scr, i, sz, 120 * i, 10 + 120 * i)
        i = i + 1
    }
    let _cl = pl_clear_img_text_if_any()
    let _tm = pl_start_timer(scr, -90, 20)
    return 0
}

fn ui_parlio_build(disp int) int {
    let scr = pl_get_active_scr(disp)
    let _lg = pl_create_img_logo(scr)
    let _st = parlio_start_animation(scr)
    return scr
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-lvgl-parlio-splash",
        "espidf_lvgl_parlio_splash",
        &[
            EspFnSpec::pure("pl_sinf", vec![ResKind::F32], ResOut::F32),
            EspFnSpec::pure("pl_cosf", vec![ResKind::F32], ResOut::F32),
            EspFnSpec::pure("pl_get_active_scr", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_create_img_logo", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_center_img_logo", vec![], ResOut::I32),
            EspFnSpec::pure(
                "pl_create_arc",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::pure("pl_clear_img_text_if_any", vec![], ResOut::I32),
            EspFnSpec::pure("pl_start_timer", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_arc_set_bg_angles", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_arc_set_rotation", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_arc_delete", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_create_img_text", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_align_img_logo", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_align_img_text", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_set_img_text_opa", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pl_timer_delete", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip =
        compile_and_emit_triplet(&scratch, "parlio_splash", auto_src, &foreign, Family::Collections);

    let harness_c = r#"
#define _POSIX_C_SOURCE 199309L
#include "lvgl.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

extern void example_lvgl_demo_ui(lv_display_t *disp);

#define W 320
#define H 240
static uint16_t g_fb[W * H];
static uint16_t g_draw_buf[W * H];

static void sw_flush(lv_display_t *disp, const lv_area_t *area, uint8_t *px_map) {
    const uint16_t *src = (const uint16_t *)px_map;
    int32_t w = area->x2 - area->x1 + 1;
    for (int32_t y = area->y1; y <= area->y2; y++) {
        if (y >= 0 && y < H && area->x1 >= 0 && area->x1 + w <= W) {
            memcpy(&g_fb[y * W + area->x1], src, (size_t)w * sizeof(uint16_t));
        }
        src += w;
    }
    lv_display_flush_ready(disp);
}

static uint64_t fnv1a_fb(void) {
    uint64_t h = 14695981039346656037ULL;
    const uint8_t *p = (const uint8_t *)g_fb;
    for (size_t i = 0; i < sizeof(g_fb); i++) { h ^= p[i]; h *= 1099511628211ULL; }
    return h;
}

static void step_ms(int total_ms) {
    for (int t = 0; t < total_ms; t += 20) {
        lv_tick_inc(20);
        lv_timer_handler();
    }
}

int main(void) {
    lv_init();
    lv_display_t *disp = lv_display_create(W, H);
    lv_display_set_flush_cb(disp, sw_flush);
    lv_display_set_buffers(disp, g_draw_buf, NULL, sizeof(g_draw_buf), LV_DISPLAY_RENDER_MODE_FULL);
    memset(g_fb, 0, sizeof(g_fb));

    example_lvgl_demo_ui(disp);
    lv_timer_handler();
    uint64_t h0 = fnv1a_fb(); /* t=0ms init */

    step_ms(500);
    uint64_t h1 = fnv1a_fb(); /* t=500ms spinning arcs (count=35) */

    step_ms(220);
    uint64_t h2 = fnv1a_fb(); /* t=720ms transition (count=90, arcs deleted, img_text created) */

    step_ms(220);
    uint64_t h3 = fnv1a_fb(); /* t=940ms sine-eased logo/text slide + fade */

    step_ms(400);
    uint64_t h4 = fnv1a_fb(); /* t=1340ms finished & timer self-deleted */

    printf("H0=%016llx H1=%016llx H2=%016llx H3=%016llx H4=%016llx\n",
           (unsigned long long)h0, (unsigned long long)h1, (unsigned long long)h2,
           (unsigned long long)h3, (unsigned long long)h4);
    return 0;
}
"#;
    let bridge_body = r#"
#include "lvgl.h"
#include "foreign_imports.h"
#include <math.h>
#include <stdint.h>

LV_IMG_DECLARE(esp_logo)
LV_IMG_DECLARE(esp_text)

extern a2x_result fn_ui_parlio_build(int32_t disp);
extern a2x_result fn_parlio_anim_timer_cb(int32_t timer, int32_t scr, int32_t count_in);

static lv_display_t *g_disp = NULL;
static lv_obj_t *g_scr = NULL;
static lv_obj_t *g_arcs[3];
static lv_obj_t *g_img_logo = NULL;
static lv_obj_t *g_img_text = NULL;
static lv_timer_t *g_timer = NULL;
static int32_t g_count_val = 0;

static lv_color_t g_arc_colors[3] = {
    LV_COLOR_MAKE(232, 87, 116),
    LV_COLOR_MAKE(126, 87, 162),
    LV_COLOR_MAKE(90, 202, 228),
};

float pl_sinf(float x) { return sinf(x); }
float pl_cosf(float x) { return cosf(x); }

static void auto_timer_tramp(lv_timer_t *t) {
    (void)t;
    a2x_result r = fn_parlio_anim_timer_cb(1, 1, g_count_val);
    g_count_val = r.value;
}

int32_t pl_get_active_scr(int32_t d) { (void)d; g_scr = lv_display_get_screen_active(g_disp); return 1; }
int32_t pl_create_img_logo(int32_t s) { (void)s; g_img_logo = lv_image_create(g_scr); lv_image_set_src(g_img_logo, &esp_logo); return 0; }
int32_t pl_center_img_logo(void) { lv_obj_center(g_img_logo); return 0; }
int32_t pl_create_arc(int32_t s, int32_t idx, int32_t sz, int32_t a0, int32_t a1) {
    (void)s;
    lv_obj_t *a = lv_arc_create(g_scr);
    lv_obj_set_size(a, sz, sz);
    lv_arc_set_bg_angles(a, a0, a1);
    lv_arc_set_value(a, 0);
    lv_obj_remove_style(a, NULL, LV_PART_KNOB);
    lv_obj_set_style_arc_width(a, 10, 0);
    lv_obj_set_style_arc_color(a, g_arc_colors[idx], 0);
    lv_obj_center(a);
    g_arcs[idx] = a;
    return 0;
}
int32_t pl_clear_img_text_if_any(void) {
    if (g_img_text) { lv_obj_delete(g_img_text); g_img_text = NULL; }
    return 0;
}
int32_t pl_start_timer(int32_t s, int32_t init_count, int32_t period_ms) {
    (void)s;
    g_count_val = init_count;
    g_timer = lv_timer_create(auto_timer_tramp, (uint32_t)period_ms, NULL);
    return 0;
}
int32_t pl_arc_set_bg_angles(int32_t idx, int32_t a0, int32_t a1) { lv_arc_set_bg_angles(g_arcs[idx], a0, a1); return 0; }
int32_t pl_arc_set_rotation(int32_t idx, int32_t deg) { lv_arc_set_rotation(g_arcs[idx], deg); return 0; }
int32_t pl_arc_delete(int32_t idx) { lv_obj_delete(g_arcs[idx]); return 0; }
int32_t pl_create_img_text(int32_t s) {
    (void)s;
    g_img_text = lv_image_create(g_scr);
    lv_image_set_src(g_img_text, &esp_text);
    lv_obj_set_style_image_opa(g_img_text, 0, 0);
    return 0;
}
int32_t pl_align_img_logo(int32_t x, int32_t y) { lv_obj_align(g_img_logo, LV_ALIGN_CENTER, x, y); return 0; }
int32_t pl_align_img_text(int32_t x, int32_t y) { lv_obj_align(g_img_text, LV_ALIGN_CENTER, x, y); return 0; }
int32_t pl_set_img_text_opa(int32_t opa) { lv_obj_set_style_image_opa(g_img_text, (lv_opa_t)opa, 0); return 0; }
int32_t pl_timer_delete(int32_t t) { (void)t; lv_timer_delete(g_timer); g_timer = NULL; return 0; }

void example_lvgl_demo_ui(lv_display_t *disp) {
    g_disp = disp; g_img_logo = NULL; g_img_text = NULL; g_timer = NULL;
    (void)fn_ui_parlio_build(1);
}
"#;
    let harness_p = scratch.path().join("harness.c");
    let aa_bridge_p = scratch.path().join("aa_bridge.c");
    let ra_bridge_p = scratch.path().join("ra_bridge.c");
    fs::write(&harness_p, harness_c).unwrap();
    fs::write(&aa_bridge_p, format!("#include \"a2x_c_rt_runtime.h\"\n{bridge_body}")).unwrap();
    fs::write(&ra_bridge_p, format!("#include \"a2x_c_runtime.h\"\n{bridge_body}")).unwrap();

    let lv_conf_dir = Path::new(LVGL_FULL_DIR);
    let lv_inc = Path::new(LVGL_INC);
    let lib_s = liblvgl.to_str().unwrap();

    let off_out = build_and_run_host_c(&scratch.path().join("pl_off"), &[&harness_p, &official_c, &esp_logo_c, &esp_text_c], &[scratch.path(), lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("pl_aao"), &[&harness_p, &trip.aa_opt_dir.join("generated.c"), &aa_bridge_p, &esp_logo_c, &esp_text_c], &[&trip.aa_opt_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("pl_aas"), &[&harness_p, &trip.aa_std_dir.join("generated.c"), &aa_bridge_p, &esp_logo_c, &esp_text_c], &[&trip.aa_std_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("pl_ra"), &[&harness_p, &trip.ra_dir.join("generated.c"), &ra_bridge_p, &esp_logo_c, &esp_text_c], &[&trip.ra_dir, lv_conf_dir, lv_inc], &["-DLV_CONF_INCLUDE_SIMPLE"], &[lib_s], false);

    assert_eq!(aao_out, off_out, "parlio_splash AA2C-opt vs Official LVGL pixel mismatch!");
    assert_eq!(aas_out, off_out, "parlio_splash AA2C-std vs Official LVGL pixel mismatch!");
    assert_eq!(ra_out, off_out, "parlio_splash RA2C vs Official LVGL pixel mismatch!");
    // Confirm each stage actually rendered a distinct frame!
    let parts: Vec<&str> = off_out.trim().split_whitespace().collect();
    assert_ne!(parts[0], parts[1], "arcs must animate: {off_out}");
    assert_ne!(parts[1], parts[2], "transition must delete arcs: {off_out}");
    assert_ne!(parts[2], parts[3], "logo/text must slide+fade: {off_out}");

    let i0 = format!("-I{}", scratch.path().display());
    let i1 = format!("-I{LVGL_FULL_DIR}");
    let i2 = format!("-I{LVGL_INC}");
    let rv_sz = audit_esp32p4_rv32(
        &scratch,
        "parlio_splash",
        &trip,
        Some((&official_c, &["-DLV_CONF_INCLUDE_SIMPLE", &i0, &i1, &i2])),
    );
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!(
        "T3_09_LVGL_PARLIO_SPLASH_PASS (320x240 f32_trig+4stage, pixel-identical) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n  {}\n{rv_sz}",
        trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps, off_out.trim()
    );
}
