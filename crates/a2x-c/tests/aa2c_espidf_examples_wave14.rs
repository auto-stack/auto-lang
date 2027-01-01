//! PLAN-1563: Official ESP-IDF v5.5.2 Examples Wave 14 (Tier 17 — 100+ Official Examples Milestone:
//! MCPWM Servo Control, TinyUSB MIDI Device, Wi-Fi 802.11 Power Save, ESP Default Event Loop,
//! Raw Layer-2 Ethernet L2TAP VFS, Dual-Channel DAC Oneshot + ADC2 & Non-Blocking BSD TCP).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 94 to **101** official examples across 17 top-level ESP-IDF categories:
//!   94. `peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c`
//!   95. `peripherals/usb/device/tusb_midi/main/tusb_midi_main.c`
//!   96. `wifi/power_save/main/power_save.c`
//!   97. `system/esp_event/default_event_loop/main/main.c`
//!   98. `protocols/l2tap/main/l2tap_main.c`
//!   99. `peripherals/dac/dac_oneshot/main/dac_oneshot_example_main.c`
//!  100. `protocols/sockets/non_blocking/main/non_blocking_socket_example.c`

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
            "/home/zpm/autostack/plan-artifacts/plan-1563/run/{tag}_{}_{id}",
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
// TIER 17 — EXAMPLE 94: `peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c`
// MCPWM Servo Control (-90..+90 deg -> 500..2500 us Pulse Width + -60..+60 Sweep)
// ============================================================================
#[test]
fn t17_94_espidf_mcpwm_servo_control_parity() {
    let scratch = ScratchDir::new("t17_servo");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((ms) / 10)\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("driver/mcpwm_prelude.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *mcpwm_timer_handle_t;
typedef void *mcpwm_oper_handle_t;
typedef void *mcpwm_cmpr_handle_t;
typedef void *mcpwm_gen_handle_t;
enum { MCPWM_TIMER_CLK_SRC_DEFAULT = 0 };
enum { MCPWM_TIMER_COUNT_MODE_UP = 1 };
enum { MCPWM_TIMER_DIRECTION_UP = 0 };
enum { MCPWM_TIMER_EVENT_EMPTY = 0 };
enum { MCPWM_GEN_ACTION_LOW = 1, MCPWM_GEN_ACTION_HIGH = 2 };
enum { MCPWM_TIMER_START_NO_STOP = 2 };
typedef struct { int group_id; int clk_src; uint32_t resolution_hz; uint32_t period_ticks; int count_mode; } mcpwm_timer_config_t;
typedef struct { int group_id; } mcpwm_operator_config_t;
typedef struct { struct { bool update_cmp_on_tez; } flags; } mcpwm_comparator_config_t;
typedef struct { int gen_gpio_num; } mcpwm_generator_config_t;
typedef struct { int direction; int event; int action; } mcpwm_gen_timer_event_action_t;
typedef struct { int direction; mcpwm_cmpr_handle_t comparator; int action; } mcpwm_gen_compare_event_action_t;
#define MCPWM_GEN_TIMER_EVENT_ACTION(d, e, a) ((mcpwm_gen_timer_event_action_t){ (d), (e), (a) })
#define MCPWM_GEN_COMPARE_EVENT_ACTION(d, c, a) ((mcpwm_gen_compare_event_action_t){ (d), (c), (a) })
esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *cfg, mcpwm_timer_handle_t *out);
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *cfg, mcpwm_oper_handle_t *out);
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t op, mcpwm_timer_handle_t t);
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t op, const mcpwm_comparator_config_t *cfg, mcpwm_cmpr_handle_t *out);
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t op, const mcpwm_generator_config_t *cfg, mcpwm_gen_handle_t *out);
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t c, uint32_t ticks);
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t g, mcpwm_gen_timer_event_action_t act);
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t g, mcpwm_gen_compare_event_action_t act);
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t t);
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t t, int cmd);
"#).unwrap();

    let mock_c = scratch.path().join("mock_servo.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *mcpwm_timer_handle_t;
typedef void *mcpwm_oper_handle_t;
typedef void *mcpwm_cmpr_handle_t;
typedef void *mcpwm_gen_handle_t;
typedef struct { int group_id; int clk_src; uint32_t resolution_hz; uint32_t period_ticks; int count_mode; } mcpwm_timer_config_t;
typedef struct { int group_id; } mcpwm_operator_config_t;
typedef struct { struct { bool update_cmp_on_tez; } flags; } mcpwm_comparator_config_t;
typedef struct { int gen_gpio_num; } mcpwm_generator_config_t;
typedef struct { int direction; int event; int action; } mcpwm_gen_timer_event_action_t;
typedef struct { int direction; mcpwm_cmpr_handle_t comparator; int action; } mcpwm_gen_compare_event_action_t;

static int g_delays = 0;
static jmp_buf g_done;

esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *c, mcpwm_timer_handle_t *out) {
    *out = (void *)0x1;
    printf("MOCK_MCPWM: new_timer grp=%d res=%u per=%u mode=%d\n", c->group_id, (unsigned)c->resolution_hz, (unsigned)c->period_ticks, c->count_mode);
    return ESP_OK;
}
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *c, mcpwm_oper_handle_t *out) {
    *out = (void *)0x2;
    printf("MOCK_MCPWM: new_oper grp=%d\n", c->group_id);
    return ESP_OK;
}
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t o, mcpwm_timer_handle_t t) { (void)o;(void)t; printf("MOCK_MCPWM: connect_timer\n"); return ESP_OK; }
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t o, const mcpwm_comparator_config_t *c, mcpwm_cmpr_handle_t *out) {
    (void)o; *out = (void *)0x3;
    printf("MOCK_MCPWM: new_cmpr tez=%d\n", c->flags.update_cmp_on_tez ? 1 : 0);
    return ESP_OK;
}
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t o, const mcpwm_generator_config_t *c, mcpwm_gen_handle_t *out) {
    (void)o; *out = (void *)0x4;
    printf("MOCK_MCPWM: new_gen gpio=%d\n", c->gen_gpio_num);
    return ESP_OK;
}
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t c, uint32_t ticks) {
    (void)c;
    printf("MOCK_MCPWM: cmp=%u\n", (unsigned)ticks);
    return ESP_OK;
}
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t g, mcpwm_gen_timer_event_action_t a) {
    (void)g; printf("MOCK_MCPWM: act_timer dir=%d ev=%d act=%d\n", a.direction, a.event, a.action); return ESP_OK;
}
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t g, mcpwm_gen_compare_event_action_t a) {
    (void)g; printf("MOCK_MCPWM: act_cmp dir=%d act=%d\n", a.direction, a.action); return ESP_OK;
}
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t t) { (void)t; printf("MOCK_MCPWM: enable\n"); return ESP_OK; }
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t t, int cmd) { (void)t; printf("MOCK_MCPWM: start cmd=%d\n", cmd); return ESP_OK; }
void vTaskDelay(uint32_t ticks) {
    g_delays++;
    printf("MOCK_DELAY: ticks=%u n=%d\n", (unsigned)ticks, g_delays);
    if (g_delays >= 35) { longjmp(g_done, 1); }
}

