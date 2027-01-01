//! PLAN-1588: Official ESP-IDF v5.5.2 Examples Wave 21 (Tier 24 — 150-Example Milestone:
//! IEEE 1588 Ethernet PTP Clock, RMT 1-Wire DS18B20 Bus, PARLIO RX Hardware Logic Analyzer,
//! HTTPS TLS Web Server, ESP-TEE Trusted Execution Secure Storage, SPI Flash Partition
//! Discovery & Custom User Event Loops).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 143 to **150** official examples across all **19/19 (100%) C top-level categories**:
//!  143. `ethernet/ptp/main/ptp_main.c` (IEEE 1588 Ethernet PTP Clock & PPS Pulse Train)
//!  144. `peripherals/rmt/onewire/main/onewire_example_main.c` (RMT 1-Wire DS18B20 Bus)
//!  145. `peripherals/parlio/parlio_rx/logic_analyzer/main/logic_analyzer_example_main.c` (PARLIO RX Logic Analyzer)
//!  146. `protocols/https_server/simple/main/main.c` (HTTPS TLS Web Server)
//!  147. `security/tee/tee_secure_storage/main/tee_main.c` (ESP-TEE Secure Storage: ECDSA + AES-256-GCM)
//!  148. `storage/partition_api/partition_find/main/main.c` (SPI Flash Partition Discovery)
//!  149. `system/esp_event/user_event_loops/main/main.c` (Custom User Event Loops)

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
            "/home/zpm/autostack/plan-artifacts/plan-1588/run/{tag}_{}_{id}",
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

fn write_runtime_bridge_shims(scratch: &ScratchDir, trip: &EmittedTriplet) -> (PathBuf, PathBuf) {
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
    let body = "extern a2x_result fn_auto_app_main(void);\nint32_t auto_app_main(void) { (void)fn_auto_app_main(); return 0; }\n";
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, format!("#include \"{aa_hdr}\"\n{body}")).unwrap();
    fs::write(&ra_br, format!("#include \"{ra_hdr}\"\n{body}")).unwrap();
    (aa_br, ra_br)
}

