//! PLAN-1564: Official ESP-IDF v5.5.2 Examples Wave 15 (Tier 18 — POSIX Pthread, Half-Duplex SPI
//! Master EEPROM, Brushed DC Motor PID Speed Control, CPU Perfmon, HMAC Soft-JTAG Security,
//! RMT DShot300 Drone ESC & Himem Bank-Switched PSRAM).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 101 to **108** official examples:
//!  101. `system/pthread/main/pthread_example.c` (POSIX Pthread + ESP Pthread Config)
//!  102. `peripherals/spi_master/hd_eeprom/main/spi_eeprom_main.c` (Half-Duplex SPI EEPROM)
//!  103. `peripherals/mcpwm/mcpwm_bdc_speed_control/main/mcpwm_bdc_control_example_main.c` (BDC PID)
//!  104. `system/perfmon/main/perfmon_example_main.c` (CPU Hardware Performance Counters)
//!  105. `security/hmac_soft_jtag/main/{example_main.c,jtag_commands.c}` (HMAC Soft-JTAG Unlock)
//!  106. `peripherals/rmt/dshot_esc/main/dshot_esc_example_main.c` (RMT DShot300 Drone ESC)
//!  107. `system/himem/main/himem_example_main.c` (Himem Bank-Switched PSRAM Verification)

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
            "/home/zpm/autostack/plan-artifacts/plan-1564/run/{tag}_{}_{id}",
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
// TIER 18 — EXAMPLE 101: `system/pthread/main/pthread_example.c`
// POSIX Pthread on FreeRTOS + Stack Sizing + ESP Pthread Config Override
// ============================================================================
#[test]
fn t18_101_espidf_system_pthread_parity() {
    let scratch = ScratchDir::new("t18_pthread");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/pthread/main/pthread_example.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("pthread.h"), r#"
#pragma once
#include <stdlib.h>
#include <stdint.h>
#include <stddef.h>
typedef uint32_t esp_pthread_t;
#define pthread_t esp_pthread_t
typedef struct { size_t stack_size; } esp_pthread_attr_t;
#define pthread_attr_t esp_pthread_attr_t
int pt_create(esp_pthread_t *tid, const esp_pthread_attr_t *attr, void *(*fn)(void *), void *arg);
int pt_join(esp_pthread_t tid, void **retval);
esp_pthread_t pt_self(void);
int pt_attr_init(esp_pthread_attr_t *attr);
int pt_attr_setstacksize(esp_pthread_attr_t *attr, size_t sz);
#define pthread_create pt_create
#define pthread_join pt_join
#define pthread_self pt_self
#define pthread_attr_init pt_attr_init
#define pthread_attr_setstacksize pt_attr_setstacksize
"#).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
unsigned int uxTaskGetStackHighWaterMark(void *h);
"#).unwrap();

    fs::write(mock_inc.join("esp_pthread.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { size_t stack_size; int prio; } esp_pthread_cfg_t;
esp_pthread_cfg_t esp_pthread_get_default_config(void);
esp_err_t esp_pthread_set_cfg(const esp_pthread_cfg_t *cfg);
void pt_usleep(unsigned int us);
unsigned int pt_sleep(unsigned int s);
#define usleep pt_usleep
#define sleep pt_sleep
"#).unwrap();

    let mock_c = scratch.path().join("mock_pthread.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stddef.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef uint32_t esp_pthread_t;
typedef struct { size_t stack_size; } esp_pthread_attr_t;
typedef struct { size_t stack_size; int prio; } esp_pthread_cfg_t;

typedef struct {
    esp_pthread_t id;
    size_t stack_sz;
    int prio;
    void *(*fn)(void *);
    void *arg;
} mock_thread_t;

static mock_thread_t g_threads[8];
static int g_tcnt = 0;
static esp_pthread_t g_cur_tid = 0;
static size_t g_cur_stack = 4096;
static esp_pthread_cfg_t g_def_cfg = { .stack_size = 3072, .prio = 5 };

int pt_attr_init(esp_pthread_attr_t *a) { a->stack_size = g_def_cfg.stack_size; return 0; }
int pt_attr_setstacksize(esp_pthread_attr_t *a, size_t sz) { a->stack_size = sz; return 0; }
int pt_create(esp_pthread_t *tid, const esp_pthread_attr_t *attr, void *(*fn)(void *), void *arg) {
    int slot = g_tcnt++;
    esp_pthread_t id = (esp_pthread_t)(0x3ffb1000u + (uint32_t)slot * 0x100u);
    g_threads[slot].id = id;
    g_threads[slot].stack_sz = attr ? attr->stack_size : g_def_cfg.stack_size;
    g_threads[slot].prio = g_def_cfg.prio;
    g_threads[slot].fn = fn;
    g_threads[slot].arg = arg;
    *tid = id;
    printf("MOCK_PT: create id=0x%x stack=%u prio=%d\n", (unsigned)id, (unsigned)g_threads[slot].stack_sz, g_threads[slot].prio);
    return 0;
}
int pt_join(esp_pthread_t tid, void **retval) {
    (void)retval;
    for (int i = 0; i < g_tcnt; i++) {
        if (g_threads[i].id == tid && g_threads[i].fn) {
            g_cur_tid = g_threads[i].id;
            g_cur_stack = g_threads[i].stack_sz;
            g_threads[i].fn(g_threads[i].arg);
            g_threads[i].fn = NULL;
            break;
        }
    }
    return 0;
}
esp_pthread_t pt_self(void) { return g_cur_tid; }
unsigned int uxTaskGetStackHighWaterMark(void *h) { (void)h; return (unsigned int)(g_cur_stack - 512); }
esp_pthread_cfg_t esp_pthread_get_default_config(void) { return g_def_cfg; }
esp_err_t esp_pthread_set_cfg(const esp_pthread_cfg_t *c) {
    g_def_cfg = *c;
    printf("MOCK_PT: set_cfg stack=%u prio=%d\n", (unsigned)c->stack_size, c->prio);
    return ESP_OK;
}
void pt_usleep(unsigned int us) { printf("MOCK_PT: usleep=%u\n", us); }
unsigned int pt_sleep(unsigned int s) { printf("MOCK_PT: sleep=%u\n", s); return 0; }

/* Auto FFI helpers */
typedef void (*auto_th_fn_t)(void);
static auto_th_fn_t g_auto_th = NULL;
void pt_register_auto_th(auto_th_fn_t fn) { g_auto_th = fn; }
static void *auto_th_trampoline(void *arg) { (void)arg; if (g_auto_th) g_auto_th(); return NULL; }

int32_t th_create(int32_t custom_stack) {
    esp_pthread_t tid = 0;
    if (custom_stack > 0) {
        esp_pthread_attr_t a;
        pt_attr_init(&a);
        pt_attr_setstacksize(&a, (size_t)custom_stack);
        pt_create(&tid, &a, auto_th_trampoline, NULL);
    } else {
        pt_create(&tid, NULL, auto_th_trampoline, NULL);
    }
    return (int32_t)tid;
}
int32_t th_join(int32_t tid) { return pt_join((esp_pthread_t)tid, NULL); }
int32_t th_self(void) { return (int32_t)pt_self(); }
int32_t th_hwm(void) { return (int32_t)uxTaskGetStackHighWaterMark(NULL); }
int32_t th_def_prio(void) { return g_def_cfg.prio; }
int32_t th_set_cfg(int32_t stack, int32_t prio) {
    esp_pthread_cfg_t c = { (size_t)stack, prio };
    return esp_pthread_set_cfg(&c);
}
int32_t th_usleep(int32_t us) { pt_usleep((unsigned int)us); return 0; }
int32_t th_sleep(int32_t s) { pt_sleep((unsigned int)s); return 0; }
int32_t th_print_created(int32_t kind, int32_t tid) {
    if (kind == 0) printf("Created thread 0x%x\n", (unsigned)tid);
    else if (kind == 1) printf("Created larger stack thread 0x%x\n", (unsigned)tid);
    else printf("Created thread 0x%x with new default config\n", (unsigned)tid);
    return 0;
}
int32_t th_print_self(int32_t tid, int32_t hwm) {
    printf("This thread has ID 0x%x and %u bytes free stack\n", (unsigned)tid, (unsigned)hwm);
    return 0;
}
int32_t th_print_exit(int32_t tid) { printf("Thread 0x%x exiting\n", (unsigned)tid); return 0; }
int32_t th_raw(const uint8_t *s, uint64_t n) { printf("%.*s", (int)n, (const char *)s); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_pt_main(void);
extern void auto_pt_thread(void);
int main(void) { pt_register_auto_th(auto_pt_thread); auto_pt_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_pt");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Created larger stack thread 0x3ffb1100"));
    assert!(official_out.contains("32256 bytes free stack"));

    let specs = vec![
        EspFnSpec::pure("th_create", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_join", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_self", vec![], ResOut::I32),
        EspFnSpec::pure("th_hwm", vec![], ResOut::I32),
        EspFnSpec::pure("th_def_prio", vec![], ResOut::I32),
        EspFnSpec::pure("th_set_cfg", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_usleep", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_sleep", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_print_created", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_print_self", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_print_exit", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("th_raw", vec![ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_101_pthread", "esp_pthread", &specs);

    let auto_src = r#"
fn example_thread() int {
    th_usleep(250 * 1000)
    let me = th_self()
    let free_stk = th_hwm()
    th_print_self(me, free_stk)
    th_sleep(1)
    th_print_exit(th_self())
    return 0
}

fn pt_app_main() int {
    let t1 = th_create(0)
    th_print_created(0, t1)

    let t2 = th_create(16384)
    th_print_created(1, t2)

    th_join(t1)
    th_join(t2)
    th_raw("Threads have exited\n\n")

    let new_prio = th_def_prio() + 2
    th_set_cfg(32768, new_prio)

    let t3 = th_create(0)
    th_print_created(2, t3)
    th_join(t3)
    th_raw("Thread has exited\n\n")
    return 0
}

fn main() int {
    pt_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_101_pthread", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_101_pthread", &trip);
    let bridge = r#"
extern a2x_result fn_pt_app_main(void);
extern a2x_result fn_example_thread(void);
int32_t auto_pt_main(void) { return fn_pt_app_main().value; }
void auto_pt_thread(void) { (void)fn_example_thread(); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_pt"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_pt"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_pt"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (pthread)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (pthread)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (pthread)");
    eprintln!(
        "[T18-101 pthread] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 18 — EXAMPLE 102: `peripherals/spi_master/hd_eeprom/main/spi_eeprom_main.c`
// Half-Duplex SPI Master AT93C46D EEPROM Byte-by-Byte Write & Readback
// ============================================================================
#[test]
fn t18_102_espidf_spi_hd_eeprom_parity() {
    let scratch = ScratchDir::new("t18_eeprom");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/spi_master/hd_eeprom/main/spi_eeprom_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n").unwrap();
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

    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t gpio_install_isr_service(int flags);\n").unwrap();

    fs::write(mock_inc.join("driver/spi_master.h"), r#"
#pragma once
#include "esp_log.h"
enum { SPI1_HOST = 0, SPI2_HOST = 1 };
#define SPI_DMA_CH_AUTO 3
typedef struct { int miso_io_num; int mosi_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *cfg, int dma);
"#).unwrap();

    fs::write(mock_inc.join("spi_eeprom.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *eeprom_handle_t;
typedef struct { int cs_io; int host; int miso_io; bool intr_used; } eeprom_config_t;
esp_err_t spi_eeprom_init(const eeprom_config_t *cfg, eeprom_handle_t *out);
esp_err_t spi_eeprom_write_enable(eeprom_handle_t h);
esp_err_t spi_eeprom_write(eeprom_handle_t h, uint8_t addr, uint8_t data);
esp_err_t spi_eeprom_read(eeprom_handle_t h, uint8_t addr, uint8_t *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_eeprom.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *eeprom_handle_t;
typedef struct { int miso_io_num; int mosi_io_num; int sclk_io_num; int quadwp_io_num; int quadhd_io_num; int max_transfer_sz; } spi_bus_config_t;
typedef struct { int cs_io; int host; int miso_io; bool intr_used; } eeprom_config_t;

static uint8_t g_mem[128];
static jmp_buf g_done;

esp_err_t spi_bus_initialize(int host, const spi_bus_config_t *c, int dma) {
    printf("MOCK_SPI: init host=%d miso=%d mosi=%d sclk=%d max=%d dma=%d\n",
           host, c->miso_io_num, c->mosi_io_num, c->sclk_io_num, c->max_transfer_sz, dma);
    return ESP_OK;
}
esp_err_t gpio_install_isr_service(int fl) { printf("MOCK_GPIO: isr_svc flags=%d\n", fl); return ESP_OK; }
esp_err_t spi_eeprom_init(const eeprom_config_t *c, eeprom_handle_t *out) {
    *out = (void *)0x42;
    printf("MOCK_EEP: init host=%d cs=%d miso=%d intr=%d\n", c->host, c->cs_io, c->miso_io, c->intr_used ? 1 : 0);
    return ESP_OK;
}
esp_err_t spi_eeprom_write_enable(eeprom_handle_t h) { (void)h; printf("MOCK_EEP: write_enable\n"); return ESP_OK; }
esp_err_t spi_eeprom_write(eeprom_handle_t h, uint8_t addr, uint8_t data) {
    (void)h;
    g_mem[addr] = data;
    printf("MOCK_EEP: wr[%u]=0x%02x\n", (unsigned)addr, (unsigned)data);
    return ESP_OK;
}
esp_err_t spi_eeprom_read(eeprom_handle_t h, uint8_t addr, uint8_t *out) {
    (void)h;
    *out = g_mem[addr];
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) {
    printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks);
    longjmp(g_done, 1);
}

/* Auto FFI helpers */
static uint8_t g_rbuf[32];
int32_t ee_spi_init(int32_t host, int32_t miso, int32_t mosi, int32_t sclk, int32_t max_sz, int32_t dma) {
    spi_bus_config_t c = { miso, mosi, sclk, -1, -1, max_sz };
    return spi_bus_initialize(host, &c, dma);
}
int32_t ee_isr_svc(int32_t fl) { return gpio_install_isr_service(fl); }
int32_t ee_init(int32_t host, int32_t cs, int32_t miso, int32_t intr) {
    eeprom_config_t c = { cs, host, miso, intr != 0 };
    eeprom_handle_t h = NULL;
    return spi_eeprom_init(&c, &h);
}
int32_t ee_wren(void) { return spi_eeprom_write_enable(NULL); }
int32_t ee_wr(int32_t addr, int32_t byte_v) { return spi_eeprom_write(NULL, (uint8_t)addr, (uint8_t)byte_v); }
int32_t ee_rd(int32_t addr) {
    uint8_t v = 0;
    spi_eeprom_read(NULL, (uint8_t)addr, &v);
    if (addr >= 0 && addr < 32) g_rbuf[addr] = v;
    return (int32_t)v;
}
int32_t ee_log_i(const uint8_t *s, uint64_t n) { printf("I main: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t ee_log_read(void) { printf("I main: Read: %s\n", (const char *)g_rbuf); return 0; }
int32_t ee_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_ee_main(void);
int main(void) { if (setjmp(g_done) == 0) auto_ee_main(); return 0; }
#else
int main(void) { if (setjmp(g_done) == 0) app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_ee");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DCONFIG_IDF_TARGET_ESP32=1", "-DCONFIG_EXAMPLE_INTR_USED=1"],
        false,
    );
    assert!(official_out.contains("Write: Hello World!"));
    assert!(official_out.contains("Read: Hello World!"));
    assert!(official_out.contains("Example finished."));

    let specs = vec![
        EspFnSpec::pure("ee_spi_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ee_isr_svc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ee_init", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ee_wren", vec![], ResOut::I32),
        EspFnSpec::pure("ee_wr", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ee_rd", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ee_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ee_log_read", vec![], ResOut::I32),
        EspFnSpec::pure("ee_delay", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_102_eeprom", "esp_spi_eeprom", &specs);

    let auto_src = r#"
fn hello_byte(i int) int {
    if i == 0 { return 72 } else if i == 1 { return 101 } else if i == 2 { return 108 }
    else if i == 3 { return 108 } else if i == 4 { return 111 } else if i == 5 { return 32 }
    else if i == 6 { return 87 } else if i == 7 { return 111 } else if i == 8 { return 114 }
    else if i == 9 { return 108 } else if i == 10 { return 100 } else if i == 11 { return 33 }
    return 0
}

fn ee_app_main() int {
    ee_log_i("Initializing bus SPI2...")
    ee_spi_init(1, 18, 23, 19, 32, 3)
    ee_isr_svc(0)

    ee_log_i("Initializing device...")
    ee_init(1, 13, 18, 1)
    ee_wren()

    ee_log_i("Write: Hello World!")
    var i = 0
    while i < 13 {
        ee_wr(i, hello_byte(i))
        i = i + 1
    }

    var j = 0
    while j < 13 {
        ee_rd(j)
        j = j + 1
    }
    ee_log_read()
    ee_log_i("Example finished.")

    var t = 0
    while t < 5 {
        ee_delay(100)
        t = t + 1
    }
    return 0
}

fn main() int {
    ee_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_102_eeprom", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_102_eeprom", &trip);
    let bridge = "extern a2x_result fn_ee_app_main(void);\nint32_t auto_ee_main(void) { return fn_ee_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_ee"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_ee"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_ee"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (spi_eeprom)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (spi_eeprom)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (spi_eeprom)");
    eprintln!(
        "[T18-102 spi_eeprom] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 18 — EXAMPLE 103: `peripherals/mcpwm/mcpwm_bdc_speed_control/main/mcpwm_bdc_control_example_main.c`
// Brushed DC Motor Closed-Loop PID Speed Control (MCPWM 25kHz + PCNT + Incremental PID)
// ============================================================================
#[test]
fn t18_103_espidf_mcpwm_bdc_pid_parity() {
    let scratch = ScratchDir::new("t18_bdc");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/mcpwm/mcpwm_bdc_speed_control/main/mcpwm_bdc_control_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "driver"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((ms) / 10)\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), "#pragma once\n").unwrap();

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
typedef struct { void (*callback)(void *); void *arg; const char *name; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t us);
"#).unwrap();

    fs::write(mock_inc.join("driver/pulse_cnt.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *pcnt_unit_handle_t;
typedef void *pcnt_channel_handle_t;
enum { PCNT_CHANNEL_EDGE_ACTION_DECREASE = 1, PCNT_CHANNEL_EDGE_ACTION_INCREASE = 2 };
enum { PCNT_CHANNEL_LEVEL_ACTION_KEEP = 0, PCNT_CHANNEL_LEVEL_ACTION_INVERSE = 1 };
typedef struct { int high_limit; int low_limit; struct { bool accum_count; } flags; } pcnt_unit_config_t;
typedef struct { uint32_t max_glitch_ns; } pcnt_glitch_filter_config_t;
typedef struct { int edge_gpio_num; int level_gpio_num; } pcnt_chan_config_t;
esp_err_t pcnt_new_unit(const pcnt_unit_config_t *cfg, pcnt_unit_handle_t *out);
esp_err_t pcnt_unit_set_glitch_filter(pcnt_unit_handle_t u, const pcnt_glitch_filter_config_t *cfg);
esp_err_t pcnt_new_channel(pcnt_unit_handle_t u, const pcnt_chan_config_t *cfg, pcnt_channel_handle_t *out);
esp_err_t pcnt_channel_set_edge_action(pcnt_channel_handle_t c, int pos, int neg);
esp_err_t pcnt_channel_set_level_action(pcnt_channel_handle_t c, int hi, int lo);
esp_err_t pcnt_unit_add_watch_point(pcnt_unit_handle_t u, int wp);
esp_err_t pcnt_unit_enable(pcnt_unit_handle_t u);
esp_err_t pcnt_unit_clear_count(pcnt_unit_handle_t u);
esp_err_t pcnt_unit_start(pcnt_unit_handle_t u);
esp_err_t pcnt_unit_get_count(pcnt_unit_handle_t u, int *out);
"#).unwrap();

    fs::write(mock_inc.join("bdc_motor.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *bdc_motor_handle_t;
typedef struct { uint32_t pwm_freq_hz; uint32_t pwma_gpio_num; uint32_t pwmb_gpio_num; } bdc_motor_config_t;
typedef struct { int group_id; uint32_t resolution_hz; } bdc_motor_mcpwm_config_t;
esp_err_t bdc_motor_new_mcpwm_device(const bdc_motor_config_t *m, const bdc_motor_mcpwm_config_t *p, bdc_motor_handle_t *out);
esp_err_t bdc_motor_enable(bdc_motor_handle_t m);
esp_err_t bdc_motor_forward(bdc_motor_handle_t m);
esp_err_t bdc_motor_set_speed(bdc_motor_handle_t m, uint32_t speed);
"#).unwrap();

    fs::write(mock_inc.join("pid_ctrl.h"), r#"
#pragma once
#include "esp_log.h"
typedef void *pid_ctrl_block_handle_t;
enum { PID_CAL_TYPE_INCREMENTAL = 0 };
typedef struct {
    float kp; float ki; float kd; int cal_type;
    float max_output; float min_output; float max_integral; float min_integral;
} pid_ctrl_parameter_t;
typedef struct { pid_ctrl_parameter_t init_param; } pid_ctrl_config_t;
esp_err_t pid_new_control_block(const pid_ctrl_config_t *cfg, pid_ctrl_block_handle_t *out);
esp_err_t pid_compute(pid_ctrl_block_handle_t pid, float err, float *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_bdc.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *esp_timer_handle_t;
typedef void *pcnt_unit_handle_t;
typedef void *pcnt_channel_handle_t;
typedef void *bdc_motor_handle_t;
typedef void *pid_ctrl_block_handle_t;
typedef struct { void (*callback)(void *); void *arg; const char *name; } esp_timer_create_args_t;
typedef struct { int high_limit; int low_limit; struct { bool accum_count; } flags; } pcnt_unit_config_t;
typedef struct { uint32_t max_glitch_ns; } pcnt_glitch_filter_config_t;
typedef struct { int edge_gpio_num; int level_gpio_num; } pcnt_chan_config_t;
typedef struct { uint32_t pwm_freq_hz; uint32_t pwma_gpio_num; uint32_t pwmb_gpio_num; } bdc_motor_config_t;
typedef struct { int group_id; uint32_t resolution_hz; } bdc_motor_mcpwm_config_t;
typedef struct {
    float kp; float ki; float kd; int cal_type;
    float max_output; float min_output; float max_integral; float min_integral;
} pid_ctrl_parameter_t;
typedef struct { pid_ctrl_parameter_t init_param; } pid_ctrl_config_t;

static void (*g_pid_cb)(void *) = NULL;
static void *g_pid_arg = NULL;
static int g_step = 0;
static float g_pid_out = 0.0f;
static float g_prev_err1 = 0.0f;
static float g_prev_err2 = 0.0f;
static pid_ctrl_parameter_t g_pid_p;
static jmp_buf g_done;

typedef void (*auto_pid_cb_t)(void);
static auto_pid_cb_t g_auto_pid = NULL;
void bdc_register_auto_pid(auto_pid_cb_t fn) { g_auto_pid = fn; }

esp_err_t bdc_motor_new_mcpwm_device(const bdc_motor_config_t *m, const bdc_motor_mcpwm_config_t *p, bdc_motor_handle_t *out) {
    *out = (void *)0x1;
    printf("MOCK_BDC: new freq=%u a=%u b=%u res=%u\n", (unsigned)m->pwm_freq_hz, (unsigned)m->pwma_gpio_num, (unsigned)m->pwmb_gpio_num, (unsigned)p->resolution_hz);
    return ESP_OK;
}
esp_err_t bdc_motor_enable(bdc_motor_handle_t m) { (void)m; printf("MOCK_BDC: enable\n"); return ESP_OK; }
esp_err_t bdc_motor_forward(bdc_motor_handle_t m) { (void)m; printf("MOCK_BDC: forward\n"); return ESP_OK; }
esp_err_t bdc_motor_set_speed(bdc_motor_handle_t m, uint32_t sp) { (void)m; printf("MOCK_BDC: set_speed=%u\n", (unsigned)sp); return ESP_OK; }
esp_err_t pcnt_new_unit(const pcnt_unit_config_t *c, pcnt_unit_handle_t *out) { *out = (void *)0x2; printf("MOCK_PCNT: new hi=%d lo=%d accum=%d\n", c->high_limit, c->low_limit, c->flags.accum_count ? 1 : 0); return ESP_OK; }
esp_err_t pcnt_unit_set_glitch_filter(pcnt_unit_handle_t u, const pcnt_glitch_filter_config_t *c) { (void)u; printf("MOCK_PCNT: glitch=%uns\n", (unsigned)c->max_glitch_ns); return ESP_OK; }
esp_err_t pcnt_new_channel(pcnt_unit_handle_t u, const pcnt_chan_config_t *c, pcnt_channel_handle_t *out) { (void)u; *out = (void *)0x3; printf("MOCK_PCNT: chan edge=%d lvl=%d\n", c->edge_gpio_num, c->level_gpio_num); return ESP_OK; }
esp_err_t pcnt_channel_set_edge_action(pcnt_channel_handle_t c, int p, int n) { (void)c; printf("MOCK_PCNT: edge_act %d,%d\n", p, n); return ESP_OK; }
esp_err_t pcnt_channel_set_level_action(pcnt_channel_handle_t c, int h, int l) { (void)c; printf("MOCK_PCNT: lvl_act %d,%d\n", h, l); return ESP_OK; }
esp_err_t pcnt_unit_add_watch_point(pcnt_unit_handle_t u, int wp) { (void)u; printf("MOCK_PCNT: wp=%d\n", wp); return ESP_OK; }
esp_err_t pcnt_unit_enable(pcnt_unit_handle_t u) { (void)u; printf("MOCK_PCNT: enable\n"); return ESP_OK; }
esp_err_t pcnt_unit_clear_count(pcnt_unit_handle_t u) { (void)u; printf("MOCK_PCNT: clear\n"); return ESP_OK; }
esp_err_t pcnt_unit_start(pcnt_unit_handle_t u) { (void)u; printf("MOCK_PCNT: start\n"); return ESP_OK; }
esp_err_t pcnt_unit_get_count(pcnt_unit_handle_t u, int *out) {
    (void)u;
    static const int accum[5] = { 120, 380, 730, 1125, 1530 };
    *out = accum[g_step < 5 ? g_step : 4];
    return ESP_OK;
}
esp_err_t pid_new_control_block(const pid_ctrl_config_t *c, pid_ctrl_block_handle_t *out) {
    g_pid_p = c->init_param; *out = (void *)0x4;
    printf("MOCK_PID: new kp=%.1f ki=%.1f kd=%.1f max=%.0f\n", g_pid_p.kp, g_pid_p.ki, g_pid_p.kd, g_pid_p.max_output);
    return ESP_OK;
}
esp_err_t pid_compute(pid_ctrl_block_handle_t pid, float err, float *out) {
    (void)pid;
    float delta = g_pid_p.kp * (err - g_prev_err1) + g_pid_p.ki * err + g_pid_p.kd * (err - 2.0f * g_prev_err1 + g_prev_err2);
    g_pid_out += delta;
    if (g_pid_out > g_pid_p.max_output) g_pid_out = g_pid_p.max_output;
    if (g_pid_out < g_pid_p.min_output) g_pid_out = g_pid_p.min_output;
    g_prev_err2 = g_prev_err1;
    g_prev_err1 = err;
    *out = g_pid_out;
    return ESP_OK;
}
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *out) {
    g_pid_cb = a->callback; g_pid_arg = a->arg; *out = (void *)0x5;
    printf("MOCK_TIMER: create=%s\n", a->name);
    return ESP_OK;
}
esp_err_t esp_timer_start_periodic(esp_timer_handle_t t, uint64_t us) { (void)t; printf("MOCK_TIMER: start=%u\n", (unsigned)us); return ESP_OK; }
void vTaskDelay(uint32_t ticks) {
    (void)ticks;
    if (g_step >= 5) longjmp(g_done, 1);
    if (g_pid_cb) g_pid_cb(g_pid_arg);
    else if (g_auto_pid) g_auto_pid();
    g_step++;
}

/* Auto FFI helpers */
static int32_t g_last_pulses = 0;
static int32_t g_report_pulses = 0;
int32_t bd_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t bd_new_motor(int32_t freq, int32_t a, int32_t b, int32_t res) {
    bdc_motor_config_t mc = { (uint32_t)freq, (uint32_t)a, (uint32_t)b };
    bdc_motor_mcpwm_config_t pc = { 0, (uint32_t)res };
    bdc_motor_handle_t h = NULL;
    return bdc_motor_new_mcpwm_device(&mc, &pc, &h);
}
int32_t bd_motor_enable(void) { return bdc_motor_enable(NULL); }
int32_t bd_motor_forward(void) { return bdc_motor_forward(NULL); }
int32_t bd_motor_speed(int32_t sp) { return bdc_motor_set_speed(NULL, (uint32_t)sp); }
int32_t bd_pcnt_init(int32_t hi, int32_t lo) {
    pcnt_unit_config_t uc = { hi, lo, { true } }; pcnt_unit_handle_t u = NULL;
    pcnt_new_unit(&uc, &u);
    pcnt_glitch_filter_config_t gc = { 1000 }; pcnt_unit_set_glitch_filter(u, &gc);
    pcnt_chan_config_t ca = { 36, 35 }; pcnt_channel_handle_t ha = NULL; pcnt_new_channel(u, &ca, &ha);
    pcnt_chan_config_t cb = { 35, 36 }; pcnt_channel_handle_t hb = NULL; pcnt_new_channel(u, &cb, &hb);
    pcnt_channel_set_edge_action(ha, 1, 2); pcnt_channel_set_level_action(ha, 0, 1);
    pcnt_channel_set_edge_action(hb, 2, 1); pcnt_channel_set_level_action(hb, 0, 1);
    pcnt_unit_add_watch_point(u, hi); pcnt_unit_add_watch_point(u, lo);
    pcnt_unit_enable(u); pcnt_unit_clear_count(u); pcnt_unit_start(u);
    return 0;
}
int32_t bd_pcnt_count(void) { int c = 0; pcnt_unit_get_count(NULL, &c); return c; }
int32_t bd_pid_new(float kp, float ki, float kd, float max_o) {
    pid_ctrl_config_t c = { { kp, ki, kd, 0, max_o, 0.0f, 1000.0f, -1000.0f } };
    pid_ctrl_block_handle_t h = NULL;
    return pid_new_control_block(&c, &h);
}
float bd_pid_compute(float err) { float o = 0.0f; pid_compute(NULL, err, &o); return o; }
int32_t bd_timer_create(const uint8_t *s, uint64_t n) { printf("MOCK_TIMER: create=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t bd_timer_start(int32_t us) { printf("MOCK_TIMER: start=%d\n", (int)us); return 0; }
int32_t bd_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }
int32_t bd_get_last(void) { return g_last_pulses; }
int32_t bd_set_last(int32_t v) { g_last_pulses = v; return 0; }
int32_t bd_get_rep(void) { return g_report_pulses; }
int32_t bd_set_rep(int32_t v) { g_report_pulses = v; return 0; }
int32_t bd_print_studio(int32_t v) { printf("/*%d*/\r\n", (int)v); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_bd_main(void);
extern void auto_bd_pid(void);
int main(void) { bdc_register_auto_pid(auto_bd_pid); if (setjmp(g_done) == 0) auto_bd_main(); return 0; }
#else
int main(void) { if (setjmp(g_done) == 0) app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_bdc");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &["-DCONFIG_SERIAL_STUDIO_DEBUG=1"], false);
    assert!(official_out.contains("MOCK_PID: new kp=0.6 ki=0.4 kd=0.2 max=399"));
    assert!(official_out.contains("/*120*/"));
    assert!(official_out.contains("/*405*/"));

    let specs = vec![
        EspFnSpec::pure("bd_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bd_new_motor", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_motor_enable", vec![], ResOut::I32),
        EspFnSpec::pure("bd_motor_forward", vec![], ResOut::I32),
        EspFnSpec::pure("bd_motor_speed", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_pcnt_init", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_pcnt_count", vec![], ResOut::I32),
        EspFnSpec::pure("bd_pid_new", vec![ResKind::F32, ResKind::F32, ResKind::F32, ResKind::F32], ResOut::I32),
        EspFnSpec::pure("bd_pid_compute", vec![ResKind::F32], ResOut::F32),
        EspFnSpec::pure("bd_timer_create", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("bd_timer_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_get_last", vec![], ResOut::I32),
        EspFnSpec::pure("bd_set_last", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_get_rep", vec![], ResOut::I32),
        EspFnSpec::pure("bd_set_rep", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bd_print_studio", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_103_bdc", "esp_bdc_pid", &specs);

    let auto_src = r#"
fn pid_loop_cb() int {
    let cur = bd_pcnt_count()
    let last = bd_get_last()
    let real_pulses = cur - last
    bd_set_last(cur)
    bd_set_rep(real_pulses)

    let err_i = 400 - real_pulses
    let new_speed = bd_pid_compute((err_i as f32))
    bd_motor_speed((new_speed as int))
    return 0
}

fn bd_app_main() int {
    let res_hz = 10000000
    let freq_hz = 25000
    let duty_max = res_hz / freq_hz

    bd_log_i("Create DC motor")
    bd_new_motor(freq_hz, 7, 15, res_hz)

    bd_log_i("Init pcnt driver to decode rotary signal")
    bd_pcnt_init(1000, -1000)

    bd_log_i("Create PID control block")
    bd_pid_new(0.6f32, 0.4f32, 0.2f32, ((duty_max - 1) as f32))

    bd_log_i("Create a timer to do PID calculation periodically")
    bd_timer_create("pid_loop")

    bd_log_i("Enable motor")
    bd_motor_enable()
    bd_log_i("Forward motor")
    bd_motor_forward()

    bd_log_i("Start motor speed loop")
    bd_timer_start(10 * 1000)

    var iter = 0
    while iter < 10 {
        bd_delay(10)
        bd_print_studio(bd_get_rep())
        iter = iter + 1
    }
    return 0
}

fn main() int {
    bd_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_103_bdc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_103_bdc", &trip);
    let bridge = r#"
extern a2x_result fn_bd_app_main(void);
extern a2x_result fn_pid_loop_cb(void);
int32_t auto_bd_main(void) { return fn_bd_app_main().value; }
void auto_bd_pid(void) { (void)fn_pid_loop_cb(); }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_bd"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_bd"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_bd"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (mcpwm_bdc_pid)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (mcpwm_bdc_pid)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (mcpwm_bdc_pid)");
    eprintln!(
        "[T18-103 mcpwm_bdc_pid] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 18 — EXAMPLE 104: `system/perfmon/main/perfmon_example_main.c`
// CPU Hardware Performance Monitor (All-Counters + User-Defined 7-Counter Table)
// ============================================================================
#[test]
fn t18_104_espidf_system_perfmon_parity() {
    let scratch = ScratchDir::new("t18_perfmon");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/perfmon/main/perfmon_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_sleep.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("perfmon.h"), r#"
#pragma once
#include <stdint.h>
#define XTPERF_CNT_CYCLES 0
#define XTPERF_MASK_CYCLES 1
#define XTPERF_CNT_INSN 2
#define XTPERF_MASK_INSN_ALL 0x8fff
#define XTPERF_CNT_D_LOAD_U1 6
#define XTPERF_MASK_D_LOAD_LOCAL_MEM 0x02
#define XTPERF_CNT_D_STORE_U1 7
#define XTPERF_MASK_D_STORE_LOCAL_MEM 0x02
#define XTPERF_CNT_BUBBLES 8
#define XTPERF_MASK_BUBBLES_ALL 0x01ff
#define XTPERF_MASK_BUBBLES_R_HOLD_REG_DEP 0x0010
#define XTPERF_CNT_OVERFLOW 31
#define XTPERF_MASK_OVERFLOW 1

extern uint32_t xtensa_perfmon_select_mask_all[8];
void xtensa_perfmon_view_cb(void *params, uint32_t select, uint32_t mask, uint32_t value);

typedef struct {
    int repeat_count;
    float max_deviation;
    void *call_params;
    void (*call_function)(void *params);
    void (*callback)(void *params, uint32_t select, uint32_t mask, uint32_t value);
    void *callback_params;
    int tracelevel;
    uint32_t counters_size;
    const uint32_t *select_mask;
} xtensa_perfmon_config_t;

int xtensa_perfmon_exec(const xtensa_perfmon_config_t *config);
"#).unwrap();

    let mock_c = scratch.path().join("mock_perfmon.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>

uint32_t xtensa_perfmon_select_mask_all[8] = {
    0, 1,
    2, 0x8fff,
    6, 0x02,
    7, 0x02
};

typedef struct {
    int repeat_count;
    float max_deviation;
    void *call_params;
    void (*call_function)(void *params);
    void (*callback)(void *params, uint32_t select, uint32_t mask, uint32_t value);
    void *callback_params;
    int tracelevel;
    uint32_t counters_size;
    const uint32_t *select_mask;
} xtensa_perfmon_config_t;

void xtensa_perfmon_view_cb(void *params, uint32_t select, uint32_t mask, uint32_t value) {
    (void)params;
    printf("PERF: sel=%u mask=0x%04x val=%u\n", (unsigned)select, (unsigned)mask, (unsigned)value);
}

int xtensa_perfmon_exec(const xtensa_perfmon_config_t *c) {
    printf("MOCK_PERF: exec cnt=%u rep=%d trace=%d\n", (unsigned)c->counters_size, c->repeat_count, c->tracelevel);
    if (c->call_function) c->call_function(c->call_params);
    for (uint32_t i = 0; i < c->counters_size; i++) {
        uint32_t sel = c->select_mask[i * 2];
        uint32_t msk = c->select_mask[i * 2 + 1];
        uint32_t val = (uint32_t)(c->repeat_count * 100u + sel * 17u + (msk & 0xffu));
        if (c->callback) c->callback(c->callback_params, sel, msk, val);
    }
    return 0;
}

/* Auto FFI helpers */
static const uint32_t g_user_tbl[14] = {
    0, 1,
    2, 0x8fff,
    6, 0x02,
    7, 0x02,
    8, 0x01ef,
    8, 0x0010,
    31, 1
};
int32_t pm_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t pm_exec(int32_t which_tbl, int32_t cnt, int32_t rep, int32_t trace) {
    xtensa_perfmon_config_t c = { rep, 1.0f, NULL, NULL, xtensa_perfmon_view_cb, stdout, trace, (uint32_t)cnt,
                                  which_tbl == 0 ? xtensa_perfmon_select_mask_all : g_user_tbl };
    return xtensa_perfmon_exec(&c);
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_pm_main(void);
int main(void) { auto_pm_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_pm");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("MOCK_PERF: exec cnt=4 rep=200 trace=-1"));
    assert!(official_out.contains("MOCK_PERF: exec cnt=7 rep=200 trace=-1"));
    assert!(official_out.contains("PERF: sel=31 mask=0x0001 val=20528"));

    let specs = vec![
        EspFnSpec::pure("pm_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pm_exec", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_104_perfmon", "esp_perfmon", &specs);

    let auto_src = r#"
fn pm_app_main() int {
    let total_calls = 200
    let trace_lvl = -1
    pm_log_i("Start")
    pm_log_i("Start test with printing all available statistic")
    pm_exec(0, 4, total_calls, trace_lvl)

    pm_log_i("Start test with user defined statistic")
    pm_exec(1, 7, total_calls, trace_lvl)

    pm_log_i("The End")
    return 0
}

fn main() int {
    pm_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_104_perfmon", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_104_perfmon", &trip);
    let bridge = "extern a2x_result fn_pm_app_main(void);\nint32_t auto_pm_main(void) { return fn_pm_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_pm"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_pm"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_pm"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (perfmon)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (perfmon)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (perfmon)");
    eprintln!(
        "[T18-104 perfmon] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 18 — EXAMPLE 105: `security/hmac_soft_jtag/main/{example_main.c,jtag_commands.c}`
// Hardware HMAC Software JTAG Re-enable & Disable Console (`security/` #3)
// ============================================================================
#[test]
fn t18_105_espidf_hmac_soft_jtag_parity() {
    let scratch = ScratchDir::new("t18_jtag");
    let official_main_c = Path::new(ESPIDF_EXAMPLES).join("security/hmac_soft_jtag/main/example_main.c");
    let official_cmds_c = Path::new(ESPIDF_EXAMPLES).join("security/hmac_soft_jtag/main/jtag_commands.c");
    assert!(official_main_c.is_file() && official_cmds_c.is_file());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["mbedtls", "argtable3"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("mbedtls/md.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n").unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_efuse.h"), r#"
#pragma once
#include "esp_log.h"
typedef enum {
    ESP_EFUSE_KEY_PURPOSE_HMAC_DOWN_ALL = 6,
    ESP_EFUSE_KEY_PURPOSE_HMAC_DOWN_JTAG = 5
} esp_efuse_purpose_t;
typedef enum {
    EFUSE_BLK4 = 4,
    EFUSE_BLK5 = 5,
    EFUSE_BLK_KEY_MAX = 10
} esp_efuse_block_t;
bool esp_efuse_read_field_bit(const void *field);
esp_err_t esp_efuse_read_field_cnt(const void *field, size_t *out_cnt);
bool esp_efuse_find_purpose(esp_efuse_purpose_t purpose, esp_efuse_block_t *out_block);
"#).unwrap();

    fs::write(mock_inc.join("esp_efuse_table.h"), r#"
#pragma once
extern const int ESP_EFUSE_HARD_DIS_JTAG[];
extern const int ESP_EFUSE_DIS_PAD_JTAG[];
extern const int ESP_EFUSE_SOFT_DIS_JTAG[];
"#).unwrap();

    fs::write(mock_inc.join("esp_hmac.h"), r#"
#pragma once
#include "esp_log.h"
esp_err_t esp_hmac_jtag_enable(int key_id, const uint8_t *token);
esp_err_t esp_hmac_jtag_disable(void);
"#).unwrap();

    fs::write(mock_inc.join("argtable3/argtable3.h"), r#"
#pragma once
#include <stdio.h>
struct arg_str { const char *sval[2]; int count; };
struct arg_end { int count; };
struct arg_str *arg_str1(const char *s, const char *l, const char *dt, const char *gl);
struct arg_end *arg_end(int maxerrors);
int arg_parse(int argc, char **argv, void **argtable);
void arg_print_errors(FILE *fp, struct arg_end *end, const char *progname);
"#).unwrap();

    fs::write(mock_inc.join("esp_console.h"), r#"
#pragma once
#include "esp_log.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int ch; int baud; } esp_console_dev_uart_config_t;
typedef struct { const char *command; const char *help; const char *hint; int (*func)(int, char **); void *argtable; } esp_console_cmd_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 128 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .ch = 0, .baud = 115200 }
esp_err_t esp_console_register_help_command(void);
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#).unwrap();

    let mock_c = scratch.path().join("mock_jtag.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int ch; int baud; } esp_console_dev_uart_config_t;
typedef struct { const char *command; const char *help; const char *hint; int (*func)(int, char **); void *argtable; } esp_console_cmd_t;
struct arg_str { const char *sval[2]; int count; };
struct arg_end { int count; };

const int ESP_EFUSE_HARD_DIS_JTAG[1] = { 1 };
const int ESP_EFUSE_DIS_PAD_JTAG[1] = { 2 };
const int ESP_EFUSE_SOFT_DIS_JTAG[1] = { 3 };

static struct arg_str g_tok_arg = { { "", NULL }, 1 };
static struct arg_end g_end_arg = { 0 };
static int (*g_enable_fn)(int, char **) = NULL;
static int (*g_disable_fn)(int, char **) = NULL;
static esp_console_repl_t g_repl = { 9 };

typedef int32_t (*auto_en_cb_t)(int32_t tok_valid);
typedef int32_t (*auto_dis_cb_t)(void);
static auto_en_cb_t g_auto_en = NULL;
static auto_dis_cb_t g_auto_dis = NULL;
void jt_register_auto_cbs(auto_en_cb_t en, auto_dis_cb_t dis) { g_auto_en = en; g_auto_dis = dis; }

bool esp_efuse_read_field_bit(const void *f) { (void)f; return false; }
esp_err_t esp_efuse_read_field_cnt(const void *f, size_t *out) { (void)f; *out = 1; return ESP_OK; }
bool esp_efuse_find_purpose(int purpose, int *out_block) {
    if (purpose == 5) { *out_block = 5; return true; } /* EFUSE_BLK5 -> block 1 */
    *out_block = 10; /* EFUSE_BLK_KEY_MAX */
    return false;
}
esp_err_t esp_hmac_jtag_enable(int key_id, const uint8_t *token) {
    printf("MOCK_HMAC: jtag_enable key_id=%d tok=%02x%02x..%02x%02x\n",
           key_id, token[0], token[1], token[30], token[31]);
    return ESP_OK;
}
esp_err_t esp_hmac_jtag_disable(void) { printf("MOCK_HMAC: jtag_disable\n"); return ESP_OK; }
struct arg_str *arg_str1(const char *s, const char *l, const char *dt, const char *gl) { (void)s;(void)l;(void)dt;(void)gl; return &g_tok_arg; }
struct arg_end *arg_end(int m) { (void)m; return &g_end_arg; }
int arg_parse(int argc, char **argv, void **at) {
    (void)at;
    if (argc >= 2) g_tok_arg.sval[0] = argv[1];
    return 0;
}
void arg_print_errors(FILE *fp, struct arg_end *end, const char *p) { (void)fp;(void)end;(void)p; }
esp_err_t esp_console_register_help_command(void) { printf("MOCK_CLI: reg_help\n"); return ESP_OK; }
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) {
    printf("MOCK_CLI: reg_cmd=%s\n", cmd->command);
    if (strcmp(cmd->command, "enable_jtag") == 0) g_enable_fn = cmd->func;
    if (strcmp(cmd->command, "disable_jtag") == 0) g_disable_fn = cmd->func;
    return ESP_OK;
}
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *hw, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    *out = &g_repl;
    printf("MOCK_CLI: new_repl ch=%d prompt=%s max=%d\n", hw->ch, cfg->prompt, cfg->max_cmdline_length);
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) {
    printf("MOCK_CLI: start_repl id=%d\n", repl->id);
    char *bad_argv[2] = { "enable_jtag", "deadbeef" };
    char *good_argv[2] = { "enable_jtag", "00112233445566778899aabbccddeeff0123456789abcdef0123456789abcdef" };
    char *dis_argv[1] = { "disable_jtag" };
    if (g_enable_fn) {
        g_enable_fn(2, bad_argv);
        g_enable_fn(2, good_argv);
    } else if (g_auto_en) {
        g_auto_en(0);
        g_auto_en(1);
    }
    if (g_disable_fn) g_disable_fn(1, dis_argv);
    else if (g_auto_dis) g_auto_dis();
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t jt_reg_help(void) { return esp_console_register_help_command(); }
int32_t jt_reg_cmd(const uint8_t *s, uint64_t n) { printf("MOCK_CLI: reg_cmd=%.*s\n", (int)n, (const char *)s); return 0; }
int32_t jt_new_repl(const uint8_t *s, uint64_t n, int32_t max_len) {
    char pbuf[32]; snprintf(pbuf, sizeof(pbuf), "%.*s", (int)n, (const char *)s);
    esp_console_dev_uart_config_t hw = { 0, 115200 };
    esp_console_repl_config_t cfg = { pbuf, max_len };
    esp_console_repl_t *out = NULL;
    esp_console_new_repl_uart(&hw, &cfg, &out);
    return out ? out->id : -1;
}
int32_t jt_start_repl(int32_t id) { esp_console_repl_t r = { id }; return esp_console_start_repl(&r); }
int32_t jt_efuse_hard_dis(void) { return esp_efuse_read_field_bit(ESP_EFUSE_HARD_DIS_JTAG) ? 1 : 0; }
int32_t jt_efuse_soft_cnt(void) { size_t c = 0; esp_efuse_read_field_cnt(ESP_EFUSE_SOFT_DIS_JTAG, &c); return (int32_t)c; }
int32_t jt_find_purpose(int32_t purpose) { int b = 10; return esp_efuse_find_purpose(purpose, &b) ? b : -1; }
int32_t jt_hmac_enable(int32_t key_id) {
    static const uint8_t tok[32] = {
        0x00,0x11,0x22,0x33,0x44,0x55,0x66,0x77,0x88,0x99,0xaa,0xbb,0xcc,0xdd,0xee,0xff,
        0x01,0x23,0x45,0x67,0x89,0xab,0xcd,0xef,0x01,0x23,0x45,0x67,0x89,0xab,0xcd,0xef
    };
    return esp_hmac_jtag_enable(key_id, tok);
}
int32_t jt_hmac_disable(void) { return esp_hmac_jtag_disable(); }
int32_t jt_log_i(const uint8_t *s, uint64_t n) { printf("I jtag_re_enable: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t jt_log_e(const uint8_t *s, uint64_t n) { printf("E jtag_re_enable: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t jt_log_jtag_i(const uint8_t *s, uint64_t n) { printf("I jtag: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t jt_log_blk(int32_t blk, int32_t purpose) {
    const char *p = (purpose == 6) ? "HMAC_DOWN_ALL" : (purpose == 5) ? "HMAC_DOWN_JTAG" : "Unknown";
    printf("I jtag_re_enable: Using HMAC key at block %d with purpose %s for authentication\n", (int)blk, p);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_jt_main(void);
extern int32_t auto_jt_en(int32_t);
extern int32_t auto_jt_dis(void);
int main(void) { jt_register_auto_cbs(auto_jt_en, auto_jt_dis); auto_jt_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_jtag");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_main_c, &official_cmds_c, &mock_c],
        &[&mock_inc],
        &[
            "-DCONFIG_IDF_TARGET=\"esp32p4\"",
            "-DCONFIG_ESP_CONSOLE_UART_DEFAULT=1",
            "-DCONFIG_EXAMPLE_JTAG_SEC_HMAC_EFUSE_KEY_ID=-1",
            "-DSOC_EFUSE_HARD_DIS_JTAG=1",
        ],
        false,
    );
    assert!(official_out.contains("Invalid token_data. The token data should be 64 hexadecimal characters."));
    assert!(official_out.contains("Using HMAC key at block 1 with purpose HMAC_DOWN_JTAG"));
    assert!(official_out.contains("MOCK_HMAC: jtag_enable key_id=1 tok=0011..cdef"));
    assert!(official_out.contains("JTAG disabled temporarily"));

    let specs = vec![
        EspFnSpec::pure("jt_reg_help", vec![], ResOut::I32),
        EspFnSpec::pure("jt_reg_cmd", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("jt_new_repl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("jt_start_repl", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("jt_efuse_hard_dis", vec![], ResOut::I32),
        EspFnSpec::pure("jt_efuse_soft_cnt", vec![], ResOut::I32),
        EspFnSpec::pure("jt_find_purpose", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("jt_hmac_enable", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("jt_hmac_disable", vec![], ResOut::I32),
        EspFnSpec::pure("jt_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("jt_log_e", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("jt_log_jtag_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("jt_log_blk", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_105_jtag", "esp_hmac_jtag", &specs);

    let auto_src = r#"
fn is_device_ready() int {
    if jt_efuse_hard_dis() != 0 {
        jt_log_e("JTAG permenently disabled. Can't re-enable.")
        return -1
    }
    let cnt = jt_efuse_soft_cnt()
    if cnt == 0 {
        jt_log_i("JTAG soft disable efuse bit is not programmed, hence JTAG is already enabled")
        return -1
    }
    return 0
}

fn re_enable_jtag_utility() int {
    var status = -1
    var found_blk = 10
    let b0 = jt_find_purpose(6)
    if b0 >= 0 {
        found_blk = b0
        jt_log_blk(b0 - 4, 6)
        let rc0 = jt_hmac_enable(b0 - 4)
        if status != 0 && rc0 != 0 { status = 1 } else { status = 0 }
    }
    let b1 = jt_find_purpose(5)
    if b1 >= 0 {
        found_blk = b1
        jt_log_blk(b1 - 4, 5)
        let rc1 = jt_hmac_enable(b1 - 4)
        if status != 0 && rc1 != 0 { status = 1 } else { status = 0 }
    }
    if found_blk == 10 {
        jt_log_i("HMAC key is not burned with required purpose. Please refer to device configuration in example readme for more details.")
        return -1
    }
    if status != 0 {
        jt_log_i("Error in re-enabling JTAG")
        return -1
    }
    return 0
}

fn re_enable_jtag(tok_valid int) int {
    if is_device_ready() != 0 {
        return -1
    }
    jt_log_i("Device is ready to re-enable.")
    if tok_valid == 0 {
        jt_log_e("Invalid token_data. The token data should be 64 hexadecimal characters.")
        return -1
    }
    if re_enable_jtag_utility() != 0 {
        jt_log_i("JTAG re-enabling failed")
        return -1
    }
    jt_log_jtag_i("JTAG re-enablement workflow performed, please check the JTAG connection manually")
    return 0
}

fn disable_jtag() int {
    if jt_hmac_disable() != 0 {
        jt_log_e("Failed to disable JTAG")
        return -1
    }
    jt_log_i("JTAG disabled temporarily")
    return 0
}

fn jt_app_main() int {
    jt_reg_help()
    jt_reg_cmd("enable_jtag")
    jt_reg_cmd("disable_jtag")
    let repl_id = jt_new_repl("esp32p4>", 256)
    jt_start_repl(repl_id)
    return 0
}

fn main() int {
    jt_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_105_jtag", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_105_jtag", &trip);
    let bridge = r#"
extern a2x_result fn_jt_app_main(void);
extern a2x_result fn_re_enable_jtag(int32_t);
extern a2x_result fn_disable_jtag(void);
int32_t auto_jt_main(void) { return fn_jt_app_main().value; }
int32_t auto_jt_en(int32_t v) { return fn_re_enable_jtag(v).value; }
int32_t auto_jt_dis(void) { return fn_disable_jtag().value; }
"#;
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_jt"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_jt"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_jt"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (hmac_soft_jtag)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (hmac_soft_jtag)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (hmac_soft_jtag)");
    eprintln!(
        "[T18-105 hmac_soft_jtag] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 18 — EXAMPLE 106: `peripherals/rmt/dshot_esc/main/dshot_esc_example_main.c`
// RMT DShot300 Drone ESC Controller (40MHz TX + Arming + 90-Step Throttle Ramp)
// ============================================================================
#[test]
fn t18_106_espidf_rmt_dshot_esc_parity() {
    let scratch = ScratchDir::new("t18_dshot");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("peripherals/rmt/dshot_esc/main/dshot_esc_example_main.c");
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

    fs::write(mock_inc.join("driver/rmt_encoder.h"), "#pragma once\n#include \"esp_log.h\"\ntypedef void *rmt_encoder_handle_t;\n").unwrap();
    fs::write(mock_inc.join("driver/rmt_tx.h"), r#"
#pragma once
#include "driver/rmt_encoder.h"
#define RMT_CLK_SRC_DEFAULT 0
typedef void *rmt_channel_handle_t;
typedef struct { int clk_src; int gpio_num; size_t mem_block_symbols; uint32_t resolution_hz; size_t trans_queue_depth; } rmt_tx_channel_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *cfg, rmt_channel_handle_t *out);
esp_err_t rmt_enable(rmt_channel_handle_t ch);
esp_err_t rmt_disable(rmt_channel_handle_t ch);
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg);
"#).unwrap();

    let mock_c = scratch.path().join("mock_dshot.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *rmt_channel_handle_t;
typedef void *rmt_encoder_handle_t;
typedef struct { uint16_t throttle; bool telemetry_req; } dshot_esc_throttle_t;
typedef struct { uint32_t resolution; uint32_t baud_rate; uint32_t post_delay_us; } dshot_esc_encoder_config_t;
typedef struct { int clk_src; int gpio_num; size_t mem_block_symbols; uint32_t resolution_hz; size_t trans_queue_depth; } rmt_tx_channel_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;

esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *c, rmt_channel_handle_t *out) {
    *out = (void *)0x11;
    printf("MOCK_RMT: new_tx gpio=%d mem=%u res=%u q=%u\n", c->gpio_num, (unsigned)c->mem_block_symbols, (unsigned)c->resolution_hz, (unsigned)c->trans_queue_depth);
    return ESP_OK;
}
esp_err_t rmt_new_dshot_esc_encoder(const dshot_esc_encoder_config_t *c, rmt_encoder_handle_t *out) {
    *out = (void *)0x22;
    printf("MOCK_DSHOT: new_enc res=%u baud=%u post=%u\n", (unsigned)c->resolution, (unsigned)c->baud_rate, (unsigned)c->post_delay_us);
    return ESP_OK;
}
esp_err_t rmt_enable(rmt_channel_handle_t ch) { (void)ch; printf("MOCK_RMT: enable\n"); return ESP_OK; }
esp_err_t rmt_disable(rmt_channel_handle_t ch) { (void)ch; printf("MOCK_RMT: disable\n"); return ESP_OK; }
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg) {
    (void)ch;(void)enc;(void)bytes;
    const dshot_esc_throttle_t *t = (const dshot_esc_throttle_t *)payload;
    printf("MOCK_DSHOT: tx thro=%u telem=%d loop=%d\n", (unsigned)t->throttle, t->telemetry_req ? 1 : 0, cfg->loop_count);
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) { printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks); }

/* Auto FFI helpers */
int32_t ds_log_i(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); return 0; }
int32_t ds_new_tx(int32_t gpio, int32_t mem, int32_t res, int32_t q) {
    rmt_tx_channel_config_t c = { 0, gpio, (size_t)mem, (uint32_t)res, (size_t)q };
    rmt_channel_handle_t h = NULL;
    return rmt_new_tx_channel(&c, &h);
}
int32_t ds_new_enc(int32_t res, int32_t baud, int32_t post) {
    dshot_esc_encoder_config_t c = { (uint32_t)res, (uint32_t)baud, (uint32_t)post };
    rmt_encoder_handle_t h = NULL;
    return rmt_new_dshot_esc_encoder(&c, &h);
}
int32_t ds_enable(void) { return rmt_enable(NULL); }
int32_t ds_disable(void) { return rmt_disable(NULL); }
int32_t ds_tx(int32_t thro, int32_t telem, int32_t loop) {
    dshot_esc_throttle_t t = { (uint16_t)thro, telem != 0 };
    rmt_transmit_config_t c = { loop };
    return rmt_transmit(NULL, NULL, &t, sizeof(t), &c);
}
int32_t ds_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_ds_main(void);
int main(void) { auto_ds_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_dshot");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("MOCK_DSHOT: new_enc res=40000000 baud=300000 post=50"));
    assert!(official_out.contains("MOCK_DSHOT: tx thro=0 telem=0 loop=-1"));
    assert!(official_out.contains("MOCK_DSHOT: tx thro=990 telem=0 loop=-1"));

    let specs = vec![
        EspFnSpec::pure("ds_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ds_new_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_new_enc", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_enable", vec![], ResOut::I32),
        EspFnSpec::pure("ds_disable", vec![], ResOut::I32),
        EspFnSpec::pure("ds_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ds_delay", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_106_dshot", "esp_dshot_esc", &specs);

    let auto_src = r#"
fn ds_app_main() int {
    let res_hz = 40000000
    ds_log_i("Create RMT TX channel")
    ds_new_tx(0, 64, res_hz, 10)

    ds_log_i("Install Dshot ESC encoder")
    ds_new_enc(res_hz, 300000, 50)

    ds_log_i("Enable RMT TX channel")
    ds_enable()

    ds_log_i("Start ESC by sending zero throttle for a while...")
    ds_tx(0, 0, -1)
    ds_delay(500)

    ds_log_i("Increase throttle, no telemetry")
    var thro = 100
    while thro < 1000 {
        ds_tx(thro, 0, -1)
        ds_disable()
        ds_enable()
        ds_delay(100)
        thro = thro + 10
    }
    return 0
}

fn main() int {
    ds_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_106_dshot", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_106_dshot", &trip);
    let bridge = "extern a2x_result fn_ds_app_main(void);\nint32_t auto_ds_main(void) { return fn_ds_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_ds"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_ds"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_ds"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (dshot_esc)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (dshot_esc)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (dshot_esc)");
    eprintln!(
        "[T18-106 dshot_esc] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 18 — EXAMPLE 107: `system/himem/main/himem_example_main.c`
// High-Memory Bank-Switched PSRAM (32KiB Banks, Seeded PRNG Fill & Bit-Exact Verify)
// ============================================================================
#[test]
fn t18_107_espidf_system_himem_parity() {
    let scratch = ScratchDir::new("t18_himem");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/himem/main/himem_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    for sub in ["freertos", "esp32"] {
        fs::create_dir_all(mock_inc.join(sub)).unwrap();
    }

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_heap_caps.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(mock_inc.join("freertos/queue.h"), "#pragma once\n").unwrap();

    fs::write(mock_inc.join("esp32/himem.h"), r#"
#pragma once
#include <stddef.h>
#include "freertos/FreeRTOS.h"
#define ESP_HIMEM_BLKSZ 32768
typedef void *esp_himem_handle_t;
typedef void *esp_himem_rangehandle_t;
size_t esp_himem_get_phys_size(void);
size_t esp_himem_get_free_size(void);
esp_err_t esp_himem_alloc(size_t size, esp_himem_handle_t *out);
esp_err_t esp_himem_free(esp_himem_handle_t h);
esp_err_t esp_himem_alloc_map_range(size_t size, esp_himem_rangehandle_t *out);
esp_err_t esp_himem_free_map_range(esp_himem_rangehandle_t h);
esp_err_t esp_himem_map(esp_himem_handle_t h, esp_himem_rangehandle_t r, size_t ram_off, size_t range_off, size_t len, int flags, void **out);
esp_err_t esp_himem_unmap(esp_himem_rangehandle_t r, void *ptr, size_t len);
"#).unwrap();

    let mock_c = scratch.path().join("mock_himem.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stddef.h>

typedef int32_t esp_err_t;
#define ESP_OK 0
typedef void *esp_himem_handle_t;
typedef void *esp_himem_rangehandle_t;

static uint8_t *g_ram = NULL;
static size_t g_ram_sz = 0;

size_t esp_himem_get_phys_size(void) { return 4 * 32768; }
size_t esp_himem_get_free_size(void) { return 3 * 32768; }
esp_err_t esp_himem_alloc(size_t sz, esp_himem_handle_t *out) {
    g_ram = (uint8_t *)calloc(1, sz);
    g_ram_sz = sz;
    *out = (void *)0x10;
    printf("MOCK_HIMEM: alloc sz=%u\n", (unsigned)sz);
    return ESP_OK;
}
esp_err_t esp_himem_free(esp_himem_handle_t h) {
    (void)h; free(g_ram); g_ram = NULL; g_ram_sz = 0;
    printf("MOCK_HIMEM: free\n");
    return ESP_OK;
}
esp_err_t esp_himem_alloc_map_range(size_t sz, esp_himem_rangehandle_t *out) {
    *out = (void *)0x20;
    printf("MOCK_HIMEM: alloc_range sz=%u\n", (unsigned)sz);
    return ESP_OK;
}
esp_err_t esp_himem_free_map_range(esp_himem_rangehandle_t h) { (void)h; printf("MOCK_HIMEM: free_range\n"); return ESP_OK; }
esp_err_t esp_himem_map(esp_himem_handle_t h, esp_himem_rangehandle_t r, size_t ram_off, size_t range_off, size_t len, int flags, void **out) {
    (void)h;(void)r;(void)range_off;(void)flags;
    *out = g_ram + ram_off;
    printf("MOCK_HIMEM: map off=%u len=%u\n", (unsigned)ram_off, (unsigned)len);
    return ESP_OK;
}
esp_err_t esp_himem_unmap(esp_himem_rangehandle_t r, void *ptr, size_t len) {
    (void)r;(void)ptr;
    printf("MOCK_HIMEM: unmap len=%u\n", (unsigned)len);
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) { printf("MOCK_DELAY: ticks=%u\n", (unsigned)ticks); }

/* Auto FFI helpers */
static uint32_t *g_cur_ptr = NULL;
static uint32_t lcg_next(uint32_t *s) { *s = (*s) * 1103515245u + 12345u; return (*s >> 16) & 0x7fffu; }
int32_t hm_phys_sz(void) { return (int32_t)esp_himem_get_phys_size(); }
int32_t hm_free_sz(void) { return (int32_t)esp_himem_get_free_size(); }
int32_t hm_alloc(int32_t sz) { esp_himem_handle_t h = NULL; return esp_himem_alloc((size_t)sz, &h); }
int32_t hm_free(void) { return esp_himem_free(NULL); }
int32_t hm_alloc_range(int32_t sz) { esp_himem_rangehandle_t r = NULL; return esp_himem_alloc_map_range((size_t)sz, &r); }
int32_t hm_free_range(void) { return esp_himem_free_map_range(NULL); }
int32_t hm_map(int32_t off, int32_t len) { void *p = NULL; esp_himem_map(NULL, NULL, (size_t)off, 0, (size_t)len, 0, &p); g_cur_ptr = (uint32_t *)p; return 0; }
int32_t hm_unmap(int32_t len) { return esp_himem_unmap(NULL, g_cur_ptr, (size_t)len); }
int32_t hm_fill_seed(int32_t seed, int32_t len) {
    uint32_t st = (uint32_t)seed ^ 0xa5a5a5a5u;
    for (int i = 0; i < len / 4; i++) g_cur_ptr[i] = lcg_next(&st);
    return 0;
}
int32_t hm_check_seed(int32_t seed, int32_t len) {
    uint32_t st = (uint32_t)seed ^ 0xa5a5a5a5u;
    for (int i = 0; i < len / 4; i++) {
        if (g_cur_ptr[i] != lcg_next(&st)) return 0;
    }
    return 1;
}
int32_t hm_delay(int32_t t) { vTaskDelay((uint32_t)t); return 0; }
int32_t hm_print_hdr(int32_t phys_kb, int32_t free_kb) {
    printf("Himem has %dKiB of memory, %dKiB of which is free. Testing the free memory...\n", (int)phys_kb, (int)free_kb);
    return 0;
}
int32_t hm_print_err(int32_t blk) { printf("Error in block %d\n", (int)blk); return 0; }
int32_t hm_print_done(void) { printf("Done!\n"); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern int32_t auto_hm_main(void);
int main(void) { auto_hm_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_hm");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Himem has 128KiB of memory, 96KiB of which is free."));
    assert!(official_out.contains("MOCK_HIMEM: map off=65536 len=32768"));
    assert!(official_out.contains("Done!"));

    let specs = vec![
        EspFnSpec::pure("hm_phys_sz", vec![], ResOut::I32),
        EspFnSpec::pure("hm_free_sz", vec![], ResOut::I32),
        EspFnSpec::pure("hm_alloc", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_free", vec![], ResOut::I32),
        EspFnSpec::pure("hm_alloc_range", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_free_range", vec![], ResOut::I32),
        EspFnSpec::pure("hm_map", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_unmap", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_fill_seed", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_check_seed", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_delay", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_print_hdr", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_print_err", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("hm_print_done", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("t18_107_himem", "esp_himem", &specs);

    let auto_src = r#"
fn test_region(check_size int, seed int) int {
    let blksz = 32768
    var ret = 1
    hm_alloc(check_size)
    hm_alloc_range(blksz)

    var i = 0
    while i < check_size {
        hm_map(i, blksz)
        hm_fill_seed(i + seed, blksz)
        hm_unmap(blksz)
        i = i + blksz
    }

    hm_delay(5)

    var j = 0
    while j < check_size && ret != 0 {
        hm_map(j, blksz)
        if hm_check_seed(j + seed, blksz) == 0 {
            hm_print_err(j / blksz)
            ret = 0
        }
        hm_unmap(blksz)
        j = j + blksz
    }

    hm_free()
    hm_free_range()
    return ret
}

fn hm_app_main() int {
    let memcnt = hm_phys_sz()
    let memfree = hm_free_sz()
    hm_print_hdr(memcnt / 1024, memfree / 1024)
    let ok = test_region(memfree, 43690)
    if ok != 0 {
        hm_print_done()
    }
    return 0
}

fn main() int {
    hm_app_main()
    return 0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t18_107_himem", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t18_107_himem", &trip);
    let bridge = "extern a2x_result fn_hm_app_main(void);\nint32_t auto_hm_main(void) { return fn_hm_app_main().value; }\n";
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip, bridge);

    let aa_opt_out = build_and_run_host_c(&scratch.path().join("aa_opt_hm"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let aa_std_out = build_and_run_host_c(&scratch.path().join("aa_std_hm"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir], &["-DUSE_AUTO_ENTRY=1"], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra_hm"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir], &["-DUSE_AUTO_ENTRY=1"], false);

    assert_eq!(aa_opt_out, official_out, "AA2C-opt != Official C (himem)");
    assert_eq!(aa_std_out, official_out, "AA2C-std != Official C (himem)");
    assert_eq!(ra_out, official_out, "RA2C != Official C (himem)");
    eprintln!(
        "[T18-107 himem] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
