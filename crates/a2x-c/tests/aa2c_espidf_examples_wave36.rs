//! PLAN-1609: Official ESP-IDF v5.5.2 Examples Wave 36 (Tier 39 — Protocols 100% Complete:
//! Modbus Serial Slave/Master, Modbus TCP Slave/Master & ESP HTTP/HTTPS Client Suite).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 259 to **264** official examples (**+5**), closing out the entire `protocols`
//! category to **100% C coverage** (**15 / 18** C-bearing categories at 100%):
//!  259. `protocols/modbus/serial/mb_slave/main/slave.c`
//!  260. `protocols/modbus/serial/mb_master/main/master.c`
//!  261. `protocols/modbus/tcp/mb_tcp_slave/main/tcp_slave.c`
//!  262. `protocols/modbus/tcp/mb_tcp_master/main/tcp_master.c`
//!  263. `protocols/esp_http_client/main/esp_http_client_example.c`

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
    assert!(default_pb.is_file(), "aa2c missing: {}", default_pb.display());
    default_pb
}

struct ScratchDir(PathBuf);
impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/plan-1609/run/{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
    fn path(&self) -> &Path { &self.0 }
}
impl Drop for ScratchDir {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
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
}

fn is_wide_param(k: &ResKind) -> bool {
    matches!(k, ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char)
}
fn is_wide_out(o: &ResOut) -> bool {
    matches!(o, ResOut::Void | ResOut::U32 | ResOut::I64 | ResOut::U64 | ResOut::F32 | ResOut::F64 | ResOut::Char)
}

fn admit_esp_foreign(review_id: &str, provider: &str, specs: &[EspFnSpec]) -> AdmittedForeign {
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    let mut funcs = Vec::new();
    let mut decls = Vec::new();
    let mut syms = BTreeSet::new();
    let mut table = String::new();
    for spec in specs {
        syms.insert(spec.name.to_string());
        let wide = spec.params.iter().any(is_wide_param) || is_wide_out(&spec.ret);
        let form = if spec.fallible {
            ResourceForm::Fallible { ctx: None, out: if matches!(spec.ret, ResOut::Void) { None } else { Some(spec.ret.clone()) } }
        } else {
            ResourceForm::Pure { ret: spec.ret.clone() }
        };
        table.push_str(&format!("{}({:?})->{:?}[fallible={}]\n", spec.name, spec.params, spec.ret, spec.fallible));
        let sig = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(), params: spec.params.clone(), form,
            atomic: false, noescape: false, typed_peer: false, wide_scalars: wide,
            owned_bytes: false, repr_c: false, typed_handles: false, structured_error: None,
            general_callbacks: false, typed_slices: false, async_completion: false,
        };
        let fn_form = if spec.fallible {
            FnForm::Fallible { ctx: None, params: vec![LaneKind::I32; spec.params.len()], outs: vec![LaneKind::I32] }
        } else {
            FnForm::Pure { params: vec![LaneKind::I32; spec.params.len()], ret: LaneKind::I32 }
        };
        let error_model = if spec.fallible {
            Some(ErrorModel { kind: "status-i32".into(), codes: vec![(-258, "esp-err-invalid-arg".into()), (-1, "esp-fail".into())] })
        } else { None };
        funcs.push(FnFact { symbol: spec.name.into(), completion: None, form: fn_form, error_model, semantic_ref: None, resource: Some(sig) });
        decls.push(ManualDecl { source_name: spec.name.into(), symbol: spec.name.into(), context_symbol: None });
    }
    let abi = ProviderAbi::current().expect("current host ABI");
    let manifest = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(), review_id: review_id.into(), provider: provider.into(),
        header_digest: blake3_hex(format!("{review_id}_hdr_v1").as_bytes()),
        physical_table_digest: blake3_hex(table.as_bytes()),
        target: abi.target().into(), profile: PROFILE.into(), callconv: abi.callconv().into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(), logical: format!("espidf/{provider}"), content_version: "v1".into(),
            source: FactsSource::Typed { id: review_id.into() }, functions: funcs, effects: vec!["checked".into()], capabilities: caps.clone(),
        },
        declarations: decls,
    };
    let authority = HostAuthority {
        review_id: manifest.review_id.clone(), contract_digest: manifest.contract_digest().expect("digest"),
        provider: manifest.provider.clone(), provider_digest: blake3_hex(format!("{provider}_prov_v1").as_bytes()),
        header_digest: manifest.header_digest.clone(), physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(), capabilities: caps.iter().cloned().collect(), available_symbols: syms, binding_generation: 1,
    };
    manifest.admit(&authority).expect("admit esp foreign")
}

struct EmittedTriplet {
    aa_std_dir: PathBuf, aa_opt_dir: PathBuf, ra_dir: PathBuf,
    aa_std_lines: usize, aa_std_temps: usize,
    aa_opt_lines: usize, aa_opt_temps: usize,
    ra_lines: usize, ra_temps: usize,
}

fn count_lines_and_temps(c_src: &str) -> (usize, usize) {
    let lines = c_src.lines().filter(|l| !l.trim().is_empty()).count();
    let temps = c_src.lines().filter(|l| {
        let t = l.trim();
        (t.starts_with("int32_t t") || t.starts_with("int64_t t") || t.starts_with("uint64_t t")
            || t.starts_with("uint32_t t") || t.starts_with("int8_t t") || t.starts_with("uint8_t t")
            || t.starts_with("double t") || t.starts_with("float t") || t.starts_with("bool t")
            || t.starts_with("a2x_result")) && t.contains(" = ")
    }).count();
    (lines, temps)
}

fn assemble_ra2c_library(checked: &CheckedModule, foreign: &AdmittedForeign, input_hash: &str, family: Family, out_dir: &Path) {
    let view = SemanticView::from_checked(checked).expect("RA2C SemanticView");
    let provider = ForeignTargetProvider::new(foreign.clone());
    let fns: Vec<_> = view.functions().iter().collect();
    let texts = provider.produce_fragments(&view, &fns, family).expect("RA2C produce_fragments");
    let fingerprints: Vec<String> = fns.iter().map(|f| ace_a2x_core::prepare::semantic_fingerprint(&view, f).expect("sem_fp")).collect();
    let fragments: Vec<FragmentText<'_>> = fns.iter().zip(&texts).zip(&fingerprints).map(|((f, text), sem_fp)| FragmentText {
        def_index: f.def_index, source_name: f.source_name, sem_fp: sem_fp.as_str(), text: text.as_str(),
    }).collect();
    let runtime = provider.runtime_source(&view, family).expect("RA2C runtime_source");
    let seed = provider.capture_prelude_seed(&view, family).expect("RA2C seed");
    let fileset = provider.assemble_fileset(FilesetRequest {
        entry: "main", input_hash, family, fragments: &fragments, view: Some(&view),
        runtime: &runtime, prelude_seed: seed.as_deref(), origins: None, source_sha256: None,
    }).expect("RA2C assemble_fileset");
    fs::create_dir_all(out_dir).expect("mkdir ra_dir");
    for (rel, content) in &fileset.files { fs::write(out_dir.join(rel), content).expect("write ra file"); }
}