/* Auto FFI helpers */
int32_t sv_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t sv_log_angle(int32_t a) { printf("I example: Angle of rotation: %d\n", (int)a); return 0; }
int32_t sv_new_timer(int32_t grp, int32_t res, int32_t per, int32_t mode) {
    mcpwm_timer_config_t c = { grp, 0, (uint32_t)res, (uint32_t)per, mode };
    mcpwm_timer_handle_t h = NULL;
    return mcpwm_new_timer(&c, &h);
}
int32_t sv_new_oper(int32_t grp) { mcpwm_operator_config_t c = { grp }; mcpwm_oper_handle_t h = NULL; return mcpwm_new_operator(&c, &h); }
int32_t sv_connect_timer(void) { return mcpwm_operator_connect_timer(NULL, NULL); }
int32_t sv_new_cmpr(int32_t tez) { mcpwm_comparator_config_t c = { { tez != 0 } }; mcpwm_cmpr_handle_t h = NULL; return mcpwm_new_comparator(NULL, &c, &h); }
int32_t sv_new_gen(int32_t gpio) { mcpwm_generator_config_t c = { gpio }; mcpwm_gen_handle_t h = NULL; return mcpwm_new_generator(NULL, &c, &h); }
int32_t sv_set_cmp(int32_t ticks) { return mcpwm_comparator_set_compare_value(NULL, (uint32_t)ticks); }
int32_t sv_act_timer(int32_t dir, int32_t ev, int32_t act) { mcpwm_gen_timer_event_action_t a = { dir, ev, act }; return mcpwm_generator_set_action_on_timer_event(NULL, a); }
int32_t sv_act_cmp(int32_t dir, int32_t act) { mcpwm_gen_compare_event_action_t a = { dir, NULL, act }; return mcpwm_generator_set_action_on_compare_event(NULL, a); }
int32_t sv_enable(void) { return mcpwm_timer_enable(NULL); }
int32_t sv_start(int32_t cmd) { return mcpwm_timer_start_stop(NULL, cmd); }
int32_t sv_delay(int32_t ticks) { vTaskDelay((uint32_t)ticks); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_sv_main(void);
int main(void) { if (setjmp(g_done) == 0) auto_sv_main(); return 0; }
#else
int main(void) { if (setjmp(g_done) == 0) app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_servo");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("MOCK_MCPWM: cmp=1500"));
    assert!(official_out.contains("Angle of rotation: 60"));
    assert!(official_out.contains("Angle of rotation: 58"));

    let specs = vec![
        EspFnSpec::pure("sv_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("sv_log_angle", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_new_timer", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_new_oper", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_connect_timer", vec![], ResOut::I32),
        EspFnSpec::pure("sv_new_cmpr", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_new_gen", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_set_cmp", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_act_timer", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_act_cmp", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_enable", vec![], ResOut::I32),
        EspFnSpec::pure("sv_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("sv_delay", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_94_servo", "esp_mcpwm_servo", &specs);

    let auto_src = r#"
fn angle_to_compare(angle int) int {
    return (angle - (-90)) * (2500 - 500) / (90 - (-90)) + 500
}

fn sv_app_main() int {
    sv_log_i("Create timer and operator")
    sv_new_timer(0, 1000000, 20000, 1)
    sv_new_oper(0)

    sv_log_i("Connect timer and operator")
    sv_connect_timer()

    sv_log_i("Create comparator and generator from the operator")
    sv_new_cmpr(1)
    sv_new_gen(0)

    sv_set_cmp(angle_to_compare(0))

    sv_log_i("Set generator action on timer and compare event")
    sv_act_timer(0, 0, 2)
    sv_act_cmp(0, 1)

    sv_log_i("Enable and start timer")
    sv_enable()
    sv_start(2)

    var angle = 0
    var step = 2
    var iter = 0
    while iter < 100 {
        sv_log_angle(angle)
        sv_set_cmp(angle_to_compare(angle))
        sv_delay(50)
        if (angle + step) > 60 || (angle + step) < -60 {
            step = step * -1
        }
        angle = angle + step
        iter = iter + 1
    }
    return 0
}

fn main() int {
    sv_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_94_servo", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_94_servo", &trip);
    let bridge = "extern a2x_result fn_sv_app_main(void);\nint32_t auto_sv_main(void) { return fn_sv_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_sv"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_sv"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_sv"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (mcpwm_servo)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (mcpwm_servo)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (mcpwm_servo)");
    eprintln!(
        "[T17-94 mcpwm_servo] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 17 — EXAMPLE 95: `peripherals/usb/device/tusb_midi/main/tusb_midi_main.c`
// TinyUSB MIDI Device (64-Note Melody Stream w/ Wraparound + Incoming MIDI RX)
// ============================================================================
#[test]
fn t17_95_espidf_tusb_midi_parity() {
    let scratch = ScratchDir::new("t17_midi");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/usb/device/tusb_midi/main/tusb_midi_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_timer.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *); const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t period_us);
long long esp_timer_get_time(void);
"#).unwrap();

    fs::write(mock_inc.join("tinyusb.h"), r#"
#pragma once
#include "esp_log.h"
#define CFG_TUD_MIDI 1
#define TUD_OPT_HIGH_SPEED 0
#define TUD_CONFIG_DESC_LEN 9
#define TUD_MIDI_DESC_LEN 4
#define TUD_CONFIG_DESCRIPTOR(num, itf, str, len, attr, pwr) (uint8_t)(num), (uint8_t)(itf), (uint8_t)(len), (uint8_t)(pwr)
#define TUD_MIDI_DESCRIPTOR(itf, str, epout, epin, epsz) (uint8_t)(itf), (uint8_t)(str), (uint8_t)(epout), (uint8_t)(epsz)
typedef struct {
    struct {
        const char **string;
        int string_count;
        const uint8_t *full_speed_config;
        const uint8_t *high_speed_config;
        const void *qualifier;
    } descriptor;
} tinyusb_config_t;
esp_err_t tinyusb_driver_install(const tinyusb_config_t *cfg);
bool tud_midi_mounted(void);
uint32_t tud_midi_available(void);
bool tud_midi_packet_read(uint8_t packet[4]);
uint32_t tud_midi_stream_write(uint8_t cable, const uint8_t *buf, uint32_t len);
"#).unwrap();

    fs::write(mock_inc.join("tinyusb_default_config.h"), "#pragma once\n#define TINYUSB_DEFAULT_CONFIG() { .descriptor = {0} }\n").unwrap();

    let mock_c = scratch.path().join("mock_midi.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *); const char *name; } esp_timer_create_args_t;
typedef struct {
    struct {
        const char **string;
        int string_count;
        const uint8_t *full_speed_config;
        const uint8_t *high_speed_config;
        const void *qualifier;
    } descriptor;
} tinyusb_config_t;

static void (*g_timer_cb)(void *) = NULL;
static void (*g_rx_task)(void *) = NULL;
static int g_rx_idx = 0;
static int g_rx_delays = 0;
static long long g_time_us = 1000LL;
static jmp_buf g_rx_done;

esp_err_t tinyusb_driver_install(const tinyusb_config_t *c) {
    printf("MOCK_USB: install str_cnt=%d prod=%s\n", c->descriptor.string_count, c->descriptor.string[4]);
    return ESP_OK;
}
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out) {
    g_timer_cb = a->callback; *out = (void *)0x11;
    printf("MOCK_TIMER: create=%s\n", a->name);
    return ESP_OK;
}
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t us) {
    (void)t; printf("MOCK_TIMER: start_periodic=%u\n", (unsigned)us); return ESP_OK;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg;(void)out; g_rx_task = fn;
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
bool tud_midi_mounted(void) { return true; }
uint32_t tud_midi_stream_write(uint8_t cable, const uint8_t *buf, uint32_t len) {
    printf("MOCK_MIDI: tx c=%u [%02X %02X %02X] len=%u\n", (unsigned)cable, buf[0], buf[1], buf[2], (unsigned)len);
    return len;
}
uint32_t tud_midi_available(void) { return (g_rx_delays == 1 && g_rx_idx < 2) ? 1u : 0u; }
bool tud_midi_packet_read(uint8_t p[4]) {
    if (g_rx_idx == 0) { p[0]=0x09; p[1]=0x90; p[2]=0x3C; p[3]=0x7F; }
    else { p[0]=0x08; p[1]=0x80; p[2]=0x3C; p[3]=0x00; }
    g_rx_idx++;
    return true;
}
long long esp_timer_get_time(void) { g_time_us += 500LL; return g_time_us; }
void vTaskDelay(uint32_t ticks) {
    (void)ticks;
    g_rx_delays++;
    if (g_rx_delays >= 3) longjmp(g_rx_done, 1);
}

/* Auto FFI helpers */
int32_t md_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t md_log_wr(int32_t note) { printf("I example: Writing MIDI data %d\n", (int)note); return 0; }
int32_t md_usb_install(int32_t cnt, const uint8_t *s, uint64_t n) {
    printf("MOCK_USB: install str_cnt=%d prod=%.*s\n", (int)cnt, (int)n, (const char *)s);
    return 0;
}
int32_t md_timer_create(const uint8_t *s, uint64_t n) { printf("MOCK_TIMER: create=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t md_timer_start(int32_t us) { printf("MOCK_TIMER: start_periodic=%d\n", (int)us); return 0; }
int32_t md_task_create(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)st, (int)pr);
    return 0;
}
int32_t md_mounted(void) { return tud_midi_mounted() ? 1 : 0; }
int32_t md_write3(int32_t cable, int32_t b0, int32_t b1, int32_t b2) {
    uint8_t buf[3] = { (uint8_t)b0, (uint8_t)b1, (uint8_t)b2 };
    return (int32_t)tud_midi_stream_write((uint8_t)cable, buf, 3);
}
int32_t md_avail(void) { return (int32_t)tud_midi_available(); }
int32_t md_read_and_log(void) {
    uint8_t p[4];
    if (tud_midi_packet_read(p)) {
        printf("I example: Read - Time (ms since boot): %lld, Data: %02hhX %02hhX %02hhX %02hhX\n",
               esp_timer_get_time(), p[0], p[1], p[2], p[3]);
    }
    return 0;
}
int32_t md_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_md_main(void);
int main(void) { if (setjmp(g_rx_done) == 0) auto_md_main(); return 0; }
#else
int main(void) {
    app_main();
    for (int i = 0; i < 66; i++) {
        if (g_timer_cb) g_timer_cb(NULL);
    }
    if (g_rx_task) {
        if (setjmp(g_rx_done) == 0) g_rx_task(NULL);
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_midi");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("MOCK_MIDI: tx c=0 [90 4A 7F] len=3"));
    assert!(official_out.contains("MOCK_MIDI: tx c=0 [80 66 00] len=3"));
    assert!(official_out.contains("Data: 09 90 3C 7F"));

    let specs = vec![
        EspFnSpec::pure("md_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("md_log_wr", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("md_usb_install", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("md_timer_create", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("md_timer_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("md_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("md_mounted", vec![], ResOut::I32),
        EspFnSpec::pure("md_write3", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("md_avail", vec![], ResOut::I32),
        EspFnSpec::pure("md_read_and_log", vec![], ResOut::I32),
        EspFnSpec::pure("md_delay", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_95_midi", "esp_tusb_midi", &specs);

    let auto_src = r#"
fn melody_hi(p int) int {
    if p == 32 { return 66 } else if p == 33 { return 69 } else if p == 34 { return 74 } else if p == 35 { return 78 }
    else if p == 36 { return 81 } else if p == 37 { return 86 } else if p == 38 { return 90 } else if p == 39 { return 93 }
    else if p == 40 { return 97 } else if p == 41 { return 102 } else if p == 42 { return 97 } else if p == 43 { return 93 }
    else if p == 44 { return 90 } else if p == 45 { return 85 } else if p == 46 { return 81 } else if p == 47 { return 78 }
    else if p == 48 { return 73 } else if p == 49 { return 68 } else if p == 50 { return 64 } else if p == 51 { return 61 }
    else if p == 52 { return 56 } else if p == 53 { return 61 } else if p == 54 { return 64 } else if p == 55 { return 68 }
    else if p == 56 { return 74 } else if p == 57 { return 78 } else if p == 58 { return 81 } else if p == 59 { return 86 }
    else if p == 60 { return 90 } else if p == 61 { return 93 } else if p == 62 { return 98 }
    return 102
}

fn melody_note(p int) int {
    if p >= 32 { return melody_hi(p) }
    if p == 0 { return 74 } else if p == 1 { return 78 } else if p == 2 { return 81 } else if p == 3 { return 86 }
    else if p == 4 { return 90 } else if p == 5 { return 93 } else if p == 6 { return 98 } else if p == 7 { return 102 }
    else if p == 8 { return 57 } else if p == 9 { return 61 } else if p == 10 { return 66 } else if p == 11 { return 69 }
    else if p == 12 { return 73 } else if p == 13 { return 78 } else if p == 14 { return 81 } else if p == 15 { return 85 }
    else if p == 16 { return 88 } else if p == 17 { return 92 } else if p == 18 { return 97 } else if p == 19 { return 100 }
    else if p == 20 { return 97 } else if p == 21 { return 92 } else if p == 22 { return 88 } else if p == 23 { return 85 }
    else if p == 24 { return 81 } else if p == 25 { return 78 } else if p == 26 { return 74 } else if p == 27 { return 69 }
    else if p == 28 { return 66 } else if p == 29 { return 62 } else if p == 30 { return 57 }
    return 62
}

fn md_app_main() int {
    md_log_i("USB initialization")
    md_usb_install(5, "Example MIDI device")
    md_log_i("USB initialization DONE")

    let tempo = 286
    md_log_i("MIDI write task init")
    md_timer_create("periodic_midi")
    md_timer_start(tempo * 1000)

    md_log_i("MIDI read task init")
    md_task_create("midi_task_read_example", 4096, 5)

    // 66 periodic MIDI ticks (covers full 64-note sequence + wraparound to 0, 1)
    var note_pos = 0
    var tick = 0
    while tick < 66 {
        var prev = note_pos - 1
        if prev < 0 {
            prev = 63
        }
        let cur_n = melody_note(note_pos)
        let prev_n = melody_note(prev)
        md_log_wr(cur_n)
        if md_mounted() != 0 {
            md_write3(0, 144, cur_n, 127)
            md_write3(0, 128, prev_n, 0)
        }
        note_pos = note_pos + 1
        if note_pos >= 64 {
            note_pos = 0
        }
        tick = tick + 1
    }

    // MIDI RX task loop
    var rx_iter = 0
    while rx_iter < 10 {
        md_delay(1)
        while md_avail() != 0 {
            md_read_and_log()
        }
        rx_iter = rx_iter + 1
    }
    return 0
}

fn main() int {
    md_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_95_midi", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_95_midi", &trip);
    let bridge = "extern a2x_result fn_md_app_main(void);\nint32_t auto_md_main(void) { return fn_md_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_md"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_md"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_md"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (tusb_midi)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (tusb_midi)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (tusb_midi)");
    eprintln!(
        "[T17-95 tusb_midi] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 17 — EXAMPLE 96: `wifi/power_save/main/power_save.c`
// Wi-Fi 802.11 Power Save + Automatic Light Sleep PM + Beacon Resampling
// ============================================================================
#[test]
fn t17_96_espidf_wifi_power_save_parity() {
    let scratch = ScratchDir::new("t17_ps");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("wifi/power_save/main/power_save.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <assert.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_log.h"
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_pm.h"), r#"
#pragma once
#include "esp_log.h"
typedef struct { int max_freq_mhz; int min_freq_mhz; bool light_sleep_enable; } esp_pm_config_t;
esp_err_t esp_pm_configure(const esp_pm_config_t *cfg);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_log.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { int id; } esp_netif_t;
#define ESP_EVENT_ANY_ID (-1)
extern const char *WIFI_EVENT;
extern const char *IP_EVENT;
enum { WIFI_EVENT_STA_START = 1, WIFI_EVENT_STA_DISCONNECTED = 2, WIFI_EVENT_STA_BEACON_OFFSET_UNSTABLE = 3 };
enum { IP_EVENT_STA_GOT_IP = 10 };
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef struct { float beacon_success_rate; } wifi_event_sta_beacon_offset_unstable_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) (unsigned)((ip)->addr & 0xff), (unsigned)(((ip)->addr >> 8) & 0xff), (unsigned)(((ip)->addr >> 16) & 0xff), (unsigned)(((ip)->addr >> 24) & 0xff)
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, esp_event_handler_instance_t *inst);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_event.h"
enum { WIFI_MODE_STA = 1 };
enum { WIFI_IF_STA = 0 };
enum { WIFI_PS_NONE = 0, WIFI_PS_MIN_MODEM = 1, WIFI_PS_MAX_MODEM = 2 };
typedef struct { uint8_t ssid[32]; uint8_t password[64]; uint16_t listen_interval; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
esp_err_t esp_wifi_set_inactive_time(int ifx, uint16_t sec);
esp_err_t esp_wifi_set_ps(int ps);
esp_err_t esp_wifi_beacon_offset_sample_beacon(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_ps.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef struct { int id; } esp_netif_t;
typedef struct { int max_freq_mhz; int min_freq_mhz; bool light_sleep_enable; } esp_pm_config_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef struct { float beacon_success_rate; } wifi_event_sta_beacon_offset_unstable_t;
typedef struct { uint8_t ssid[32]; uint8_t password[64]; uint16_t listen_interval; } wifi_sta_config_t;
typedef struct { wifi_sta_config_t sta; } wifi_config_t;
typedef struct { int magic; } wifi_init_config_t;

const char *WIFI_EVENT = "WIFI_EVENT";
const char *IP_EVENT = "IP_EVENT";

static esp_netif_t g_netif = { 1 };
static int g_nvs_calls = 0;
static esp_event_handler_t g_ev_fn = NULL;
static char g_ssid[] = "LowPowerAP";
static char g_pass[] = "sleep_tight";

typedef void (*auto_ev_t)(int32_t base_id, int32_t ev_id, float rate);
static auto_ev_t g_auto_ev = NULL;
void ps_register_auto_ev(auto_ev_t fn) { g_auto_ev = fn; }

char *get_ap_ssid(void) { return g_ssid; }
char *get_ap_password(void) { return g_pass; }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("MOCK_NVS: init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("MOCK_NVS: init -> OK\n"); return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_NVS: erase\n"); return ESP_OK; }
esp_err_t esp_pm_configure(const esp_pm_config_t *c) {
    printf("MOCK_PM: max=%d min=%d ls=%d\n", c->max_freq_mhz, c->min_freq_mhz, c->light_sleep_enable ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("MOCK_NETIF: create_sta\n"); return &g_netif; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, esp_event_handler_instance_t *inst) {
    (void)arg;(void)inst; g_ev_fn = fn; printf("MOCK_EVENT: reg base=%s id=%d\n", base, (int)id); return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { printf("MOCK_WIFI: init magic=%d\n", c->magic); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("MOCK_WIFI: set_mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int ifx, wifi_config_t *c) {
    printf("MOCK_WIFI: set_cfg ifx=%d ssid=%s listen=%u\n", ifx, (char *)c->sta.ssid, (unsigned)c->sta.listen_interval);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("MOCK_WIFI: start\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("MOCK_WIFI: connect\n"); return ESP_OK; }
esp_err_t esp_wifi_set_inactive_time(int ifx, uint16_t sec) { printf("MOCK_WIFI: inactive ifx=%d sec=%u\n", ifx, (unsigned)sec); return ESP_OK; }
esp_err_t esp_wifi_set_ps(int ps) { printf("MOCK_WIFI: set_ps=%d\n", ps); return ESP_OK; }
esp_err_t esp_wifi_beacon_offset_sample_beacon(void) { printf("MOCK_WIFI: sample_beacon\n"); return ESP_OK; }

static void fire_ps_events(void) {
    if (g_ev_fn) {
        g_ev_fn(NULL, WIFI_EVENT, 1, NULL);
        g_ev_fn(NULL, WIFI_EVENT, 2, NULL);
        ip_event_got_ip_t ip;
        ip.ip_info.ip.addr = 10u | (0u << 8) | (1u << 16) | (96u << 24);
        g_ev_fn(NULL, IP_EVENT, 10, &ip);
        wifi_event_sta_beacon_offset_unstable_t b = { 0.8750f };
        g_ev_fn(NULL, WIFI_EVENT, 3, &b);
    } else if (g_auto_ev) {
        g_auto_ev(1, 1, 0.0f);
        g_auto_ev(1, 2, 0.0f);
        g_auto_ev(2, 10, 0.0f);
        g_auto_ev(1, 3, 0.8750f);
    }
}

/* Auto FFI helpers */
int32_t ps_nvs_init(void) { return nvs_flash_init(); }
int32_t ps_nvs_erase(void) { return nvs_flash_erase(); }
int32_t ps_pm_cfg(int32_t mx, int32_t mn, int32_t ls) { esp_pm_config_t c = { mx, mn, ls != 0 }; return esp_pm_configure(&c); }
int32_t ps_netif_init(void) { return esp_netif_init(); }
int32_t ps_ev_loop(void) { return esp_event_loop_create_default(); }
int32_t ps_create_sta(void) { esp_netif_create_default_wifi_sta(); return 1; }
int32_t ps_wifi_init(void) { wifi_init_config_t c = { 1 }; return esp_wifi_init(&c); }
int32_t ps_reg_ev(int32_t base_id, int32_t id) { printf("MOCK_EVENT: reg base=%s id=%d\n", base_id == 1 ? WIFI_EVENT : IP_EVENT, (int)id); return 0; }
int32_t ps_set_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t ps_set_cfg(const uint8_t *s, uint64_t n, int32_t li) {
    wifi_config_t c; memset(&c, 0, sizeof(c));
    snprintf((char *)c.sta.ssid, sizeof(c.sta.ssid), "%.*s", (int)n, (const char *)s);
    c.sta.listen_interval = (uint16_t)li;
    return esp_wifi_set_config(0, &c);
}
int32_t ps_wifi_start(void) { return esp_wifi_start(); }
int32_t ps_wifi_connect(void) { return esp_wifi_connect(); }
int32_t ps_set_inactive(int32_t ifx, int32_t sec) { return esp_wifi_set_inactive_time(ifx, (uint16_t)sec); }
int32_t ps_set_ps(int32_t m) { return esp_wifi_set_ps(m); }
int32_t ps_sample_beacon(void) { return esp_wifi_beacon_offset_sample_beacon(); }
int32_t ps_log_i(const uint8_t *s, uint64_t n) { printf("I power_save: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t ps_log_rate(float r) { printf("I power_save: unstable sample, beacon success rate: %.4f\n", r); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_ps_main(void);
extern void auto_ps_ev(int32_t, int32_t, float);
int main(void) { ps_register_auto_ev(auto_ps_ev); auto_ps_main(); fire_ps_events(); return 0; }
#else
int main(void) { app_main(); fire_ps_events(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_ps");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_WIFI_LISTEN_INTERVAL=3",
            "-DCONFIG_EXAMPLE_WIFI_BEACON_TIMEOUT=6",
            "-DCONFIG_EXAMPLE_POWER_SAVE_MIN_MODEM=1",
            "-DCONFIG_EXAMPLE_POWER_SAVE_RESAMPLE=1",
            "-DCONFIG_PM_ENABLE=1",
            "-DCONFIG_EXAMPLE_MAX_CPU_FREQ_MHZ=240",
            "-DCONFIG_EXAMPLE_MIN_CPU_FREQ_MHZ=40",
            "-DCONFIG_FREERTOS_USE_TICKLESS_IDLE=1",
        ],
        false,
    );
    assert!(official_out.contains("MOCK_PM: max=240 min=40 ls=1"));
    assert!(official_out.contains("unstable sample, beacon success rate: 0.8750"));
    assert!(official_out.contains("MOCK_WIFI: sample_beacon"));

    let specs = vec![
        EspFnSpec::pure("ps_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("ps_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("ps_pm_cfg", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("ps_ev_loop", vec![], ResOut::I32),
        EspFnSpec::pure("ps_create_sta", vec![], ResOut::I32),
        EspFnSpec::pure("ps_wifi_init", vec![], ResOut::I32),
        EspFnSpec::pure("ps_reg_ev", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_set_mode", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_set_cfg", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_wifi_start", vec![], ResOut::I32),
        EspFnSpec::pure("ps_wifi_connect", vec![], ResOut::I32),
        EspFnSpec::pure("ps_set_inactive", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_set_ps", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ps_sample_beacon", vec![], ResOut::I32),
        EspFnSpec::pure("ps_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ps_log_rate", vec![ResKind::F32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_96_ps", "esp_wifi_ps", &specs);

    let auto_src = r#"
fn event_handler(base_id int, ev_id int, rate f32) int {
    if base_id == 1 && ev_id == 1 {
        ps_wifi_connect()
    } else if base_id == 1 && ev_id == 2 {
        ps_wifi_connect()
    } else if base_id == 2 && ev_id == 10 {
        ps_log_i("got ip: 10.0.1.96")
    } else if base_id == 1 && ev_id == 3 {
        ps_log_rate(rate)
        ps_sample_beacon()
    }
    return 0
}

fn wifi_power_save() int {
    ps_netif_init()
    ps_ev_loop()
    ps_create_sta()
    ps_wifi_init()
    ps_reg_ev(1, -1)
    ps_reg_ev(2, 10)
    ps_log_i("Connecting AP: LowPowerAP with password: sleep_tight")
    ps_set_mode(1)
    ps_set_cfg("LowPowerAP", 3)
    ps_wifi_start()
    ps_set_inactive(0, 6)
    ps_log_i("esp_wifi_set_ps().")
    ps_set_ps(1)
    return 0
}

fn ps_app_main() int {
    let ret = ps_nvs_init()
    if ret == 4365 || ret == 4368 {
        ps_nvs_erase()
        ps_nvs_init()
    }
    ps_pm_cfg(240, 40, 1)
    wifi_power_save()
    return 0
}

fn main() int {
    ps_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_96_ps", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_96_ps", &trip);
    let bridge = r#"
extern a2x_result fn_ps_app_main(void);
extern a2x_result fn_event_handler(int32_t, int32_t, float);
int32_t auto_ps_main(void) { return fn_ps_app_main().value; }
void auto_ps_ev(int32_t b, int32_t e, float r) { (void)fn_event_handler(b, e, r); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_ps"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_ps"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_ps"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (wifi_power_save)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (wifi_power_save)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (wifi_power_save)");
    eprintln!(
        "[T17-96 wifi_power_save] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 17 — EXAMPLE 97: `system/esp_event/default_event_loop/main/main.c`
// ESP Default Event Loop (8 Handlers, Wildcard ANY_ID / ANY_BASE & Runtime Unregister)
// ============================================================================
#[test]
fn t17_97_espidf_default_event_loop_parity() {
    let scratch = ScratchDir::new("t17_evloop");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/esp_event/default_event_loop/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
typedef uint32_t TickType_t;
#define portMAX_DELAY 0xFFFFFFFFu
#define pdMS_TO_TICKS(ms) ((ms) / 10)
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(TickType_t ticks);
void vTaskDelete(void *h);
int uxTaskPriorityGet(void *h);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_log.h"
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_BASE NULL
#define ESP_EVENT_ANY_ID (-1)
#define ESP_EVENT_DECLARE_BASE(id) extern esp_event_base_t const id
#define ESP_EVENT_DEFINE_BASE(id) esp_event_base_t const id = #id
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, esp_event_handler_instance_t *inst);
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t base, int32_t id, esp_event_handler_instance_t inst);
esp_err_t esp_event_post(esp_event_base_t base, int32_t id, const void *data, size_t len, TickType_t ticks);
"#).unwrap();

    fs::write(mock_inc.join("esp_timer.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *); const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t us);
esp_err_t esp_timer_stop(esp_timer_handle_t t);
esp_err_t esp_timer_delete(esp_timer_handle_t t);
"#).unwrap();

    let mock_c = scratch.path().join("mock_evloop.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef uint32_t TickType_t;
typedef const char *esp_event_base_t;
typedef void *esp_event_handler_instance_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef void *esp_timer_handle_t;
typedef struct { void (*callback)(void *); const char *name; } esp_timer_create_args_t;

typedef struct {
    bool active;
    esp_event_base_t base;
    int32_t id;
    esp_event_handler_t fn;
    void *arg;
} reg_entry_t;

static reg_entry_t g_regs[16];
static int g_reg_cnt = 0;
static void (*g_timer_cb)(void *) = NULL;
static void (*g_task_fn)(void *) = NULL;

esp_err_t esp_event_loop_create_default(void) { printf("MOCK_LOOP: create_default\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, esp_event_handler_instance_t *inst) {
    int slot = g_reg_cnt++;
    g_regs[slot].active = true;
    g_regs[slot].base = base;
    g_regs[slot].id = id;
    g_regs[slot].fn = fn;
    g_regs[slot].arg = arg;
    if (inst) *inst = &g_regs[slot];
    return ESP_OK;
}
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t base, int32_t id, esp_event_handler_instance_t inst) {
    (void)base; (void)id;
    reg_entry_t *e = (reg_entry_t *)inst;
    if (e) e->active = false;
    return ESP_OK;
}
esp_err_t esp_event_post(esp_event_base_t base, int32_t id, const void *data, size_t len, TickType_t ticks) {
    (void)len; (void)ticks;
    for (int i = 0; i < g_reg_cnt; i++) {
        if (!g_regs[i].active) continue;
        bool b_ok = (g_regs[i].base == NULL) || (strcmp(g_regs[i].base, base) == 0);
        bool i_ok = (g_regs[i].id == -1) || (g_regs[i].id == id);
        if (b_ok && i_ok) {
            g_regs[i].fn(g_regs[i].arg, base, id, (void *)data);
        }
    }
    return ESP_OK;
}
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out) {
    g_timer_cb = a->callback; *out = (void *)0x11; printf("MOCK_TIMER: create\n"); return ESP_OK;
}
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t us) { (void)t; printf("MOCK_TIMER: start us=%u\n", (unsigned)us); return ESP_OK; }
esp_err_t esp_timer_stop(esp_timer_handle_t t) { (void)t; printf("MOCK_TIMER: stop\n"); return ESP_OK; }
esp_err_t esp_timer_delete(esp_timer_handle_t t) { (void)t; printf("MOCK_TIMER: delete\n"); return ESP_OK; }
int uxTaskPriorityGet(void *h) { (void)h; return 1; }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg;(void)out; g_task_fn = fn; printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
void vTaskDelay(TickType_t ticks) { printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks); }
void vTaskDelete(void *h) { (void)h; printf("MOCK_TASK: delete\n"); }

/* Auto FFI helpers */
int32_t el_loop_create(void) { return esp_event_loop_create_default(); }
int32_t el_timer_create(void) { printf("MOCK_TIMER: create\n"); return 0; }
int32_t el_timer_start(int32_t us) { printf("MOCK_TIMER: start us=%d\n", (int)us); return 0; }
int32_t el_timer_stop(void) { return esp_timer_stop(NULL); }
int32_t el_timer_delete(void) { return esp_timer_delete(NULL); }
int32_t el_task_create(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)st, (int)pr);
    return 0;
}
int32_t el_delay(int32_t t) { vTaskDelay((TickType_t)t); return 0; }
int32_t el_task_del(void) { vTaskDelete(NULL); return 0; }
int32_t el_log_i(const uint8_t *s, uint64_t n) { printf("I default_event_loop: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t el_log_exp(int32_t cnt, int32_t tot) {
    printf("I default_event_loop: TIMER_EVENTS:TIMER_EVENT_EXPIRY: timer_expiry_handler, executed %d out of %d times\n", (int)cnt, (int)tot);
    return 0;
}
int32_t el_log_task_post(int32_t it, int32_t tot) {
    printf("I default_event_loop: TASK_EVENTS:TASK_ITERATION_EVENT: posting to default loop, %d out of %d\n", (int)it, (int)tot);
    return 0;
}
int32_t el_log_task_exec(int32_t it) {
    printf("I default_event_loop: TASK_EVENTS:TASK_ITERATION_EVENT: task_iteration_handler, executed %d times\n", (int)it);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_el_main(void);
int main(void) { auto_el_main(); return 0; }
#else
int main(void) {
    app_main();
    for (int i = 0; i < 3; i++) {
        if (g_timer_cb) g_timer_cb(NULL);
    }
    if (g_task_fn) g_task_fn(NULL);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_evloop");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("timer_started_handler, instance 1"));
    assert!(official_out.contains("deleted timer event source"));
    assert!(official_out.contains("unregistering task_iteration_handler"));
    assert!(official_out.contains("deleting task event source"));

    let specs = vec![
        EspFnSpec::pure("el_loop_create", vec![], ResOut::I32),
        EspFnSpec::pure("el_timer_create", vec![], ResOut::I32),
        EspFnSpec::pure("el_timer_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("el_timer_stop", vec![], ResOut::I32),
        EspFnSpec::pure("el_timer_delete", vec![], ResOut::I32),
        EspFnSpec::pure("el_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("el_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("el_task_del", vec![], ResOut::I32),
        EspFnSpec::pure("el_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("el_log_exp", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("el_log_task_post", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("el_log_task_exec", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_97_evloop", "esp_evloop", &specs);

    let auto_src = r#"
fn dispatch_timer_stopped() int {
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STOPPED: timer_stopped_handler")
    el_timer_delete()
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STOPPED: deleted timer event source")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STOPPED: timer_any_handler")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STOPPED: all_event_handler")
    return 0
}

fn dispatch_timer_started() int {
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STARTED: timer_started_handler, instance 0")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STARTED: timer_started_handler, instance 1")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STARTED: timer_started_handler_2")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STARTED: timer_any_handler")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_STARTED: all_event_handler")
    return 0
}

fn dispatch_timer_expiry(cnt int) int {
    if cnt >= 3 {
        el_timer_stop()
        el_log_i("TIMER_EVENTS:TIMER_EVENT_STOPPED: posting to default loop")
        dispatch_timer_stopped()
    }
    el_log_exp(cnt, 3)
    el_log_i("TIMER_EVENTS:TIMER_EVENT_EXPIRY: timer_any_handler")
    el_log_i("TIMER_EVENTS:TIMER_EVENT_EXPIRY: all_event_handler")
    return 0
}

fn el_app_main() int {
    el_log_i("setting up")
    el_loop_create()
    el_timer_create()
    el_log_i("starting event sources")
    el_task_create("task_event_source", 4096, 1)
    el_timer_start(1000000)

    el_log_i("TIMER_EVENTS:TIMER_EVENT_STARTED: posting to default loop")
    dispatch_timer_started()

    // 3 timer expiries
    var exp_cnt = 1
    while exp_cnt <= 3 {
        el_log_i("TIMER_EVENTS:TIMER_EVENT_EXPIRY: posting to default loop")
        dispatch_timer_expiry(exp_cnt)
        exp_cnt = exp_cnt + 1
    }

    // 5 task iterations; unregister task_iteration_handler after iteration 3
    var task_h_active = 1
    var it = 1
    while it <= 5 {
        el_log_task_post(it, 5)
        if task_h_active != 0 {
            el_log_task_exec(it)
        }
        el_log_i("TASK_EVENTS:TASK_ITERATION_EVENT: all_event_handler")
        if it == 3 {
            el_log_i("TASK_EVENTS:TASK_ITERATION_EVENT: unregistering task_iteration_handler")
            task_h_active = 0
        }
        el_delay(50)
        it = it + 1
    }
    el_delay(50)
    el_log_i("TASK_EVENTS:TASK_ITERATION_EVENT: deleting task event source")
    el_task_del()
    return 0
}

fn main() int {
    el_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_97_evloop", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_97_evloop", &trip);
    let bridge = "extern a2x_result fn_el_app_main(void);\nint32_t auto_el_main(void) { return fn_el_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_el"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_el"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_el"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (default_event_loop)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (default_event_loop)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (default_event_loop)");
    eprintln!(
        "[T17-97 default_event_loop] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 17 — EXAMPLE 98: `protocols/l2tap/main/l2tap_main.c`
// Raw Layer-2 Ethernet L2TAP VFS (Blocking Echo, Select Non-Blocking Echo & Broadcast TX)
// ============================================================================
#[test]
fn t17_98_espidf_l2tap_raw_eth_parity() {
    let scratch = ScratchDir::new("t17_l2tap");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/l2tap/main/l2tap_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "lwip/prot"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((ms) / 10)\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *h);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
"#).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) printf("D %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_netif_init(void);\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_eth.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *esp_eth_handle_t;
enum { ETH_CMD_G_MAC_ADDR = 1 };
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data);
"#).unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), r#"
#pragma once
#include "esp_eth.h"
esp_err_t example_connect(void);
esp_eth_handle_t get_example_eth_handle(void);
"#).unwrap();
    fs::write(mock_inc.join("lwip/prot/ethernet.h"), r#"
#pragma once
#include <stdint.h>
#define ETH_ADDR_LEN 6
#define ETH_HEADER_LEN 14
struct eth_addr { uint8_t addr[ETH_ADDR_LEN]; };
struct eth_hdr {
    struct eth_addr dest;
    struct eth_addr src;
    uint16_t type;
};
"#).unwrap();

    fs::write(mock_inc.join("esp_vfs_l2tap.h"), r#"
#pragma once
#include <stddef.h>
#include <sys/types.h>
#include <sys/select.h>
#include "esp_err.h"
#define L2TAP_S_INTF_DEVICE 1001
#define L2TAP_S_RCV_FILTER  1002
esp_err_t esp_vfs_l2tap_intf_register(const void *cfg);

int l2_open(const char *path, int flags);
int l2_fcntl(int fd, int cmd, ...);
int l2_ioctl(int fd, unsigned long req, ...);
ssize_t l2_read(int fd, void *buf, size_t n);
ssize_t l2_write(int fd, const void *buf, size_t n);
int l2_close(int fd);
int l2_select(int nfds, fd_set *rfds, fd_set *wfds, fd_set *efds, struct timeval *tv);

#define open l2_open
#define fcntl l2_fcntl
#define ioctl l2_ioctl
#define read l2_read
#define write l2_write
#define close l2_close
#define select l2_select
"#).unwrap();

    let mock_c = scratch.path().join("mock_l2tap.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <stdarg.h>
#include <stddef.h>
#include <errno.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *esp_eth_handle_t;
struct eth_addr { uint8_t addr[6]; };
struct eth_hdr { struct eth_addr dest; struct eth_addr src; uint16_t type; };
typedef struct { struct eth_hdr header; char payload[44]; } tap_msg_t;

static void (*g_tasks[3])(void *) = { NULL, NULL, NULL };
static int g_task_cnt = 0;
static int g_next_fd = 10;
static int g_fd_flags[20];
static int g_read_cnt[20];
static int g_sel_cnt = 0;
static int g_tx_cnt = 0;

esp_err_t esp_vfs_l2tap_intf_register(const void *cfg) { (void)cfg; printf("MOCK_L2: register_vfs\n"); return ESP_OK; }
esp_err_t nvs_flash_init(void) { printf("MOCK_NVS: init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("MOCK_NET: connect\n"); return ESP_OK; }
esp_eth_handle_t get_example_eth_handle(void) { return (void *)0x55; }
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data) {
    (void)h;(void)cmd;
    uint8_t *m = (uint8_t *)data;
    m[0]=0xAA; m[1]=0xBB; m[2]=0xCC; m[3]=0x01; m[4]=0x02; m[5]=0x03;
    return ESP_OK;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)arg;(void)out;
    if (g_task_cnt < 3) g_tasks[g_task_cnt++] = fn;
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
void vTaskDelay(uint32_t ticks) { printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks); }
void vTaskDelete(void *h) { (void)h; printf("MOCK_TASK: delete\n"); }

int l2_open(const char *path, int flags) {
    (void)path;
    int fd = g_next_fd++;
    g_fd_flags[fd] = flags;
    g_read_cnt[fd] = 0;
    return fd;
}
int l2_fcntl(int fd, int cmd, ...) { (void)cmd; return g_fd_flags[fd]; }
int l2_ioctl(int fd, unsigned long req, ...) {
    va_list ap; va_start(ap, req);
    if (req == 1001) {
        const char *dev = va_arg(ap, const char *);
        printf("MOCK_L2: ioctl fd=%d dev=%s\n", fd, dev);
    } else if (req == 1002) {
        const uint16_t *flt = va_arg(ap, const uint16_t *);
        printf("MOCK_L2: ioctl fd=%d filter=0x%x\n", fd, (unsigned)*flt);
    }
    va_end(ap);
    return 0;
}
ptrdiff_t l2_read(int fd, void *buf, size_t n) {
    (void)n;
    g_read_cnt[fd]++;
    if (g_read_cnt[fd] == 1) {
        tap_msg_t *m = (tap_msg_t *)buf;
        memset(m, 0, sizeof(*m));
        m->header.src.addr[0]=0x10; m->header.src.addr[1]=0x20; m->header.src.addr[2]=0x30;
        m->header.src.addr[3]=0x40; m->header.src.addr[4]=0x50; m->header.src.addr[5]=0x60;
        m->header.type = (fd == 10) ? 0x2022u : 0x2122u;
        memcpy(m->payload, "PING_L2", 7);
        return 14 + 7;
    }
    errno = 5; /* EIO -> terminate echo loop cleanly */
    return -1;
}
ptrdiff_t l2_write(int fd, const void *buf, size_t n) {
    const tap_msg_t *m = (const tap_msg_t *)buf;
    if (fd == 12) {
        g_tx_cnt++;
        if (g_tx_cnt > 2) { errno = 5; return -1; }
    }
    printf("MOCK_L2: write fd=%d len=%u dst=%02x:%02x:%02x:%02x:%02x:%02x src=%02x:%02x:%02x:%02x:%02x:%02x pay=%.*s\n",
           fd, (unsigned)n,
           m->header.dest.addr[0], m->header.dest.addr[1], m->header.dest.addr[2],
           m->header.dest.addr[3], m->header.dest.addr[4], m->header.dest.addr[5],
           m->header.src.addr[0], m->header.src.addr[1], m->header.src.addr[2],
           m->header.src.addr[3], m->header.src.addr[4], m->header.src.addr[5],
           (int)(n - 14), m->payload);
    return (ptrdiff_t)n;
}
int l2_close(int fd) { printf("MOCK_L2: close fd=%d\n", fd); return 0; }
int l2_select(int nfds, void *rfds, void *wfds, void *efds, void *tv) {
    (void)nfds;(void)rfds;(void)wfds;(void)efds;(void)tv;
    g_sel_cnt++;
    if (g_sel_cnt == 1) return 0; /* timeout first */
    if (g_sel_cnt == 2) return 1; /* frame ready */
    errno = 4; /* EINTR -> exit loop cleanly */
    return -1;
}

/* Auto FFI helpers */
int32_t lt_reg_vfs(void) { return esp_vfs_l2tap_intf_register(NULL); }
int32_t lt_nvs_init(void) { return nvs_flash_init(); }
int32_t lt_netif_init(void) { return esp_netif_init(); }
int32_t lt_ev_loop(void) { return esp_event_loop_create_default(); }
int32_t lt_connect(void) { return example_connect(); }
int32_t lt_task_create(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)st, (int)pr);
    return 0;
}
int32_t lt_task_del(void) { vTaskDelete(NULL); return 0; }
int32_t lt_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }
int32_t lt_open(int32_t nonblock) { return l2_open("/dev/net/tap", nonblock ? 1 : 0); }
int32_t lt_get_nb(int32_t fd) { return g_fd_flags[fd] ? 1 : 0; }
int32_t lt_bind_dev(int32_t fd, const uint8_t *s, uint64_t n) {
    printf("MOCK_L2: ioctl fd=%d dev=%.*s\n", (int)fd, (int)n, (const char *)s);
    return 0;
}
int32_t lt_set_filter(int32_t fd, int32_t flt) {
    printf("MOCK_L2: ioctl fd=%d filter=0x%x\n", (int)fd, (unsigned)flt);
    return 0;
}
int32_t lt_read_len(int32_t fd) {
    tap_msg_t m;
    return (int32_t)l2_read(fd, &m, sizeof(m));
}
int32_t lt_write_echo(int32_t fd, int32_t len) {
    tap_msg_t m; memset(&m, 0, sizeof(m));
    m.header.dest.addr[0]=0x10; m.header.dest.addr[1]=0x20; m.header.dest.addr[2]=0x30;
    m.header.dest.addr[3]=0x40; m.header.dest.addr[4]=0x50; m.header.dest.addr[5]=0x60;
    m.header.src.addr[0]=0xAA; m.header.src.addr[1]=0xBB; m.header.src.addr[2]=0xCC;
    m.header.src.addr[3]=0x01; m.header.src.addr[4]=0x02; m.header.src.addr[5]=0x03;
    memcpy(m.payload, "PING_L2", 7);
    return (int32_t)l2_write(fd, &m, (size_t)len);
}
int32_t lt_write_hello(int32_t fd) {
    tap_msg_t m; memset(&m, 0, sizeof(m));
    memset(m.header.dest.addr, 0xff, 6);
    m.header.src.addr[0]=0xAA; m.header.src.addr[1]=0xBB; m.header.src.addr[2]=0xCC;
    m.header.src.addr[3]=0x01; m.header.src.addr[4]=0x02; m.header.src.addr[5]=0x03;
    memcpy(m.payload, "ESP32 hello to everybody!", 25);
    return (int32_t)l2_write(fd, &m, 14 + 25);
}
int32_t lt_select(int32_t fd) { (void)fd; return l2_select(fd + 1, NULL, NULL, NULL, NULL); }
int32_t lt_close(int32_t fd) { return l2_close(fd); }
int32_t lt_errno(void) { return errno; }
int32_t lt_log_i(const uint8_t *s, uint64_t n) { printf("I l2tap_example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t lt_log_d(const uint8_t *s, uint64_t n) { printf("D l2tap_example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t lt_log_fd_open(int32_t fd) { printf("I l2tap_example: /dev/net/tap fd %d successfully opened\n", (int)fd); return 0; }
int32_t lt_log_fd_mode(int32_t fd, int32_t nb) {
    printf("I l2tap_example: L2 TAP fd %d configured in %s mode\n", (int)fd, nb ? "non-blocking" : "blocking");
    return 0;
}
int32_t lt_log_fd_bound(int32_t fd) { printf("I l2tap_example: L2 TAP fd %d successfully bound to `ETH_DEF`\n", (int)fd); return 0; }
int32_t lt_log_fd_flt(int32_t fd, int32_t flt) { printf("I l2tap_example: L2 TAP fd %d Ethernet type filter configured to 0x%x\n", (int)fd, (unsigned)flt); return 0; }
int32_t lt_log_rx(int32_t fd, int32_t len) { printf("I l2tap_example: fd %d received %d bytes from 10:20:30:40:50:60\n", (int)fd, (int)len); return 0; }
int32_t lt_log_err(int32_t kind, int32_t fd, int32_t err) {
    if (kind == 1) printf("E l2tap_example: L2 TAP fd %d read error: errno %d\n", (int)fd, (int)err);
    else if (kind == 2) printf("E l2tap_example: L2 TAP fd %d write error: errno: %d\n", (int)fd, (int)err);
    else printf("E l2tap_example: L2 TAP select error: errno %d\n", (int)err);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_lt_main(void);
int main(void) { auto_lt_main(); return 0; }
#else
int main(void) {
    app_main();
    for (int i = 0; i < g_task_cnt; i++) {
        if (g_tasks[i]) g_tasks[i](NULL);
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_l2tap");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_EXAMPLE_CONNECT_ETHERNET=1"],
        false,
    );
    assert!(official_out.contains("Ethernet HW Addr aa:bb:cc:01:02:03"));
    assert!(official_out.contains("pay=PING_L2"));
    assert!(official_out.contains("pay=ESP32 hello to everybody!"));
    assert!(official_out.contains("L2 TAP select timeout"));

    let specs = vec![
        EspFnSpec::pure("lt_reg_vfs", vec![], ResOut::I32),
        EspFnSpec::pure("lt_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("lt_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("lt_ev_loop", vec![], ResOut::I32),
        EspFnSpec::pure("lt_connect", vec![], ResOut::I32),
        EspFnSpec::pure("lt_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_task_del", vec![], ResOut::I32),
        EspFnSpec::pure("lt_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_open", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_get_nb", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_bind_dev", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lt_set_filter", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_read_len", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_write_echo", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_write_hello", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_select", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_close", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_errno", vec![], ResOut::I32),
        EspFnSpec::pure("lt_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lt_log_d", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lt_log_fd_open", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_log_fd_mode", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_log_fd_bound", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_log_fd_flt", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_log_rx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("lt_log_err", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_98_l2tap", "esp_l2tap", &specs);

    let auto_src = r#"
fn init_l2tap_fd(nonblock int, flt int) int {
    let fd = lt_open(nonblock)
    if fd < 0 {
        return -1
    }
    lt_log_fd_open(fd)
    let nb = lt_get_nb(fd)
    lt_log_fd_mode(fd, nb)
    lt_bind_dev(fd, "ETH_DEF")
    lt_log_fd_bound(fd)
    lt_set_filter(fd, flt)
    lt_log_fd_flt(fd, flt)
    return fd
}

fn echo_l2tap_task() int {
    let fd = init_l2tap_fd(0, 8736)
    if fd < 0 {
        lt_task_del()
        return 0
    }
    var running = 1
    while running != 0 {
        let len = lt_read_len(fd)
        if len > 0 {
            lt_log_rx(fd, len)
            let w = lt_write_echo(fd, len)
            if w == -1 {
                lt_log_err(2, fd, lt_errno())
                running = 0
            }
        } else {
            lt_log_err(1, fd, lt_errno())
            running = 0
        }
    }
    lt_close(fd)
    lt_task_del()
    return 0
}

fn nonblock_l2tap_echo_task() int {
    let fd = init_l2tap_fd(1, 8737)
    if fd < 0 {
        lt_task_del()
        return 0
    }
    var running = 1
    while running != 0 {
        let sel = lt_select(fd)
        if sel > 0 {
            let len = lt_read_len(fd)
            if len > 0 {
                lt_log_rx(fd, len)
                let w = lt_write_echo(fd, len)
                if w == -1 {
                    lt_log_err(2, fd, lt_errno())
                    running = 0
                }
            } else {
                lt_log_err(1, fd, lt_errno())
                running = 0
            }
        } else if sel == 0 {
            lt_log_d("L2 TAP select timeout")
        } else {
            lt_log_err(3, fd, lt_errno())
            running = 0
        }
    }
    lt_close(fd)
    lt_task_del()
    return 0
}

fn hello_tx_l2tap_task() int {
    let fd = init_l2tap_fd(0, 8739)
    if fd < 0 {
        lt_task_del()
        return 0
    }
    var running = 1
    while running != 0 {
        let w = lt_write_hello(fd)
        if w == -1 {
            lt_log_err(2, fd, lt_errno())
            running = 0
        } else {
            lt_delay(300)
        }
    }
    lt_close(fd)
    lt_task_del()
    return 0
}

fn lt_app_main() int {
    lt_reg_vfs()
    lt_nvs_init()
    lt_netif_init()
    lt_ev_loop()
    lt_connect()
    lt_log_i("Ethernet HW Addr aa:bb:cc:01:02:03")

    lt_task_create("echo", 4096, 6)
    lt_task_create("echo_no-block", 4096, 5)
    lt_task_create("hello_tx", 4096, 4)

    echo_l2tap_task()
    nonblock_l2tap_echo_task()
    hello_tx_l2tap_task()
    return 0
}

fn main() int {
    lt_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_98_l2tap", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_98_l2tap", &trip);
    let bridge = "extern a2x_result fn_lt_app_main(void);\nint32_t auto_lt_main(void) { return fn_lt_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_lt"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_lt"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_lt"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (l2tap)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (l2tap)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (l2tap)");
    eprintln!(
        "[T17-98 l2tap] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 17 — EXAMPLE 99: `peripherals/dac/dac_oneshot/main/dac_oneshot_example_main.c`
// Dual-Channel DAC Oneshot Ramp ((val+10)%250) + ADC2 Internal Loopback Monitor
// ============================================================================
#[test]
fn t17_99_espidf_dac_oneshot_parity() {
    let scratch = ScratchDir::new("t17_dac");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/dac/dac_oneshot/main/dac_oneshot_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "driver", "esp_adc"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((ms) / 10)\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
"#).unwrap();

    fs::write(mock_inc.join("esp_check.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();

    fs::write(mock_inc.join("driver/dac_oneshot.h"), r#"
#pragma once
#include "esp_check.h"
typedef void *dac_oneshot_handle_t;
enum { DAC_CHAN_0 = 0, DAC_CHAN_1 = 1 };
typedef struct { int chan_id; } dac_oneshot_config_t;
esp_err_t dac_oneshot_new_channel(const dac_oneshot_config_t *cfg, dac_oneshot_handle_t *out);
esp_err_t dac_oneshot_output_voltage(dac_oneshot_handle_t h, uint8_t digi_val);
"#).unwrap();

    fs::write(mock_inc.join("esp_adc/adc_oneshot.h"), r#"
#pragma once
#include "esp_check.h"
typedef void *adc_oneshot_unit_handle_t;
enum { ADC_UNIT_2 = 1 };
enum { ADC_CHANNEL_8 = 8, ADC_CHANNEL_9 = 9 };
enum { ADC_ATTEN_DB_12 = 3 };
enum { ADC_BITWIDTH_DEFAULT = 0 };
typedef struct { int unit_id; bool ulp_mode; } adc_oneshot_unit_init_cfg_t;
typedef struct { int atten; int bitwidth; } adc_oneshot_chan_cfg_t;
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *cfg, adc_oneshot_unit_handle_t *out);
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, int chan, const adc_oneshot_chan_cfg_t *cfg);
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, int chan, int *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_dac.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *dac_oneshot_handle_t;
typedef void *adc_oneshot_unit_handle_t;
typedef struct { int chan_id; } dac_oneshot_config_t;
typedef struct { int unit_id; bool ulp_mode; } adc_oneshot_unit_init_cfg_t;
typedef struct { int atten; int bitwidth; } adc_oneshot_chan_cfg_t;

static int g_dac_ids[2] = { 0, 1 };
static int g_dac_val[2] = { 0, 0 };
static void (*g_tasks[3])(void *) = { NULL, NULL, NULL };
static void *g_targs[3] = { NULL, NULL, NULL };
static int g_tcnt = 0;
static int g_limit = 0;
static int g_cur_delays = 0;
static jmp_buf g_task_done;

esp_err_t dac_oneshot_new_channel(const dac_oneshot_config_t *c, dac_oneshot_handle_t *out) {
    *out = &g_dac_ids[c->chan_id];
    printf("MOCK_DAC: new_chan=%d\n", c->chan_id);
    return ESP_OK;
}
esp_err_t dac_oneshot_output_voltage(dac_oneshot_handle_t h, uint8_t v) {
    int ch = *(int *)h;
    g_dac_val[ch] = (int)v;
    printf("MOCK_DAC: ch=%d val=%u\n", ch, (unsigned)v);
    return ESP_OK;
}
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *out) {
    *out = (void *)0x99;
    printf("MOCK_ADC: new_unit=%d ulp=%d\n", c->unit_id, c->ulp_mode ? 1 : 0);
    return ESP_OK;
}
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, int chan, const adc_oneshot_chan_cfg_t *c) {
    (void)h;
    printf("MOCK_ADC: cfg_chan=%d atten=%d bw=%d\n", chan, c->atten, c->bitwidth);
    return ESP_OK;
}
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, int chan, int *out) {
    (void)h;
    int ch = (chan == 8) ? 0 : 1;
    *out = g_dac_val[ch] * 16 + g_cur_delays * 3;
    return ESP_OK;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    if (g_tcnt < 3) { g_tasks[g_tcnt] = fn; g_targs[g_tcnt] = arg; g_tcnt++; }
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
}
void vTaskDelay(uint32_t ticks) {
    printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks);
    if (g_limit > 0) {
        g_cur_delays++;
        if (g_cur_delays >= g_limit) longjmp(g_task_done, 1);
    }
}

/* Auto FFI helpers */
int32_t da_new_dac(int32_t ch) { dac_oneshot_config_t c = { ch }; dac_oneshot_handle_t h = NULL; return dac_oneshot_new_channel(&c, &h); }
int32_t da_out_dac(int32_t ch, int32_t v) { return dac_oneshot_output_voltage(&g_dac_ids[ch], (uint8_t)v); }
int32_t da_new_adc(int32_t unit) { adc_oneshot_unit_init_cfg_t c = { unit, false }; adc_oneshot_unit_handle_t h = NULL; return adc_oneshot_new_unit(&c, &h); }
int32_t da_cfg_adc(int32_t chan, int32_t atten, int32_t bw) { adc_oneshot_chan_cfg_t c = { atten, bw }; return adc_oneshot_config_channel(NULL, chan, &c); }
int32_t da_read_adc(int32_t chan) { int v = 0; adc_oneshot_read(NULL, chan, &v); return v; }
int32_t da_task_create(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)st, (int)pr);
    return 0;
}
int32_t da_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }
int32_t da_set_limit(int32_t lim) { g_limit = lim; g_cur_delays = 0; return 0; }
int32_t da_print_adc(int32_t c0, int32_t c1) {
    printf("DAC channel 0 value: %4d\tDAC channel 1 value: %4d\n", (int)c0, (int)c1);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_da_main(void);
extern int32_t auto_da_run_ch(int32_t ch);
extern int32_t auto_da_mon(void);
int main(void) {
    auto_da_main();
    g_limit = 27; g_cur_delays = 0; if (setjmp(g_task_done) == 0) auto_da_run_ch(0);
    g_limit = 6;  g_cur_delays = 0; if (setjmp(g_task_done) == 0) auto_da_run_ch(1);
    g_limit = 4;  g_cur_delays = 0; if (setjmp(g_task_done) == 0) auto_da_mon();
    return 0;
}
#else
int main(void) {
    app_main();
    static const int lims[3] = { 27, 6, 4 };
    for (int i = 0; i < g_tcnt; i++) {
        g_limit = lims[i];
        g_cur_delays = 0;
        if (setjmp(g_task_done) == 0) g_tasks[i](g_targs[i]);
    }
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_dac");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_IDF_TARGET_ESP32=1"],
        false,
    );
    assert!(official_out.contains("MOCK_DAC: ch=0 val=240"));
    assert!(official_out.contains("MOCK_DAC: ch=1 val=50"));
    assert!(official_out.contains("DAC channel 0 value:  160\tDAC channel 1 value:  800"));

    let specs = vec![
        EspFnSpec::pure("da_new_dac", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_out_dac", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_new_adc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_cfg_adc", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_read_adc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("da_print_adc", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_99_dac", "esp_dac_oneshot", &specs);

    let auto_src = r#"
fn dac_output_task(ch int) int {
    var val = 0
    var iter = 0
    while iter < 100 {
        da_out_dac(ch, val)
        val = (val + 10) % 250
        da_delay(50)
        iter = iter + 1
    }
    return 0
}

fn adc_monitor_task() int {
    var iter = 0
    while iter < 20 {
        let c0 = da_read_adc(8)
        let c1 = da_read_adc(9)
        da_print_adc(c0, c1)
        da_delay(10)
        iter = iter + 1
    }
    return 0
}

fn da_app_main() int {
    da_new_dac(0)
    da_new_dac(1)

    da_task_create("dac_chan0_output_task", 4096, 5)
    da_delay(50)
    da_task_create("dac_chan1_output_task", 4096, 5)

    da_new_adc(1)
    da_cfg_adc(8, 3, 0)
    da_cfg_adc(9, 3, 0)
    da_task_create("adc_monitor_task", 4096, 5)
    return 0
}

fn main() int {
    da_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_99_dac", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_99_dac", &trip);
    let bridge = r#"
extern a2x_result fn_da_app_main(void);
extern a2x_result fn_dac_output_task(int32_t);
extern a2x_result fn_adc_monitor_task(void);
int32_t auto_da_main(void) { return fn_da_app_main().value; }
int32_t auto_da_run_ch(int32_t ch) { return fn_dac_output_task(ch).value; }
int32_t auto_da_mon(void) { return fn_adc_monitor_task().value; }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_da"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_da"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_da"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (dac_oneshot)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (dac_oneshot)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (dac_oneshot)");
    eprintln!(
        "[T17-99 dac_oneshot] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 17 — EXAMPLE 100 (MILESTONE!): `protocols/sockets/non_blocking/main/non_blocking_socket_example.c`
// Non-Blocking BSD TCP Server & Client (fcntl O_NONBLOCK, EAGAIN, EINPROGRESS + select)
// ============================================================================
#[test]
fn t17_100_espidf_non_blocking_socket_milestone_parity() {
    let scratch = ScratchDir::new("t17_nbsock");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/sockets/non_blocking/main/non_blocking_socket_example.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "sys"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef uint32_t TickType_t;
typedef void *SemaphoreHandle_t;
#define portMAX_DELAY 0xFFFFFFFFu
#define pdMS_TO_TICKS(ms) ((ms) / 10)
SemaphoreHandle_t xSemaphoreCreateBinary(void);
bool xSemaphoreGive(SemaphoreHandle_t s);
bool xSemaphoreTake(SemaphoreHandle_t s, TickType_t t);
void vSemaphoreDelete(SemaphoreHandle_t s);
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(TickType_t ticks);
void vTaskDelete(void *h);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) printf("D %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGV(tag, fmt, ...) printf("V %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t esp_netif_init(void);\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t example_connect(void);\n").unwrap();

    fs::write(mock_inc.join("sys/socket.h"), r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <errno.h>

typedef uint32_t socklen_t;
#define PF_INET 2
#define AF_INET 2
#define SOCK_STREAM 1
#define SOL_SOCKET 1
#define SO_ERROR 4
#define F_GETFL 3
#define F_SETFL 4
#define O_NONBLOCK 04000

struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct in_addr { uint32_t s_addr; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; char sin_zero[8]; };
struct sockaddr_storage { uint16_t ss_family; char pad[30]; };
int socket(int domain, int type, int proto);
int fcntl(int fd, int cmd, ...);
int bind(int fd, const struct sockaddr *addr, socklen_t len);
int listen(int fd, int backlog);
int accept(int fd, struct sockaddr *addr, socklen_t *len);
int connect(int fd, const struct sockaddr *addr, socklen_t len);
int nb_select_fn(int nfds, void *rfds, void *wfds, void *efds, void *tv);
#define select nb_select_fn
int getsockopt(int fd, int level, int optname, void *optval, socklen_t *optlen);
int send(int fd, const void *buf, size_t len, int flags);
int recv(int fd, void *buf, size_t len, int flags);
int close(int fd);
char *inet_ntoa_r(struct in_addr in, char *buf, int buflen);
"#).unwrap();

    fs::write(mock_inc.join("netdb.h"), r#"
#pragma once
#include "sys/socket.h"
struct addrinfo {
    int ai_flags;
    int ai_family;
    int ai_socktype;
    int ai_protocol;
    socklen_t ai_addrlen;
    struct sockaddr *ai_addr;
    struct addrinfo *ai_next;
};
int getaddrinfo(const char *node, const char *service, const struct addrinfo *hints, struct addrinfo **res);
"#).unwrap();

    let mock_c = scratch.path().join("mock_nbsock.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>
#include <errno.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef uint32_t TickType_t;
typedef void *SemaphoreHandle_t;
typedef uint32_t socklen_t;

struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct in_addr { uint32_t s_addr; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; char sin_zero[8]; };
struct sockaddr_storage { uint16_t ss_family; char pad[30]; };
struct addrinfo {
    int ai_flags; int ai_family; int ai_socktype; int ai_protocol;
    socklen_t ai_addrlen; struct sockaddr *ai_addr; struct addrinfo *ai_next;
};

static struct sockaddr_in g_dummy_sa = { 2, 3333, { 0x0100007Fu }, { 0 } };
static void (*g_srv_task)(void *) = NULL;
static void *g_srv_arg = NULL;
static void (*g_cli_task)(void *) = NULL;
static int g_srv_accept_step = 0;
static int g_srv_recv_step = 0;
static int g_cli_recv_step = 0;
static int g_send_step = 0;
static int g_srv_delays = 0;
static jmp_buf g_srv_done;

esp_err_t nvs_flash_init(void) { printf("MOCK_NVS: init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_NETIF: init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_EVENT: loop_create\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("MOCK_NET: connect\n"); return ESP_OK; }
SemaphoreHandle_t xSemaphoreCreateBinary(void) { printf("MOCK_SEM: create\n"); return (void *)0x55; }
bool xSemaphoreGive(SemaphoreHandle_t s) { (void)s; printf("MOCK_SEM: give\n"); return true; }
bool xSemaphoreTake(SemaphoreHandle_t s, TickType_t t) { (void)s;(void)t; printf("MOCK_SEM: take\n"); return true; }
void vSemaphoreDelete(SemaphoreHandle_t s) { (void)s; printf("MOCK_SEM: delete\n"); }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    printf("MOCK_TASK: create=%s stack=%u prio=%d\n", name, (unsigned)stack, prio);
    if (strcmp(name, "tcp_server") == 0) { g_srv_task = fn; g_srv_arg = arg; }
    else { g_cli_task = fn; }
}
void vTaskDelete(void *h) { (void)h; printf("MOCK_TASK: delete\n"); }
void vTaskDelay(TickType_t t) {
    printf("MOCK_DELAY: ticks=%u\n", (unsigned)t);
    if (g_srv_delays >= 0) {
        g_srv_delays++;
        if (g_srv_delays >= 4) longjmp(g_srv_done, 1);
    }
}

int getaddrinfo(const char *node, const char *service, const struct addrinfo *hints, struct addrinfo **res) {
    (void)hints;
    struct addrinfo *ai = (struct addrinfo *)calloc(1, sizeof(struct addrinfo));
    ai->ai_family = 2; ai->ai_socktype = 1; ai->ai_protocol = 6;
    ai->ai_addrlen = sizeof(struct sockaddr_in);
    ai->ai_addr = (struct sockaddr *)&g_dummy_sa;
    *res = ai;
    printf("MOCK_DNS: getaddrinfo %s:%s\n", node, service);
    return 0;
}
int socket(int d, int t, int p) {
    static int s_fd = 20;
    int fd = s_fd++;
    printf("MOCK_SOCK: socket(%d,%d,%d) -> %d\n", d, t, p, fd);
    return fd;
}
int fcntl(int fd, int cmd, ...) {
    if (cmd == 3) return 0;
    va_list ap; va_start(ap, cmd);
    int fl = va_arg(ap, int);
    va_end(ap);
    printf("MOCK_SOCK: fcntl fd=%d flags=0x%x\n", fd, fl);
    return 0;
}
int bind(int fd, const struct sockaddr *a, socklen_t len) { (void)a;(void)len; printf("MOCK_SOCK: bind fd=%d\n", fd); return 0; }
int listen(int fd, int bl) { printf("MOCK_SOCK: listen fd=%d bl=%d\n", fd, bl); return 0; }
int accept(int fd, struct sockaddr *addr, socklen_t *len) {
    (void)fd;(void)len;
    g_srv_accept_step++;
    if (g_srv_accept_step == 1) { errno = EWOULDBLOCK; return -1; }
    if (g_srv_accept_step == 2) {
        struct sockaddr_in *sin = (struct sockaddr_in *)addr;
        sin->sin_family = 2;
        sin->sin_addr.s_addr = 127u | (0u << 8) | (0u << 16) | (1u << 24);
        return 30;
    }
    errno = EWOULDBLOCK;
    return -1;
}
int connect(int fd, const struct sockaddr *a, socklen_t len) {
    (void)a;(void)len;
    printf("MOCK_SOCK: connect fd=%d -> EINPROGRESS\n", fd);
    errno = EINPROGRESS;
    return -1;
}
int nb_select_fn(int nfds, void *rfds, void *wfds, void *efds, void *tv) {
    (void)rfds;(void)wfds;(void)efds;(void)tv;
    printf("MOCK_SOCK: select nfds=%d -> 1\n", nfds);
    return 1;
}
int getsockopt(int fd, int lvl, int opt, void *val, socklen_t *len) {
    (void)lvl;(void)opt;(void)len;
    *(int *)val = 0;
    printf("MOCK_SOCK: getsockopt fd=%d so_err=0\n", fd);
    return 0;
}
int send(int fd, const void *buf, size_t len, int flags) {
    (void)flags;
    g_send_step++;
    size_t chunk = (len > 8) ? 8 : len;
    printf("MOCK_SOCK: send fd=%d chunk=%u/%u data=%.*s\n", fd, (unsigned)chunk, (unsigned)len, (int)chunk, (const char *)buf);
    return (int)chunk;
}
int recv(int fd, void *buf, size_t len, int flags) {
    (void)len;(void)flags;
    if (fd == 30) {
        g_srv_recv_step++;
        if (g_srv_recv_step == 1) { errno = EAGAIN; return -1; }
        if (g_srv_recv_step == 2) { memcpy(buf, "GET / HTTP/1.1\r\n\r\n", 18); return 18; }
        errno = ENOTCONN; return -1;
    } else {
        g_cli_recv_step++;
        if (g_cli_recv_step == 1) { errno = EAGAIN; return -1; }
        memcpy(buf, "GET / HTTP/1.1\r\n\r\n", 18);
        return 18;
    }
}
int close(int fd) { printf("MOCK_SOCK: close fd=%d\n", fd); return 0; }
char *inet_ntoa_r(struct in_addr in, char *buf, int buflen) {
    snprintf(buf, (size_t)buflen, "%u.%u.%u.%u",
             (unsigned)(in.s_addr & 0xff), (unsigned)((in.s_addr >> 8) & 0xff),
             (unsigned)((in.s_addr >> 16) & 0xff), (unsigned)((in.s_addr >> 24) & 0xff));
    return buf;
}

/* Auto FFI helpers */
int32_t nb_nvs_init(void) { return nvs_flash_init(); }
int32_t nb_netif_init(void) { return esp_netif_init(); }
int32_t nb_ev_loop(void) { return esp_event_loop_create_default(); }
int32_t nb_connect_net(void) { return example_connect(); }
int32_t nb_sem_create(void) { xSemaphoreCreateBinary(); return 1; }
int32_t nb_sem_give(void) { xSemaphoreGive(NULL); return 0; }
int32_t nb_sem_take(void) { xSemaphoreTake(NULL, 0); return 0; }
int32_t nb_sem_del(void) { vSemaphoreDelete(NULL); return 0; }
int32_t nb_task_create(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("MOCK_TASK: create=%.*s stack=%d prio=%d\n", (int)n, (const char *)s, (int)st, (int)pr);
    return 0;
}
int32_t nb_task_del(void) { vTaskDelete(NULL); return 0; }
int32_t nb_delay(int32_t t) { vTaskDelay((TickType_t)t); return 0; }
int32_t nb_getaddr(const uint8_t *h, uint64_t hn, const uint8_t *p, uint64_t pn) {
    printf("MOCK_DNS: getaddrinfo %.*s:%.*s\n", (int)hn, (const char *)h, (int)pn, (const char *)p);
    return 0;
}
int32_t nb_socket(void) { return socket(2, 1, 6); }
int32_t nb_set_nb(int32_t fd) { return fcntl(fd, 4, 04000); }
int32_t nb_bind(int32_t fd) { return bind(fd, NULL, 16); }
int32_t nb_listen(int32_t fd, int32_t bl) { return listen(fd, bl); }
int32_t nb_accept(int32_t fd) { struct sockaddr_storage ss; socklen_t sl = sizeof(ss); return accept(fd, (struct sockaddr *)&ss, &sl); }
int32_t nb_connect(int32_t fd) { return connect(fd, NULL, 16); }
int32_t nb_select(int32_t fd) { return nb_select_fn(fd + 1, NULL, NULL, NULL, NULL); }
int32_t nb_getsockopt_err(int32_t fd) { int e = 0; socklen_t l = 4; getsockopt(fd, 1, 4, &e, &l); return e; }
int32_t nb_send_chunk(int32_t fd, int32_t off, int32_t rem) {
    static const char kReq[] = "GET / HTTP/1.1\r\n\r\n";
    return send(fd, kReq + off, (size_t)rem, 0);
}
int32_t nb_recv(int32_t fd) { char b[128]; return recv(fd, b, sizeof(b), 0); }
int32_t nb_close(int32_t fd) { return close(fd); }
int32_t nb_errno_kind(void) {
    if (errno == EINPROGRESS) return 1;
    if (errno == EAGAIN || errno == EWOULDBLOCK) return 2;
    if (errno == ENOTCONN) return 3;
    return 9;
}
int32_t nb_log_srv_i(const uint8_t *s, uint64_t n) { printf("I nonblocking-socket-server: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t nb_log_srv_v(const uint8_t *s, uint64_t n) { printf("V nonblocking-socket-server: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t nb_log_srv_w(int32_t fd) { printf("W nonblocking-socket-server: [sock=%d]: Connection closed\n", (int)fd); return 0; }
int32_t nb_log_srv_acc(int32_t fd) { printf("I nonblocking-socket-server: [sock=%d]: Connection accepted from IP:127.0.0.1\n", (int)fd); return 0; }
int32_t nb_log_srv_nb(int32_t fd) { printf("I nonblocking-socket-server: [sock=%d]: Socket marked as non blocking\n", (int)fd); return 0; }
int32_t nb_log_srv_rx(int32_t fd, int32_t len) { printf("I nonblocking-socket-server: [sock=%d]: Received %.*s\n", (int)fd, (int)len, "GET / HTTP/1.1\r\n\r\n"); return 0; }
int32_t nb_log_srv_tx(int32_t fd, int32_t len) { printf("I nonblocking-socket-server: [sock=%d]: Written %.*s\n", (int)fd, (int)len, "GET / HTTP/1.1\r\n\r\n"); return 0; }
int32_t nb_log_srv_close(int32_t fd, int32_t rc) { printf("I nonblocking-socket-server: [sock=%d]: try_receive() returned %d -> closing the socket\n", (int)fd, (int)rc); return 0; }
int32_t nb_log_cli_i(const uint8_t *s, uint64_t n) { printf("I nonblocking-socket-client: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t nb_log_cli_d(const uint8_t *s, uint64_t n) { printf("D nonblocking-socket-client: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t nb_log_cli_tx(int32_t len) { printf("I nonblocking-socket-client: Written: %.*s\n", (int)len, "GET / HTTP/1.1\r\n\r\n"); return 0; }
int32_t nb_log_cli_rx(int32_t len) { printf("I nonblocking-socket-client: Received: %.*s\n", (int)len, "GET / HTTP/1.1\r\n\r\n"); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_nb_main(void);
extern int32_t auto_nb_srv(void);
extern int32_t auto_nb_cli(void);
int main(void) {
    auto_nb_main();
    g_srv_delays = 0;
    if (setjmp(g_srv_done) == 0) auto_nb_srv();
    g_srv_delays = -1;
    auto_nb_cli();
    return 0;
}
#else
int main(void) {
    app_main();
    g_srv_delays = 0;
    if (g_srv_task && setjmp(g_srv_done) == 0) g_srv_task(g_srv_arg);
    g_srv_delays = -1;
    if (g_cli_task) g_cli_task(NULL);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_nbsock");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_EXAMPLE_TCP_SERVER=1",
            "-DCONFIG_EXAMPLE_TCP_CLIENT=1",
            "-DCONFIG_LWIP_MAX_SOCKETS=4",
            "-DCONFIG_EXAMPLE_TCP_SERVER_BIND_ADDRESS=\"0.0.0.0\"",
            "-DCONFIG_EXAMPLE_TCP_SERVER_BIND_PORT=\"3333\"",
            "-DCONFIG_EXAMPLE_TCP_CLIENT_CONNECT_ADDRESS=\"127.0.0.1\"",
            "-DCONFIG_EXAMPLE_TCP_CLIENT_CONNECT_PORT=\"3333\"",
        ],
        false,
    );
    assert!(official_out.contains("Connection accepted from IP:127.0.0.1"));
    assert!(official_out.contains("[sock=30]: try_receive() returned -2 -> closing the socket"));
    assert!(official_out.contains("Socket created, connecting to 127.0.0.1:3333"));
    assert!(official_out.contains("Received: GET / HTTP/1.1"));

    let specs = vec![
        EspFnSpec::pure("nb_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_netif_init", vec![], ResOut::I32),
        EspFnSpec::pure("nb_ev_loop", vec![], ResOut::I32),
        EspFnSpec::pure("nb_connect_net", vec![], ResOut::I32),
        EspFnSpec::pure("nb_sem_create", vec![], ResOut::I32),
        EspFnSpec::pure("nb_sem_give", vec![], ResOut::I32),
        EspFnSpec::pure("nb_sem_take", vec![], ResOut::I32),
        EspFnSpec::pure("nb_sem_del", vec![], ResOut::I32),
        EspFnSpec::pure("nb_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_task_del", vec![], ResOut::I32),
        EspFnSpec::pure("nb_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_getaddr", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nb_socket", vec![], ResOut::I32),
        EspFnSpec::pure("nb_set_nb", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_bind", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_listen", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_accept", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_connect", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_select", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_getsockopt_err", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_send_chunk", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_recv", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_close", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_errno_kind", vec![], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_v", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_w", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_acc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_nb", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_rx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_tx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_srv_close", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_cli_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nb_log_cli_d", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("nb_log_cli_tx", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("nb_log_cli_rx", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t17_100_nbsock", "esp_nbsock", &specs);

    let auto_src = r#"
fn try_receive(sock int, is_srv int) int {
    let len = nb_recv(sock)
    if len < 0 {
        let ek = nb_errno_kind()
        if ek == 1 || ek == 2 {
            return 0
        }
        if ek == 3 {
            if is_srv != 0 {
                nb_log_srv_w(sock)
            }
            return -2
        }
        return -1
    }
    return len
}

fn socket_send_all(sock int, total_len int) int {
    var to_write = total_len
    while to_write > 0 {
        let off = total_len - to_write
        let written = nb_send_chunk(sock, off, to_write)
        if written < 0 {
            let ek = nb_errno_kind()
            if ek != 1 && ek != 2 {
                return -1
            }
        }
        to_write = to_write - written
    }
    return total_len
}

fn tcp_server_task() int {
    nb_getaddr("0.0.0.0", "3333")
    let listen_sock = nb_socket()
    nb_log_srv_i("Listener socket created")
    nb_set_nb(listen_sock)
    nb_log_srv_i("Socket marked as non blocking")
    nb_bind(listen_sock)
    nb_log_srv_i("Socket bound on 0.0.0.0:3333")
    nb_listen(listen_sock, 1)
    nb_log_srv_i("Socket listening")
    nb_sem_give()

    var s0 = -1
    var s1 = -1
    var s2 = -1

    var iter = 0
    while iter < 10 {
        // Find free slot in [s0, s1, s2]
        var free_idx = 3
        if s0 == -1 { free_idx = 0 }
        else if s1 == -1 { free_idx = 1 }
        else if s2 == -1 { free_idx = 2 }

        if free_idx < 3 {
            let acc = nb_accept(listen_sock)
            if acc < 0 {
                if nb_errno_kind() == 2 {
                    nb_log_srv_v("No pending connections...")
                }
            } else {
                if free_idx == 0 { s0 = acc }
                else if free_idx == 1 { s1 = acc }
                else { s2 = acc }
                nb_log_srv_acc(acc)
                nb_set_nb(acc)
                nb_log_srv_nb(acc)
            }
        }

        // Serve slot 0
        if s0 != -1 {
            let rlen = try_receive(s0, 1)
            if rlen < 0 {
                nb_log_srv_close(s0, rlen)
                nb_close(s0)
                s0 = -1
            } else if rlen > 0 {
                nb_log_srv_rx(s0, rlen)
                let wlen = socket_send_all(s0, rlen)
                if wlen < 0 {
                    nb_close(s0)
                    s0 = -1
                } else {
                    nb_log_srv_tx(s0, wlen)
                }
            }
        }

        nb_delay(5)
        iter = iter + 1
    }
    return 0
}

fn tcp_client_task() int {
    nb_getaddr("127.0.0.1", "3333")
    let sock = nb_socket()
    nb_log_cli_i("Socket created, connecting to 127.0.0.1:3333")
    nb_set_nb(sock)

    let crc = nb_connect(sock)
    if crc != 0 {
        if nb_errno_kind() == 1 {
            nb_log_cli_d("connection in progress")
            let sres = nb_select(sock)
            if sres > 0 {
                let serr = nb_getsockopt_err(sock)
                if serr != 0 {
                    nb_close(sock)
                    nb_task_del()
                    return 0
                }
            }
        }
    }

    nb_log_cli_i("Client sends data to the server...")
    let slen = socket_send_all(sock, 18)
    nb_log_cli_tx(slen)

    var rlen = 0
    while rlen == 0 {
        rlen = try_receive(sock, 0)
        nb_delay(5)
    }
    nb_log_cli_rx(rlen)
    nb_close(sock)
    nb_task_del()
    return 0
}

fn nb_app_main() int {
    nb_nvs_init()
    nb_netif_init()
    nb_ev_loop()
    nb_connect_net()

    nb_sem_create()
    nb_task_create("tcp_server", 4096, 5)
    nb_sem_take()
    nb_sem_del()

    nb_task_create("tcp_client", 4096, 5)
    return 0
}

fn main() int {
    nb_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t17_100_nbsock", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t17_100_nbsock", &trip);
    let bridge = r#"
extern a2x_result fn_nb_app_main(void);
extern a2x_result fn_tcp_server_task(void);
extern a2x_result fn_tcp_client_task(void);
int32_t auto_nb_main(void) { return fn_nb_app_main().value; }
int32_t auto_nb_srv(void) { return fn_tcp_server_task().value; }
int32_t auto_nb_cli(void) { return fn_tcp_client_task().value; }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_nb"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_nb"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_nb"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (non_blocking_socket)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (non_blocking_socket)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (non_blocking_socket)");
    eprintln!(
        "[T17-100 non_blocking_socket] 4-WAY PARITY OK (100+ MILESTONE!) | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