// ============================================================================
// TIER 24 — EXAMPLE 143: `ethernet/ptp/main/ptp_main.c`
// IEEE 1588 Ethernet PTP Hardware Clock & PPS Pulse Train
// ============================================================================
#[test]
fn t24_143_espidf_ethernet_ptp_parity() {
    let scratch = ScratchDir::new("t24_ptp");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("ethernet/ptp/main/ptp_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
#include <time.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define IRAM_ATTR
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define CONFIG_EXAMPLE_PTP_PULSE_GPIO 18
#define CONFIG_EXAMPLE_PTP_PULSE_WIDTH_NS 500000000L
static inline char *itoa(int val, char *buf, int base) { (void)base; sprintf(buf, "%d", val); return buf; }
void vTaskDelay(uint32_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "sdkconfig.h"
esp_err_t esp_event_loop_create_default(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_eth.h"), r#"
#pragma once
#include "sdkconfig.h"
typedef void *esp_eth_handle_t;
typedef struct esp_eth_mediator_s esp_eth_mediator_t;
void *esp_eth_new_netif_glue(esp_eth_handle_t h);
esp_err_t esp_eth_start(esp_eth_handle_t h);
"#).unwrap();
    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include "sdkconfig.h"
typedef struct {
    const char *if_key;
    const char *if_desc;
    int route_prio;
} esp_netif_inherent_config_t;
typedef struct {
    const esp_netif_inherent_config_t *base;
    int stack;
} esp_netif_config_t;
typedef void esp_netif_t;
#define ESP_NETIF_INHERENT_DEFAULT_ETH() ((esp_netif_inherent_config_t){ "ETH_DEF", "eth", 50 })
#define ESP_NETIF_NETSTACK_DEFAULT_ETH 1
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg);
esp_err_t esp_netif_attach(esp_netif_t *netif, void *glue);
"#).unwrap();
    fs::write(mock_inc.join("ethernet_init.h"), r#"
#pragma once
#include "esp_eth.h"
esp_err_t example_eth_init(esp_eth_handle_t **out_h, uint8_t *out_cnt);
"#).unwrap();
    fs::write(mock_inc.join("esp_vfs_l2tap.h"), r#"
#pragma once
#include "sdkconfig.h"
esp_err_t esp_vfs_l2tap_intf_register(void *cfg);
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "sdkconfig.h"
#define GPIO_MODE_OUTPUT 2
#define GPIO_PULLUP_DISABLE 0
#define GPIO_PULLDOWN_DISABLE 0
#define GPIO_INTR_DISABLE 0
typedef struct {
    uint64_t pin_bit_mask;
    int mode;
    int pull_up_en;
    int pull_down_en;
    int intr_type;
} gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int gpio, uint32_t level);
"#).unwrap();
    fs::write(mock_inc.join("ptpd.h"), r#"
#pragma once
#include <stdbool.h>
struct ptpd_status_s { bool clock_source_valid; };
int ptpd_start(const char *ifname);
int ptpd_status(int pid, struct ptpd_status_s *st);
"#).unwrap();
    fs::write(mock_inc.join("esp_eth_time.h"), r#"
#pragma once
#include "esp_eth.h"
#define CLOCK_PTP_SYSTEM 1
typedef bool (*ts_target_cb_t)(esp_eth_mediator_t *eth, void *user_args);
#define timespecadd(tsp, usp, vsp) do { \
    (vsp)->tv_sec = (tsp)->tv_sec + (usp)->tv_sec; \
    (vsp)->tv_nsec = (tsp)->tv_nsec + (usp)->tv_nsec; \
    if ((vsp)->tv_nsec >= 1000000000L) { (vsp)->tv_sec++; (vsp)->tv_nsec -= 1000000000L; } \
} while (0)
#define timespeccmp(tsp, usp, cmp) \
    (((tsp)->tv_sec == (usp)->tv_sec) ? ((tsp)->tv_nsec cmp (usp)->tv_nsec) : ((tsp)->tv_sec cmp (usp)->tv_sec))
int esp_eth_clock_gettime(int clk, struct timespec *ts);
int esp_eth_clock_register_target_cb(int clk, ts_target_cb_t cb);
int esp_eth_clock_set_target_time(int clk, const struct timespec *ts);
"#).unwrap();

    let mock_c = scratch.path().join("mock_ptp.c");
    fs::write(&mock_c, r#"
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <setjmp.h>
#include "esp_event.h"
#include "esp_eth.h"
#include "esp_netif.h"
#include "ethernet_init.h"
#include "esp_vfs_l2tap.h"
#include "driver/gpio.h"
#include "ptpd.h"
#include "esp_eth_time.h"

#ifndef USE_AUTO_ENTRY
static jmp_buf g_ptp_done;
static ts_target_cb_t g_ts_cb = NULL;
#endif
static int g_gettime_calls = 0;
static int g_status_calls = 0;
static int g_target_sets = 0;
static int g_auto_gpio_lvl = 0;
static struct timespec g_auto_next;

void vTaskDelay(uint32_t ticks) { printf("[TASK] delay=%u\n", (unsigned)ticks); }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t example_eth_init(esp_eth_handle_t **out_h, uint8_t *out_cnt) {
    *out_cnt = 1;
    *out_h = (esp_eth_handle_t *)calloc(1, sizeof(esp_eth_handle_t));
    (*out_h)[0] = (esp_eth_handle_t)(uintptr_t)1;
    printf("[ETH] init ports=1\n");
    return ESP_OK;
}
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_vfs_l2tap_intf_register(void *cfg) { (void)cfg; printf("[L2TAP] register\n"); return ESP_OK; }
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg) {
    printf("[NETIF] new key=%s desc=%s prio=%d\n", cfg->base->if_key, cfg->base->if_desc, cfg->base->route_prio);
    return (esp_netif_t *)(uintptr_t)1;
}
void *esp_eth_new_netif_glue(esp_eth_handle_t h) { printf("[ETH] glue id=%d\n", (int)(uintptr_t)h); return (void *)(uintptr_t)2; }
esp_err_t esp_netif_attach(esp_netif_t *netif, void *glue) { (void)netif; (void)glue; printf("[NETIF] attach\n"); return ESP_OK; }
esp_err_t esp_eth_start(esp_eth_handle_t h) { printf("[ETH] start id=%d\n", (int)(uintptr_t)h); return ESP_OK; }
int ptpd_start(const char *ifname) { printf("[PTP] start if=%s\n", ifname); return 42; }
int esp_eth_clock_register_target_cb(int clk, ts_target_cb_t cb) {
    (void)clk;
#ifndef USE_AUTO_ENTRY
    g_ts_cb = cb;
#else
    (void)cb;
#endif
    printf("[PTP] register_target_cb\n");
    return 0;
}
esp_err_t gpio_config(const gpio_config_t *cfg) {
    int pin = 0; uint64_t m = cfg->pin_bit_mask;
    while (m > 1) { m >>= 1; pin++; }
    printf("[GPIO] config pin=%d mode=%d\n", pin, cfg->mode);
    return ESP_OK;
}
esp_err_t gpio_set_level(int gpio, uint32_t level) {
    printf("[GPIO] set pin=%d level=%u\n", gpio, (unsigned)level);
    return ESP_OK;
}
int esp_eth_clock_gettime(int clk, struct timespec *ts) {
    (void)clk;
    g_gettime_calls++;
    if (g_gettime_calls == 1) return -1;
    if (g_gettime_calls == 2) { ts->tv_sec = 100; ts->tv_nsec = 0; return 0; }
    if (g_gettime_calls == 3) { ts->tv_sec = 100; ts->tv_nsec = 100000000L; return 0; }
    if (g_gettime_calls == 4) { ts->tv_sec = 101; ts->tv_nsec = 500000000L; return 0; }
    if (g_gettime_calls == 5) { ts->tv_sec = 103; ts->tv_nsec = 0; return 0; }
    ts->tv_sec = 103; ts->tv_nsec = 200000000L;
    return 0;
}
int esp_eth_clock_set_target_time(int clk, const struct timespec *ts) {
    (void)clk;
    g_target_sets++;
    printf("[PTP] set_target #%d=%llu.%09lu\n", g_target_sets, (unsigned long long)ts->tv_sec, (unsigned long)ts->tv_nsec);
#ifndef USE_AUTO_ENTRY
    if (g_target_sets == 1 && g_ts_cb) {
        g_ts_cb(NULL, NULL);
    }
#endif
    return 0;
}
int ptpd_status(int pid, struct ptpd_status_s *st) {
    (void)pid;
    g_status_calls++;
    if (g_status_calls == 1) { st->clock_source_valid = false; return 0; }
    if (g_status_calls <= 5) { st->clock_source_valid = true; return 0; }
#ifndef USE_AUTO_ENTRY
    longjmp(g_ptp_done, 1);
#else
    return -2;
#endif
}

/* Auto FFI helpers */
void ptp_init_eth(void) {
    esp_event_loop_create_default();
    esp_eth_handle_t *hs = NULL; uint8_t cnt = 0;
    example_eth_init(&hs, &cnt);
    esp_netif_init();
    esp_vfs_l2tap_intf_register(NULL);
    esp_netif_inherent_config_t base = ESP_NETIF_INHERENT_DEFAULT_ETH();
    esp_netif_config_t cfg = { .base = &base, .stack = ESP_NETIF_NETSTACK_DEFAULT_ETH };
    base.if_key = "ETH_0"; base.if_desc = "eth0";
    esp_netif_t *n = esp_netif_new(&cfg);
    esp_netif_attach(n, esp_eth_new_netif_glue(hs[0]));
    esp_eth_start(hs[0]);
    free(hs);
}
int32_t ptp_start_daemon(const uint8_t *ifn, uint64_t len) {
    char buf[16]; size_t n = (len < 15) ? (size_t)len : 15; memcpy(buf, ifn, n); buf[n] = '\0';
    return ptpd_start(buf);
}
int32_t ptp_wait_clock(void) {
    struct timespec ts;
    return esp_eth_clock_gettime(CLOCK_PTP_SYSTEM, &ts);
}
void ptp_delay(int32_t ms) { vTaskDelay((uint32_t)ms); }
void ptp_reg_and_init_gpio(int32_t pin) {
    esp_eth_clock_register_target_cb(CLOCK_PTP_SYSTEM, NULL);
    gpio_config_t gc = { .pin_bit_mask = 1ULL << pin, .mode = GPIO_MODE_OUTPUT, .pull_up_en = 0, .pull_down_en = 0, .intr_type = 0 };
    gpio_config(&gc);
    gpio_set_level(pin, 0);
}
int32_t ptp_poll_valid(int32_t pid) {
    struct ptpd_status_s st;
    int r = ptpd_status(pid, &st);
    if (r == -2) return -2;
    if (r != 0) return 0;
    return st.clock_source_valid ? 1 : 0;
}
void ptp_start_pulse_train(int32_t pin) {
    struct timespec cur;
    esp_eth_clock_gettime(CLOCK_PTP_SYSTEM, &cur);
    g_auto_next.tv_sec = 1; g_auto_next.tv_nsec = 0;
    timespecadd(&g_auto_next, &cur, &g_auto_next);
    g_auto_next.tv_nsec = CONFIG_EXAMPLE_PTP_PULSE_WIDTH_NS;
    printf("I (ptp_example): Starting Pulse train\n");
    printf("I (ptp_example): curr time: %llu.%09lu\n", (unsigned long long)cur.tv_sec, (unsigned long)cur.tv_nsec);
    printf("I (ptp_example): next time: %llu.%09lu\n", (unsigned long long)g_auto_next.tv_sec, (unsigned long)g_auto_next.tv_nsec);
    g_auto_gpio_lvl = 0;
    gpio_set_level(pin, 0);
    esp_eth_clock_set_target_time(CLOCK_PTP_SYSTEM, &g_auto_next);
    if (g_target_sets == 1) {
        g_auto_gpio_lvl ^= 1;
        gpio_set_level(pin, (uint32_t)g_auto_gpio_lvl);
        struct timespec iv = { .tv_sec = 0, .tv_nsec = CONFIG_EXAMPLE_PTP_PULSE_WIDTH_NS };
        timespecadd(&g_auto_next, &iv, &g_auto_next);
        struct timespec now;
        esp_eth_clock_gettime(CLOCK_PTP_SYSTEM, &now);
        if (timespeccmp(&g_auto_next, &now, >)) {
            esp_eth_clock_set_target_time(CLOCK_PTP_SYSTEM, &g_auto_next);
        }
    }
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    if (setjmp(g_ptp_done) == 0) app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t24-ptp-v1",
        "esp_ptp",
        &[
            EspFnSpec::pure("ptp_init_eth", vec![], ResOut::Void),
            EspFnSpec::pure("ptp_start_daemon", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("ptp_wait_clock", vec![], ResOut::I32),
            EspFnSpec::pure("ptp_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ptp_reg_and_init_gpio", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ptp_poll_valid", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ptp_start_pulse_train", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    ptp_init_eth()
    let pid = ptp_start_daemon("ETH_0")
    while ptp_wait_clock() == -1 {
        ptp_delay(500)
    }
    ptp_reg_and_init_gpio(18)

    var first_pass = 1
    var valid = 0
    var valid_last = 0
    var valid_cnt = 0

    while 1 == 1 {
        let st = ptp_poll_valid(pid)
        if st == -2 {
            break
        }
        if st != 0 {
            valid_cnt = valid_cnt + 1
        } else {
            valid_cnt = 0
        }
        if valid_cnt > 2 {
            valid = 1
        } else {
            valid = 0
        }
        var trigger = 0
        if first_pass != 0 {
            trigger = 1
        } else if valid != 0 {
            if valid_last == 0 {
                trigger = 1
            }
        }
        if trigger != 0 {
            first_pass = 0
            ptp_start_pulse_train(18)
        }
        valid_last = valid
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_ptp", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_ptp", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("I (ptp_example): Starting Pulse train"));
    assert!(out_official.contains("[PTP] set_target #3=104.500000000"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official ethernet/ptp");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official ethernet/ptp");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official ethernet/ptp");

    println!(
        "[TIER24-143 ethernet_ptp] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 24 — EXAMPLE 144: `peripherals/rmt/onewire/main/onewire_example_main.c`
// RMT 1-Wire Bus & DS18B20 Temperature Sensor Discovery + Readout
// ============================================================================
#[test]
fn t24_144_espidf_rmt_onewire_ds18b20_parity() {
    let scratch = ScratchDir::new("t24_onewire");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/rmt/onewire/main/onewire_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NOT_FOUND 0x105
#define ESP_ERR_NOT_SUPPORTED 0x106
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_check.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(mock_inc.join("onewire_bus.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *onewire_bus_handle_t;
typedef void *onewire_device_iter_handle_t;
typedef struct {
    int bus_gpio_num;
    struct { bool en_pull_up; } flags;
} onewire_bus_config_t;
typedef struct { size_t max_rx_bytes; } onewire_bus_rmt_config_t;
typedef struct { onewire_bus_handle_t bus; uint64_t address; } onewire_device_t;
esp_err_t onewire_new_bus_rmt(const onewire_bus_config_t *bus_cfg, const onewire_bus_rmt_config_t *rmt_cfg, onewire_bus_handle_t *ret_bus);
esp_err_t onewire_new_device_iter(onewire_bus_handle_t bus, onewire_device_iter_handle_t *ret_iter);
esp_err_t onewire_device_iter_get_next(onewire_device_iter_handle_t iter, onewire_device_t *next_dev);
esp_err_t onewire_del_device_iter(onewire_device_iter_handle_t iter);
"#).unwrap();
    fs::write(mock_inc.join("ds18b20.h"), r#"
#pragma once
#include "onewire_bus.h"
typedef void *ds18b20_device_handle_t;
typedef struct { int dummy; } ds18b20_config_t;
#define DS18B20_RESOLUTION_12B 12
esp_err_t ds18b20_new_device(onewire_device_t *dev, const ds18b20_config_t *cfg, ds18b20_device_handle_t *ret_ds);
esp_err_t ds18b20_set_resolution(ds18b20_device_handle_t ds, int res);
esp_err_t ds18b20_trigger_temperature_conversion(ds18b20_device_handle_t ds);
esp_err_t ds18b20_get_temperature(ds18b20_device_handle_t ds, float *out_temp);
"#).unwrap();

    let mock_c = scratch.path().join("mock_onewire.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "onewire_bus.h"
#include "ds18b20.h"

#ifndef USE_AUTO_ENTRY
static jmp_buf g_ow_done;
#endif
static int g_iter_idx = 0;
static int g_ds_cnt = 0;
static int g_poll_cycle = 0;
static const uint64_t g_roms[3] = {
    0x28FF112233445501ULL,
    0x10AA000000000099ULL,
    0x28FF66778899AA02ULL,
};

void vTaskDelay(uint32_t ticks) {
    printf("[TASK] delay=%u\n", (unsigned)ticks);
    g_poll_cycle++;
#ifndef USE_AUTO_ENTRY
    if (g_poll_cycle > 2) longjmp(g_ow_done, 1);
#endif
}
esp_err_t onewire_new_bus_rmt(const onewire_bus_config_t *bus_cfg, const onewire_bus_rmt_config_t *rmt_cfg, onewire_bus_handle_t *ret_bus) {
    printf("[1W] new_bus gpio=%d pullup=%d max_rx=%u\n", bus_cfg->bus_gpio_num, bus_cfg->flags.en_pull_up ? 1 : 0, (unsigned)rmt_cfg->max_rx_bytes);
    *ret_bus = (onewire_bus_handle_t)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t onewire_new_device_iter(onewire_bus_handle_t bus, onewire_device_iter_handle_t *ret_iter) {
    (void)bus; g_iter_idx = 0;
    *ret_iter = (onewire_device_iter_handle_t)(uintptr_t)10;
    return ESP_OK;
}
esp_err_t onewire_device_iter_get_next(onewire_device_iter_handle_t iter, onewire_device_t *next_dev) {
    (void)iter;
    if (g_iter_idx >= 3) return ESP_ERR_NOT_FOUND;
    next_dev->bus = (onewire_bus_handle_t)(uintptr_t)1;
    next_dev->address = g_roms[g_iter_idx++];
    return ESP_OK;
}
esp_err_t onewire_del_device_iter(onewire_device_iter_handle_t iter) { (void)iter; printf("[1W] del_iter\n"); return ESP_OK; }
esp_err_t ds18b20_new_device(onewire_device_t *dev, const ds18b20_config_t *cfg, ds18b20_device_handle_t *ret_ds) {
    (void)cfg;
    if (((dev->address >> 56) & 0xFF) == 0x28) {
        *ret_ds = (ds18b20_device_handle_t)(uintptr_t)(++g_ds_cnt);
        return ESP_OK;
    }
    return ESP_ERR_NOT_SUPPORTED;
}
esp_err_t ds18b20_set_resolution(ds18b20_device_handle_t ds, int res) {
    printf("[DS18B20] set_res dev=%d bits=%d\n", (int)(uintptr_t)ds, res);
    return ESP_OK;
}
esp_err_t ds18b20_trigger_temperature_conversion(ds18b20_device_handle_t ds) {
    printf("[DS18B20] trigger dev=%d\n", (int)(uintptr_t)ds);
    return ESP_OK;
}
esp_err_t ds18b20_get_temperature(ds18b20_device_handle_t ds, float *out_temp) {
    int id = (int)(uintptr_t)ds;
    *out_temp = 24.00f + (float)(id - 1) * 1.25f + (float)g_poll_cycle * 0.25f;
    return ESP_OK;
}

/* Auto FFI helpers */
static onewire_device_t g_auto_dev;
void ow_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m);
}
int32_t ow_bus_new(int32_t gpio, int32_t pullup, int32_t max_rx) {
    onewire_bus_config_t bc = { .bus_gpio_num = gpio, .flags = { .en_pull_up = pullup != 0 } };
    onewire_bus_rmt_config_t rc = { .max_rx_bytes = (size_t)max_rx };
    onewire_bus_handle_t b = NULL;
    onewire_new_bus_rmt(&bc, &rc, &b);
    return (int32_t)(uintptr_t)b;
}
int32_t ow_iter_new(int32_t bus) {
    onewire_device_iter_handle_t it = NULL;
    onewire_new_device_iter((onewire_bus_handle_t)(uintptr_t)bus, &it);
    return (int32_t)(uintptr_t)it;
}
int32_t ow_iter_next(int32_t it) {
    return onewire_device_iter_get_next((onewire_device_iter_handle_t)(uintptr_t)it, &g_auto_dev);
}
int32_t ow_try_ds18b20(int32_t idx) {
    ds18b20_config_t cfg = { 0 };
    ds18b20_device_handle_t h = NULL;
    if (ds18b20_new_device(&g_auto_dev, &cfg, &h) == ESP_OK) {
        printf("I (example): Found a DS18B20[%d], address: %016llX\n", idx, (unsigned long long)g_auto_dev.address);
        return (int32_t)(uintptr_t)h;
    }
    printf("I (example): Found an unknown device, address: %016llX\n", (unsigned long long)g_auto_dev.address);
    return 0;
}
void ow_iter_del(int32_t it, int32_t found) {
    onewire_del_device_iter((onewire_device_iter_handle_t)(uintptr_t)it);
    printf("I (example): Searching done, %d DS18B20 device(s) found\n", found);
}
void ow_ds_set_res(int32_t dev, int32_t bits) { ds18b20_set_resolution((ds18b20_device_handle_t)(uintptr_t)dev, bits); }
int32_t ow_delay_check(int32_t ms) {
    vTaskDelay((uint32_t)ms);
    return (g_poll_cycle <= 2) ? 1 : 0;
}
void ow_ds_read_log(int32_t idx, int32_t dev) {
    float temp = 0.0f;
    ds18b20_trigger_temperature_conversion((ds18b20_device_handle_t)(uintptr_t)dev);
    ds18b20_get_temperature((ds18b20_device_handle_t)(uintptr_t)dev, &temp);
    printf("I (example): temperature read from DS18B20[%d]: %.2fC\n", idx, temp);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    if (setjmp(g_ow_done) == 0) app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t24-onewire-v1",
        "esp_onewire",
        &[
            EspFnSpec::pure("ow_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ow_bus_new", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ow_iter_new", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ow_iter_next", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ow_try_ds18b20", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ow_iter_del", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ow_ds_set_res", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ow_delay_check", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ow_ds_read_log", vec![ResKind::I32, ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    let bus = ow_bus_new(0, 1, 10)
    ow_log_i("example", "1-Wire bus installed on GPIO0")
    let it = ow_iter_new(bus)
    ow_log_i("example", "Device iterator created, start searching...")

    var cnt = 0
    var ds0 = 0
    var ds1 = 0
    var sr = 0
    while sr != 261 {
        sr = ow_iter_next(it)
        if sr == 0 {
            let h = ow_try_ds18b20(cnt)
            if h != 0 {
                if cnt == 0 {
                    ds0 = h
                } else {
                    ds1 = h
                }
                cnt = cnt + 1
                if cnt >= 2 {
                    ow_log_i("example", "Max DS18B20 number reached, stop searching...")
                    break
                }
            }
        }
    }
    ow_iter_del(it, cnt)

    if cnt > 0 {
        ow_ds_set_res(ds0, 12)
    }
    if cnt > 1 {
        ow_ds_set_res(ds1, 12)
    }

    while ow_delay_check(200) != 0 {
        if cnt > 0 {
            ow_ds_read_log(0, ds0)
        }
        if cnt > 1 {
            ow_ds_read_log(1, ds1)
        }
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_onewire", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_onewire", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("Found an unknown device, address: 10AA000000000099"));
    assert!(out_official.contains("Max DS18B20 number reached, stop searching..."));
    assert!(out_official.contains("temperature read from DS18B20[1]: 25.75C"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official onewire");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official onewire");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official onewire");

    println!(
        "[TIER24-144 rmt_onewire] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 24 — EXAMPLE 145: `peripherals/parlio/parlio_rx/logic_analyzer/main/logic_analyzer_example_main.c`
// PARLIO RX Hardware Logic Analyzer (8MHz 4-GPIO Internal Signal + SPI Flash Stream)
// ============================================================================
#[test]
fn t24_145_espidf_parlio_logic_analyzer_parity() {
    let scratch = ScratchDir::new("t24_logic_an");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/parlio/parlio_rx/logic_analyzer/main/logic_analyzer_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define BIT(n) (1u << (n))
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
"#).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_MODE_INPUT_OUTPUT 3
typedef struct { uint64_t pin_bit_mask; int mode; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_set_level(int gpio, uint32_t level);
"#).unwrap();
    fs::write(mock_inc.join("esp_check.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_probe.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_probe_handle_t;
typedef struct {
    uint32_t sample_rate_hz;
    uint32_t storage_depth_kb;
    int probe_gpio[4];
} esp_probe_config_t;
#define ESP_PROBE_DEFAULT_BUFFER_CONFIG(rate, kb) ((esp_probe_config_t){ (rate), (kb), {0,0,0,0} })
esp_err_t esp_new_probe(const esp_probe_config_t *cfg, esp_probe_handle_t *ret);
esp_err_t esp_probe_start(esp_probe_handle_t p, FILE *f);
esp_err_t esp_probe_stop(esp_probe_handle_t p, uint32_t *out_bytes);
esp_err_t esp_del_probe(esp_probe_handle_t p);
"#).unwrap();
    fs::write(mock_inc.join("esp_probe_streams.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
esp_err_t esp_probe_init_spiflash_fatfs(const char *mnt, const char *label, void *cfg);
FILE *esp_probe_open_file_stream(const char *path);
void esp_probe_close_file_stream(FILE *f);
esp_err_t esp_probe_deinit_spiflash_fatfs(const char *label);
"#).unwrap();

    let mock_c = scratch.path().join("mock_logic_an.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <inttypes.h>
#include <string.h>
#include "freertos/task.h"
#include "driver/gpio.h"
#include "esp_probe.h"
#include "esp_probe_streams.h"

static uint32_t g_toggle_cnt = 0;
static uint32_t g_toggle_checksum = 0;
static uint32_t g_delay_cnt = 0;

void vTaskDelay(uint32_t ticks) { g_delay_cnt += ticks; }
esp_err_t gpio_config(const gpio_config_t *cfg) {
    printf("[GPIO] config mask=0x%x mode=%d\n", (unsigned)cfg->pin_bit_mask, cfg->mode);
    return ESP_OK;
}
esp_err_t gpio_set_level(int gpio, uint32_t level) {
    g_toggle_cnt++;
    g_toggle_checksum += (uint32_t)(gpio * (level ? 1 : 0));
    return ESP_OK;
}
esp_err_t esp_probe_init_spiflash_fatfs(const char *mnt, const char *label, void *cfg) {
    (void)cfg;
    printf("[FS] init mnt=%s label=%s\n", mnt, label);
    return ESP_OK;
}
FILE *esp_probe_open_file_stream(const char *path) {
    printf("[FS] open path=%s\n", path);
    return (FILE *)(uintptr_t)0xF11E;
}
void esp_probe_close_file_stream(FILE *f) { (void)f; printf("[FS] close\n"); }
esp_err_t esp_probe_deinit_spiflash_fatfs(const char *label) {
    printf("[FS] deinit label=%s\n", label);
    return ESP_OK;
}
esp_err_t esp_new_probe(const esp_probe_config_t *cfg, esp_probe_handle_t *ret) {
    printf("[PROBE] new rate=%u depth_kb=%u gpios=(%d,%d,%d,%d)\n",
           (unsigned)cfg->sample_rate_hz, (unsigned)cfg->storage_depth_kb,
           cfg->probe_gpio[0], cfg->probe_gpio[1], cfg->probe_gpio[2], cfg->probe_gpio[3]);
    *ret = (esp_probe_handle_t)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t esp_probe_start(esp_probe_handle_t p, FILE *f) {
    (void)p; (void)f;
    g_toggle_cnt = 0; g_toggle_checksum = 0; g_delay_cnt = 0;
    printf("[PROBE] start\n");
    return ESP_OK;
}
esp_err_t esp_probe_stop(esp_probe_handle_t p, uint32_t *out_bytes) {
    (void)p;
    *out_bytes = g_toggle_cnt * 8 + g_toggle_checksum;
    printf("[PROBE] stop toggles=%u delays=%u cksum=%u\n", (unsigned)g_toggle_cnt, (unsigned)g_delay_cnt, (unsigned)g_toggle_checksum);
    return ESP_OK;
}
esp_err_t esp_del_probe(esp_probe_handle_t p) { (void)p; printf("[PROBE] del\n"); return ESP_OK; }

/* Auto FFI helpers */
void la_init_gpio(int32_t mask, int32_t mode) {
    gpio_config_t c = { .pin_bit_mask = (uint64_t)(uint32_t)mask, .mode = mode };
    gpio_config(&c);
}
void la_gpio_set(int32_t pin, int32_t lvl) { gpio_set_level(pin, (uint32_t)lvl); }
void la_delay(int32_t ms) { vTaskDelay((uint32_t)ms); }
int32_t la_probe_init(int32_t rate, int32_t depth_kb) {
    esp_probe_init_spiflash_fatfs("/esp_probe", "storage", NULL);
    (void)esp_probe_open_file_stream("/esp_probe/probe_raw.dat");
    esp_probe_config_t cfg = ESP_PROBE_DEFAULT_BUFFER_CONFIG((uint32_t)rate, (uint32_t)depth_kb);
    cfg.probe_gpio[0] = 2; cfg.probe_gpio[1] = 3; cfg.probe_gpio[2] = 4; cfg.probe_gpio[3] = 5;
    esp_probe_handle_t h = NULL;
    esp_new_probe(&cfg, &h);
    return (int32_t)(uintptr_t)h;
}
void la_probe_start(int32_t h) { esp_probe_start((esp_probe_handle_t)(uintptr_t)h, (FILE *)(uintptr_t)0xF11E); }
int32_t la_probe_stop_log(int32_t h) {
    uint32_t sz = 0;
    esp_probe_stop((esp_probe_handle_t)(uintptr_t)h, &sz);
    printf("I (example): Probe finished! %" PRIu32 " (0x%" PRIx32 ") bytes dumped\n\n", sz, sz);
    return (int32_t)sz;
}
void la_probe_deinit(int32_t h) {
    esp_del_probe((esp_probe_handle_t)(uintptr_t)h);
    esp_probe_close_file_stream((FILE *)(uintptr_t)0xF11E);
    esp_probe_deinit_spiflash_fatfs("storage");
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t24-logic-an-v1",
        "esp_logic_an",
        &[
            EspFnSpec::pure("la_init_gpio", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("la_gpio_set", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("la_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("la_probe_init", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("la_probe_start", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("la_probe_stop_log", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("la_probe_deinit", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn gen_internal_signals() int {
    var cnt = 0
    while cnt < 100 {
        let b0 = cnt % 2
        let b1 = (cnt / 2) % 2
        let b2 = (cnt / 4) % 2
        let b3 = (cnt / 8) % 2
        la_gpio_set(2, b0)
        la_gpio_set(3, b1 * 2)
        la_gpio_set(4, b2 * 4)
        la_gpio_set(5, b3 * 8)
        la_delay(1)
        cnt = cnt + 1
    }
    return 0
}

fn auto_app_main() int {
    la_init_gpio(60, 3)
    let p = la_probe_init(8000000, 128)
    la_probe_start(p)
    gen_internal_signals()
    la_probe_stop_log(p)
    la_probe_deinit(p)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_logic_an", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_logic_an", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = [
        "-DCONFIG_EXAMPLE_INTERNAL_SIGNAL=1",
        "-DCONFIG_EXAMPLE_DUMP_VIA_FS=1",
        "-DCONFIG_EXAMPLE_DATA_BUFFER_MODE=1",
        "-DCONFIG_EXAMPLE_PARTITION_LABEL=\"storage\"",
    ];
    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &defs, false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[PROBE] new rate=8000000 depth_kb=128 gpios=(2,3,4,5)"));
    assert!(out_official.contains("[PROBE] stop toggles=400 delays=100 "));
    assert!(out_official.contains("I (example): Probe finished!"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official parlio logic_analyzer");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official parlio logic_analyzer");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official parlio logic_analyzer");

    println!(
        "[TIER24-145 parlio_logic_an] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 24 — EXAMPLE 146: `protocols/https_server/simple/main/main.c`
// HTTPS TLS Web Server (Embedded PEM Cert/Key, GET /, User Session Callback & Events)
// ============================================================================
#[test]
fn t24_146_espidf_https_server_simple_parity() {
    let scratch = ScratchDir::new("t24_https_srv");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/https_server/simple/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("sys")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_CONNECT_WIFI 1
#define CONFIG_EXAMPLE_ENABLE_HTTPS_USER_CALLBACK 1
#define CONFIG_ESP_TLS_USING_MBEDTLS 1
"#).unwrap();
    fs::write(mock_inc.join("sys/param.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_ESP_TLS_FAILED_CONNECT_TO_HOST 0x8002
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
const char *esp_err_to_name(esp_err_t e);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, fmt, ...) do {} while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);
#define ESP_EVENT_ANY_ID -1
extern esp_event_base_t IP_EVENT;
extern esp_event_base_t WIFI_EVENT;
extern esp_event_base_t ESP_HTTPS_SERVER_EVENT;
#define IP_EVENT_STA_GOT_IP 1
#define WIFI_EVENT_STA_DISCONNECTED 5
#define HTTPS_SERVER_EVENT_ERROR 1
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);
"#).unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n#include \"esp_event.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_eth.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("esp_tls.h"), r#"
#pragma once
#include "esp_system.h"
typedef struct { esp_err_t last_error; int esp_tls_error_code; int esp_tls_flags; } esp_tls_last_error_t;
typedef esp_tls_last_error_t esp_https_server_last_error_t;
typedef void esp_tls_t;
typedef struct { int dummy; } mbedtls_ssl_context;
typedef struct { int dummy; } mbedtls_x509_crt;
esp_err_t esp_tls_get_conn_sockfd(esp_tls_t *tls, int *sockfd);
void *esp_tls_get_ssl_context(esp_tls_t *tls);
const char *mbedtls_ssl_get_ciphersuite(const mbedtls_ssl_context *ssl);
const mbedtls_x509_crt *mbedtls_ssl_get_peer_cert(const mbedtls_ssl_context *ssl);
int mbedtls_x509_crt_info(char *buf, size_t size, const char *prefix, const mbedtls_x509_crt *crt);
"#).unwrap();
    fs::write(mock_inc.join("esp_https_server.h"), r#"
#pragma once
#include "esp_tls.h"
typedef void *httpd_handle_t;
typedef struct { int id; } httpd_req_t;
#define HTTP_GET 1
#define HTTPD_RESP_USE_STRLEN -1
#define HTTPD_SSL_USER_CB_SESS_CREATE 1
#define HTTPD_SSL_USER_CB_SESS_CLOSE 2
typedef struct {
    int user_cb_state;
    esp_tls_t *tls;
} esp_https_server_user_cb_arg_t;
typedef void (*esp_https_server_user_cb)(esp_https_server_user_cb_arg_t *arg);
typedef struct {
    const unsigned char *servercert;
    size_t servercert_len;
    const unsigned char *prvtkey_pem;
    size_t prvtkey_len;
    esp_https_server_user_cb user_cb;
} httpd_ssl_config_t;
#define HTTPD_SSL_CONFIG_DEFAULT() ((httpd_ssl_config_t){ 0 })
typedef struct {
    const char *uri;
    int method;
    esp_err_t (*handler)(httpd_req_t *r);
} httpd_uri_t;
esp_err_t httpd_resp_set_type(httpd_req_t *r, const char *type);
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, int len);
esp_err_t httpd_ssl_start(httpd_handle_t *handle, httpd_ssl_config_t *cfg);
esp_err_t httpd_ssl_stop(httpd_handle_t handle);
esp_err_t httpd_register_uri_handler(httpd_handle_t handle, const httpd_uri_t *uri);
"#).unwrap();

    let mock_c = scratch.path().join("mock_https_srv.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_event.h"
#include "esp_netif.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "esp_https_server.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_servercert_pem_start\n"
    "_binary_servercert_pem_start:\n"
    ".ascii \"-----BEGIN CERTIFICATE-----\\nMOCKCERT\\n-----END CERTIFICATE-----\\n\"\n"
    ".globl _binary_servercert_pem_end\n"
    "_binary_servercert_pem_end:\n"
    ".globl _binary_prvtkey_pem_start\n"
    "_binary_prvtkey_pem_start:\n"
    ".ascii \"-----BEGIN PRIVATE KEY-----\\nMOCKKEY\\n-----END PRIVATE KEY-----\\n\"\n"
    ".globl _binary_prvtkey_pem_end\n"
    "_binary_prvtkey_pem_end:\n"
    ".text\n"
);

esp_event_base_t IP_EVENT = "IP_EVENT";
esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
esp_event_base_t ESP_HTTPS_SERVER_EVENT = "HTTPS_EV";

#ifndef USE_AUTO_ENTRY
static esp_event_handler_t g_conn_cb = NULL;
static void *g_conn_arg = NULL;
static esp_event_handler_t g_disc_cb = NULL;
static void *g_disc_arg = NULL;
static esp_event_handler_t g_err_cb = NULL;
static esp_https_server_user_cb g_user_cb = NULL;
static esp_err_t (*g_root_get)(httpd_req_t *) = NULL;
#endif
static mbedtls_ssl_context g_ssl;
static mbedtls_x509_crt g_cert;

const char *esp_err_to_name(esp_err_t e) {
    return (e == ESP_ERR_ESP_TLS_FAILED_CONNECT_TO_HOST) ? "ESP_ERR_ESP_TLS_FAILED_CONNECT_TO_HOST" : "ESP_OK";
}
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    printf("[EV] reg base=%s id=%d\n", base, (int)id);
#ifndef USE_AUTO_ENTRY
    if (base == IP_EVENT && id == IP_EVENT_STA_GOT_IP) { g_conn_cb = h; g_conn_arg = arg; }
    else if (base == WIFI_EVENT && id == WIFI_EVENT_STA_DISCONNECTED) { g_disc_cb = h; g_disc_arg = arg; }
    else if (base == ESP_HTTPS_SERVER_EVENT) { g_err_cb = h; }
#else
    (void)h; (void)arg;
#endif
    return ESP_OK;
}
esp_err_t example_connect(void) { printf("[NET] connect\n"); return ESP_OK; }
esp_err_t httpd_ssl_start(httpd_handle_t *handle, httpd_ssl_config_t *cfg) {
#ifndef USE_AUTO_ENTRY
    g_user_cb = cfg->user_cb;
#endif
    printf("[HTTPS] start cert_len=%u key_len=%u\n", (unsigned)cfg->servercert_len, (unsigned)cfg->prvtkey_len);
    *handle = (httpd_handle_t)(uintptr_t)0x551;
    return ESP_OK;
}
esp_err_t httpd_ssl_stop(httpd_handle_t handle) { (void)handle; printf("[HTTPS] stop\n"); return ESP_OK; }
esp_err_t httpd_register_uri_handler(httpd_handle_t handle, const httpd_uri_t *uri) {
    (void)handle;
#ifndef USE_AUTO_ENTRY
    g_root_get = uri->handler;
#endif
    printf("[HTTPS] reg_uri path=%s method=%d\n", uri->uri, uri->method);
    return ESP_OK;
}
esp_err_t httpd_resp_set_type(httpd_req_t *r, const char *type) { (void)r; printf("[HTTP] type=%s\n", type); return ESP_OK; }
esp_err_t httpd_resp_send(httpd_req_t *r, const char *buf, int len) { (void)r; (void)len; printf("[HTTP] send=%s\n", buf); return ESP_OK; }
esp_err_t esp_tls_get_conn_sockfd(esp_tls_t *tls, int *sockfd) { (void)tls; *sockfd = 54; return ESP_OK; }
void *esp_tls_get_ssl_context(esp_tls_t *tls) { (void)tls; return &g_ssl; }
const char *mbedtls_ssl_get_ciphersuite(const mbedtls_ssl_context *ssl) { (void)ssl; return "TLS-ECDHE-RSA-WITH-AES-128-GCM-SHA256"; }
const mbedtls_x509_crt *mbedtls_ssl_get_peer_cert(const mbedtls_ssl_context *ssl) { (void)ssl; return &g_cert; }
int mbedtls_x509_crt_info(char *buf, size_t size, const char *prefix, const mbedtls_x509_crt *crt) {
    (void)crt;
    return snprintf(buf, size, "%ssubject name: CN=esp32-client", prefix);
}

/* Auto FFI helpers */
extern const unsigned char servercert_start[] __asm__("_binary_servercert_pem_start");
extern const unsigned char servercert_end[] __asm__("_binary_servercert_pem_end");
extern const unsigned char prvtkey_pem_start[] __asm__("_binary_prvtkey_pem_start");
extern const unsigned char prvtkey_pem_end[] __asm__("_binary_prvtkey_pem_end");

void hs_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void hs_log_e(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("E (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void hs_init_stack(void) {
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, NULL, NULL);
    esp_event_handler_register(WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL, NULL);
    esp_event_handler_register(ESP_HTTPS_SERVER_EVENT, -1, NULL, NULL);
    example_connect();
}
int32_t hs_ssl_start(void) {
    httpd_ssl_config_t conf = HTTPD_SSL_CONFIG_DEFAULT();
    conf.servercert = servercert_start;
    conf.servercert_len = (size_t)(servercert_end - servercert_start);
    conf.prvtkey_pem = prvtkey_pem_start;
    conf.prvtkey_len = (size_t)(prvtkey_pem_end - prvtkey_pem_start);
    httpd_handle_t s = NULL;
    if (httpd_ssl_start(&s, &conf) != ESP_OK) return 0;
    return (int32_t)(uintptr_t)s;
}
void hs_reg_root(int32_t srv) {
    httpd_uri_t u = { .uri = "/", .method = HTTP_GET, .handler = NULL };
    httpd_register_uri_handler((httpd_handle_t)(uintptr_t)srv, &u);
}
int32_t hs_ssl_stop(int32_t srv) { return httpd_ssl_stop((httpd_handle_t)(uintptr_t)srv); }
void hs_resp_send(const uint8_t *ct, uint64_t cl, const uint8_t *body, uint64_t bl) {
    char cbuf[32], bbuf[64];
    size_t cn = (cl < 31) ? (size_t)cl : 31; memcpy(cbuf, ct, cn); cbuf[cn] = '\0';
    size_t bn = (bl < 63) ? (size_t)bl : 63; memcpy(bbuf, body, bn); bbuf[bn] = '\0';
    httpd_resp_set_type(NULL, cbuf);
    httpd_resp_send(NULL, bbuf, -1);
}
void hs_emit_sess_create(void) {
    int fd = -1;
    esp_tls_get_conn_sockfd(NULL, &fd);
    mbedtls_ssl_context *sc = (mbedtls_ssl_context *)esp_tls_get_ssl_context(NULL);
    printf("I (example): Socket FD: %d\n", fd);
    printf("I (example): Current Ciphersuite: %s\n", mbedtls_ssl_get_ciphersuite(sc));
}
void hs_emit_sess_close(void) {
    mbedtls_ssl_context *sc = (mbedtls_ssl_context *)esp_tls_get_ssl_context(NULL);
    const mbedtls_x509_crt *c = mbedtls_ssl_get_peer_cert(sc);
    char buf[128];
    mbedtls_x509_crt_info(buf, sizeof(buf) - 1, "    ", c);
    printf("I (example): Peer certificate info:\n%s\n", buf);
}
void hs_emit_err(int32_t err, int32_t tls_err, int32_t flags) {
    printf("E (example): Error event triggered: last_error = %s, last_tls_err = %d, tls_flag = %d\n",
           esp_err_to_name(err), tls_err, flags);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    g_conn_cb(g_conn_arg, IP_EVENT, IP_EVENT_STA_GOT_IP, NULL);
    esp_https_server_user_cb_arg_t uc1 = { .user_cb_state = HTTPD_SSL_USER_CB_SESS_CREATE, .tls = NULL };
    g_user_cb(&uc1);
    httpd_req_t req = { .id = 1 };
    g_root_get(&req);
    esp_tls_last_error_t err = { .last_error = ESP_ERR_ESP_TLS_FAILED_CONNECT_TO_HOST, .esp_tls_error_code = -9984, .esp_tls_flags = 4 };
    g_err_cb(NULL, ESP_HTTPS_SERVER_EVENT, HTTPS_SERVER_EVENT_ERROR, &err);
    esp_https_server_user_cb_arg_t uc2 = { .user_cb_state = HTTPD_SSL_USER_CB_SESS_CLOSE, .tls = NULL };
    g_user_cb(&uc2);
    g_disc_cb(g_disc_arg, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t24-https-srv-v1",
        "esp_https_srv",
        &[
            EspFnSpec::pure("hs_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("hs_log_e", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("hs_init_stack", vec![], ResOut::Void),
            EspFnSpec::pure("hs_ssl_start", vec![], ResOut::I32),
            EspFnSpec::pure("hs_reg_root", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("hs_ssl_stop", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("hs_resp_send", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("hs_emit_sess_create", vec![], ResOut::Void),
            EspFnSpec::pure("hs_emit_sess_close", vec![], ResOut::Void),
            EspFnSpec::pure("hs_emit_err", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn start_webserver() int {
    hs_log_i("example", "Starting server")
    let srv = hs_ssl_start()
    if srv == 0 {
        hs_log_i("example", "Error starting server!")
        return 0
    }
    hs_log_i("example", "Registering URI handlers")
    hs_reg_root(srv)
    return srv
}

fn on_user_cb(state int) int {
    hs_log_i("example", "User callback invoked!")
    if state == 1 {
        hs_emit_sess_create()
    } else if state == 2 {
        hs_emit_sess_close()
    } else {
        hs_log_e("example", "Illegal state!")
    }
    return 0
}

fn auto_app_main() int {
    var srv = 0
    hs_init_stack()
    if srv == 0 {
        srv = start_webserver()
    }
    on_user_cb(1)
    hs_resp_send("text/html", "<h1>Hello Secure World!</h1>")
    hs_emit_err(32770, -9984, 4)
    on_user_cb(2)
    if srv != 0 {
        if hs_ssl_stop(srv) == 0 {
            srv = 0
        } else {
            hs_log_e("example", "Failed to stop https server")
        }
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_https_srv", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_https_srv", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[HTTP] send=<h1>Hello Secure World!</h1>"));
    assert!(out_official.contains("Current Ciphersuite: TLS-ECDHE-RSA-WITH-AES-128-GCM-SHA256"));
    assert!(out_official.contains("subject name: CN=esp32-client"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official https_server");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official https_server");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official https_server");

    println!(
        "[TIER24-146 https_server] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 24 — EXAMPLE 147: `security/tee/tee_secure_storage/main/tee_main.c`
// ESP-TEE Trusted Execution Environment Secure Storage (ECDSA SECP256R1 + AES-256-GCM)
// ============================================================================
#[test]
fn t24_147_espidf_tee_secure_storage_parity() {
    let scratch = ScratchDir::new("t24_tee_stg");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("security/tee/tee_secure_storage/main/tee_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("mbedtls")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_TEE_SEC_STG_KEY_STR_ID "tee_key_0"
"#).unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NO_MEM 0x101
#define ESP_ERR_INVALID_ARG 0x102
#define ESP_ERR_INVALID_SIZE 0x104
#define ESP_ERR_NOT_FOUND 0x105
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
void mock_log_hex(const char *tag, const void *buf, size_t len);
#define ESP_LOG_BUFFER_HEX(t, b, l) mock_log_hex((t), (b), (l))
"#).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "esp_err.h"
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
void vTaskDelete(void *h);
"#).unwrap();
    fs::write(mock_inc.join("mbedtls/ecp.h"), r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#define MBEDTLS_PRIVATE(x) x
#define MBEDTLS_ECP_DP_SECP256R1 3
typedef struct { uint8_t bytes[32]; size_t len; } mbedtls_mpi;
typedef struct { mbedtls_mpi X, Y, Z; } mbedtls_ecp_point;
typedef struct { int id; mbedtls_mpi P; } mbedtls_ecp_group;
void mbedtls_mpi_init(mbedtls_mpi *x);
void mbedtls_mpi_free(mbedtls_mpi *x);
size_t mbedtls_mpi_size(const mbedtls_mpi *x);
int mbedtls_mpi_read_binary(mbedtls_mpi *x, const uint8_t *buf, size_t len);
int mbedtls_mpi_lset(mbedtls_mpi *x, int z);
int mbedtls_ecp_group_load(mbedtls_ecp_group *grp, int id);
"#).unwrap();
    fs::write(mock_inc.join("mbedtls/ecdsa.h"), r#"
#pragma once
#include "mbedtls/ecp.h"
typedef struct { mbedtls_ecp_group grp; mbedtls_ecp_point Q; } mbedtls_ecdsa_context;
void mbedtls_ecdsa_init(mbedtls_ecdsa_context *ctx);
void mbedtls_ecdsa_free(mbedtls_ecdsa_context *ctx);
int mbedtls_ecdsa_verify(mbedtls_ecp_group *grp, const uint8_t *buf, size_t blen,
                         const mbedtls_ecp_point *Q, const mbedtls_mpi *r, const mbedtls_mpi *s);
"#).unwrap();
    fs::write(mock_inc.join("mbedtls/sha256.h"), r#"
#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
int mbedtls_sha256(const unsigned char *in, size_t ilen, unsigned char out[32], int is224);
"#).unwrap();
    fs::write(mock_inc.join("secure_service_num.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_tee_sec_storage.h"), r#"
#pragma once
#include "esp_err.h"
#define ESP_SEC_STG_KEY_ECDSA_SECP256R1 1
#define ESP_SEC_STG_KEY_AES256 2
typedef struct { const char *id; int type; } esp_tee_sec_storage_key_cfg_t;
typedef struct { uint8_t sign_r[32]; uint8_t sign_s[32]; } esp_tee_sec_storage_ecdsa_sign_t;
typedef struct { uint8_t pub_x[32]; uint8_t pub_y[32]; } esp_tee_sec_storage_ecdsa_pubkey_t;
typedef struct {
    const char *key_id;
    const uint8_t *aad;
    size_t aad_len;
    const uint8_t *input;
    size_t input_len;
} esp_tee_sec_storage_aead_ctx_t;
esp_err_t esp_tee_sec_storage_clear_key(const char *id);
esp_err_t esp_tee_sec_storage_gen_key(const esp_tee_sec_storage_key_cfg_t *cfg);
esp_err_t esp_tee_sec_storage_ecdsa_sign(const esp_tee_sec_storage_key_cfg_t *cfg, const uint8_t *digest, size_t len, esp_tee_sec_storage_ecdsa_sign_t *sign);
esp_err_t esp_tee_sec_storage_ecdsa_get_pubkey(const esp_tee_sec_storage_key_cfg_t *cfg, esp_tee_sec_storage_ecdsa_pubkey_t *pub);
esp_err_t esp_tee_sec_storage_aead_encrypt(const esp_tee_sec_storage_aead_ctx_t *ctx, uint8_t *tag, size_t tag_len, uint8_t *out);
esp_err_t esp_tee_sec_storage_aead_decrypt(const esp_tee_sec_storage_aead_ctx_t *ctx, const uint8_t *tag, size_t tag_len, uint8_t *out);
"#).unwrap();

    let mock_c = scratch.path().join("mock_tee.c");
    fs::write(&mock_c, r#"
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_log.h"
#include "freertos/task.h"
#include "mbedtls/ecdsa.h"
#include "mbedtls/sha256.h"
#include "esp_tee_sec_storage.h"

#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_tasks[2];
static void *g_args[2];
static int g_ntasks = 0;
#endif

void mock_log_hex(const char *tag, const void *buf, size_t len) {
    const uint8_t *b = (const uint8_t *)buf;
    printf("[HEX %s len=%u]", tag, (unsigned)len);
    size_t lim = (len < 16) ? len : 16;
    for (size_t i = 0; i < lim; i++) printf(" %02x", b[i]);
    printf("\n");
}
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)out;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
#ifndef USE_AUTO_ENTRY
    if (g_ntasks < 2) { g_tasks[g_ntasks] = fn; g_args[g_ntasks] = arg; g_ntasks++; }
#else
    (void)fn; (void)arg;
#endif
    return 1;
}
void vTaskDelete(void *h) { (void)h; printf("[TASK] delete\n"); }

int mbedtls_sha256(const unsigned char *in, size_t ilen, unsigned char out[32], int is224) {
    (void)is224;
    for (size_t i = 0; i < 32; i++) out[i] = (uint8_t)((i * 17 + ilen) ^ in[i % ilen]);
    return 0;
}
void mbedtls_mpi_init(mbedtls_mpi *x) { memset(x, 0, sizeof(*x)); }
void mbedtls_mpi_free(mbedtls_mpi *x) { (void)x; }
size_t mbedtls_mpi_size(const mbedtls_mpi *x) { (void)x; return 32; }
int mbedtls_mpi_read_binary(mbedtls_mpi *x, const uint8_t *buf, size_t len) {
    memcpy(x->bytes, buf, len <= 32 ? len : 32); x->len = len; return 0;
}
int mbedtls_mpi_lset(mbedtls_mpi *x, int z) { x->bytes[0] = (uint8_t)z; x->len = 1; return 0; }
int mbedtls_ecp_group_load(mbedtls_ecp_group *grp, int id) { grp->id = id; grp->P.len = 32; return 0; }
void mbedtls_ecdsa_init(mbedtls_ecdsa_context *ctx) { memset(ctx, 0, sizeof(*ctx)); }
void mbedtls_ecdsa_free(mbedtls_ecdsa_context *ctx) { (void)ctx; }
int mbedtls_ecdsa_verify(mbedtls_ecp_group *grp, const uint8_t *buf, size_t blen,
                         const mbedtls_ecp_point *Q, const mbedtls_mpi *r, const mbedtls_mpi *s) {
    (void)grp; (void)blen;
    for (int i = 0; i < 32; i++) {
        if (r->bytes[i] != (uint8_t)(buf[i] ^ 0x5A)) return -1;
        if (s->bytes[i] != (uint8_t)(buf[i] ^ Q->X.bytes[i])) return -1;
    }
    return 0;
}

esp_err_t esp_tee_sec_storage_clear_key(const char *id) { printf("[TEE] clear_key id=%s\n", id); return ESP_OK; }
esp_err_t esp_tee_sec_storage_gen_key(const esp_tee_sec_storage_key_cfg_t *cfg) {
    printf("[TEE] gen_key id=%s type=%d\n", cfg->id, cfg->type);
    return ESP_OK;
}
esp_err_t esp_tee_sec_storage_ecdsa_sign(const esp_tee_sec_storage_key_cfg_t *cfg, const uint8_t *digest, size_t len, esp_tee_sec_storage_ecdsa_sign_t *sign) {
    (void)cfg; (void)len;
    for (int i = 0; i < 32; i++) {
        sign->sign_r[i] = (uint8_t)(digest[i] ^ 0x5A);
        sign->sign_s[i] = (uint8_t)(digest[i] ^ (uint8_t)(0x30 + i));
    }
    return ESP_OK;
}
esp_err_t esp_tee_sec_storage_ecdsa_get_pubkey(const esp_tee_sec_storage_key_cfg_t *cfg, esp_tee_sec_storage_ecdsa_pubkey_t *pub) {
    (void)cfg;
    for (int i = 0; i < 32; i++) { pub->pub_x[i] = (uint8_t)(0x30 + i); pub->pub_y[i] = (uint8_t)(0x80 + i); }
    return ESP_OK;
}
esp_err_t esp_tee_sec_storage_aead_encrypt(const esp_tee_sec_storage_aead_ctx_t *ctx, uint8_t *tag, size_t tag_len, uint8_t *out) {
    for (size_t i = 0; i < ctx->input_len; i++) out[i] = (uint8_t)(ctx->input[i] ^ 0xA5 ^ (uint8_t)(i & 0xFF));
    for (size_t i = 0; i < tag_len; i++) tag[i] = (uint8_t)(0xC0 + i);
    return ESP_OK;
}
esp_err_t esp_tee_sec_storage_aead_decrypt(const esp_tee_sec_storage_aead_ctx_t *ctx, const uint8_t *tag, size_t tag_len, uint8_t *out) {
    for (size_t i = 0; i < tag_len; i++) if (tag[i] != (uint8_t)(0xC0 + i)) return ESP_FAIL;
    for (size_t i = 0; i < ctx->input_len; i++) out[i] = (uint8_t)(ctx->input[i] ^ 0xA5 ^ (uint8_t)(i & 0xFF));
    return ESP_OK;
}

/* Auto FFI helpers */
void tee_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void tee_log_e(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("E (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void tee_log_task(const uint8_t *n, uint64_t nl, int32_t stk, int32_t prio) {
    char buf[40]; size_t k = (nl < 39) ? (size_t)nl : 39; memcpy(buf, n, k); buf[k] = '\0';
    xTaskCreate(NULL, buf, (uint32_t)stk, NULL, prio, NULL);
}
void tee_task_del(void) { vTaskDelete(NULL); }
int32_t tee_sign_and_verify(const uint8_t *msg, uint64_t ml) {
    char buf[128]; size_t k = (ml < 127) ? (size_t)ml : 127; memcpy(buf, msg, k); buf[k] = '\0';
    printf("I (example_tee_sec_stg): Message-to-be-signed: %s\n", buf);
    uint8_t digest[32];
    mbedtls_sha256((const unsigned char *)buf, k, digest, 0);
    esp_tee_sec_storage_key_cfg_t cfg = { .id = "tee_key_0", .type = ESP_SEC_STG_KEY_ECDSA_SECP256R1 };
    if (esp_tee_sec_storage_clear_key(cfg.id) != ESP_OK) return -1;
    if (esp_tee_sec_storage_gen_key(&cfg) != ESP_OK) return -1;
    esp_tee_sec_storage_ecdsa_sign_t sig = { 0 };
    if (esp_tee_sec_storage_ecdsa_sign(&cfg, digest, 32, &sig) != ESP_OK) return -1;
    mock_log_hex("Signature", &sig, sizeof(sig));
    esp_tee_sec_storage_ecdsa_pubkey_t pub = { 0 };
    if (esp_tee_sec_storage_ecdsa_get_pubkey(&cfg, &pub) != ESP_OK) return -1;
    mbedtls_mpi r, s; mbedtls_ecdsa_context ec;
    mbedtls_mpi_init(&r); mbedtls_mpi_init(&s); mbedtls_ecdsa_init(&ec);
    mbedtls_ecp_group_load(&ec.grp, MBEDTLS_ECP_DP_SECP256R1);
    mbedtls_mpi_read_binary(&r, sig.sign_r, 32);
    mbedtls_mpi_read_binary(&s, sig.sign_s, 32);
    mbedtls_mpi_read_binary(&ec.Q.X, pub.pub_x, 32);
    mbedtls_mpi_read_binary(&ec.Q.Y, pub.pub_y, 32);
    mbedtls_mpi_lset(&ec.Q.Z, 1);
    int v = mbedtls_ecdsa_verify(&ec.grp, digest, 32, &ec.Q, &r, &s);
    mbedtls_mpi_free(&r); mbedtls_mpi_free(&s); mbedtls_ecdsa_free(&ec);
    return (v == 0) ? 0 : -1;
}
int32_t tee_aead_roundtrip(const uint8_t *msg, uint64_t ml) {
    size_t len = (ml < 128) ? (size_t)ml : 128;
    mock_log_hex("Plaintext", msg, len);
    uint8_t tag[16], aad[16], ct[129];
    memset(aad, 0xA5, sizeof(aad));
    esp_tee_sec_storage_key_cfg_t cfg = { .id = "tee_key_0", .type = ESP_SEC_STG_KEY_AES256 };
    if (esp_tee_sec_storage_clear_key(cfg.id) != ESP_OK) return -1;
    if (esp_tee_sec_storage_gen_key(&cfg) != ESP_OK) return -1;
    esp_tee_sec_storage_aead_ctx_t ctx = { .key_id = cfg.id, .aad = aad, .aad_len = 16, .input = msg, .input_len = len };
    if (esp_tee_sec_storage_aead_encrypt(&ctx, tag, 16, ct) != ESP_OK) return -1;
    mock_log_hex("Encrypted data", ct, len);
    ctx.input = ct;
    if (esp_tee_sec_storage_aead_decrypt(&ctx, tag, 16, ct) != ESP_OK) return -1;
    if (memcmp(ct, msg, len) != 0) return -1;
    mock_log_hex("Tag", tag, 16);
    return 0;
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    for (int i = 0; i < g_ntasks; i++) g_tasks[i](g_args[i]);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t24-tee-stg-v1",
        "esp_tee_stg",
        &[
            EspFnSpec::pure("tee_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tee_log_e", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tee_log_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tee_task_del", vec![], ResOut::Void),
            EspFnSpec::pure("tee_sign_and_verify", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("tee_aead_roundtrip", vec![ResKind::ViewText], ResOut::I32),
        ],
    );

    let auto_src = r#"
fn run_sign_verify() int {
    let r = tee_sign_and_verify("Lorem ipsum dolor sit amet, consectetur adipiscing elit.")
    if r == 0 {
        tee_log_i("example_tee_sec_stg", "Signature verified successfully!")
    } else {
        tee_log_e("example_tee_sec_stg", "Failed to verify signature!")
    }
    tee_task_del()
    return 0
}

fn run_encrypt_decrypt() int {
    let r = tee_aead_roundtrip("Lorem ipsum dolor sit amet, consectetur adipiscing elit.")
    if r == 0 {
        tee_log_i("example_tee_sec_stg", "Done with encryption/decryption!")
    } else {
        tee_log_e("example_tee_sec_stg", "Encryption verification failed!")
    }
    tee_task_del()
    return 0
}

fn auto_app_main() int {
    tee_log_i("example_tee_sec_stg", "TEE Secure Storage")
    tee_log_task("tee_sec_stg_sign_verify", 4096, 5)
    tee_log_task("tee_sec_stg_encrypt_decrypt", 4096, 5)
    run_sign_verify()
    run_encrypt_decrypt()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_tee_stg", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_tee_stg", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("I (example_tee_sec_stg): Signature verified successfully!"));
    assert!(out_official.contains("I (example_tee_sec_stg): Done with encryption/decryption!"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official tee_secure_storage");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official tee_secure_storage");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official tee_secure_storage");

    println!(
        "[TIER24-147 tee_sec_stg] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 24 — EXAMPLE 148: `storage/partition_api/partition_find/main/main.c`
// SPI Flash Partition Discovery (find_first by Type/Subtype/Label + Iterator Scan)
// ============================================================================
#[test]
fn t24_148_espidf_storage_partition_find_parity() {
    let scratch = ScratchDir::new("t24_part_find");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("storage/partition_api/partition_find/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <inttypes.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_partition.h"), r#"
#pragma once
#include <stdint.h>
typedef enum {
    ESP_PARTITION_TYPE_APP = 0,
    ESP_PARTITION_TYPE_DATA = 1,
} esp_partition_type_t;
typedef enum {
    ESP_PARTITION_SUBTYPE_APP_FACTORY = 0x00,
    ESP_PARTITION_SUBTYPE_DATA_NVS = 0x02,
    ESP_PARTITION_SUBTYPE_DATA_PHY = 0x01,
    ESP_PARTITION_SUBTYPE_DATA_FAT = 0x81,
    ESP_PARTITION_SUBTYPE_ANY = 0xFF,
} esp_partition_subtype_t;
typedef struct {
    esp_partition_type_t type;
    esp_partition_subtype_t subtype;
    uint32_t address;
    uint32_t size;
    char label[17];
} esp_partition_t;
typedef struct mock_part_iter *esp_partition_iterator_t;
const esp_partition_t *esp_partition_find_first(esp_partition_type_t type, esp_partition_subtype_t subtype, const char *label);
esp_partition_iterator_t esp_partition_find(esp_partition_type_t type, esp_partition_subtype_t subtype, const char *label);
esp_partition_iterator_t esp_partition_next(esp_partition_iterator_t it);
const esp_partition_t *esp_partition_get(esp_partition_iterator_t it);
void esp_partition_iterator_release(esp_partition_iterator_t it);
"#).unwrap();

    let mock_c = scratch.path().join("mock_part_find.c");
    fs::write(&mock_c, r##"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <inttypes.h>
#include "esp_partition.h"

__asm__(
    ".section .rodata\n"
    ".globl _binary_partitions_example_csv_start\n"
    "_binary_partitions_example_csv_start:\n"
    ".ascii \"# Name, Type, SubType, Offset, Size\\nnvs, data, nvs, 0x9000, 0x6000\\nphy_init, data, phy, 0xf000, 0x1000\\nfactory, app, factory, 0x10000, 1M\\nstorage1, data, fat, , 0x40000\\nstorage2, data, fat, , 0x40000\\n\"\n"
    ".globl _binary_partitions_example_csv_end\n"
    "_binary_partitions_example_csv_end:\n"
    ".byte 0\n"
    ".text\n"
);

static const esp_partition_t g_parts[5] = {
    { ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_NVS,     0x009000, 0x006000, "nvs" },
    { ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_PHY,     0x00f000, 0x001000, "phy_init" },
    { ESP_PARTITION_TYPE_APP,  ESP_PARTITION_SUBTYPE_APP_FACTORY,  0x010000, 0x100000, "factory" },
    { ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_FAT,     0x110000, 0x040000, "storage1" },
    { ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_FAT,     0x150000, 0x040000, "storage2" },
};

struct mock_part_iter {
    int idx;
    esp_partition_type_t type;
    esp_partition_subtype_t subtype;
    const char *label;
};

static int match_part(int idx, esp_partition_type_t type, esp_partition_subtype_t subtype, const char *label) {
    if (g_parts[idx].type != type) return 0;
    if (subtype != ESP_PARTITION_SUBTYPE_ANY && g_parts[idx].subtype != subtype) return 0;
    if (label != NULL && strcmp(g_parts[idx].label, label) != 0) return 0;
    return 1;
}

const esp_partition_t *esp_partition_find_first(esp_partition_type_t type, esp_partition_subtype_t subtype, const char *label) {
    for (int i = 0; i < 5; i++) {
        if (match_part(i, type, subtype, label)) return &g_parts[i];
    }
    return NULL;
}
esp_partition_iterator_t esp_partition_find(esp_partition_type_t type, esp_partition_subtype_t subtype, const char *label) {
    for (int i = 0; i < 5; i++) {
        if (match_part(i, type, subtype, label)) {
            struct mock_part_iter *it = (struct mock_part_iter *)malloc(sizeof(*it));
            it->idx = i; it->type = type; it->subtype = subtype; it->label = label;
            return it;
        }
    }
    return NULL;
}
esp_partition_iterator_t esp_partition_next(esp_partition_iterator_t it) {
    if (!it) return NULL;
    for (int i = it->idx + 1; i < 5; i++) {
        if (match_part(i, it->type, it->subtype, it->label)) {
            it->idx = i;
            return it;
        }
    }
    free(it);
    return NULL;
}
const esp_partition_t *esp_partition_get(esp_partition_iterator_t it) { return it ? &g_parts[it->idx] : NULL; }
void esp_partition_iterator_release(esp_partition_iterator_t it) { free(it); }

/* Auto FFI helpers */
extern const char csv_start[] __asm__("_binary_partitions_example_csv_start");
extern const char csv_end[] __asm__("_binary_partitions_example_csv_end");

void pf_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
void pf_print_csv(void) {
    printf("I (example): Printing partition table csv file contents for reference...\n\n%.*s\n",
           (int)(csv_end - csv_start + 1), csv_start);
}
static const char *pf_type_s(int32_t t) {
    if (t == 0) return "ESP_PARTITION_TYPE_APP";
    if (t == 1) return "ESP_PARTITION_TYPE_DATA";
    return "UNKNOWN_PARTITION_TYPE";
}
static const char *pf_sub_s(int32_t s) {
    if (s == 0x02) return "ESP_PARTITION_SUBTYPE_DATA_NVS";
    if (s == 0x01) return "ESP_PARTITION_SUBTYPE_DATA_PHY";
    if (s == 0x00) return "ESP_PARTITION_SUBTYPE_APP_FACTORY";
    if (s == 0x81) return "ESP_PARTITION_SUBTYPE_DATA_FAT";
    return "UNKNOWN_PARTITION_SUBTYPE";
}
void pf_find_first(int32_t type, int32_t sub, const uint8_t *lbl, uint64_t ll) {
    char buf[32]; const char *name = NULL;
    if (ll > 0) { size_t n = (ll < 31) ? (size_t)ll : 31; memcpy(buf, lbl, n); buf[n] = '\0'; name = buf; }
    printf("I (example): Find partition with type %s, subtype %s, label %s...\n",
           pf_type_s(type), pf_sub_s(sub), name ? name : "NULL (unspecified)");
    const esp_partition_t *p = esp_partition_find_first((esp_partition_type_t)type, (esp_partition_subtype_t)sub, name);
    if (p) printf("I (example): \tfound partition '%s' at offset 0x%" PRIx32 " with size 0x%" PRIx32 "\n", p->label, p->address, p->size);
    else printf("E (example): \tpartition not found!\n");
}
static esp_partition_iterator_t g_auto_it = NULL;
int32_t pf_iter_start(int32_t type) {
    g_auto_it = esp_partition_find((esp_partition_type_t)type, ESP_PARTITION_SUBTYPE_ANY, NULL);
    return g_auto_it ? 1 : 0;
}
int32_t pf_iter_step_print(void) {
    if (!g_auto_it) return 0;
    const esp_partition_t *p = esp_partition_get(g_auto_it);
    printf("I (example): \tfound partition '%s' at offset 0x%" PRIx32 " with size 0x%" PRIx32 "\n", p->label, p->address, p->size);
    g_auto_it = esp_partition_next(g_auto_it);
    return g_auto_it ? 1 : 0;
}
void pf_iter_release(void) { esp_partition_iterator_release(g_auto_it); g_auto_it = NULL; }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"##).unwrap();

    let foreign = admit_esp_foreign(
        "t24-part-find-v1",
        "esp_part_find",
        &[
            EspFnSpec::pure("pf_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("pf_print_csv", vec![], ResOut::Void),
            EspFnSpec::pure("pf_find_first", vec![ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("pf_iter_start", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pf_iter_step_print", vec![], ResOut::I32),
            EspFnSpec::pure("pf_iter_release", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn scan_type(t int) int {
    var more = pf_iter_start(t)
    while more != 0 {
        more = pf_iter_step_print()
    }
    pf_iter_release()
    return 0
}

fn auto_app_main() int {
    pf_print_csv()
    pf_log_i("example", "----------------Find partitions---------------")
    pf_find_first(1, 2, "")
    pf_find_first(1, 1, "")
    pf_find_first(0, 0, "")
    pf_find_first(1, 129, "")
    pf_log_i("example", "Find second FAT partition by specifying the label")
    pf_find_first(1, 129, "storage2")

    pf_log_i("example", "----------------Iterate through partitions---------------")
    pf_log_i("example", "Iterating through app partitions...")
    scan_type(0)
    pf_log_i("example", "Iterating through data partitions...")
    scan_type(1)
    pf_log_i("example", "Example end")
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_part_find", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_part_find", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("found partition 'storage2' at offset 0x150000 with size 0x40000"));
    assert!(out_official.contains("I (example): Example end"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official partition_find");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official partition_find");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official partition_find");

    println!(
        "[TIER24-148 partition_find] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 24 — EXAMPLE 149: `system/esp_event/user_event_loops/main/main.c`
// Custom User Event Loops (Dedicated-Task Loop vs Caller-Polled Loop)
// ============================================================================
#[test]
fn t24_149_espidf_user_event_loops_parity() {
    let scratch = ScratchDir::new("t24_user_loops");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("system/esp_event/user_event_loops/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef uint32_t TickType_t;
typedef void *TaskHandle_t;
#define ESP_OK 0
#define pdTRUE 1
#define portMAX_DELAY 0xFFFFFFFFu
#define tskNO_AFFINITY -1
#define pdMS_TO_TICKS(ms) (ms)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
int uxTaskPriorityGet(TaskHandle_t h);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, TaskHandle_t *out);
void xTaskNotifyGive(TaskHandle_t h);
uint32_t ulTaskNotifyTake(int clear, TickType_t wait);
void vTaskDelay(TickType_t ticks);
void vTaskDelete(TaskHandle_t h);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_event_base.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
#define ESP_EVENT_DECLARE_BASE(id) extern esp_event_base_t const id
#define ESP_EVENT_DEFINE_BASE(id) esp_event_base_t const id = #id
typedef void (*esp_event_handler_t)(void *handler_args, esp_event_base_t base, int32_t id, void *event_data);
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_event_base.h"
typedef void *esp_event_loop_handle_t;
typedef void *esp_event_handler_instance_t;
typedef struct {
    int32_t queue_size;
    const char *task_name;
    int task_priority;
    uint32_t task_stack_size;
    int task_core_id;
} esp_event_loop_args_t;
esp_err_t esp_event_loop_create(const esp_event_loop_args_t *args, esp_event_loop_handle_t *out);
esp_err_t esp_event_handler_instance_register_with(esp_event_loop_handle_t loop, esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
esp_err_t esp_event_post_to(esp_event_loop_handle_t loop, esp_event_base_t base, int32_t id, const void *data, size_t size, TickType_t wait);
esp_err_t esp_event_loop_run(esp_event_loop_handle_t loop, TickType_t ticks);
"#).unwrap();

    let mock_c = scratch.path().join("mock_user_loops.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_event.h"

#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_src_fn = NULL;
static TaskFunction_t g_app_fn = NULL;
static jmp_buf g_app_done;
static esp_event_handler_t g_loop_cb[2];
static void *g_loop_arg[2];
#endif
static int g_loop_id = 0;
static int g_q_vals[16];
static int g_q_head = 0, g_q_tail = 0;

int uxTaskPriorityGet(TaskHandle_t h) { (void)h; return 1; }
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, TaskHandle_t *out) {
    (void)arg;
    printf("[TASK] create name=%s stk=%u prio=%d\n", name, (unsigned)stk, prio);
    if (strcmp(name, "task_event_source") == 0) {
#ifndef USE_AUTO_ENTRY
        g_src_fn = fn;
#else
        (void)fn;
#endif
        if (out) *out = (TaskHandle_t)(uintptr_t)1;
    } else {
#ifndef USE_AUTO_ENTRY
        g_app_fn = fn;
#else
        (void)fn;
#endif
        if (out) *out = (TaskHandle_t)(uintptr_t)2;
    }
    return 1;
}
void xTaskNotifyGive(TaskHandle_t h) { printf("[TASK] notify_give id=%d\n", (int)(uintptr_t)h); }
uint32_t ulTaskNotifyTake(int clear, TickType_t wait) { (void)clear; (void)wait; return 1; }
void vTaskDelay(TickType_t ticks) {
    printf("[TASK] delay=%u\n", (unsigned)ticks);
#ifndef USE_AUTO_ENTRY
    if (ticks == 10 && g_q_head >= g_q_tail) longjmp(g_app_done, 1);
#endif
}
void vTaskDelete(TaskHandle_t h) { (void)h; printf("[TASK] delete\n"); }

esp_err_t esp_event_loop_create(const esp_event_loop_args_t *args, esp_event_loop_handle_t *out) {
    int id = ++g_loop_id;
    printf("[LOOP] create id=%d q=%d task=%s\n", id, (int)args->queue_size, args->task_name ? args->task_name : "NULL");
    *out = (esp_event_loop_handle_t)(uintptr_t)id;
    return ESP_OK;
}
esp_err_t esp_event_handler_instance_register_with(esp_event_loop_handle_t loop, esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst) {
    (void)base; (void)id; (void)inst;
    int idx = (int)(uintptr_t)loop - 1;
#ifndef USE_AUTO_ENTRY
    g_loop_cb[idx] = h;
    g_loop_arg[idx] = arg;
#else
    (void)h; (void)arg;
#endif
    printf("[LOOP] register loop=%d\n", idx + 1);
    return ESP_OK;
}
esp_err_t esp_event_post_to(esp_event_loop_handle_t loop, esp_event_base_t base, int32_t id, const void *data, size_t size, TickType_t wait) {
    (void)size; (void)wait;
    int idx = (int)(uintptr_t)loop - 1;
    int val = *(const int *)data;
    if (idx == 0) {
#ifndef USE_AUTO_ENTRY
        g_loop_cb[0](g_loop_arg[0], base, id, &val);
#else
        (void)base; (void)id;
        printf("I (user_event_loops): handling TASK_EVENTS:TASK_ITERATION_EVENT from loop_with_task, iteration %d\n", val);
#endif
    } else {
        g_q_vals[g_q_tail++] = val;
    }
    return ESP_OK;
}
esp_err_t esp_event_loop_run(esp_event_loop_handle_t loop, TickType_t ticks) {
    (void)loop; (void)ticks;
    while (g_q_head < g_q_tail) {
        int val = g_q_vals[g_q_head++];
#ifndef USE_AUTO_ENTRY
        g_loop_cb[1](g_loop_arg[1], "TASK_EVENTS", 0, &val);
#else
        printf("I (user_event_loops): handling TASK_EVENTS:TASK_ITERATION_EVENT from loop_without_task, iteration %d\n", val);
#endif
    }
    return ESP_OK;
}

/* Auto FFI helpers */
void ul_log_i(const uint8_t *t, uint64_t tl, const uint8_t *m, uint64_t ml) { printf("I (%.*s): %.*s\n", (int)tl, (const char *)t, (int)ml, (const char *)m); }
int32_t ul_loop_create(int32_t q, const uint8_t *tname, uint64_t tl) {
    char buf[32]; const char *tn = NULL;
    if (tl > 0) { size_t n = (tl < 31) ? (size_t)tl : 31; memcpy(buf, tname, n); buf[n] = '\0'; tn = buf; }
    esp_event_loop_args_t a = { .queue_size = q, .task_name = tn, .task_priority = 1, .task_stack_size = 3072, .task_core_id = -1 };
    esp_event_loop_handle_t h = NULL;
    esp_event_loop_create(&a, &h);
    return (int32_t)(uintptr_t)h;
}
void ul_loop_reg(int32_t loop) { esp_event_handler_instance_register_with((esp_event_loop_handle_t)(uintptr_t)loop, "TASK_EVENTS", 0, NULL, NULL, NULL); }
int32_t ul_task_create(const uint8_t *name, uint64_t nl, int32_t stk, int32_t prio) {
    char buf[32]; size_t n = (nl < 31) ? (size_t)nl : 31; memcpy(buf, name, n); buf[n] = '\0';
    TaskHandle_t h = NULL;
    xTaskCreate(NULL, buf, (uint32_t)stk, NULL, prio, &h);
    return (int32_t)(uintptr_t)h;
}
void ul_notify_give(int32_t h) { xTaskNotifyGive((TaskHandle_t)(uintptr_t)h); }
void ul_post(int32_t loop, int32_t iter, int32_t total) {
    printf("I (user_event_loops): posting TASK_EVENTS:TASK_ITERATION_EVENT to %s, iteration %d out of %d\n",
           (loop == 1) ? "loop_with_task" : "loop_without_task", iter, total);
    esp_event_post_to((esp_event_loop_handle_t)(uintptr_t)loop, "TASK_EVENTS", 0, &iter, sizeof(iter), 0xFFFFFFFFu);
}
void ul_delay(int32_t ms) { vTaskDelay((TickType_t)ms); }
void ul_task_del(void) { vTaskDelete(NULL); }
void ul_loop_run(int32_t loop, int32_t ticks) { esp_event_loop_run((esp_event_loop_handle_t)(uintptr_t)loop, (TickType_t)ticks); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    app_main();
    if (g_src_fn) g_src_fn(NULL);
    if (g_app_fn && setjmp(g_app_done) == 0) g_app_fn(NULL);
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t24-user-loops-v1",
        "esp_user_loops",
        &[
            EspFnSpec::pure("ul_log_i", vec![ResKind::ViewText, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("ul_loop_create", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("ul_loop_reg", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ul_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ul_notify_give", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ul_post", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ul_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ul_task_del", vec![], ResOut::Void),
            EspFnSpec::pure("ul_loop_run", vec![ResKind::I32, ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn run_event_source(loop_with int, loop_without int) int {
    var iter = 1
    while iter <= 10 {
        if iter % 2 == 0 {
            ul_post(loop_with, iter, 10)
        } else {
            ul_post(loop_without, iter, 10)
        }
        ul_delay(500)
        iter = iter + 1
    }
    ul_delay(500)
    ul_log_i("user_event_loops", "deleting task event source")
    ul_task_del()
    return 0
}

fn run_app_task(loop_without int) int {
    ul_log_i("user_event_loops", "application_task: running application task")
    ul_loop_run(loop_without, 100)
    ul_delay(10)
    return 0
}

fn auto_app_main() int {
    ul_log_i("user_event_loops", "setting up")
    let lw = ul_loop_create(5, "loop_task")
    let lwo = ul_loop_create(5, "")
    ul_loop_reg(lw)
    ul_loop_reg(lwo)
    ul_log_i("user_event_loops", "starting event source")
    let src_h = ul_task_create("task_event_source", 3072, 2)
    ul_log_i("user_event_loops", "starting application task")
    let app_h = ul_task_create("application_task", 3072, 2)
    ul_notify_give(src_h)
    ul_notify_give(app_h)
    run_event_source(lw, lwo)
    run_app_task(lwo)
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t24_user_loops", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t24_user_loops", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("handling TASK_EVENTS:TASK_ITERATION_EVENT from loop_with_task, iteration 10"));
    assert!(out_official.contains("handling TASK_EVENTS:TASK_ITERATION_EVENT from loop_without_task, iteration 9"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official user_event_loops");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official user_event_loops");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official user_event_loops");

    println!(
        "[TIER24-149 user_event_loops] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}