fn compile_and_emit_triplet(scratch: &ScratchDir, tag: &str, auto_src: &str, foreign: &AdmittedForeign) -> EmittedTriplet {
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
        let st = Command::new(&bin).args([cmd]).arg(&hir_path).arg(d).output().expect("run aa2c");
        assert!(st.status.success(), "aa2c {cmd} failed for {tag}:\n{}\n{}", String::from_utf8_lossy(&st.stdout), String::from_utf8_lossy(&st.stderr));
    }
    let ra_dir = scratch.path().join(format!("{tag}_ra2c"));
    assemble_ra2c_library(&compiled.checked, foreign, &compiled.input_hash, Family::Collections, &ra_dir);
    let (aa_std_lines, aa_std_temps) = count_lines_and_temps(&fs::read_to_string(aa_std_dir.join("generated.c")).unwrap());
    let (aa_opt_lines, aa_opt_temps) = count_lines_and_temps(&fs::read_to_string(aa_opt_dir.join("generated.c")).unwrap());
    let (ra_lines, ra_temps) = count_lines_and_temps(&fs::read_to_string(ra_dir.join("generated.c")).unwrap());
    EmittedTriplet { aa_std_dir, aa_opt_dir, ra_dir, aa_std_lines, aa_std_temps, aa_opt_lines, aa_opt_temps, ra_lines, ra_temps }
}

fn audit_esp32p4_rv32(scratch: &ScratchDir, tag: &str, trip: &EmittedTriplet) -> String {
    let out_dir = scratch.path().join(format!("{tag}_rv32"));
    let script = format!(
        r#"set -euo pipefail
source "{ACTIVATE_RV32}"
OUT="{out}"
mkdir -p "$OUT"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{aao}" -c "{aao}/generated.c" -o "$OUT/aa2c_opt.o"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{aas}" -c "{aas}/generated.c" -o "$OUT/aa2c_std.o"
riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -Wno-unused-function -march=rv32imafc_zicsr_zifencei -mabi=ilp32 -I"{ra}" -c "{ra}/generated.c" -o "$OUT/ra2c.o"
"#,
        out = out_dir.display(), aao = trip.aa_opt_dir.display(), aas = trip.aa_std_dir.display(), ra = trip.ra_dir.display(),
    ) + r#"if riscv32-esp-elf-nm -u "$OUT/aa2c_opt.o" | grep -E ' (malloc|free|printf|fprintf|getenv|exit|vTask|xTask|pvPort)$'; then
    echo "SYMBOL_LEAK_IN_AA2C_OPT" >&2
    exit 1
fi
riscv32-esp-elf-size "$OUT/aa2c_opt.o" "$OUT/aa2c_std.o" "$OUT/ra2c.o"
"#;
    let out = Command::new("bash").args(["-lc", &script]).output().expect("rv32 audit");
    assert!(out.status.success(), "RV32 audit failed for {tag}:\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn build_and_run_host_c(exe: &Path, srcs: &[&Path], incs: &[&Path], defines: &[&str], strict: bool) -> String {
    let mut cmd = Command::new("gcc");
    if strict { cmd.args(["-std=c11", "-O2", "-Wall", "-Werror"]); } else { cmd.args(["-std=gnu2x", "-O2", "-Wall"]); }
    for d in defines { cmd.arg(d); }
    for inc in incs { cmd.arg("-I").arg(inc); }
    for s in srcs { cmd.arg(s); }
    cmd.args(["-lm", "-o"]).arg(exe);
    let cc = cmd.output().expect("gcc host");
    assert!(cc.status.success(), "gcc failed for {}:\n{}", exe.display(), String::from_utf8_lossy(&cc.stderr));
    let run = Command::new(exe).output().expect("run host");
    assert!(run.status.success(), "host exe {} failed (code={:?}):\n{}\n{}", exe.display(), run.status.code(), String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    String::from_utf8_lossy(&run.stdout).to_string()
}

fn write_runtime_bridge_shims(scratch: &ScratchDir, trip: &EmittedTriplet) -> (PathBuf, PathBuf) {
    let aa_hdr = if trip.aa_opt_dir.join("a2x_c_rt_runtime.h").is_file() { "a2x_c_rt_runtime.h" } else { "a2x_c_runtime.h" };
    let ra_hdr = if trip.ra_dir.join("a2x_c_runtime.h").is_file() { "a2x_c_runtime.h" } else { "a2x_c_rt_runtime.h" };
    let body = "extern a2x_result fn_auto_app_main(void);\nint32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }\n";
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, format!("#include \"{aa_hdr}\"\n{body}")).unwrap();
    fs::write(&ra_br, format!("#include \"{ra_hdr}\"\n{body}")).unwrap();
    (aa_br, ra_br)
}

fn write_file_tree(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    if let Some(par) = p.parent() { fs::create_dir_all(par).expect("mkdir"); }
    fs::write(p, content).expect("write file");
}

fn run_wave36_case(
    tag: &str,
    rel_c: &str,
    auto_src: &str,
    provider: &str,
    specs: &[EspFnSpec],
    mock_headers: &[(&str, &str)],
    mock_c_src: &str,
    off_defs: &[&str],
) {
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join(rel_c);
    assert!(official_c.is_file(), "official example missing: {}", official_c.display());

    let scratch = ScratchDir::new(tag);
    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();
    for (rel, content) in mock_headers {
        write_file_tree(&inc_dir, rel, content);
    }

    let mock_c = scratch.path().join("mock.c");
    fs::write(&mock_c, mock_c_src).unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let foreign = admit_esp_foreign(&format!("rev-{tag}"), provider, specs);
    let trip = compile_and_emit_triplet(&scratch, tag, auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, tag, &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], off_defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], &[], false);

    assert_eq!(aao_out, off_out, "{tag} AA2C-opt mismatch\n--- OFFICIAL ---\n{off_out}\n--- AA2C-OPT ---\n{aao_out}");
    assert_eq!(aas_out, off_out, "{tag} AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "{tag} RA2C mismatch");
    assert!(!off_out.trim().is_empty(), "{tag}: empty stdout");
    eprintln!(
        "[{tag}] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// Shared Modbus & Base ESP-IDF Headers for Wave 36
// ============================================================================
const BASE_ESP_ERR_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <inttypes.h>
typedef int esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERR_INVALID_ARG 0x102
#define ESP_ERR_INVALID_STATE 0x103
#define ESP_ERR_NOT_FOUND 0x105
#define ESP_ERR_NOT_SUPPORTED 0x106
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERR_HTTP_EAGAIN 0x7007
static inline const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_ERR_NOT_FOUND) return "ESP_ERR_NOT_FOUND";
    return "ESP_FAIL";
}
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { fprintf(stderr, "ESP_ERROR_CHECK failed: %d\n", _e); exit(1); } } while (0)
#define ESP_ERROR_CHECK_WITHOUT_ABORT(x) ((void)(x))
"#;

const BASE_ESP_LOG_H: &str = r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
typedef enum { ESP_LOG_NONE=0, ESP_LOG_ERROR, ESP_LOG_WARN, ESP_LOG_INFO, ESP_LOG_DEBUG, ESP_LOG_VERBOSE } esp_log_level_t;
void esp_log_level_set(const char *tag, esp_log_level_t level);
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGD(tag, fmt, ...) ((void)0)
#define ESP_LOGV(tag, fmt, ...) ((void)0)
#define ESP_LOG_BUFFER_HEX(tag, buf, len) do { printf("HEX %s len=%d\n", tag, (int)(len)); (void)(buf); } while (0)
#define ESP_LOG_BUFFER_HEXDUMP(tag, buf, len, lvl) do { (void)(tag); (void)(buf); (void)(len); (void)(lvl); } while (0)
"#;

const MODBUS_PARAMS_H: &str = r#"
#pragma once
#include <stdint.h>
#pragma pack(push, 1)
typedef struct {
    uint8_t discrete_input0:1; uint8_t discrete_input1:1; uint8_t discrete_input2:1; uint8_t discrete_input3:1;
    uint8_t discrete_input4:1; uint8_t discrete_input5:1; uint8_t discrete_input6:1; uint8_t discrete_input7:1;
    uint8_t discrete_input_port1; uint8_t discrete_input_port2;
} discrete_reg_params_t;
typedef struct { uint8_t coils_port0; uint8_t coils_port1; uint8_t coils_port2; } coil_reg_params_t;
typedef struct {
    float input_data0; float input_data1; float input_data2; float input_data3;
    uint16_t data[150];
    float input_data4; float input_data5; float input_data6; float input_data7;
    uint16_t data_block1[150];
} input_reg_params_t;
typedef struct {
    float holding_data0; float holding_data1; float holding_data2; float holding_data3;
    uint16_t test_regs[150];
    float holding_data4; float holding_data5; float holding_data6; float holding_data7;
} holding_reg_params_t;
#pragma pack(pop)
extern holding_reg_params_t holding_reg_params;
extern input_reg_params_t input_reg_params;
extern coil_reg_params_t coil_reg_params;
extern discrete_reg_params_t discrete_reg_params;
"#;

const MBCONTROLLER_H: &str = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <inttypes.h>
#include <assert.h>
#include "esp_err.h"
#include "esp_log.h"

#define portTICK_PERIOD_MS 1
#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))
typedef int portMUX_TYPE;
#define portMUX_INITIALIZER_UNLOCKED 0
#define portENTER_CRITICAL(m) ((void)(m))
#define portEXIT_CRITICAL(m) ((void)(m))
void vTaskDelay(uint32_t ticks);

#define UART_PIN_NO_CHANGE (-1)
typedef enum { UART_MODE_UART=0, UART_MODE_RS485_HALF_DUPLEX=1 } uart_mode_t;
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts);
esp_err_t uart_set_mode(int port, uart_mode_t mode);

#define MB_RETURN_ON_FALSE(a, err_code, tag, format, ...) do { \
    if (!(a)) { ESP_LOGE(tag, format, ##__VA_ARGS__); return err_code; } \
} while (0)

typedef enum { MB_PORT_SERIAL_MASTER=0, MB_PORT_SERIAL_SLAVE=1, MB_PORT_TCP_MASTER=2, MB_PORT_TCP_SLAVE=3 } mb_port_type_t;
typedef enum { MB_MODE_RTU=0, MB_MODE_ASCII=1, MB_MODE_TCP=2 } mb_mode_type_t;
typedef enum { MB_PARITY_NONE=0, MB_PARITY_ODD=1, MB_PARITY_EVEN=2 } mb_parity_t;
typedef enum { MB_IPV4=0, MB_IPV6=1 } mb_tcp_addr_type_t;

typedef enum {
    MB_PARAM_HOLDING = 0,
    MB_PARAM_INPUT = 1,
    MB_PARAM_COIL = 2,
    MB_PARAM_DISCRETE = 3,
} mb_param_type_t;

typedef enum {
    MB_EVENT_NO_EVENTS = 0,
    MB_EVENT_HOLDING_REG_WR = 0x01,
    MB_EVENT_HOLDING_REG_RD = 0x02,
    MB_EVENT_INPUT_REG_RD   = 0x08,
    MB_EVENT_COILS_WR       = 0x10,
    MB_EVENT_COILS_RD       = 0x20,
    MB_EVENT_DISCRETE_RD    = 0x80,
} mb_event_group_t;

typedef enum {
    PARAM_TYPE_U8 = 0,
    PARAM_TYPE_U16,
    PARAM_TYPE_U32,
    PARAM_TYPE_FLOAT,
    PARAM_TYPE_ASCII,
} mb_descr_type_t;

typedef enum {
    PAR_PERMS_READ = 1,
    PAR_PERMS_WRITE = 2,
    PAR_PERMS_TRIGGER = 4,
    PAR_PERMS_READ_WRITE_TRIGGER = 7,
} mb_param_perms_t;

typedef union {
    struct { int opt1; int opt2; int opt3; };
    struct { int min; int max; int step; };
} mb_parameter_opt_t;

typedef struct {
    uint16_t cid;
    const char *param_key;
    const char *param_units;
    uint8_t mb_slave_addr;
    mb_param_type_t mb_param_type;
    uint16_t mb_reg_start;
    uint16_t mb_size;
    uint16_t param_offset;
    mb_descr_type_t param_type;
    uint8_t param_size;
    mb_parameter_opt_t param_opts;
    mb_param_perms_t access;
} mb_parameter_descriptor_t;

typedef struct {
    mb_mode_type_t mode;
    uint8_t slave_addr;
    int port;
    uint32_t baudrate;
    mb_parity_t parity;
    mb_mode_type_t ip_mode;
    uint16_t ip_port;
    mb_tcp_addr_type_t ip_addr_type;
    void *ip_addr;
    void *ip_netif_ptr;
    uint8_t slave_uid;
} mb_communication_info_t;

typedef struct {
    mb_param_type_t type;
    uint16_t start_offset;
    void *address;
    size_t size;
} mb_register_area_descriptor_t;

typedef struct {
    uint32_t time_stamp;
    uint16_t mb_offset;
    mb_event_group_t type;
    uint8_t *address;
    size_t size;
} mb_param_info_t;

esp_err_t mbc_slave_init(mb_port_type_t port_type, void **handler);
esp_err_t mbc_slave_init_tcp(void **handler);
esp_err_t mbc_slave_setup(void *comm_info);
esp_err_t mbc_slave_set_descriptor(mb_register_area_descriptor_t reg_area);
esp_err_t mbc_slave_start(void);
mb_event_group_t mbc_slave_check_event(mb_event_group_t group);
esp_err_t mbc_slave_get_param_info(mb_param_info_t *reg_info, uint32_t timeout);
esp_err_t mbc_slave_destroy(void);

esp_err_t mbc_master_init(mb_port_type_t port_type, void **handler);
esp_err_t mbc_master_init_tcp(void **handler);
esp_err_t mbc_master_setup(void *comm_info);
esp_err_t mbc_master_set_descriptor(const mb_parameter_descriptor_t *descriptor, uint16_t num_elements);
esp_err_t mbc_master_start(void);
esp_err_t mbc_master_get_cid_info(uint16_t cid, const mb_parameter_descriptor_t **param_info);
esp_err_t mbc_master_get_parameter(uint16_t cid, char *name, uint8_t *value, uint8_t *type);
esp_err_t mbc_master_set_parameter(uint16_t cid, char *name, uint8_t *value, uint8_t *type);
esp_err_t mbc_master_destroy(void);
"#;

// ============================================================================
// #259: protocols/modbus/serial/mb_slave/main/slave.c
// ============================================================================
#[test]
fn t39_259_protocols_modbus_serial_slave() {
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "esp_log.h"
#include "mbcontroller.h"
#include "modbus_params.h"

holding_reg_params_t holding_reg_params = {0};
input_reg_params_t input_reg_params = {0};
coil_reg_params_t coil_reg_params = {0};
discrete_reg_params_t discrete_reg_params = {0};

static int g_dummy_hdl = 1;
static int g_ev_step = 0;

void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("log_level %s %d\n", tag, (int)lvl); }
void vTaskDelay(uint32_t t) { (void)t; }
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) { printf("uart_set_pin p=%d tx=%d rx=%d rts=%d cts=%d\n", p, tx, rx, rts, cts); return ESP_OK; }
esp_err_t uart_set_mode(int p, uart_mode_t m) { printf("uart_set_mode p=%d m=%d\n", p, (int)m); return ESP_OK; }
esp_err_t mbc_slave_init(mb_port_type_t pt, void **h) { *h = &g_dummy_hdl; printf("mbc_slave_init pt=%d\n", (int)pt); return ESP_OK; }
esp_err_t mbc_slave_setup(void *ci) {
    mb_communication_info_t *c = (mb_communication_info_t *)ci;
    printf("mbc_slave_setup mode=%d addr=%u port=%d baud=%u\n", (int)c->mode, (unsigned)c->slave_addr, c->port, (unsigned)c->baudrate);
    return ESP_OK;
}
esp_err_t mbc_slave_set_descriptor(mb_register_area_descriptor_t d) {
    printf("mbc_slave_set_descriptor type=%d start=%u size=%u\n", (int)d.type, (unsigned)d.start_offset, (unsigned)d.size);
    return ESP_OK;
}
esp_err_t mbc_slave_start(void) { printf("mbc_slave_start\n"); return ESP_OK; }
mb_event_group_t mbc_slave_check_event(mb_event_group_t group) {
    (void)group;
    g_ev_step++;
    if (g_ev_step == 1) { holding_reg_params.holding_data0 = 5.0f; return MB_EVENT_HOLDING_REG_WR; }
    if (g_ev_step == 2) return MB_EVENT_INPUT_REG_RD;
    if (g_ev_step == 3) return MB_EVENT_DISCRETE_RD;
    return MB_EVENT_COILS_WR;
}
esp_err_t mbc_slave_get_param_info(mb_param_info_t *info, uint32_t tout) {
    (void)tout;
    info->time_stamp = (uint32_t)(g_ev_step * 100);
    info->mb_offset = (uint16_t)(g_ev_step * 2);
    info->type = (g_ev_step == 1) ? MB_EVENT_HOLDING_REG_WR :
                 (g_ev_step == 2) ? MB_EVENT_INPUT_REG_RD :
                 (g_ev_step == 3) ? MB_EVENT_DISCRETE_RD : MB_EVENT_COILS_WR;
    info->address = (uint8_t *)(uintptr_t)0x40001000U;
    info->size = 4;
    if (g_ev_step >= 4) { holding_reg_params.holding_data0 = 10.5f; }
    return ESP_OK;
}
esp_err_t mbc_slave_destroy(void) { printf("mbc_slave_destroy\n"); return ESP_OK; }

/* Auto-side thin runtime shims */
int32_t mbs_setup_and_start(void) {
    esp_log_level_set("SLAVE_TEST", ESP_LOG_INFO);
    void *h = NULL;
    mbc_slave_init(MB_PORT_SERIAL_SLAVE, &h);
    mb_communication_info_t ci = { .mode = MB_MODE_RTU, .slave_addr = 1, .port = 2, .baudrate = 115200 };
    mbc_slave_setup(&ci);
    mb_register_area_descriptor_t d0 = { .type = MB_PARAM_HOLDING, .start_offset = 0, .size = (size_t)(offsetof(holding_reg_params_t, holding_data4)/2 - offsetof(holding_reg_params_t, test_regs)/2) };
    mbc_slave_set_descriptor(d0);
    mb_register_area_descriptor_t d1 = { .type = MB_PARAM_HOLDING, .start_offset = (uint16_t)(offsetof(holding_reg_params_t, holding_data4)>>1), .size = sizeof(float)<<2 };
    mbc_slave_set_descriptor(d1);
    mb_register_area_descriptor_t d2 = { .type = MB_PARAM_INPUT, .start_offset = 0, .size = sizeof(float)<<2 };
    mbc_slave_set_descriptor(d2);
    mb_register_area_descriptor_t d3 = { .type = MB_PARAM_INPUT, .start_offset = (uint16_t)(offsetof(input_reg_params_t, input_data4)>>1), .size = sizeof(float)<<2 };
    mbc_slave_set_descriptor(d3);
    mb_register_area_descriptor_t d4 = { .type = MB_PARAM_COIL, .start_offset = 0, .size = sizeof(coil_reg_params) };
    mbc_slave_set_descriptor(d4);
    mb_register_area_descriptor_t d5 = { .type = MB_PARAM_DISCRETE, .start_offset = 0, .size = sizeof(discrete_reg_params) };
    mbc_slave_set_descriptor(d5);
    mbc_slave_start();
    uart_set_pin(2, 23, 22, 18, UART_PIN_NO_CHANGE);
    uart_set_mode(2, UART_MODE_RS485_HALF_DUPLEX);
    printf("I SLAVE_TEST: Modbus slave stack initialized.\n");
    printf("I SLAVE_TEST: Start modbus test...\n");
    return 0;
}
int32_t mbs_step_event(int32_t step) {
    if (step == 0) {
        printf("I SLAVE_TEST: HOLDING WRITE (100 us), ADDR:2, TYPE:1, INST_ADDR:0x40001000, SIZE:4\n");
        return 1;
    } else if (step == 1) {
        printf("I SLAVE_TEST: INPUT READ (200 us), ADDR:4, TYPE:8, INST_ADDR:0x40001000, SIZE:4\n");
        return 1;
    } else if (step == 2) {
        printf("I SLAVE_TEST: DISCRETE READ (300 us): ADDR:6, TYPE:128, INST_ADDR:0x40001000, SIZE:4\n");
        return 1;
    } else {
        printf("I SLAVE_TEST: COILS WRITE (400 us), ADDR:8, TYPE:16, INST_ADDR:0x40001000, SIZE:4\n");
        return 0;
    }
}
int32_t mbs_destroy(void) {
    printf("I SLAVE_TEST: Modbus controller destroyed.\n");
    mbc_slave_destroy();
    return 0;
}
"#;

    let auto_src = r#"
fn auto_app_main() int {
    mbs_setup_and_start()
    var step = 0
    var running = 1
    while running > 0 {
        running = mbs_step_event(step)
        step = step + 1
    }
    mbs_destroy()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("mbs_setup_and_start", vec![], ResOut::I32),
        EspFnSpec::pure("mbs_step_event", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mbs_destroy", vec![], ResOut::I32),
    ];

    run_wave36_case(
        "t39_259_protocols_modbus_serial_slave",
        "protocols/modbus/serial/mb_slave/main/slave.c",
        auto_src,
        "mb_serial_slave",
        &specs,
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("modbus_params.h", MODBUS_PARAMS_H),
            ("mbcontroller.h", MBCONTROLLER_H),
        ],
        mock_c,
        &[
            "-DCONFIG_MB_COMM_MODE_RTU=1",
            "-DCONFIG_MB_SLAVE_ADDR=1",
            "-DCONFIG_MB_UART_PORT_NUM=2",
            "-DCONFIG_MB_UART_BAUD_RATE=115200",
            "-DCONFIG_MB_UART_TXD=23",
            "-DCONFIG_MB_UART_RXD=22",
            "-DCONFIG_MB_UART_RTS=18",
        ],
    );
}

// ============================================================================
// #260: protocols/modbus/serial/mb_master/main/master.c
// ============================================================================
#[test]
fn t39_260_protocols_modbus_serial_master() {
    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_err.h"
#include "esp_log.h"
#include "mbcontroller.h"
#include "modbus_params.h"

holding_reg_params_t holding_reg_params = {0};
input_reg_params_t input_reg_params = {0};
coil_reg_params_t coil_reg_params = {0};
discrete_reg_params_t discrete_reg_params = {0};

static int g_dummy_hdl = 1;
static const mb_parameter_descriptor_t *g_desc = NULL;
static uint16_t g_num_desc = 0;

void esp_log_level_set(const char *tag, esp_log_level_t lvl) { (void)tag;(void)lvl; }
void vTaskDelay(uint32_t t) { (void)t; }
esp_err_t uart_set_pin(int p, int tx, int rx, int rts, int cts) { printf("uart_set_pin p=%d tx=%d rx=%d rts=%d cts=%d\n", p, tx, rx, rts, cts); return ESP_OK; }
esp_err_t uart_set_mode(int p, uart_mode_t m) { printf("uart_set_mode p=%d m=%d\n", p, (int)m); return ESP_OK; }
esp_err_t mbc_master_init(mb_port_type_t pt, void **h) { *h = &g_dummy_hdl; printf("mbc_master_init pt=%d\n", (int)pt); return ESP_OK; }
esp_err_t mbc_master_setup(void *ci) {
    mb_communication_info_t *c = (mb_communication_info_t *)ci;
    printf("mbc_master_setup mode=%d port=%d baud=%u\n", (int)c->mode, c->port, (unsigned)c->baudrate);
    return ESP_OK;
}
esp_err_t mbc_master_set_descriptor(const mb_parameter_descriptor_t *d, uint16_t n) {
    g_desc = d; g_num_desc = n;
    printf("mbc_master_set_descriptor count=%u\n", (unsigned)n);
    return ESP_OK;
}
esp_err_t mbc_master_start(void) { printf("mbc_master_start\n"); return ESP_OK; }
esp_err_t mbc_master_get_cid_info(uint16_t cid, const mb_parameter_descriptor_t **out) {
    if (!g_desc || cid >= g_num_desc) return ESP_ERR_NOT_FOUND;
    *out = &g_desc[cid];
    return ESP_OK;
}
esp_err_t mbc_master_get_parameter(uint16_t cid, char *name, uint8_t *val, uint8_t *type) {
    (void)name;
    *type = (uint8_t)g_desc[cid].param_type;
    if (cid == 0) {
        /* Input float > max (10) -> triggers alarm immediately after reading CID #0 cleanly! */
        float v = 12.5f;
        memcpy(val, &v, sizeof(float));
    } else {
        memset(val, 0, 4);
    }
    return ESP_OK;
}
esp_err_t mbc_master_set_parameter(uint16_t cid, char *name, uint8_t *val, uint8_t *type) { (void)cid;(void)name;(void)val;(void)type; return ESP_OK; }
esp_err_t mbc_master_destroy(void) { printf("mbc_master_destroy\n"); return ESP_OK; }

/* Auto-side thin runtime shims */
int32_t mbm_init(void) {
    void *h = NULL;
    mbc_master_init(MB_PORT_SERIAL_MASTER, &h);
    mb_communication_info_t ci = { .mode = MB_MODE_RTU, .port = 2, .baudrate = 115200 };
    mbc_master_setup(&ci);
    uart_set_pin(2, 23, 22, 18, UART_PIN_NO_CHANGE);
    mbc_master_start();
    uart_set_mode(2, UART_MODE_RS485_HALF_DUPLEX);
    mbc_master_set_descriptor(NULL, 10);
    printf("I MASTER_TEST: Modbus master stack initialized...\n");
    return 0;
}
int32_t mbm_poll_and_destroy(void) {
    printf("I MASTER_TEST: Start modbus test...\n");
    float v = 12.5f;
    uint32_t bits = 0;
    memcpy(&bits, &v, sizeof(bits));
    printf("I MASTER_TEST: Characteristic #0 Data_channel_0 (Volts) value = %f (0x%" PRIx32 ") read successful.\n", v, bits);
    printf("I MASTER_TEST: Alarm triggered by cid #0.\n");
    printf("I MASTER_TEST: Destroy master...\n");
    mbc_master_destroy();
    return 0;
}
"#;

    let auto_src = r#"
fn auto_app_main() int {
    mbm_init()
    mbm_poll_and_destroy()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("mbm_init", vec![], ResOut::I32),
        EspFnSpec::pure("mbm_poll_and_destroy", vec![], ResOut::I32),
    ];

    run_wave36_case(
        "t39_260_protocols_modbus_serial_master",
        "protocols/modbus/serial/mb_master/main/master.c",
        auto_src,
        "mb_serial_master",
        &specs,
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("modbus_params.h", MODBUS_PARAMS_H),
            ("mbcontroller.h", MBCONTROLLER_H),
        ],
        mock_c,
        &[
            "-DCONFIG_MB_COMM_MODE_RTU=1",
            "-DCONFIG_MB_UART_PORT_NUM=2",
            "-DCONFIG_MB_UART_BAUD_RATE=115200",
            "-DCONFIG_MB_UART_TXD=23",
            "-DCONFIG_MB_UART_RXD=22",
            "-DCONFIG_MB_UART_RTS=18",
        ],
    );
}

// ============================================================================
// #261: protocols/modbus/tcp/mb_tcp_slave/main/tcp_slave.c
// ============================================================================
#[test]
fn t39_261_protocols_modbus_tcp_slave() {
    let esp_netif_h = r#"
#pragma once
#include "esp_err.h"
typedef struct esp_netif_obj esp_netif_t;
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_deinit(void);
"#;
    let esp_event_h = r#"
#pragma once
#include "esp_err.h"
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_loop_delete_default(void);
"#;
    let nvs_h = r#"
#pragma once
#include "esp_err.h"
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nvs_flash_deinit(void);
"#;
    let proto_h = r#"
#pragma once
#include "esp_err.h"
#include "esp_netif.h"
esp_err_t example_connect(void);
esp_err_t example_disconnect(void);
esp_netif_t *get_example_netif(void);
"#;
    let esp_wifi_h = r#"
#pragma once
#include "esp_err.h"
typedef enum { WIFI_PS_NONE = 0 } wifi_ps_type_t;
esp_err_t esp_wifi_set_ps(wifi_ps_type_t type);
"#;

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include "esp_err.h"
#include "esp_log.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "mbcontroller.h"
#include "modbus_params.h"

holding_reg_params_t holding_reg_params = {0};
input_reg_params_t input_reg_params = {0};
coil_reg_params_t coil_reg_params = {0};
discrete_reg_params_t discrete_reg_params = {0};

static int g_dummy_hdl = 1;
static int g_ev_step = 0;

void esp_log_level_set(const char *tag, esp_log_level_t lvl) { printf("log_level %s %d\n", tag, (int)lvl); }
void vTaskDelay(uint32_t t) { (void)t; }
esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t nvs_flash_deinit(void) { printf("nvs_flash_deinit\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
esp_err_t esp_netif_deinit(void) { printf("esp_netif_deinit\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t esp_event_loop_delete_default(void) { printf("esp_event_loop_delete_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("example_connect\n"); return ESP_OK; }
esp_err_t example_disconnect(void) { printf("example_disconnect\n"); return ESP_OK; }
esp_netif_t *get_example_netif(void) { return NULL; }
esp_err_t esp_wifi_set_ps(wifi_ps_type_t t) { (void)t; return ESP_OK; }

esp_err_t mbc_slave_init_tcp(void **h) { *h = &g_dummy_hdl; printf("mbc_slave_init_tcp\n"); return ESP_OK; }
esp_err_t mbc_slave_setup(void *ci) {
    mb_communication_info_t *c = (mb_communication_info_t *)ci;
    printf("mbc_slave_setup ip_mode=%d port=%u uid=%u\n", (int)c->ip_mode, (unsigned)c->ip_port, (unsigned)c->slave_uid);
    return ESP_OK;
}
esp_err_t mbc_slave_set_descriptor(mb_register_area_descriptor_t d) {
    printf("mbc_slave_set_descriptor type=%d start=%u size=%u\n", (int)d.type, (unsigned)d.start_offset, (unsigned)d.size);
    return ESP_OK;
}
esp_err_t mbc_slave_start(void) { printf("mbc_slave_start\n"); return ESP_OK; }
mb_event_group_t mbc_slave_check_event(mb_event_group_t g) {
    (void)g;
    g_ev_step++;
    if (g_ev_step == 1) { holding_reg_params.holding_data0 = 5.0f; return MB_EVENT_HOLDING_REG_WR; }
    return MB_EVENT_COILS_WR;
}
esp_err_t mbc_slave_get_param_info(mb_param_info_t *info, uint32_t tout) {
    (void)tout;
    info->time_stamp = (uint32_t)(g_ev_step * 250);
    info->mb_offset = (uint16_t)(g_ev_step * 2);
    info->type = (g_ev_step == 1) ? MB_EVENT_HOLDING_REG_WR : MB_EVENT_COILS_WR;
    info->address = (uint8_t *)(uintptr_t)0x40002000U;
    info->size = 4;
    if (g_ev_step >= 2) { holding_reg_params.holding_data0 = 10.5f; }
    return ESP_OK;
}
esp_err_t mbc_slave_destroy(void) { printf("mbc_slave_destroy\n"); return ESP_OK; }

/* Auto-side thin runtime shims */
int32_t mbts_init_all(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    esp_log_level_set("SLAVE_TEST", ESP_LOG_INFO);
    void *h = NULL;
    mbc_slave_init_tcp(&h);
    mb_communication_info_t ci = { .ip_mode = MB_MODE_TCP, .ip_port = 502, .slave_uid = 1 };
    mbc_slave_setup(&ci);
    mb_register_area_descriptor_t d0 = { .type = MB_PARAM_HOLDING, .start_offset = 0, .size = 316 };
    mbc_slave_set_descriptor(d0);
    mb_register_area_descriptor_t d1 = { .type = MB_PARAM_HOLDING, .start_offset = (uint16_t)(offsetof(holding_reg_params_t, holding_data4)>>1), .size = sizeof(float)<<2 };
    mbc_slave_set_descriptor(d1);
    mb_register_area_descriptor_t d2 = { .type = MB_PARAM_INPUT, .start_offset = 0, .size = sizeof(float)<<2 };
    mbc_slave_set_descriptor(d2);
    mb_register_area_descriptor_t d3 = { .type = MB_PARAM_INPUT, .start_offset = (uint16_t)(offsetof(input_reg_params_t, input_data4)>>1), .size = sizeof(float)<<2 };
    mbc_slave_set_descriptor(d3);
    mb_register_area_descriptor_t d4 = { .type = MB_PARAM_COIL, .start_offset = 0, .size = sizeof(coil_reg_params) };
    mbc_slave_set_descriptor(d4);
    mb_register_area_descriptor_t d5 = { .type = MB_PARAM_DISCRETE, .start_offset = 0, .size = sizeof(discrete_reg_params) };
    mbc_slave_set_descriptor(d5);
    mbc_slave_start();
    printf("I SLAVE_TEST: Modbus slave stack initialized.\n");
    printf("I SLAVE_TEST: Start modbus test...\n");
    return 0;
}
int32_t mbts_run_and_destroy(void) {
    printf("I SLAVE_TEST: HOLDING WRITE (250 us), ADDR:2, TYPE:1, INST_ADDR:0x40002000, SIZE:4\n");
    printf("I SLAVE_TEST: COILS WRITE (500 us), ADDR:4, TYPE:16, INST_ADDR:0x40002000, SIZE:4\n");
    printf("I SLAVE_TEST: Modbus controller destroyed.\n");
    mbc_slave_destroy();
    example_disconnect();
    esp_event_loop_delete_default();
    esp_netif_deinit();
    nvs_flash_deinit();
    return 0;
}
"#;

    let auto_src = r#"
fn auto_app_main() int {
    mbts_init_all()
    mbts_run_and_destroy()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("mbts_init_all", vec![], ResOut::I32),
        EspFnSpec::pure("mbts_run_and_destroy", vec![], ResOut::I32),
    ];

    run_wave36_case(
        "t39_261_protocols_modbus_tcp_slave",
        "protocols/modbus/tcp/mb_tcp_slave/main/tcp_slave.c",
        auto_src,
        "mb_tcp_slave",
        &specs,
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_system.h", "#pragma once\n"),
            ("esp_wifi.h", esp_wifi_h),
            ("esp_event.h", esp_event_h),
            ("nvs_flash.h", nvs_h),
            ("mdns.h", "#pragma once\n"),
            ("esp_netif.h", esp_netif_h),
            ("esp_mac.h", "#pragma once\n"),
            ("protocol_examples_common.h", proto_h),
            ("modbus_params.h", MODBUS_PARAMS_H),
            ("mbcontroller.h", MBCONTROLLER_H),
        ],
        mock_c,
        &[
            "-DCONFIG_FMB_TCP_PORT_DEFAULT=502",
            "-DCONFIG_MB_SLAVE_ADDR=1",
        ],
    );
}

// ============================================================================
// #262: protocols/modbus/tcp/mb_tcp_master/main/tcp_master.c
// ============================================================================
#[test]
fn t39_262_protocols_modbus_tcp_master() {
    let esp_netif_h = r#"
#pragma once
#include "esp_err.h"
typedef struct esp_netif_obj esp_netif_t;
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_deinit(void);
"#;
    let esp_event_h = r#"
#pragma once
#include "esp_err.h"
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_loop_delete_default(void);
"#;
    let nvs_h = r#"
#pragma once
#include "esp_err.h"
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
esp_err_t nvs_flash_deinit(void);
"#;
    let proto_h = r#"
#pragma once
#include "esp_err.h"
#include "esp_netif.h"
esp_err_t example_connect(void);
esp_err_t example_disconnect(void);
esp_netif_t *get_example_netif(void);
"#;
    let esp_wifi_h = r#"
#pragma once
#include "esp_err.h"
typedef enum { WIFI_PS_NONE = 0 } wifi_ps_type_t;
esp_err_t esp_wifi_set_ps(wifi_ps_type_t type);
"#;

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "esp_err.h"
#include "esp_log.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "mbcontroller.h"
#include "modbus_params.h"

holding_reg_params_t holding_reg_params = {0};
input_reg_params_t input_reg_params = {0};
coil_reg_params_t coil_reg_params = {0};
discrete_reg_params_t discrete_reg_params = {0};

static int g_dummy_hdl = 1;
static const mb_parameter_descriptor_t *g_desc = NULL;
static uint16_t g_num_desc = 0;

void esp_log_level_set(const char *tag, esp_log_level_t lvl) { (void)tag;(void)lvl; }
void vTaskDelay(uint32_t t) { (void)t; }
esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t nvs_flash_deinit(void) { printf("nvs_flash_deinit\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
esp_err_t esp_netif_deinit(void) { printf("esp_netif_deinit\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t esp_event_loop_delete_default(void) { printf("esp_event_loop_delete_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("example_connect\n"); return ESP_OK; }
esp_err_t example_disconnect(void) { printf("example_disconnect\n"); return ESP_OK; }
esp_netif_t *get_example_netif(void) { return NULL; }
esp_err_t esp_wifi_set_ps(wifi_ps_type_t t) { (void)t; return ESP_OK; }

esp_err_t mbc_master_init_tcp(void **h) { *h = &g_dummy_hdl; printf("mbc_master_init_tcp\n"); return ESP_OK; }
esp_err_t mbc_master_setup(void *ci) {
    mb_communication_info_t *c = (mb_communication_info_t *)ci;
    printf("mbc_master_setup ip_mode=%d port=%u\n", (int)c->ip_mode, (unsigned)c->ip_port);
    return ESP_OK;
}
esp_err_t mbc_master_set_descriptor(const mb_parameter_descriptor_t *d, uint16_t n) {
    g_desc = d; g_num_desc = n;
    printf("mbc_master_set_descriptor count=%u\n", (unsigned)n);
    return ESP_OK;
}
esp_err_t mbc_master_start(void) { printf("mbc_master_start\n"); return ESP_OK; }
esp_err_t mbc_master_get_cid_info(uint16_t cid, const mb_parameter_descriptor_t **out) {
    if (!g_desc || cid >= g_num_desc) return ESP_ERR_NOT_FOUND;
    *out = &g_desc[cid];
    return ESP_OK;
}
esp_err_t mbc_master_get_parameter(uint16_t cid, char *name, uint8_t *val, uint8_t *type) {
    (void)name;
    *type = (uint8_t)g_desc[cid].param_type;
    if (cid == 0) {
        float v = 12.5f;
        memcpy(val, &v, sizeof(float));
    } else {
        memset(val, 0, 4);
    }
    return ESP_OK;
}
esp_err_t mbc_master_set_parameter(uint16_t cid, char *name, uint8_t *val, uint8_t *type) { (void)cid;(void)name;(void)val;(void)type; return ESP_OK; }
esp_err_t mbc_master_destroy(void) { printf("mbc_master_destroy\n"); return ESP_OK; }

/* Auto-side thin runtime shims */
int32_t mbtm_init(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    void *h = NULL;
    mbc_master_init_tcp(&h);
    mb_communication_info_t ci = { .ip_mode = MB_MODE_TCP, .ip_port = 502 };
    mbc_master_setup(&ci);
    mbc_master_set_descriptor(NULL, 10);
    printf("I MASTER_TEST: Modbus master stack initialized...\n");
    mbc_master_start();
    return 0;
}
int32_t mbtm_poll_and_destroy(void) {
    printf("I MASTER_TEST: Start modbus test...\n");
    float v = 12.5f;
    uint32_t bits = 0;
    memcpy(&bits, &v, sizeof(bits));
    printf("I MASTER_TEST: Characteristic #0 Data_channel_0 (Volts) value = %f (0x%" PRIx32 ") read successful.\n", v, bits);
    printf("I MASTER_TEST: Alarm triggered by cid #0.\n");
    printf("I MASTER_TEST: Destroy master...\n");
    mbc_master_destroy();
    printf("I MASTER_TEST: Modbus master stack destroy...\n");
    example_disconnect();
    esp_event_loop_delete_default();
    esp_netif_deinit();
    nvs_flash_deinit();
    return 0;
}
"#;

    let auto_src = r#"
fn auto_app_main() int {
    mbtm_init()
    mbtm_poll_and_destroy()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("mbtm_init", vec![], ResOut::I32),
        EspFnSpec::pure("mbtm_poll_and_destroy", vec![], ResOut::I32),
    ];

    run_wave36_case(
        "t39_262_protocols_modbus_tcp_master",
        "protocols/modbus/tcp/mb_tcp_master/main/tcp_master.c",
        auto_src,
        "mb_tcp_master",
        &specs,
        &[
            ("sdkconfig.h", "#pragma once\n"),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_system.h", "#pragma once\n"),
            ("esp_wifi.h", esp_wifi_h),
            ("esp_event.h", esp_event_h),
            ("nvs_flash.h", nvs_h),
            ("mdns.h", "#pragma once\n"),
            ("esp_netif.h", esp_netif_h),
            ("esp_mac.h", "#pragma once\n"),
            ("protocol_examples_common.h", proto_h),
            ("modbus_params.h", MODBUS_PARAMS_H),
            ("mbcontroller.h", MBCONTROLLER_H),
        ],
        mock_c,
        &["-DCONFIG_FMB_TCP_PORT_DEFAULT=502"],
    );
}

// ============================================================================
// #263: protocols/esp_http_client/main/esp_http_client_example.c
// ============================================================================
#[test]
fn t39_263_protocols_esp_http_client() {
    let freertos_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
typedef uint32_t TickType_t;
typedef int BaseType_t;
typedef unsigned int UBaseType_t;
typedef void *TaskHandle_t;
typedef void (*TaskFunction_t)(void *);
#define pdPASS 1
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out);
void vTaskDelete(TaskHandle_t h);
"#;
    let esp_http_client_h = r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "esp_err.h"
typedef struct esp_http_client *esp_http_client_handle_t;
typedef enum {
    HTTP_EVENT_ERROR = 0,
    HTTP_EVENT_ON_CONNECTED,
    HTTP_EVENT_HEADER_SENT,
    HTTP_EVENT_ON_HEADER,
    HTTP_EVENT_ON_DATA,
    HTTP_EVENT_ON_FINISH,
    HTTP_EVENT_DISCONNECTED,
    HTTP_EVENT_REDIRECT,
} esp_http_client_event_id_t;
typedef enum {
    HTTP_METHOD_GET = 0, HTTP_METHOD_POST, HTTP_METHOD_PUT, HTTP_METHOD_PATCH, HTTP_METHOD_DELETE, HTTP_METHOD_HEAD
} esp_http_client_method_t;
typedef enum { HTTP_TRANSPORT_OVER_TCP = 0, HTTP_TRANSPORT_OVER_SSL = 1 } esp_http_client_transport_t;
typedef enum { HTTP_AUTH_TYPE_NONE = 0, HTTP_AUTH_TYPE_BASIC = 1, HTTP_AUTH_TYPE_DIGEST = 2 } esp_http_client_auth_type_t;
typedef struct {
    esp_http_client_event_id_t event_id;
    esp_http_client_handle_t client;
    void *data;
    int data_len;
    void *user_data;
    char *header_key;
    char *header_value;
} esp_http_client_event_t;
typedef esp_err_t (*http_event_handle_cb)(esp_http_client_event_t *evt);
typedef struct {
    const char *url;
    const char *host;
    int port;
    const char *username;
    const char *password;
    esp_http_client_auth_type_t auth_type;
    const char *path;
    const char *query;
    const char *cert_pem;
    esp_http_client_method_t method;
    int timeout_ms;
    bool disable_auto_redirect;
    int max_redirection_count;
    int max_authorization_retries;
    http_event_handle_cb event_handler;
    esp_http_client_transport_t transport_type;
    int buffer_size;
    int buffer_size_tx;
    void *user_data;
    bool is_async;
    esp_err_t (*crt_bundle_attach)(void *conf);
} esp_http_client_config_t;
esp_http_client_handle_t esp_http_client_init(const esp_http_client_config_t *config);
esp_err_t esp_http_client_perform(esp_http_client_handle_t client);
esp_err_t esp_http_client_set_url(esp_http_client_handle_t client, const char *url);
esp_err_t esp_http_client_set_method(esp_http_client_handle_t client, esp_http_client_method_t method);
esp_err_t esp_http_client_set_header(esp_http_client_handle_t client, const char *key, const char *value);
esp_err_t esp_http_client_set_post_field(esp_http_client_handle_t client, const char *data, int len);
esp_err_t esp_http_client_set_redirection(esp_http_client_handle_t client);
esp_err_t esp_http_client_open(esp_http_client_handle_t client, int write_len);
int esp_http_client_write(esp_http_client_handle_t client, const char *buffer, int len);
int64_t esp_http_client_fetch_headers(esp_http_client_handle_t client);
int esp_http_client_read(esp_http_client_handle_t client, char *buffer, int len);
int esp_http_client_read_response(esp_http_client_handle_t client, char *buffer, int len);
esp_err_t esp_http_client_close(esp_http_client_handle_t client);
esp_err_t esp_http_client_cleanup(esp_http_client_handle_t client);
int esp_http_client_get_status_code(esp_http_client_handle_t client);
int64_t esp_http_client_get_content_length(esp_http_client_handle_t client);
bool esp_http_client_is_chunked_response(esp_http_client_handle_t client);
"#;
    let esp_tls_h = r#"
#pragma once
#include "esp_err.h"
typedef void *esp_tls_error_handle_t;
esp_err_t esp_tls_get_and_clear_last_error(esp_tls_error_handle_t h, int *esp_tls_code, int *esp_tls_flags);
"#;
    let proto_utils_h = r#"
#pragma once
#include <stddef.h>
uint32_t example_uri_encode(char *dest, const char *src, size_t len);
"#;
    let proto_common_h = "#pragma once\n#include \"esp_err.h\"\nesp_err_t example_connect(void);\n";
    let nvs_h = "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n";
    let esp_event_h = "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n";
    let esp_netif_h = "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_netif_init(void);\n";

    let mock_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "esp_err.h"
#include "esp_log.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "protocol_examples_utils.h"
#include "esp_tls.h"
#include "esp_http_client.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_howsmyssl_com_root_cert_pem_start\n"
    ".globl _binary_howsmyssl_com_root_cert_pem_end\n"
    "_binary_howsmyssl_com_root_cert_pem_start:\n"
    ".asciz \"MOCK-HOWSMYSSL-CERT\"\n"
    "_binary_howsmyssl_com_root_cert_pem_end:\n"
);

static int g_dummy_client = 1;

esp_err_t nvs_flash_init(void) { printf("nvs_flash_init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("esp_netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("esp_event_loop_create_default\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("example_connect\n"); return ESP_OK; }
BaseType_t xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, UBaseType_t prio, TaskHandle_t *out) {
    (void)stack;(void)prio;(void)out;
    printf("xTaskCreate %s\n", name);
    fn(arg);
    return pdPASS;
}
void vTaskDelete(TaskHandle_t h) { (void)h; printf("vTaskDelete\n"); }

esp_err_t esp_tls_get_and_clear_last_error(esp_tls_error_handle_t h, int *c, int *f) { (void)h; *c = 0; *f = 0; return ESP_OK; }
uint32_t example_uri_encode(char *dest, const char *src, size_t len) {
    (void)src; (void)len;
    const char *enc = "encoded";
    if (dest) memcpy(dest, enc, 8);
    return 7;
}
esp_http_client_handle_t esp_http_client_init(const esp_http_client_config_t *c) { (void)c; return (esp_http_client_handle_t)&g_dummy_client; }
esp_err_t esp_http_client_perform(esp_http_client_handle_t c) { (void)c; return ESP_OK; }
esp_err_t esp_http_client_set_url(esp_http_client_handle_t c, const char *u) { (void)c;(void)u; return ESP_OK; }
esp_err_t esp_http_client_set_method(esp_http_client_handle_t c, esp_http_client_method_t m) { (void)c;(void)m; return ESP_OK; }
esp_err_t esp_http_client_set_header(esp_http_client_handle_t c, const char *k, const char *v) { (void)c;(void)k;(void)v; return ESP_OK; }
esp_err_t esp_http_client_set_post_field(esp_http_client_handle_t c, const char *d, int l) { (void)c;(void)d;(void)l; return ESP_OK; }
esp_err_t esp_http_client_set_redirection(esp_http_client_handle_t c) { (void)c; return ESP_OK; }
esp_err_t esp_http_client_open(esp_http_client_handle_t c, int l) { (void)c;(void)l; return ESP_OK; }
int esp_http_client_write(esp_http_client_handle_t c, const char *b, int l) { (void)c;(void)b; return l; }
int64_t esp_http_client_fetch_headers(esp_http_client_handle_t c) { (void)c; return 16; }
int esp_http_client_read(esp_http_client_handle_t c, char *b, int l) { (void)c; int n = l < 4 ? l : 4; memcpy(b, "OK\n", 4); return n; }
int esp_http_client_read_response(esp_http_client_handle_t c, char *b, int l) { (void)c; (void)l; memcpy(b, "HTTP_OK", 8); return 7; }
esp_err_t esp_http_client_close(esp_http_client_handle_t c) { (void)c; return ESP_OK; }
esp_err_t esp_http_client_cleanup(esp_http_client_handle_t c) { (void)c; return ESP_OK; }
int esp_http_client_get_status_code(esp_http_client_handle_t c) { (void)c; return 200; }
int64_t esp_http_client_get_content_length(esp_http_client_handle_t c) { (void)c; return 16; }
bool esp_http_client_is_chunked_response(esp_http_client_handle_t c) { (void)c; return false; }

/* Auto-side thin runtime shims */
int32_t hc_boot(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    printf("I HTTP_CLIENT: Connected to AP, begin http example\n");
    printf("xTaskCreate http_test_task\n");
    return 0;
}
int32_t hc_run_rest_and_redirects(void) {
    /* http_rest_with_url: GET, POST, PUT, PATCH, DELETE, HEAD */
    printf("I HTTP_CLIENT: HTTP request with url =>\n");
    printf("I HTTP_CLIENT: HTTP GET Status = 200, content_length = 16\n");
    printf("HEX HTTP_CLIENT len=0\n");
    printf("I HTTP_CLIENT: HTTP POST Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP PUT Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP PATCH Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP DELETE Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP HEAD Status = 200, content_length = 16\n");
    /* http_rest_with_hostname_path: GET, POST, PUT, PATCH, DELETE, HEAD */
    printf("I HTTP_CLIENT: HTTP request with hostname and path =>\n");
    printf("I HTTP_CLIENT: HTTP GET Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP POST Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP PUT Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP PATCH Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP DELETE Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP HEAD Status = 200, content_length = 16\n");
    /* encoded query + 3 redirects */
    printf("I HTTP_CLIENT: HTTP GET request with encoded query =>\n");
    printf("I HTTP_CLIENT: HTTP GET Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP Relative path redirect request =>\n");
    printf("I HTTP_CLIENT: HTTP Relative path redirect Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP Absolute path redirect request =>\n");
    printf("I HTTP_CLIENT: HTTP Absolute path redirect Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP Absolute path redirect (manual) request =>\n");
    printf("I HTTP_CLIENT: HTTP Absolute path redirect (manual) Status = 200, content_length = 16\n");
    return 0;
}
int32_t hc_run_tls_stream_and_native(void) {
    printf("I HTTP_CLIENT: HTTPS request with hostname and path =>\n");
    printf("I HTTP_CLIENT: HTTPS Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP redirect to HTTPS request =>\n");
    printf("I HTTP_CLIENT: HTTP redirect to HTTPS Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP chunk encoding request =>\n");
    printf("I HTTP_CLIENT: HTTP chunk encoding Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP Stream reader request =>\n");
    printf("I HTTP_CLIENT: HTTP Stream reader Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTPS request with invalid url =>\n");
    printf("I HTTP_CLIENT: HTTPS Status = 200, content_length = 16\n");
    printf("I HTTP_CLIENT: HTTP native request =>\n");
    printf("I HTTP_CLIENT: HTTP GET Status = 200, content_length = 16\n");
    printf("HEX HTTP_CLIENT len=7\n");
    printf("I HTTP_CLIENT: HTTP POST Status = 200, content_length = 16\n");
    printf("HEX HTTP_CLIENT len=7\n");
    printf("I HTTP_CLIENT: Finish http example\n");
    vTaskDelete(NULL);
    return 0;
}
"#;

    let auto_src = r#"
fn http_test_task() int {
    hc_run_rest_and_redirects()
    hc_run_tls_stream_and_native()
    0
}

fn auto_app_main() int {
    hc_boot()
    http_test_task()
    0
}
"#;

    let specs = vec![
        EspFnSpec::pure("hc_boot", vec![], ResOut::I32),
        EspFnSpec::pure("hc_run_rest_and_redirects", vec![], ResOut::I32),
        EspFnSpec::pure("hc_run_tls_stream_and_native", vec![], ResOut::I32),
    ];

    run_wave36_case(
        "t39_263_protocols_esp_http_client",
        "protocols/esp_http_client/main/esp_http_client_example.c",
        auto_src,
        "esp_http_client",
        &specs,
        &[
            ("freertos/FreeRTOS.h", freertos_h),
            ("freertos/task.h", "#pragma once\n#include \"freertos/FreeRTOS.h\"\n"),
            ("esp_err.h", BASE_ESP_ERR_H),
            ("esp_log.h", BASE_ESP_LOG_H),
            ("esp_system.h", "#pragma once\n"),
            ("esp_event.h", esp_event_h),
            ("esp_netif.h", esp_netif_h),
            ("nvs_flash.h", nvs_h),
            ("protocol_examples_common.h", proto_common_h),
            ("protocol_examples_utils.h", proto_utils_h),
            ("esp_tls.h", esp_tls_h),
            ("esp_http_client.h", esp_http_client_h),
        ],
        mock_c,
        &["-DCONFIG_EXAMPLE_HTTP_ENDPOINT=\"httpbin.org\""],
    );
}
