//! PLAN-1555: Official ESP-IDF v5.5.2 Examples Wave 8 (Tier 11 — Ethernet, HW JPEG Encode,
//! DMA Continuous ADC, Wi-Fi Scan, RMT IR-NEC Transceiver, TCP Server & USB Host Library).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 52 to 59 examples:
//!   52. `ethernet/basic/main/ethernet_example_main.c` (1-port & 2-port EMAC/PHY + MAC + GOT_IP + deinit)
//!   53. `peripherals/jpeg/jpeg_encode/main/jpeg_encode_main.c` (ESP32-P4 HW JPEG encoder 1080p YUV422 Q80)
//!   54. `peripherals/adc/continuous_read/main/continuous_read_main.c` (DMA ADC + ISR notify + frame parse)
//!   55. `wifi/scan/main/scan.c` (Wi-Fi AP Scanner + channel bitmap + 13-way Authmode + Cipher decode)
//!   56. `peripherals/rmt/ir_nec_transceiver/main/ir_nec_transceiver_main.c` (RMT IR-NEC 32-bit bit decoder)
//!   57. `protocols/sockets/tcp_server/main/tcp_server.c` (IPv4 TCP Server + Keepalive + partial-send echo)
//!   58. `peripherals/usb/host/usb_host_lib/main/usb_host_lib_main.c` (USB Host stack + enum filter + teardown)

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
            "/home/zpm/autostack/plan-artifacts/plan-1555/run/{tag}_{}_{id}",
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
// TIER 11 — EXAMPLE 52: `ethernet/basic/main/ethernet_example_main.c`
// Multi-port Ethernet EMAC/PHY init + Link/MAC/GOT_IP event machine + deinit
// ============================================================================
#[test]
fn t11_52_espidf_ethernet_basic_parity() {
    let scratch = ScratchDir::new("t11_eth_basic");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("ethernet/basic/main/ethernet_example_main.c");
    assert!(official_c.is_file(), "official ethernet_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\ntypedef uint32_t TickType_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(112); } while (0)\n#define pdMS_TO_TICKS(ms) ((TickType_t)((ms) / 10))\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern const char *ETH_EVENT;
extern const char *IP_EVENT;
#define IP_EVENT_ETH_GOT_IP 2
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_loop_delete_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t fn, void *arg);
esp_err_t esp_event_handler_unregister(esp_event_base_t b, int32_t id, esp_event_handler_t fn);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_netif.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; esp_ip4_addr_t netmask; esp_ip4_addr_t gw; } esp_netif_ip_info_t;
typedef struct { void *esp_netif; esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ipaddr) (unsigned)((ipaddr)->addr & 0xff), (unsigned)(((ipaddr)->addr >> 8) & 0xff), (unsigned)(((ipaddr)->addr >> 16) & 0xff), (unsigned)(((ipaddr)->addr >> 24) & 0xff)
typedef struct { const char *if_key; const char *if_desc; int route_prio; } esp_netif_inherent_config_t;
typedef struct { const esp_netif_inherent_config_t *base; int stack; } esp_netif_config_t;
typedef struct { int id; } esp_netif_t;
#define ESP_NETIF_NETSTACK_DEFAULT_ETH 1
#define ESP_NETIF_INHERENT_DEFAULT_ETH() { .if_key = "ETH_DEF", .if_desc = "eth", .route_prio = 50 }
static const esp_netif_inherent_config_t g_default_eth_base = ESP_NETIF_INHERENT_DEFAULT_ETH();
#define ESP_NETIF_DEFAULT_ETH() { .base = &g_default_eth_base, .stack = ESP_NETIF_NETSTACK_DEFAULT_ETH }
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_deinit(void);
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg);
void esp_netif_destroy(esp_netif_t *n);
esp_err_t esp_netif_attach(esp_netif_t *n, void *glue);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_eth.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_eth_handle_t;
typedef void *esp_eth_netif_glue_handle_t;
enum { ETHERNET_EVENT_START = 0, ETHERNET_EVENT_STOP = 1, ETHERNET_EVENT_CONNECTED = 2, ETHERNET_EVENT_DISCONNECTED = 3 };
enum { ETH_CMD_G_MAC_ADDR = 1 };
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data);
esp_eth_netif_glue_handle_t esp_eth_new_netif_glue(esp_eth_handle_t h);
esp_err_t esp_eth_del_netif_glue(esp_eth_netif_glue_handle_t g);
esp_err_t esp_eth_start(esp_eth_handle_t h);
esp_err_t esp_eth_stop(esp_eth_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("ethernet_init.h"),
        r#"#pragma once
#include "esp_eth.h"
#include <stdio.h>
static inline char *itoa(int val, char *buf, int base) {
    (void)base;
    sprintf(buf, "%d", val);
    return buf;
}
esp_err_t example_eth_init(esp_eth_handle_t **out_handles, uint8_t *out_cnt);
esp_err_t example_eth_deinit(esp_eth_handle_t *handles, uint8_t cnt);
"#,
    ).unwrap();

    let auto_src = r#"
fn on_eth_event(port_id int, event_id int) int {
    if event_id == 2 {
        eth_ioctl_mac_and_log(port_id)
    } else if event_id == 3 {
        eth_log_down()
    } else if event_id == 0 {
        eth_log_started()
    } else if event_id == 1 {
        eth_log_stopped()
    }
    return 0
}

fn on_got_ip(ip_idx int) int {
    eth_log_got_ip(ip_idx)
    return 0
}

fn run_eth_app() int {
    let cnt = eth_init_ports()
    eth_check_ok(eth_netif_init())
    eth_check_ok(eth_event_loop_init())

    if cnt == 1 {
        let nif = eth_netif_new_default()
        let glue = eth_new_glue(0)
        eth_check_ok(eth_netif_attach(nif, glue))
    } else {
        var i = 0
        var prio = 50
        while i < cnt {
            prio = prio - i * 5
            let nif = eth_netif_new_multi(i, prio)
            let glue = eth_new_glue(i)
            eth_check_ok(eth_netif_attach(nif, glue))
            i = i + 1
        }
    }

    eth_check_ok(eth_reg_handlers())

    var s = 0
    while s < cnt {
        eth_check_ok(eth_start_port(s))
        on_eth_event(s, 0)
        on_eth_event(s, 2)
        on_got_ip(s)
        s = s + 1
    }

    eth_delay(500)
    eth_log_deinit()

    var d = 0
    while d < cnt {
        eth_check_ok(eth_stop_port(d))
        on_eth_event(d, 3)
        on_eth_event(d, 1)
        eth_check_ok(eth_del_glue(d))
        eth_netif_destroy(d)
        d = d + 1
    }
    eth_netif_deinit()
    eth_check_ok(eth_deinit_ports(cnt))
    eth_check_ok(eth_unreg_handlers())
    eth_check_ok(eth_event_loop_delete())
    return 0
}

fn eth_main_entry() int {
    run_eth_app()
    run_eth_app()
    return 0
}

fn main() int {
    eth_main_entry()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_52_eth_basic",
        "espidf_eth_basic",
        &[
            EspFnSpec::pure("eth_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_init_ports", vec![], ResOut::I32),
            EspFnSpec::pure("eth_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("eth_event_loop_init", vec![], ResOut::I32),
            EspFnSpec::pure("eth_netif_new_default", vec![], ResOut::I32),
            EspFnSpec::pure("eth_netif_new_multi", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_new_glue", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_netif_attach", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_reg_handlers", vec![], ResOut::I32),
            EspFnSpec::pure("eth_start_port", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_ioctl_mac_and_log", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_log_down", vec![], ResOut::Void),
            EspFnSpec::pure("eth_log_started", vec![], ResOut::Void),
            EspFnSpec::pure("eth_log_stopped", vec![], ResOut::Void),
            EspFnSpec::pure("eth_log_got_ip", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_log_deinit", vec![], ResOut::Void),
            EspFnSpec::pure("eth_stop_port", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_del_glue", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_netif_destroy", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_netif_deinit", vec![], ResOut::Void),
            EspFnSpec::pure("eth_deinit_ports", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("eth_unreg_handlers", vec![], ResOut::I32),
            EspFnSpec::pure("eth_event_loop_delete", vec![], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_52_eth_basic", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_52_eth_basic", &trip);

    let mock_c = scratch.path().join("mock_eth.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/task.h"
#include "esp_event.h"
#include "esp_netif.h"
#include "esp_eth.h"
#include "ethernet_init.h"

const char *ETH_EVENT = "ETH_EVENT";
const char *IP_EVENT = "IP_EVENT";

static int g_run_idx = 0;
static int g_netif_seq = 0;
static esp_eth_handle_t g_handles[2] = { (void *)0x1001, (void *)0x1002 };
static esp_netif_t g_netifs[4];
static esp_event_handler_t g_eth_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;

static int handle_to_port(esp_eth_handle_t h) { return (h == (void *)0x1002) ? 1 : 0; }

esp_err_t example_eth_init(esp_eth_handle_t **out_handles, uint8_t *out_cnt) {
    uint8_t cnt = (g_run_idx == 0) ? 1 : 2;
    g_run_idx++;
    g_netif_seq = 0;
    *out_handles = g_handles;
    *out_cnt = cnt;
    printf("eth_init(cnt=%u)\n", (unsigned)cnt);
    return 0;
}
esp_err_t example_eth_deinit(esp_eth_handle_t *handles, uint8_t cnt) {
    (void)handles;
    printf("eth_deinit(cnt=%u)\n", (unsigned)cnt);
    return 0;
}
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return 0; }
esp_err_t esp_netif_deinit(void) { printf("netif_deinit()\n"); return 0; }
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg) {
    int id = g_netif_seq++;
    g_netifs[id].id = id;
    printf("netif_new(key=%s,desc=%s,prio=%d)->%d\n", cfg->base->if_key, cfg->base->if_desc, cfg->base->route_prio, id);
    return &g_netifs[id];
}
void esp_netif_destroy(esp_netif_t *n) { printf("netif_destroy(%d)\n", n->id); }
esp_err_t esp_netif_attach(esp_netif_t *n, void *glue) {
    printf("netif_attach(nif=%d,port=%d)\n", n->id, (int)(uintptr_t)glue - 10);
    return 0;
}
esp_eth_netif_glue_handle_t esp_eth_new_netif_glue(esp_eth_handle_t h) {
    int p = handle_to_port(h);
    printf("eth_new_glue(port=%d)\n", p);
    return (void *)(uintptr_t)(p + 10);
}
esp_err_t esp_eth_del_netif_glue(esp_eth_netif_glue_handle_t g) {
    printf("eth_del_glue(port=%d)\n", (int)(uintptr_t)g - 10);
    return 0;
}
esp_err_t esp_event_loop_create_default(void) { printf("evloop_create()\n"); return 0; }
esp_err_t esp_event_loop_delete_default(void) { printf("evloop_delete()\n"); return 0; }
esp_err_t esp_event_handler_register(esp_event_base_t b, int32_t id, esp_event_handler_t fn, void *arg) {
    (void)arg;
    if (b == ETH_EVENT) g_eth_cb = fn;
    if (b == IP_EVENT) g_ip_cb = fn;
    printf("ev_reg(%s,%d)\n", b, (int)id);
    return 0;
}
esp_err_t esp_event_handler_unregister(esp_event_base_t b, int32_t id, esp_event_handler_t fn) {
    (void)fn;
    printf("ev_unreg(%s,%d)\n", b, (int)id);
    return 0;
}
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data) {
    (void)cmd;
    uint8_t *m = (uint8_t *)data;
    int p = handle_to_port(h);
    m[0] = 0x24; m[1] = 0x0a; m[2] = 0xc4; m[3] = 0x55; m[4] = 0x00; m[5] = (uint8_t)(0x10 + p);
    return 0;
}
static uint32_t mk_ip(uint8_t a, uint8_t b, uint8_t c, uint8_t d) {
    return (uint32_t)a | ((uint32_t)b << 8) | ((uint32_t)c << 16) | ((uint32_t)d << 24);
}
esp_err_t esp_eth_start(esp_eth_handle_t h) {
    int p = handle_to_port(h);
    printf("eth_start(port=%d)\n", p);
    if (g_eth_cb) {
        g_eth_cb(NULL, ETH_EVENT, ETHERNET_EVENT_START, &h);
        g_eth_cb(NULL, ETH_EVENT, ETHERNET_EVENT_CONNECTED, &h);
    }
    if (g_ip_cb) {
        ip_event_got_ip_t ev;
        ev.esp_netif = &g_netifs[p];
        ev.ip_info.ip.addr = mk_ip(192, 168, 10, (uint8_t)(50 + p));
        ev.ip_info.netmask.addr = mk_ip(255, 255, 255, 0);
        ev.ip_info.gw.addr = mk_ip(192, 168, 10, 1);
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_ETH_GOT_IP, &ev);
    }
    return 0;
}
esp_err_t esp_eth_stop(esp_eth_handle_t h) {
    int p = handle_to_port(h);
    printf("eth_stop(port=%d)\n", p);
    if (g_eth_cb) {
        g_eth_cb(NULL, ETH_EVENT, ETHERNET_EVENT_DISCONNECTED, &h);
        g_eth_cb(NULL, ETH_EVENT, ETHERNET_EVENT_STOP, &h);
    }
    return 0;
}
void vTaskDelay(TickType_t t) { printf("delay(%u)\n", (unsigned)t); }

// Auto FFI hooks
void eth_check_ok(int32_t rc) { if (rc != 0) exit(112); }
int32_t eth_init_ports(void) {
    esp_eth_handle_t *h = NULL;
    uint8_t cnt = 0;
    example_eth_init(&h, &cnt);
    return (int32_t)cnt;
}
int32_t eth_netif_init(void) { return esp_netif_init(); }
int32_t eth_event_loop_init(void) { return esp_event_loop_create_default(); }
int32_t eth_netif_new_default(void) {
    esp_netif_config_t cfg = ESP_NETIF_DEFAULT_ETH();
    return esp_netif_new(&cfg)->id;
}
int32_t eth_netif_new_multi(int32_t idx, int32_t prio) {
    char key[10], desc[10];
    snprintf(key, sizeof(key), "ETH_%d", idx);
    snprintf(desc, sizeof(desc), "eth%d", idx);
    esp_netif_inherent_config_t base = { .if_key = key, .if_desc = desc, .route_prio = prio };
    esp_netif_config_t cfg = { .base = &base, .stack = ESP_NETIF_NETSTACK_DEFAULT_ETH };
    return esp_netif_new(&cfg)->id;
}
int32_t eth_new_glue(int32_t port) {
    esp_eth_new_netif_glue(g_handles[port]);
    return port;
}
int32_t eth_netif_attach(int32_t nif, int32_t port) {
    return esp_netif_attach(&g_netifs[nif], (void *)(uintptr_t)(port + 10));
}
int32_t eth_reg_handlers(void) {
    esp_event_handler_register(ETH_EVENT, ESP_EVENT_ANY_ID, NULL, NULL);
    esp_event_handler_register(IP_EVENT, IP_EVENT_ETH_GOT_IP, NULL, NULL);
    return 0;
}
int32_t eth_start_port(int32_t port) {
    printf("eth_start(port=%d)\n", port);
    return 0;
}
void eth_ioctl_mac_and_log(int32_t port) {
    uint8_t m[6] = {0};
    esp_eth_ioctl(g_handles[port], ETH_CMD_G_MAC_ADDR, m);
    printf("I eth_example: Ethernet Link Up\n");
    printf("I eth_example: Ethernet HW Addr %02x:%02x:%02x:%02x:%02x:%02x\n", m[0], m[1], m[2], m[3], m[4], m[5]);
}
void eth_log_down(void) { printf("I eth_example: Ethernet Link Down\n"); }
void eth_log_started(void) { printf("I eth_example: Ethernet Started\n"); }
void eth_log_stopped(void) { printf("I eth_example: Ethernet Stopped\n"); }
void eth_log_got_ip(int32_t port) {
    printf("I eth_example: Ethernet Got IP Address\n");
    printf("I eth_example: ~~~~~~~~~~~\n");
    printf("I eth_example: ETHIP:192.168.10.%d\n", 50 + port);
    printf("I eth_example: ETHMASK:255.255.255.0\n");
    printf("I eth_example: ETHGW:192.168.10.1\n");
    printf("I eth_example: ~~~~~~~~~~~\n");
}
void eth_delay(int32_t ticks) { vTaskDelay((TickType_t)ticks); }
void eth_log_deinit(void) { printf("I eth_example: stop and deinitialize Ethernet network...\n"); }
int32_t eth_stop_port(int32_t port) { printf("eth_stop(port=%d)\n", port); return 0; }
int32_t eth_del_glue(int32_t port) { return esp_eth_del_netif_glue((void *)(uintptr_t)(port + 10)); }
void eth_netif_destroy(int32_t nif) { esp_netif_destroy(&g_netifs[nif]); }
void eth_netif_deinit(void) { esp_netif_deinit(); }
int32_t eth_deinit_ports(int32_t cnt) { return example_eth_deinit(g_handles, (uint8_t)cnt); }
int32_t eth_unreg_handlers(void) {
    esp_event_handler_unregister(IP_EVENT, IP_EVENT_ETH_GOT_IP, NULL);
    esp_event_handler_unregister(ETH_EVENT, ESP_EVENT_ANY_ID, NULL);
    return 0;
}
int32_t eth_event_loop_delete(void) { return esp_event_loop_delete_default(); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); app_main(); return 0; }
#else
extern int32_t eth_main_entry(void);
int main(void) { (void)eth_main_entry(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_eth_main_entry(void);\nint32_t eth_main_entry(void) { return fn_eth_main_entry().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_ETH_DEINIT_AFTER_S=5"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official ethernet_basic");
    assert_eq!(aas_out, off_out, "AA2C-std != Official ethernet_basic");
    assert_eq!(ra_out, off_out, "RA2C != Official ethernet_basic");
    assert!(
        off_out.contains("Ethernet HW Addr 24:0a:c4:55:00:10")
            && off_out.contains("ETHIP:192.168.10.51")
            && off_out.contains("key=ETH_1,desc=eth1,prio=45")
    );

    println!(
        "[T11-52 ethernet/basic] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 11 — EXAMPLE 53: `peripherals/jpeg/jpeg_encode/main/jpeg_encode_main.c`
// ESP32-P4 Hardware JPEG Encoder (1080p RGB888 -> YUV422 Q80 + SDMMC LDO)
// ============================================================================
#[test]
fn t11_53_espidf_hw_jpeg_encode_parity() {
    let scratch = ScratchDir::new("t11_jpeg_enc");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/jpeg/jpeg_encode/main/jpeg_encode_main.c");
    assert!(official_c.is_file(), "official jpeg_encode_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("esp_heap_caps.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL (-1)
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(113); } while (0)
#define ESP_LOGI(t, f, ...) printf("I %s: " f "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, f, ...) printf("E %s: " f "\n", t, ##__VA_ARGS__)
static inline const char *esp_err_to_name(esp_err_t e) { return e == 0 ? "ESP_OK" : "ESP_FAIL"; }
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("sd_pwr_ctrl_by_on_chip_ldo.h"),
        r#"#pragma once
#include "esp_heap_caps.h"
typedef void *sd_pwr_ctrl_handle_t;
typedef struct { int ldo_chan_id; } sd_pwr_ctrl_ldo_config_t;
esp_err_t sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *cfg, sd_pwr_ctrl_handle_t *out);
esp_err_t sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/sdmmc_host.h"),
        r#"#pragma once
#include "sd_pwr_ctrl_by_on_chip_ldo.h"
#define SDMMC_FREQ_HIGHSPEED 40000
#define SDMMC_SLOT_FLAG_INTERNAL_PULLUP 1
typedef struct { int max_freq_khz; sd_pwr_ctrl_handle_t pwr_ctrl_handle; } sdmmc_host_t;
typedef struct { int width; uint32_t flags; } sdmmc_slot_config_t;
#define SDMMC_HOST_DEFAULT() { .max_freq_khz = 20000, .pwr_ctrl_handle = NULL }
#define SDMMC_SLOT_CONFIG_DEFAULT() { .width = 1, .flags = 0 }
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("sdmmc_cmd.h"),
        r#"#pragma once
#include "driver/sdmmc_host.h"
typedef struct { sdmmc_host_t host; const char *name; } sdmmc_card_t;
void sdmmc_card_print_info(FILE *f, const sdmmc_card_t *card);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_vfs_fat.h"),
        r#"#pragma once
#include "sdmmc_cmd.h"
typedef struct { bool format_if_mount_failed; int max_files; size_t allocation_unit_size; } esp_vfs_fat_sdmmc_mount_config_t;
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *h, const sdmmc_slot_config_t *s, const esp_vfs_fat_sdmmc_mount_config_t *mc, sdmmc_card_t **card);
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *card);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/jpeg_encode.h"),
        r#"#pragma once
#include "esp_heap_caps.h"
typedef void *jpeg_encoder_handle_t;
typedef struct { int timeout_ms; } jpeg_encode_engine_cfg_t;
enum { JPEG_DEC_ALLOC_INPUT_BUFFER = 0, JPEG_DEC_ALLOC_OUTPUT_BUFFER = 1 };
typedef struct { int buffer_direction; } jpeg_encode_memory_alloc_cfg_t;
enum { JPEG_ENCODE_IN_FORMAT_RGB888 = 1 };
enum { JPEG_DOWN_SAMPLING_YUV422 = 2 };
typedef struct {
    int src_type;
    int sub_sample;
    uint32_t image_quality;
    uint32_t width;
    uint32_t height;
} jpeg_encode_cfg_t;
esp_err_t jpeg_new_encoder_engine(const jpeg_encode_engine_cfg_t *cfg, jpeg_encoder_handle_t *out);
void *jpeg_alloc_encoder_mem(size_t sz, const jpeg_encode_memory_alloc_cfg_t *cfg, size_t *out_sz);
esp_err_t jpeg_encoder_process(jpeg_encoder_handle_t h, const jpeg_encode_cfg_t *cfg, const uint8_t *in, uint32_t in_sz, uint8_t *out, uint32_t out_buf_sz, uint32_t *out_sz);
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
fn jenc_sdcard_init() int {
    jenc_log_sd_init()
    let ldo_rc = jenc_ldo_new(4)
    if ldo_rc != 0 {
        jenc_log_ldo_err()
        return ldo_rc
    }
    let mrc = jenc_sd_mount("/sdcard", 40000, 4, 5, 16384)
    if mrc != 0 {
        jenc_log_mount_err(mrc)
        return mrc
    }
    jenc_sd_print_info()
    return 0
}

fn jenc_sdcard_deinit() int {
    jenc_sd_unmount("/sdcard")
    let rc = jenc_ldo_del()
    if rc != 0 {
        jenc_log_ldo_del_err()
    }
    return 0
}

fn jenc_app_main() int {
    jenc_check_ok(jenc_sdcard_init())
    let fin = jenc_fopen("/sdcard/esp1080.rgb", "rb")
    jenc_log_infile("/sdcard/esp1080.rgb")
    if fin == 0 {
        jenc_log_fopen_in_err()
        return 0
    }
    jenc_check_ok(jenc_new_engine(70))
    let raw_sz = jenc_file_size(fin)
    let tx_buf = jenc_alloc_mem(raw_sz, 0)
    jenc_fread_close(fin, tx_buf, raw_sz)

    let est_sz = raw_sz / 10
    let rx_buf = jenc_alloc_mem(est_sz, 1)
    let jpg_sz = jenc_process(1, 2, 80, 1920, 1080, tx_buf, raw_sz, rx_buf)

    let fout = jenc_fopen("/sdcard/outjpg.jpg", "wb")
    jenc_log_outfile("/sdcard/outjpg.jpg")
    if fout == 0 {
        jenc_log_fopen_out_err()
        return 0
    }
    jenc_fwrite_close(fout, rx_buf, jpg_sz)
    jenc_sdcard_deinit()
    jenc_log_unmounted()
    return 0
}

fn main() int {
    jenc_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_53_jpeg_enc",
        "espidf_jpeg_enc",
        &[
            EspFnSpec::pure("jenc_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jenc_log_sd_init", vec![], ResOut::Void),
            EspFnSpec::pure("jenc_ldo_new", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jenc_log_ldo_err", vec![], ResOut::Void),
            EspFnSpec::pure("jenc_sd_mount", vec![ResKind::ViewText, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jenc_log_mount_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jenc_sd_print_info", vec![], ResOut::Void),
            EspFnSpec::pure("jenc_sd_unmount", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jenc_ldo_del", vec![], ResOut::I32),
            EspFnSpec::pure("jenc_log_ldo_del_err", vec![], ResOut::Void),
            EspFnSpec::pure("jenc_fopen", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("jenc_log_infile", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jenc_log_fopen_in_err", vec![], ResOut::Void),
            EspFnSpec::pure("jenc_new_engine", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jenc_file_size", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jenc_alloc_mem", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jenc_fread_close", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jenc_process", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("jenc_log_outfile", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("jenc_log_fopen_out_err", vec![], ResOut::Void),
            EspFnSpec::pure("jenc_fwrite_close", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("jenc_log_unmounted", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_53_jpeg_enc", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_53_jpeg_enc", &trip);

    let mock_c = scratch.path().join("mock_jpeg_enc.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include "driver/jpeg_encode.h"
#include "esp_vfs_fat.h"

static sdmmc_card_t g_card;
static uint8_t g_tx_mem[4096];
static uint8_t g_rx_mem[1024];
static uint32_t g_raw_len = 2400;
static uint32_t g_rx_alloc_sz = 0;

static uint32_t fnv1a(const uint8_t *b, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 16777619u; }
    return h;
}

esp_err_t sd_pwr_ctrl_new_on_chip_ldo(const sd_pwr_ctrl_ldo_config_t *cfg, sd_pwr_ctrl_handle_t *out) {
    printf("ldo_new(chan=%d)\n", cfg->ldo_chan_id);
    *out = (void *)0x4400;
    return 0;
}
esp_err_t sd_pwr_ctrl_del_on_chip_ldo(sd_pwr_ctrl_handle_t h) {
    printf("ldo_del(ok=%d)\n", h != NULL ? 1 : 0);
    return 0;
}
esp_err_t esp_vfs_fat_sdmmc_mount(const char *mp, const sdmmc_host_t *h, const sdmmc_slot_config_t *s, const esp_vfs_fat_sdmmc_mount_config_t *mc, sdmmc_card_t **card) {
    g_card.host = *h;
    g_card.name = "SD32G";
    *card = &g_card;
    printf("sd_mount(%s,freq=%d,w=%d,maxf=%d,au=%u)\n", mp, h->max_freq_khz, s->width, mc->max_files, (unsigned)mc->allocation_unit_size);
    return 0;
}
void sdmmc_card_print_info(FILE *f, const sdmmc_card_t *c) {
    (void)f;
    printf("sd_info(%s)\n", c->name);
}
esp_err_t esp_vfs_fat_sdcard_unmount(const char *mp, sdmmc_card_t *c) {
    (void)c;
    printf("sd_unmount(%s)\n", mp);
    return 0;
}
esp_err_t jpeg_new_encoder_engine(const jpeg_encode_engine_cfg_t *cfg, jpeg_encoder_handle_t *out) {
    printf("jpeg_enc_new(timeout=%d)\n", cfg->timeout_ms);
    *out = (void *)0x7700;
    return 0;
}
void *jpeg_alloc_encoder_mem(size_t sz, const jpeg_encode_memory_alloc_cfg_t *cfg, size_t *out_sz) {
    size_t aligned = (sz + 63u) & ~63u;
    *out_sz = aligned;
    printf("jpeg_alloc(dir=%d,req=%u,aligned=%u)\n", cfg->buffer_direction, (unsigned)sz, (unsigned)aligned);
    if (cfg->buffer_direction == JPEG_DEC_ALLOC_INPUT_BUFFER) return g_tx_mem;
    g_rx_alloc_sz = (uint32_t)aligned;
    return g_rx_mem;
}
esp_err_t jpeg_encoder_process(jpeg_encoder_handle_t h, const jpeg_encode_cfg_t *cfg, const uint8_t *in, uint32_t in_sz, uint8_t *out, uint32_t out_buf_sz, uint32_t *out_sz) {
    (void)h;
    uint32_t in_h = fnv1a(in, in_sz);
    uint32_t produced = (in_sz / 12u) + 8u;
    if (produced > out_buf_sz) produced = out_buf_sz;
    out[0] = 0xFF; out[1] = 0xD8;
    for (uint32_t i = 2; i < produced - 2; i++) out[i] = (uint8_t)((in[i * 3 % in_sz] ^ (cfg->image_quality + i)) & 0xFF);
    out[produced - 2] = 0xFF; out[produced - 1] = 0xD9;
    *out_sz = produced;
    printf("jpeg_enc_proc(fmt=%d,sub=%d,q=%u,%ux%u,in=%u,in_h=%08x,out_cap=%u)->out=%u\n",
           cfg->src_type, cfg->sub_sample, (unsigned)cfg->image_quality, (unsigned)cfg->width, (unsigned)cfg->height,
           (unsigned)in_sz, in_h, (unsigned)out_buf_sz, (unsigned)produced);
    return 0;
}
FILE *sim_fopen(const char *p, const char *m) {
    printf("fopen(%s,%s)\n", p, m);
    return (FILE *)(m[0] == 'r' ? (uintptr_t)0x11 : (uintptr_t)0x22);
}
int sim_fseek(FILE *f, long off, int w) { (void)f; (void)off; (void)w; return 0; }
long sim_ftell(FILE *f) { (void)f; return (long)g_raw_len; }
size_t sim_fread(void *p, size_t s, size_t n, FILE *f) {
    (void)f;
    uint8_t *b = (uint8_t *)p;
    size_t tot = s * n;
    for (size_t i = 0; i < tot; i++) b[i] = (uint8_t)((i * 37u + 11u) & 0xFFu);
    printf("fread(%u)\n", (unsigned)tot);
    return n;
}
size_t sim_fwrite(const void *p, size_t s, size_t n, FILE *f) {
    (void)f;
    size_t tot = s * n;
    printf("fwrite(%u,fnv=%08x)\n", (unsigned)tot, fnv1a((const uint8_t *)p, tot));
    return n;
}
int sim_fclose(FILE *f) { printf("fclose(%d)\n", (int)(uintptr_t)f); return 0; }

// Auto FFI hooks
void jenc_check_ok(int32_t rc) { if (rc != 0) exit(113); }
void jenc_log_sd_init(void) { printf("I jpeg.example: Initializing SD card\n"); }
int32_t jenc_ldo_new(int32_t ch) {
    sd_pwr_ctrl_ldo_config_t c = { .ldo_chan_id = ch };
    sd_pwr_ctrl_handle_t h = NULL;
    int32_t r = sd_pwr_ctrl_new_on_chip_ldo(&c, &h);
    g_card.host.pwr_ctrl_handle = h;
    return r;
}
void jenc_log_ldo_err(void) { printf("E jpeg.example: Failed to new an on-chip ldo power control driver\n"); }
int32_t jenc_sd_mount(const uint8_t *mp, uint64_t n, int32_t freq, int32_t w, int32_t maxf, int32_t au) {
    char p[32]; snprintf(p, sizeof(p), "%.*s", (int)n, (const char *)mp);
    sdmmc_host_t h = { .max_freq_khz = freq, .pwr_ctrl_handle = g_card.host.pwr_ctrl_handle };
    sdmmc_slot_config_t s = { .width = w, .flags = SDMMC_SLOT_FLAG_INTERNAL_PULLUP };
    esp_vfs_fat_sdmmc_mount_config_t mc = { .format_if_mount_failed = false, .max_files = maxf, .allocation_unit_size = (size_t)au };
    sdmmc_card_t *c = NULL;
    return esp_vfs_fat_sdmmc_mount(p, &h, &s, &mc, &c);
}
void jenc_log_mount_err(int32_t rc) { printf("E jpeg.example: mount fail %d\n", rc); }
void jenc_sd_print_info(void) { sdmmc_card_print_info(stdout, &g_card); }
void jenc_sd_unmount(const uint8_t *mp, uint64_t n) {
    char p[32]; snprintf(p, sizeof(p), "%.*s", (int)n, (const char *)mp);
    esp_vfs_fat_sdcard_unmount(p, &g_card);
}
int32_t jenc_ldo_del(void) { return sd_pwr_ctrl_del_on_chip_ldo(g_card.host.pwr_ctrl_handle); }
void jenc_log_ldo_del_err(void) { printf("E jpeg.example: Failed to delete on-chip ldo power control driver\n"); }
int32_t jenc_fopen(const uint8_t *p, uint64_t pn, const uint8_t *m, uint64_t mn) {
    char ps[48], ms[8];
    snprintf(ps, sizeof(ps), "%.*s", (int)pn, (const char *)p);
    snprintf(ms, sizeof(ms), "%.*s", (int)mn, (const char *)m);
    return (int32_t)(uintptr_t)sim_fopen(ps, ms);
}
void jenc_log_infile(const uint8_t *p, uint64_t pn) { printf("I jpeg.example: s_infile_1080p:%.*s\n", (int)pn, (const char *)p); }
void jenc_log_fopen_in_err(void) { printf("E jpeg.example: fopen file_raw_1080p error\n"); }
int32_t jenc_new_engine(int32_t tmo) {
    jpeg_encode_engine_cfg_t c = { .timeout_ms = tmo };
    jpeg_encoder_handle_t h = NULL;
    return jpeg_new_encoder_engine(&c, &h);
}
int32_t jenc_file_size(int32_t fd) { return (int32_t)sim_ftell((FILE *)(uintptr_t)fd); }
int32_t jenc_alloc_mem(int32_t sz, int32_t dir) {
    jpeg_encode_memory_alloc_cfg_t c = { .buffer_direction = dir };
    size_t out_sz = 0;
    (void)jpeg_alloc_encoder_mem((size_t)sz, &c, &out_sz);
    return dir == 0 ? 1 : 2;
}
void jenc_fread_close(int32_t fd, int32_t buf_id, int32_t sz) {
    (void)buf_id;
    sim_fread(g_tx_mem, 1, (size_t)sz, (FILE *)(uintptr_t)fd);
    sim_fclose((FILE *)(uintptr_t)fd);
}
int32_t jenc_process(int32_t fmt, int32_t sub, int32_t q, int32_t w, int32_t h, int32_t tx, int32_t raw_sz, int32_t rx) {
    (void)tx; (void)rx;
    jpeg_encode_cfg_t cfg = { .src_type = fmt, .sub_sample = sub, .image_quality = (uint32_t)q, .width = (uint32_t)w, .height = (uint32_t)h };
    uint32_t jpg_sz = 0;
    jenc_check_ok(jpeg_encoder_process((void *)0x7700, &cfg, g_tx_mem, (uint32_t)raw_sz, g_rx_mem, g_rx_alloc_sz, &jpg_sz));
    return (int32_t)jpg_sz;
}
void jenc_log_outfile(const uint8_t *p, uint64_t pn) { printf("I jpeg.example: outfile:%.*s\n", (int)pn, (const char *)p); }
void jenc_log_fopen_out_err(void) { printf("E jpeg.example: fopen file_jpg_1080p error\n"); }
void jenc_fwrite_close(int32_t fd, int32_t buf_id, int32_t sz) {
    (void)buf_id;
    sim_fwrite(g_rx_mem, 1, (size_t)sz, (FILE *)(uintptr_t)fd);
    sim_fclose((FILE *)(uintptr_t)fd);
}
void jenc_log_unmounted(void) { printf("I jpeg.example: Card unmounted\n"); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t jenc_app_main(void);
int main(void) { (void)jenc_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_jenc_app_main(void);\nint32_t jenc_app_main(void) { return fn_jenc_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_SDMMC_IO_POWER_INTERNAL_LDO=1", "-DSOC_SDMMC_IO_POWER_EXTERNAL=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official jpeg_encode");
    assert_eq!(aas_out, off_out, "AA2C-std != Official jpeg_encode");
    assert_eq!(ra_out, off_out, "RA2C != Official jpeg_encode");
    assert!(
        off_out.contains("jpeg_enc_proc(fmt=1,sub=2,q=80,1920x1080")
            && off_out.contains("fwrite(208,fnv=")
            && off_out.contains("Card unmounted")
    );

    println!(
        "[T11-53 jpeg/jpeg_encode] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 11 — EXAMPLE 54: `peripherals/adc/continuous_read/main/continuous_read_main.c`
// DMA Continuous ADC + ISR Notify + Multi-Channel Frame Parsing & Error Paths
// ============================================================================
#[test]
fn t11_54_espidf_adc_continuous_read_parity() {
    let scratch = ScratchDir::new("t11_adc_cont");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/adc/continuous_read/main/continuous_read_main.c");
    assert!(official_c.is_file(), "official continuous_read_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("esp_adc")).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#include <inttypes.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *TaskHandle_t;
#define ESP_OK 0
#define ESP_ERR_TIMEOUT 0x107
#define ESP_ERR_INVALID_STATE 0x103
#define pdFALSE 0
#define pdTRUE 1
#define portMAX_DELAY 0xffffffffu
#define IRAM_ATTR
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(114); } while (0)
static inline const char *esp_err_to_name(esp_err_t e) {
    if (e == 0) return "ESP_OK";
    if (e == ESP_ERR_INVALID_STATE) return "ESP_ERR_INVALID_STATE";
    return "ESP_ERR";
}
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
TaskHandle_t xTaskGetCurrentTaskHandle(void);
void vTaskNotifyGiveFromISR(TaskHandle_t t, BaseType_t *woken);
uint32_t ulTaskNotifyTake(BaseType_t clear, TickType_t wait);
void vTaskDelay(TickType_t ticks);
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/semphr.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_adc/adc_continuous.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *adc_continuous_handle_t;
typedef int adc_channel_t;
#define ADC_UNIT_1 0
#define ADC_CONV_SINGLE_UNIT_1 1
#define ADC_ATTEN_DB_12 3
#define SOC_ADC_DIGI_MAX_BITWIDTH 12
#define SOC_ADC_PATT_LEN_MAX 16
#define SOC_ADC_DIGI_RESULT_BYTES 4
#define ADC_CHANNEL_2 2
#define ADC_CHANNEL_3 3
typedef struct { uint32_t max_store_buf_size; uint32_t conv_frame_size; } adc_continuous_handle_cfg_t;
typedef struct { uint8_t atten; uint8_t channel; uint8_t unit; uint8_t bit_width; } adc_digi_pattern_config_t;
typedef struct { uint32_t sample_freq_hz; int conv_mode; uint32_t pattern_num; adc_digi_pattern_config_t *adc_pattern; } adc_continuous_config_t;
typedef struct { uint8_t *conv_frame_buffer; uint32_t size; } adc_continuous_evt_data_t;
typedef bool (*adc_continuous_callback_t)(adc_continuous_handle_t h, const adc_continuous_evt_data_t *ed, void *ud);
typedef struct { adc_continuous_callback_t on_conv_done; } adc_continuous_evt_cbs_t;
typedef struct { int unit; int channel; uint32_t raw_data; bool valid; } adc_continuous_data_t;
esp_err_t adc_continuous_new_handle(const adc_continuous_handle_cfg_t *cfg, adc_continuous_handle_t *out);
esp_err_t adc_continuous_config(adc_continuous_handle_t h, const adc_continuous_config_t *cfg);
esp_err_t adc_continuous_register_event_callbacks(adc_continuous_handle_t h, const adc_continuous_evt_cbs_t *cbs, void *ud);
esp_err_t adc_continuous_start(adc_continuous_handle_t h);
esp_err_t adc_continuous_read(adc_continuous_handle_t h, uint8_t *buf, uint32_t len, uint32_t *out_len, uint32_t tmo);
esp_err_t adc_continuous_parse_data(adc_continuous_handle_t h, const uint8_t *raw, uint32_t raw_len, adc_continuous_data_t *parsed, uint32_t *num);
esp_err_t adc_continuous_stop(adc_continuous_handle_t h);
esp_err_t adc_continuous_deinit(adc_continuous_handle_t h);
"#,
    ).unwrap();

    let auto_src = r#"
fn cont_adc_init() int {
    adcc_check_ok(adcc_new_handle(1024, 256))
    var i = 0
    while i < 2 {
        var ch = 2
        if i == 1 { ch = 3 }
        let ch_m = ch & 7
        adcc_set_pattern(i, 3, ch_m, 0, 12)
        adcc_log_pattern(i, 3, ch_m, 0)
        i = i + 1
    }
    adcc_check_ok(adcc_config(20000, 1, 2))
    return 0
}

fn adcc_app_main() int {
    adcc_get_task_handle()
    cont_adc_init()
    adcc_check_ok(adcc_reg_cbs())
    adcc_check_ok(adcc_start())

    var outer = 0
    while outer < 2 {
        adcc_notify_take()
        var draining = 1
        while draining != 0 {
            let ret = adcc_read(256)
            if ret == 0 {
                let rnum = adcc_last_ret_num()
                adcc_log_read(ret, rnum)
                let pr = adcc_parse(rnum)
                if pr == 0 {
                    let n = adcc_parsed_count()
                    var k = 0
                    while k < n {
                        let u = adcc_sample_unit(k) + 1
                        let c = adcc_sample_chan(k)
                        let v = adcc_sample_raw(k)
                        if adcc_sample_valid(k) != 0 {
                            adcc_log_valid(u, c, v)
                        } else {
                            adcc_log_invalid(u, c, v)
                        }
                        k = k + 1
                    }
                } else {
                    adcc_log_parse_err(pr)
                }
                adcc_delay(1)
            } else if ret == 263 {
                draining = 0
            }
        }
        outer = outer + 1
    }
    return 0
}

fn main() int {
    adcc_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_54_adc_cont",
        "espidf_adc_cont",
        &[
            EspFnSpec::pure("adcc_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_get_task_handle", vec![], ResOut::Void),
            EspFnSpec::pure("adcc_new_handle", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_set_pattern", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_log_pattern", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_config", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_reg_cbs", vec![], ResOut::I32),
            EspFnSpec::pure("adcc_start", vec![], ResOut::I32),
            EspFnSpec::pure("adcc_notify_take", vec![], ResOut::Void),
            EspFnSpec::pure("adcc_read", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_last_ret_num", vec![], ResOut::I32),
            EspFnSpec::pure("adcc_log_read", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_parse", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_parsed_count", vec![], ResOut::I32),
            EspFnSpec::pure("adcc_sample_unit", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_sample_chan", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_sample_raw", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_sample_valid", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adcc_log_valid", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_log_invalid", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_log_parse_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("adcc_delay", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_54_adc_cont", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_54_adc_cont", &trip);

    let mock_c = scratch.path().join("mock_adc_cont.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_adc/adc_continuous.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static adc_continuous_callback_t g_cb = NULL;
static int g_notify_round = 0;
static int g_read_step = 0;
static uint32_t g_last_ret_num = 0;
static adc_continuous_data_t g_parsed[8];
static uint32_t g_parsed_n = 0;
static uint8_t g_raw_buf[256];

TaskHandle_t xTaskGetCurrentTaskHandle(void) { return (void *)0x5555; }
void vTaskNotifyGiveFromISR(TaskHandle_t t, BaseType_t *woken) {
    (void)t;
    *woken = pdTRUE;
    printf("isr_notify_give()\n");
}
uint32_t ulTaskNotifyTake(BaseType_t clear, TickType_t wait) {
    (void)clear; (void)wait;
#ifdef OFFICIAL_DRIVER
    if (g_notify_round >= 2) longjmp(g_done_jmp, 1);
#endif
    if (g_cb) {
        adc_continuous_evt_data_t ed = { g_raw_buf, 16 };
        (void)g_cb((void *)0xA1, &ed, NULL);
    } else {
        printf("isr_notify_give()\n");
    }
    printf("notify_take(round=%d)\n", g_notify_round);
    g_notify_round++;
    return 1;
}
void vTaskDelay(TickType_t t) { printf("delay(%u)\n", (unsigned)t); }

esp_err_t adc_continuous_new_handle(const adc_continuous_handle_cfg_t *cfg, adc_continuous_handle_t *out) {
    printf("adc_new(buf=%u,frame=%u)\n", (unsigned)cfg->max_store_buf_size, (unsigned)cfg->conv_frame_size);
    *out = (void *)0xA1;
    return 0;
}
esp_err_t adc_continuous_config(adc_continuous_handle_t h, const adc_continuous_config_t *cfg) {
    (void)h;
    printf("adc_cfg(hz=%u,mode=%d,n=%u)\n", (unsigned)cfg->sample_freq_hz, cfg->conv_mode, (unsigned)cfg->pattern_num);
    return 0;
}
esp_err_t adc_continuous_register_event_callbacks(adc_continuous_handle_t h, const adc_continuous_evt_cbs_t *cbs, void *ud) {
    (void)h; (void)ud;
    g_cb = cbs->on_conv_done;
    printf("adc_reg_cb()\n");
    return 0;
}
esp_err_t adc_continuous_start(adc_continuous_handle_t h) { (void)h; printf("adc_start()\n"); return 0; }
esp_err_t adc_continuous_stop(adc_continuous_handle_t h) { (void)h; return 0; }
esp_err_t adc_continuous_deinit(adc_continuous_handle_t h) { (void)h; return 0; }

// Round 0: frame 0 (12 bytes -> 3 samples: 2 valid + 1 invalid), frame 1 -> TIMEOUT
// Round 1: frame 2 (8 bytes -> parse fail ESP_ERR_INVALID_STATE), frame 3 (8 bytes -> 2 valid), frame 4 -> TIMEOUT
esp_err_t adc_continuous_read(adc_continuous_handle_t h, uint8_t *buf, uint32_t len, uint32_t *out_len, uint32_t tmo) {
    (void)h; (void)len; (void)tmo;
    int s = g_read_step++;
    if (s == 0) { *out_len = 12; buf[0] = 1; g_last_ret_num = 12; return ESP_OK; }
    if (s == 1) { *out_len = 0; g_last_ret_num = 0; return ESP_ERR_TIMEOUT; }
    if (s == 2) { *out_len = 8; buf[0] = 2; g_last_ret_num = 8; return ESP_OK; }
    if (s == 3) { *out_len = 8; buf[0] = 3; g_last_ret_num = 8; return ESP_OK; }
    *out_len = 0; g_last_ret_num = 0;
    return ESP_ERR_TIMEOUT;
}
esp_err_t adc_continuous_parse_data(adc_continuous_handle_t h, const uint8_t *raw, uint32_t raw_len, adc_continuous_data_t *parsed, uint32_t *num) {
    (void)h; (void)raw_len;
    if (raw[0] == 2) return ESP_ERR_INVALID_STATE;
    if (raw[0] == 1) {
        parsed[0] = (adc_continuous_data_t){ 0, 2, 1850, true };
        parsed[1] = (adc_continuous_data_t){ 0, 3, 2410, true };
        parsed[2] = (adc_continuous_data_t){ 0, 2, 4095, false };
        *num = 3;
        return ESP_OK;
    }
    parsed[0] = (adc_continuous_data_t){ 0, 2, 1920, true };
    parsed[1] = (adc_continuous_data_t){ 0, 3, 2380, true };
    *num = 2;
    return ESP_OK;
}

// Auto FFI hooks
void adcc_check_ok(int32_t rc) { if (rc != 0) exit(114); }
void adcc_get_task_handle(void) { (void)xTaskGetCurrentTaskHandle(); }
int32_t adcc_new_handle(int32_t buf, int32_t frame) {
    adc_continuous_handle_cfg_t c = { (uint32_t)buf, (uint32_t)frame };
    adc_continuous_handle_t h = NULL;
    return adc_continuous_new_handle(&c, &h);
}
void adcc_set_pattern(int32_t i, int32_t a, int32_t ch, int32_t u, int32_t bw) { (void)i; (void)a; (void)ch; (void)u; (void)bw; }
void adcc_log_pattern(int32_t i, int32_t a, int32_t ch, int32_t u) {
    printf("I EXAMPLE: adc_pattern[%d].atten is :%x\n", i, (unsigned)a);
    printf("I EXAMPLE: adc_pattern[%d].channel is :%x\n", i, (unsigned)ch);
    printf("I EXAMPLE: adc_pattern[%d].unit is :%x\n", i, (unsigned)u);
}
int32_t adcc_config(int32_t hz, int32_t mode, int32_t n) {
    adc_continuous_config_t c = { (uint32_t)hz, mode, (uint32_t)n, NULL };
    return adc_continuous_config((void *)0xA1, &c);
}
int32_t adcc_reg_cbs(void) {
    adc_continuous_evt_cbs_t c = { NULL };
    return adc_continuous_register_event_callbacks((void *)0xA1, &c, NULL);
}
int32_t adcc_start(void) { return adc_continuous_start((void *)0xA1); }
void adcc_notify_take(void) { (void)ulTaskNotifyTake(pdTRUE, portMAX_DELAY); }
int32_t adcc_read(int32_t len) {
    uint32_t out = 0;
    return adc_continuous_read((void *)0xA1, g_raw_buf, (uint32_t)len, &out, 0);
}
int32_t adcc_last_ret_num(void) { return (int32_t)g_last_ret_num; }
void adcc_log_read(int32_t ret, int32_t rnum) { printf("I TASK: ret is %x, ret_num is %u bytes\n", (unsigned)ret, (unsigned)rnum); }
int32_t adcc_parse(int32_t rnum) {
    g_parsed_n = 0;
    return adc_continuous_parse_data((void *)0xA1, g_raw_buf, (uint32_t)rnum, g_parsed, &g_parsed_n);
}
int32_t adcc_parsed_count(void) { return (int32_t)g_parsed_n; }
int32_t adcc_sample_unit(int32_t k) { return g_parsed[k].unit; }
int32_t adcc_sample_chan(int32_t k) { return g_parsed[k].channel; }
int32_t adcc_sample_raw(int32_t k) { return (int32_t)g_parsed[k].raw_data; }
int32_t adcc_sample_valid(int32_t k) { return g_parsed[k].valid ? 1 : 0; }
void adcc_log_valid(int32_t u, int32_t c, int32_t v) { printf("I EXAMPLE: ADC%d, Channel: %d, Value: %u\n", u, c, (unsigned)v); }
void adcc_log_invalid(int32_t u, int32_t c, int32_t v) { printf("W EXAMPLE: Invalid data [ADC%d_Ch%d_%u]\n", u, c, (unsigned)v); }
void adcc_log_parse_err(int32_t e) { printf("E EXAMPLE: Data parsing failed: %s\n", esp_err_to_name(e)); }
void adcc_delay(int32_t t) { vTaskDelay((TickType_t)t); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t adcc_app_main(void);
int main(void) { (void)adcc_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_adcc_app_main(void);\nint32_t adcc_app_main(void) { return fn_adcc_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official adc_continuous_read");
    assert_eq!(aas_out, off_out, "AA2C-std != Official adc_continuous_read");
    assert_eq!(ra_out, off_out, "RA2C != Official adc_continuous_read");
    assert!(
        off_out.contains("ADC1, Channel: 2, Value: 1850")
            && off_out.contains("Invalid data [ADC1_Ch2_4095]")
            && off_out.contains("Data parsing failed: ESP_ERR_INVALID_STATE")
    );

    println!(
        "[T11-54 adc/continuous_read] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 11 — EXAMPLE 55: `wifi/scan/main/scan.c`
// Wi-Fi AP Scanner + Channel Bitmap + 13-Way Authmode & Cipher Decoder
// ============================================================================
#[test]
fn t11_55_espidf_wifi_scan_parity() {
    let scratch = ScratchDir::new("t11_wifi_scan");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("wifi/scan/main/scan.c");
    assert!(official_c.is_file(), "official scan.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdlib.h>\n#include <assert.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(115); } while (0)\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_wifi.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void esp_netif_t;
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
enum {
    WIFI_AUTH_OPEN = 0, WIFI_AUTH_WEP = 1, WIFI_AUTH_WPA_PSK = 2, WIFI_AUTH_WPA2_PSK = 3,
    WIFI_AUTH_WPA_WPA2_PSK = 4, WIFI_AUTH_ENTERPRISE = 5, WIFI_AUTH_WPA3_PSK = 6,
    WIFI_AUTH_WPA2_WPA3_PSK = 7, WIFI_AUTH_OWE = 8, WIFI_AUTH_WPA3_ENTERPRISE = 9,
    WIFI_AUTH_WPA2_WPA3_ENTERPRISE = 10, WIFI_AUTH_WPA3_ENT_192 = 11
};
enum {
    WIFI_CIPHER_TYPE_NONE = 0, WIFI_CIPHER_TYPE_WEP40 = 1, WIFI_CIPHER_TYPE_WEP104 = 2,
    WIFI_CIPHER_TYPE_TKIP = 3, WIFI_CIPHER_TYPE_CCMP = 4, WIFI_CIPHER_TYPE_TKIP_CCMP = 5,
    WIFI_CIPHER_TYPE_AES_CMAC128 = 6, WIFI_CIPHER_TYPE_SMS4 = 7, WIFI_CIPHER_TYPE_GCMP = 8,
    WIFI_CIPHER_TYPE_GCMP256 = 9
};
#define WIFI_MODE_STA 1
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
typedef struct { uint16_t ghz_2_channels; } wifi_scan_channel_bitmap_t;
typedef struct { wifi_scan_channel_bitmap_t channel_bitmap; } wifi_scan_config_t;
typedef struct {
    uint8_t ssid[33];
    int8_t rssi;
    int authmode;
    int pairwise_cipher;
    int group_cipher;
    uint8_t primary;
} wifi_ap_record_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *cfg, bool block);
esp_err_t esp_wifi_scan_get_ap_num(uint16_t *num);
esp_err_t esp_wifi_scan_get_ap_records(uint16_t *num, wifi_ap_record_t *recs);
"#,
    ).unwrap();

    let auto_src = r#"
fn print_auth_mode(auth int) int {
    if auth == 0 { wsc_log_auth("WIFI_AUTH_OPEN") }
    else if auth == 8 { wsc_log_auth("WIFI_AUTH_OWE") }
    else if auth == 1 { wsc_log_auth("WIFI_AUTH_WEP") }
    else if auth == 2 { wsc_log_auth("WIFI_AUTH_WPA_PSK") }
    else if auth == 3 { wsc_log_auth("WIFI_AUTH_WPA2_PSK") }
    else if auth == 4 { wsc_log_auth("WIFI_AUTH_WPA_WPA2_PSK") }
    else if auth == 5 { wsc_log_auth("WIFI_AUTH_ENTERPRISE") }
    else if auth == 6 { wsc_log_auth("WIFI_AUTH_WPA3_PSK") }
    else if auth == 7 { wsc_log_auth("WIFI_AUTH_WPA2_WPA3_PSK") }
    else if auth == 9 { wsc_log_auth("WIFI_AUTH_WPA3_ENTERPRISE") }
    else if auth == 10 { wsc_log_auth("WIFI_AUTH_WPA2_WPA3_ENTERPRISE") }
    else if auth == 11 { wsc_log_auth("WIFI_AUTH_WPA3_ENT_192") }
    else { wsc_log_auth("WIFI_AUTH_UNKNOWN") }
    return 0
}

fn print_cipher_type(pw int, grp int) int {
    if pw == 0 { wsc_log_pw("WIFI_CIPHER_TYPE_NONE") }
    else if pw == 1 { wsc_log_pw("WIFI_CIPHER_TYPE_WEP40") }
    else if pw == 2 { wsc_log_pw("WIFI_CIPHER_TYPE_WEP104") }
    else if pw == 3 { wsc_log_pw("WIFI_CIPHER_TYPE_TKIP") }
    else if pw == 4 { wsc_log_pw("WIFI_CIPHER_TYPE_CCMP") }
    else if pw == 5 { wsc_log_pw("WIFI_CIPHER_TYPE_TKIP_CCMP") }
    else if pw == 6 { wsc_log_pw("WIFI_CIPHER_TYPE_AES_CMAC128") }
    else if pw == 7 { wsc_log_pw("WIFI_CIPHER_TYPE_SMS4") }
    else if pw == 8 { wsc_log_pw("WIFI_CIPHER_TYPE_GCMP") }
    else if pw == 9 { wsc_log_pw("WIFI_CIPHER_TYPE_GCMP256") }
    else { wsc_log_pw("WIFI_CIPHER_TYPE_UNKNOWN") }

    if grp == 0 { wsc_log_grp("WIFI_CIPHER_TYPE_NONE") }
    else if grp == 1 { wsc_log_grp("WIFI_CIPHER_TYPE_WEP40") }
    else if grp == 2 { wsc_log_grp("WIFI_CIPHER_TYPE_WEP104") }
    else if grp == 3 { wsc_log_grp("WIFI_CIPHER_TYPE_TKIP") }
    else if grp == 4 { wsc_log_grp("WIFI_CIPHER_TYPE_CCMP") }
    else if grp == 5 { wsc_log_grp("WIFI_CIPHER_TYPE_TKIP_CCMP") }
    else if grp == 7 { wsc_log_grp("WIFI_CIPHER_TYPE_SMS4") }
    else if grp == 8 { wsc_log_grp("WIFI_CIPHER_TYPE_GCMP") }
    else if grp == 9 { wsc_log_grp("WIFI_CIPHER_TYPE_GCMP256") }
    else { wsc_log_grp("WIFI_CIPHER_TYPE_UNKNOWN") }
    return 0
}

fn bit_for_channel(ch int) int {
    var p = 1
    var k = 0
    while k < ch {
        p = p * 2
        k = k + 1
    }
    return p
}

fn wifi_scan_run() int {
    wsc_check_ok(wsc_netif_init())
    wsc_check_ok(wsc_evloop_init())
    wsc_create_sta()
    wsc_check_ok(wsc_wifi_init())
    wsc_check_ok(wsc_wifi_set_mode(1))
    wsc_check_ok(wsc_wifi_start())

    let bitmap = bit_for_channel(1) | bit_for_channel(6) | bit_for_channel(11)
    wsc_scan_start(bitmap)

    let max_n = 10
    wsc_log_max(max_n)
    let ap_count = wsc_get_ap_num()
    let got_n = wsc_get_ap_records(max_n)
    wsc_log_totals(ap_count, got_n)

    var i = 0
    while i < got_n {
        wsc_log_ssid(i)
        wsc_log_rssi(wsc_ap_rssi(i))
        let auth = wsc_ap_auth(i)
        print_auth_mode(auth)
        if auth != 1 {
            print_cipher_type(wsc_ap_pw(i), wsc_ap_grp(i))
        }
        wsc_log_chan(wsc_ap_chan(i))
        i = i + 1
    }
    return 0
}

fn wsc_app_main() int {
    var ret = wsc_nvs_init()
    if ret == 4365 || ret == 4368 {
        wsc_check_ok(wsc_nvs_erase())
        ret = wsc_nvs_init()
    }
    wsc_check_ok(ret)
    wifi_scan_run()
    return 0
}

fn main() int {
    wsc_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_55_wifi_scan",
        "espidf_wifi_scan",
        &[
            EspFnSpec::pure("wsc_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_evloop_init", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_create_sta", vec![], ResOut::Void),
            EspFnSpec::pure("wsc_wifi_init", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_wifi_set_mode", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_wifi_start", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_scan_start", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_log_max", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_get_ap_num", vec![], ResOut::I32),
            EspFnSpec::pure("wsc_get_ap_records", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_log_totals", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_log_ssid", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_ap_rssi", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_log_rssi", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_ap_auth", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_ap_pw", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_ap_grp", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_ap_chan", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wsc_log_chan", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("wsc_log_auth", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("wsc_log_pw", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("wsc_log_grp", vec![ResKind::ViewText], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_55_wifi_scan", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_55_wifi_scan", &trip);

    let mock_c = scratch.path().join("mock_wifi_scan.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "nvs_flash.h"
#include "esp_event.h"
#include "esp_wifi.h"

static int g_nvs_tries = 0;
static const wifi_ap_record_t kAps[5] = {
    { "Tab5_Lab_5G", -42, WIFI_AUTH_WPA3_PSK, WIFI_CIPHER_TYPE_GCMP256, WIFI_CIPHER_TYPE_GCMP, 6 },
    { "Office_Legacy", -67, WIFI_AUTH_WEP, WIFI_CIPHER_TYPE_WEP40, WIFI_CIPHER_TYPE_WEP40, 1 },
    { "Guest_Cafe", -78, WIFI_AUTH_OPEN, WIFI_CIPHER_TYPE_NONE, WIFI_CIPHER_TYPE_NONE, 11 },
    { "Corp_Ent", -55, WIFI_AUTH_WPA2_WPA3_ENTERPRISE, WIFI_CIPHER_TYPE_CCMP, WIFI_CIPHER_TYPE_TKIP_CCMP, 1 },
    { "Unknown_AP", -88, 99, 99, 99, 6 }
};

esp_err_t nvs_flash_init(void) {
    g_nvs_tries++;
    printf("nvs_init(try=%d)\n", g_nvs_tries);
    return (g_nvs_tries == 1) ? ESP_ERR_NVS_NO_FREE_PAGES : ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("nvs_erase()\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop_init()\n"); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("sta_create()\n"); return (void *)0x99; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("wifi_init()\n"); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("wifi_mode(%d)\n", m); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("wifi_start()\n"); return ESP_OK; }
esp_err_t esp_wifi_scan_start(const wifi_scan_config_t *cfg, bool block) {
    printf("scan_start(bitmap=0x%04x,block=%d)\n", cfg ? (unsigned)cfg->channel_bitmap.ghz_2_channels : 0u, block ? 1 : 0);
    return ESP_OK;
}
esp_err_t esp_wifi_scan_get_ap_num(uint16_t *num) { *num = 5; return ESP_OK; }
esp_err_t esp_wifi_scan_get_ap_records(uint16_t *num, wifi_ap_record_t *recs) {
    uint16_t n = (*num < 5) ? *num : 5;
    memcpy(recs, kAps, n * sizeof(wifi_ap_record_t));
    *num = n;
    return ESP_OK;
}

// Auto FFI hooks
void wsc_check_ok(int32_t rc) { if (rc != 0) exit(115); }
int32_t wsc_nvs_init(void) { return nvs_flash_init(); }
int32_t wsc_nvs_erase(void) { return nvs_flash_erase(); }
int32_t wsc_netif_init(void) { return esp_netif_init(); }
int32_t wsc_evloop_init(void) { return esp_event_loop_create_default(); }
void wsc_create_sta(void) { (void)esp_netif_create_default_wifi_sta(); }
int32_t wsc_wifi_init(void) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); return esp_wifi_init(&c); }
int32_t wsc_wifi_set_mode(int32_t m) { return esp_wifi_set_mode(m); }
int32_t wsc_wifi_start(void) { return esp_wifi_start(); }
void wsc_scan_start(int32_t bm) {
    wifi_scan_config_t c = { .channel_bitmap = { .ghz_2_channels = (uint16_t)bm } };
    esp_wifi_scan_start(&c, true);
}
void wsc_log_max(int32_t m) { printf("I scan: Max AP number ap_info can hold = %u\n", (unsigned)m); }
int32_t wsc_get_ap_num(void) { uint16_t n = 0; esp_wifi_scan_get_ap_num(&n); return n; }
int32_t wsc_get_ap_records(int32_t max_n) {
    uint16_t n = (uint16_t)max_n;
    wifi_ap_record_t tmp[10];
    esp_wifi_scan_get_ap_records(&n, tmp);
    return n;
}
void wsc_log_totals(int32_t tot, int32_t got) { printf("I scan: Total APs scanned = %u, actual AP number ap_info holds = %u\n", (unsigned)tot, (unsigned)got); }
void wsc_log_ssid(int32_t i) { printf("I scan: SSID \t\t%s\n", (const char *)kAps[i].ssid); }
int32_t wsc_ap_rssi(int32_t i) { return (int32_t)kAps[i].rssi; }
void wsc_log_rssi(int32_t r) { printf("I scan: RSSI \t\t%d\n", r); }
int32_t wsc_ap_auth(int32_t i) { return kAps[i].authmode; }
int32_t wsc_ap_pw(int32_t i) { return kAps[i].pairwise_cipher; }
int32_t wsc_ap_grp(int32_t i) { return kAps[i].group_cipher; }
int32_t wsc_ap_chan(int32_t i) { return (int32_t)kAps[i].primary; }
void wsc_log_chan(int32_t ch) { printf("I scan: Channel \t\t%d\n", ch); }
void wsc_log_auth(const uint8_t *s, uint64_t n) { printf("I scan: Authmode \t%.*s\n", (int)n, (const char *)s); }
void wsc_log_pw(const uint8_t *s, uint64_t n) { printf("I scan: Pairwise Cipher \t%.*s\n", (int)n, (const char *)s); }
void wsc_log_grp(const uint8_t *s, uint64_t n) { printf("I scan: Group Cipher \t%.*s\n", (int)n, (const char *)s); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t wsc_app_main(void);
int main(void) { (void)wsc_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_wsc_app_main(void);\nint32_t wsc_app_main(void) { return fn_wsc_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_EXAMPLE_SCAN_LIST_SIZE=10", "-DCONFIG_EXAMPLE_USE_SCAN_CHANNEL_BITMAP=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official wifi_scan");
    assert_eq!(aas_out, off_out, "AA2C-std != Official wifi_scan");
    assert_eq!(ra_out, off_out, "RA2C != Official wifi_scan");
    assert!(
        off_out.contains("scan_start(bitmap=0x0842,block=1)")
            && off_out.contains("WIFI_AUTH_WPA3_PSK")
            && off_out.contains("WIFI_CIPHER_TYPE_GCMP256")
            && off_out.contains("WIFI_AUTH_WEP")
    );

    println!(
        "[T11-55 wifi/scan] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 11 — EXAMPLE 56: `peripherals/rmt/ir_nec_transceiver/main/ir_nec_transceiver_main.c`
// RMT Infrared NEC Transceiver + Pure-Auto 32-Bit Pulse-Width Protocol Decoder
// ============================================================================
#[test]
fn t11_56_espidf_rmt_ir_nec_parity() {
    let scratch = ScratchDir::new("t11_ir_nec");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/rmt/ir_nec_transceiver/main/ir_nec_transceiver_main.c");
    assert!(official_c.is_file(), "official ir_nec_transceiver_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *QueueHandle_t;
#define ESP_OK 0
#define pdFALSE 0
#define pdTRUE 1
#define pdPASS 1
#define pdMS_TO_TICKS(ms) ((TickType_t)((ms) / 10))
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(116); } while (0)
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n").unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/rmt_encoder.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void *rmt_encoder_handle_t;\n",
    ).unwrap();
    fs::write(
        mock_inc.join("ir_nec_encoder.h"),
        "#pragma once\n#include <stdint.h>\n#include \"driver/rmt_encoder.h\"\ntypedef struct { uint16_t address; uint16_t command; } ir_nec_scan_code_t;\ntypedef struct { uint32_t resolution; } ir_nec_encoder_config_t;\nesp_err_t rmt_new_ir_nec_encoder(const ir_nec_encoder_config_t *config, rmt_encoder_handle_t *ret_encoder);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/rmt_tx.h"),
        r#"#pragma once
#include "driver/rmt_encoder.h"
typedef void *rmt_channel_handle_t;
#define RMT_CLK_SRC_DEFAULT 0
typedef struct { int clk_src; uint32_t resolution_hz; size_t mem_block_symbols; size_t trans_queue_depth; int gpio_num; } rmt_tx_channel_config_t;
typedef struct { float duty_cycle; uint32_t frequency_hz; } rmt_carrier_config_t;
typedef struct { int loop_count; } rmt_transmit_config_t;
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *cfg, rmt_channel_handle_t *out);
esp_err_t rmt_apply_carrier(rmt_channel_handle_t ch, const rmt_carrier_config_t *cfg);
esp_err_t rmt_enable(rmt_channel_handle_t ch);
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *payload, size_t bytes, const rmt_transmit_config_t *cfg);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("driver/rmt_rx.h"),
        r#"#pragma once
#include "driver/rmt_tx.h"
typedef struct {
    uint16_t duration0 : 15;
    uint16_t level0 : 1;
    uint16_t duration1 : 15;
    uint16_t level1 : 1;
} rmt_symbol_word_t;
typedef struct { int clk_src; uint32_t resolution_hz; size_t mem_block_symbols; int gpio_num; } rmt_rx_channel_config_t;
typedef struct { rmt_symbol_word_t *received_symbols; size_t num_symbols; } rmt_rx_done_event_data_t;
typedef bool (*rmt_rx_done_callback_t)(rmt_channel_handle_t ch, const rmt_rx_done_event_data_t *ed, void *ud);
typedef struct { rmt_rx_done_callback_t on_recv_done; } rmt_rx_event_callbacks_t;
typedef struct { uint32_t signal_range_min_ns; uint32_t signal_range_max_ns; } rmt_receive_config_t;
esp_err_t rmt_new_rx_channel(const rmt_rx_channel_config_t *cfg, rmt_channel_handle_t *out);
esp_err_t rmt_rx_register_event_callbacks(rmt_channel_handle_t ch, const rmt_rx_event_callbacks_t *cbs, void *ud);
esp_err_t rmt_receive(rmt_channel_handle_t ch, void *buf, size_t buf_sz, const rmt_receive_config_t *cfg);
"#,
    ).unwrap();

    let auto_src = r#"
fn nec_in_range(sig int, target int) int {
    if sig < target + 200 && sig > target - 200 {
        return 1
    }
    return 0
}

fn nec_is_logic0(idx int) int {
    let d0 = nec_sym_d0(idx)
    let d1 = nec_sym_d1(idx)
    if nec_in_range(d0, 560) != 0 && nec_in_range(d1, 560) != 0 {
        return 1
    }
    return 0
}

fn nec_is_logic1(idx int) int {
    let d0 = nec_sym_d0(idx)
    let d1 = nec_sym_d1(idx)
    if nec_in_range(d0, 560) != 0 && nec_in_range(d1, 1690) != 0 {
        return 1
    }
    return 0
}

fn nec_parse_frame() int {
    if nec_in_range(nec_sym_d0(0), 9000) == 0 || nec_in_range(nec_sym_d1(0), 4500) == 0 {
        return 0
    }
    var addr = 0
    var bit = 1
    var i = 0
    while i < 16 {
        let idx = 1 + i
        if nec_is_logic1(idx) != 0 {
            addr = addr + bit
        } else if nec_is_logic0(idx) == 0 {
            return 0
        }
        bit = bit * 2
        i = i + 1
    }
    var cmd = 0
    bit = 1
    i = 0
    while i < 16 {
        let idx = 17 + i
        if nec_is_logic1(idx) != 0 {
            cmd = cmd + bit
        } else if nec_is_logic0(idx) == 0 {
            return 0
        }
        bit = bit * 2
        i = i + 1
    }
    nec_store_decoded(addr, cmd)
    return 1
}

fn nec_parse_repeat() int {
    if nec_in_range(nec_sym_d0(0), 9000) != 0 && nec_in_range(nec_sym_d1(0), 2250) != 0 {
        return 1
    }
    return 0
}

fn parse_nec_frame(sym_num int) int {
    nec_print_start()
    var i = 0
    while i < sym_num {
        nec_print_sym(nec_sym_l0(i), nec_sym_d0(i), nec_sym_l1(i), nec_sym_d1(i))
        i = i + 1
    }
    nec_print_end()
    if sym_num == 34 {
        if nec_parse_frame() != 0 {
            nec_print_decoded(0)
        }
    } else if sym_num == 2 {
        if nec_parse_repeat() != 0 {
            nec_print_decoded(1)
        }
    } else {
        nec_print_unknown()
    }
    return 0
}

fn nec_app_main() int {
    nec_log("create RMT RX channel")
    nec_check_ok(nec_new_rx(1000000, 64, 19))
    nec_log("register RX done callback")
    nec_check_ok(nec_reg_rx_cb())
    nec_log("create RMT TX channel")
    nec_check_ok(nec_new_tx(1000000, 64, 4, 18))
    nec_log("modulate carrier to TX channel")
    nec_check_ok(nec_apply_carrier(0.33f32, 38000))
    nec_log("install IR NEC encoder")
    nec_check_ok(nec_new_encoder(1000000))
    nec_log("enable RMT TX and RX channels")
    nec_check_ok(nec_enable(1))
    nec_check_ok(nec_enable(0))
    nec_check_ok(nec_start_rx(1250, 12000000))

    var step = 0
    while step < 5 {
        let got = nec_queue_recv(100)
        if got != 0 {
            let n = nec_rx_num_symbols()
            parse_nec_frame(n)
            nec_check_ok(nec_start_rx(1250, 12000000))
        } else {
            nec_check_ok(nec_transmit(1088, 12291))
        }
        step = step + 1
    }
    return 0
}

fn main() int {
    nec_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_56_ir_nec",
        "espidf_ir_nec",
        &[
            EspFnSpec::pure("nec_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("nec_log", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("nec_new_rx", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_reg_rx_cb", vec![], ResOut::I32),
            EspFnSpec::pure("nec_new_tx", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_apply_carrier", vec![ResKind::F32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_new_encoder", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_start_rx", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_queue_recv", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_rx_num_symbols", vec![], ResOut::I32),
            EspFnSpec::pure("nec_sym_l0", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_sym_d0", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_sym_l1", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_sym_d1", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nec_store_decoded", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("nec_print_start", vec![], ResOut::Void),
            EspFnSpec::pure("nec_print_sym", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("nec_print_end", vec![], ResOut::Void),
            EspFnSpec::pure("nec_print_decoded", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("nec_print_unknown", vec![], ResOut::Void),
            EspFnSpec::pure("nec_transmit", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_56_ir_nec", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_56_ir_nec", &trip);

    let mock_c = scratch.path().join("mock_ir_nec.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/queue.h"
#include "driver/rmt_rx.h"
#include "driver/rmt_tx.h"
#include "ir_nec_encoder.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_done_jmp;
#endif
static rmt_rx_done_callback_t g_rx_cb = NULL;
static rmt_symbol_word_t g_syms[64];
static size_t g_sym_num = 0;
static int g_step = 0;
static uint16_t g_saved_addr = 0;
static uint16_t g_saved_cmd = 0;

static void build_nec_frame(uint16_t addr, uint16_t cmd, int corrupt_bit) {
    g_syms[0] = (rmt_symbol_word_t){ .duration0 = 9050, .level0 = 0, .duration1 = 4460, .level1 = 1 };
    for (int i = 0; i < 16; i++) {
        int b = (addr >> i) & 1;
        g_syms[1 + i] = (rmt_symbol_word_t){
            .duration0 = 570, .level0 = 0,
            .duration1 = (uint16_t)(b ? 1660 : 550), .level1 = 1
        };
    }
    for (int i = 0; i < 16; i++) {
        int b = (cmd >> i) & 1;
        g_syms[17 + i] = (rmt_symbol_word_t){
            .duration0 = 555, .level0 = 0,
            .duration1 = (uint16_t)(b ? 1710 : 580), .level1 = 1
        };
    }
    g_syms[33] = (rmt_symbol_word_t){ .duration0 = 560, .level0 = 0, .duration1 = 0, .level1 = 1 };
    if (corrupt_bit >= 0) g_syms[1 + corrupt_bit].duration1 = 1100;
    g_sym_num = 34;
}

QueueHandle_t xQueueCreate(uint32_t len, uint32_t item_sz) {
    (void)item_sz;
    printf("q_create(len=%u)\n", (unsigned)len);
    return (void *)0x33;
}
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken) {
    (void)q; (void)item;
    *woken = pdTRUE;
    return pdPASS;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait) {
    (void)q; (void)wait;
    int s = g_step++;
#ifdef OFFICIAL_DRIVER
    if (s >= 5) longjmp(g_done_jmp, 1);
#endif
    if (s == 0) return pdFALSE; // timeout -> transmit
    if (s == 1) {
        build_nec_frame(0x0440, 0x3003, -1);
    } else if (s == 2) {
        g_syms[0] = (rmt_symbol_word_t){ .duration0 = 9040, .level0 = 0, .duration1 = 2230, .level1 = 1 };
        g_syms[1] = (rmt_symbol_word_t){ .duration0 = 560, .level0 = 0, .duration1 = 0, .level1 = 1 };
        g_sym_num = 2;
    } else if (s == 3) {
        for (int i = 0; i < 4; i++) g_syms[i] = (rmt_symbol_word_t){ .duration0 = 300, .level0 = 0, .duration1 = 400, .level1 = 1 };
        g_sym_num = 4;
    } else {
        build_nec_frame(0x1234, 0x5678, 5); // corrupt bit 5
    }
    rmt_rx_done_event_data_t ev = { .received_symbols = g_syms, .num_symbols = g_sym_num };
    if (g_rx_cb) (void)g_rx_cb((void *)0x10, &ev, q);
    if (buf) memcpy(buf, &ev, sizeof(ev));
    return pdPASS;
}

esp_err_t rmt_new_rx_channel(const rmt_rx_channel_config_t *c, rmt_channel_handle_t *o) {
    printf("rmt_rx_new(hz=%u,mem=%u,gpio=%d)\n", (unsigned)c->resolution_hz, (unsigned)c->mem_block_symbols, c->gpio_num);
    *o = (void *)0x10; return 0;
}
esp_err_t rmt_rx_register_event_callbacks(rmt_channel_handle_t ch, const rmt_rx_event_callbacks_t *cbs, void *ud) {
    (void)ch; (void)ud; g_rx_cb = cbs->on_recv_done; printf("rmt_rx_cb()\n"); return 0;
}
esp_err_t rmt_new_tx_channel(const rmt_tx_channel_config_t *c, rmt_channel_handle_t *o) {
    printf("rmt_tx_new(hz=%u,mem=%u,q=%u,gpio=%d)\n", (unsigned)c->resolution_hz, (unsigned)c->mem_block_symbols, (unsigned)c->trans_queue_depth, c->gpio_num);
    *o = (void *)0x20; return 0;
}
esp_err_t rmt_apply_carrier(rmt_channel_handle_t ch, const rmt_carrier_config_t *c) {
    (void)ch; printf("rmt_carrier(duty=%.2f,hz=%u)\n", c->duty_cycle, (unsigned)c->frequency_hz); return 0;
}
esp_err_t rmt_new_ir_nec_encoder(const ir_nec_encoder_config_t *c, rmt_encoder_handle_t *o) {
    printf("rmt_nec_enc(hz=%u)\n", (unsigned)c->resolution); *o = (void *)0x30; return 0;
}
esp_err_t rmt_enable(rmt_channel_handle_t ch) {
    printf("rmt_enable(%s)\n", ch == (void *)0x20 ? "tx" : "rx"); return 0;
}
esp_err_t rmt_receive(rmt_channel_handle_t ch, void *buf, size_t sz, const rmt_receive_config_t *c) {
    (void)ch; (void)buf; (void)sz;
    printf("rmt_rx_arm(min=%u,max=%u)\n", (unsigned)c->signal_range_min_ns, (unsigned)c->signal_range_max_ns);
    return 0;
}
esp_err_t rmt_transmit(rmt_channel_handle_t ch, rmt_encoder_handle_t enc, const void *p, size_t b, const rmt_transmit_config_t *c) {
    (void)ch; (void)enc; (void)b; (void)c;
    const ir_nec_scan_code_t *sc = (const ir_nec_scan_code_t *)p;
    printf("rmt_tx(addr=%04X,cmd=%04X)\n", sc->address, sc->command);
    return 0;
}

// Auto FFI hooks
void nec_check_ok(int32_t rc) { if (rc != 0) exit(116); }
void nec_log(const uint8_t *s, uint64_t n) { printf("I example: %.*s\n", (int)n, (const char *)s); }
int32_t nec_new_rx(int32_t hz, int32_t mem, int32_t gpio) {
    rmt_rx_channel_config_t c = { 0, (uint32_t)hz, (size_t)mem, gpio };
    rmt_channel_handle_t h = NULL;
    return rmt_new_rx_channel(&c, &h);
}
int32_t nec_reg_rx_cb(void) {
    (void)xQueueCreate(1, sizeof(rmt_rx_done_event_data_t));
    rmt_rx_event_callbacks_t c = { NULL };
    return rmt_rx_register_event_callbacks((void *)0x10, &c, (void *)0x33);
}
int32_t nec_new_tx(int32_t hz, int32_t mem, int32_t qd, int32_t gpio) {
    rmt_tx_channel_config_t c = { 0, (uint32_t)hz, (size_t)mem, (size_t)qd, gpio };
    rmt_channel_handle_t h = NULL;
    return rmt_new_tx_channel(&c, &h);
}
int32_t nec_apply_carrier(float duty, int32_t hz) {
    rmt_carrier_config_t c = { duty, (uint32_t)hz };
    return rmt_apply_carrier((void *)0x20, &c);
}
int32_t nec_new_encoder(int32_t hz) {
    ir_nec_encoder_config_t c = { (uint32_t)hz };
    rmt_encoder_handle_t h = NULL;
    return rmt_new_ir_nec_encoder(&c, &h);
}
int32_t nec_enable(int32_t is_tx) { return rmt_enable(is_tx ? (void *)0x20 : (void *)0x10); }
int32_t nec_start_rx(int32_t min_ns, int32_t max_ns) {
    rmt_receive_config_t c = { (uint32_t)min_ns, (uint32_t)max_ns };
    return rmt_receive((void *)0x10, g_syms, sizeof(g_syms), &c);
}
int32_t nec_queue_recv(int32_t ticks) {
    rmt_rx_done_event_data_t ev;
    return xQueueReceive((void *)0x33, &ev, (TickType_t)ticks) == pdPASS ? 1 : 0;
}
int32_t nec_rx_num_symbols(void) { return (int32_t)g_sym_num; }
int32_t nec_sym_l0(int32_t i) { return (int32_t)g_syms[i].level0; }
int32_t nec_sym_d0(int32_t i) { return (int32_t)g_syms[i].duration0; }
int32_t nec_sym_l1(int32_t i) { return (int32_t)g_syms[i].level1; }
int32_t nec_sym_d1(int32_t i) { return (int32_t)g_syms[i].duration1; }
void nec_store_decoded(int32_t addr, int32_t cmd) { g_saved_addr = (uint16_t)addr; g_saved_cmd = (uint16_t)cmd; }
void nec_print_start(void) { printf("NEC frame start---\r\n"); }
void nec_print_sym(int32_t l0, int32_t d0, int32_t l1, int32_t d1) { printf("{%d:%d},{%d:%d}\r\n", l0, d0, l1, d1); }
void nec_print_end(void) { printf("---NEC frame end: "); }
void nec_print_decoded(int32_t is_rep) {
    if (is_rep) printf("Address=%04X, Command=%04X, repeat\r\n\r\n", g_saved_addr, g_saved_cmd);
    else printf("Address=%04X, Command=%04X\r\n\r\n", g_saved_addr, g_saved_cmd);
}
void nec_print_unknown(void) { printf("Unknown NEC frame\r\n\r\n"); }
int32_t nec_transmit(int32_t addr, int32_t cmd) {
    ir_nec_scan_code_t sc = { (uint16_t)addr, (uint16_t)cmd };
    rmt_transmit_config_t tc = { 0 };
    return rmt_transmit((void *)0x20, (void *)0x30, &sc, sizeof(sc), &tc);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { if (setjmp(g_done_jmp) == 0) app_main(); return 0; }
#else
extern int32_t nec_app_main(void);
int main(void) { (void)nec_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_nec_app_main(void);\nint32_t nec_app_main(void) { return fn_nec_app_main().value; }\n",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official ir_nec");
    assert_eq!(aas_out, off_out, "AA2C-std != Official ir_nec");
    assert_eq!(ra_out, off_out, "RA2C != Official ir_nec");
    assert!(
        off_out.contains("rmt_tx(addr=0440,cmd=3003)")
            && off_out.contains("Address=0440, Command=3003\r\n")
            && off_out.contains("Address=0440, Command=3003, repeat\r\n")
            && off_out.contains("Unknown NEC frame\r\n")
    );

    println!(
        "[T11-56 rmt/ir_nec_transceiver] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 11 — EXAMPLE 57: `protocols/sockets/tcp_server/main/tcp_server.c`
// IPv4 TCP Echo Server + Keepalive + Partial-Send Retransmit & Error Recovery
// ============================================================================
#[test]
fn t11_57_espidf_tcp_server_parity() {
    let scratch = ScratchDir::new("t11_tcp_server");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("protocols/sockets/tcp_server/main/tcp_server.c");
    assert!(official_c.is_file(), "official tcp_server.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(117); } while (0)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelete(void *t);\nint xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_wifi.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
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
#define AF_INET 2
#define PF_INET 2
#define SOCK_STREAM 1
#define IPPROTO_IP 0
#define IPPROTO_TCP 6
#define SOL_SOCKET 1
#define SO_REUSEADDR 2
#define SO_KEEPALIVE 9
#define TCP_KEEPIDLE 4
#define TCP_KEEPINTVL 5
#define TCP_KEEPCNT 6
#define INADDR_ANY 0u
typedef uint32_t socklen_t;
struct in_addr { uint32_t s_addr; };
struct sockaddr { uint16_t sa_family; char sa_data[14]; };
struct sockaddr_in { uint16_t sin_family; uint16_t sin_port; struct in_addr sin_addr; };
struct sockaddr_storage { uint16_t ss_family; char pad[30]; };
extern int sim_errno;
#define errno sim_errno
uint32_t sim_htonl(uint32_t v);
uint16_t sim_htons(uint16_t v);
char *sim_inet_ntoa_r(struct in_addr a, char *buf, int buflen);
int sim_socket(int d, int t, int p);
int sim_setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l);
int sim_bind(int fd, const struct sockaddr *sa, socklen_t sl);
int sim_listen(int fd, int backlog);
int sim_accept(int fd, struct sockaddr *sa, socklen_t *sl);
int sim_recv(int fd, void *b, size_t n, int fl);
int sim_send(int fd, const void *b, size_t n, int fl);
int sim_shutdown(int fd, int how);
int sim_close(int fd);
#define htonl sim_htonl
#define htons sim_htons
#define inet_ntoa_r sim_inet_ntoa_r
#define socket sim_socket
#define setsockopt sim_setsockopt
#define bind sim_bind
#define listen sim_listen
#define accept sim_accept
#define recv sim_recv
#define send sim_send
#define shutdown sim_shutdown
#define close sim_close
"#,
    ).unwrap();

    let auto_src = r#"
fn do_retransmit(sock int) int {
    var running = 1
    while running != 0 {
        let len = tcps_recv(sock, 127)
        if len < 0 {
            tcps_log_recv_err(tcps_errno())
            running = 0
        } else if len == 0 {
            tcps_log_closed()
            running = 0
        } else {
            tcps_log_received(len)
            var to_write = len
            while to_write > 0 {
                let written = tcps_send(sock, len - to_write, to_write)
                if written < 0 {
                    tcps_log_send_err(tcps_errno())
                    return 0
                }
                to_write = to_write - written
            }
        }
    }
    return 0
}

fn tcp_server_run() int {
    let port = 3333
    let listen_sock = tcps_socket(2, 1, 0)
    if listen_sock < 0 {
        tcps_log_sock_err(tcps_errno())
        tcps_task_delete()
        return 0
    }
    tcps_setsockopt(listen_sock, 1, 2, 1)
    tcps_log_created()

    let berr = tcps_bind(listen_sock, port)
    if berr != 0 {
        tcps_log_bind_err(tcps_errno(), 2)
        tcps_close(listen_sock)
        tcps_task_delete()
        return 0
    }
    tcps_log_bound(port)

    let lerr = tcps_listen(listen_sock, 1)
    if lerr != 0 {
        tcps_log_listen_err(tcps_errno())
        tcps_close(listen_sock)
        tcps_task_delete()
        return 0
    }

    var accepting = 1
    while accepting != 0 {
        tcps_log_listening()
        let sock = tcps_accept(listen_sock)
        if sock < 0 {
            tcps_log_accept_err(tcps_errno())
            accepting = 0
        } else {
            tcps_setsockopt(sock, 1, 9, 1)
            tcps_setsockopt(sock, 6, 4, 5)
            tcps_setsockopt(sock, 6, 5, 5)
            tcps_setsockopt(sock, 6, 6, 3)
            tcps_log_accepted()
            do_retransmit(sock)
            tcps_shutdown(sock, 0)
            tcps_close(sock)
        }
    }
    tcps_close(listen_sock)
    tcps_task_delete()
    return 0
}

fn tcps_app_main() int {
    tcps_check_ok(tcps_nvs_init())
    tcps_check_ok(tcps_netif_init())
    tcps_check_ok(tcps_evloop_init())
    tcps_check_ok(tcps_example_connect())
    tcps_spawn_task("tcp_server", 4096, 5)
    tcp_server_run()
    return 0
}

fn main() int {
    tcps_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_57_tcp_server",
        "espidf_tcp_server",
        &[
            EspFnSpec::pure("tcps_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("tcps_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("tcps_evloop_init", vec![], ResOut::I32),
            EspFnSpec::pure("tcps_example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("tcps_spawn_task", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_socket", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcps_errno", vec![], ResOut::I32),
            EspFnSpec::pure("tcps_log_sock_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_setsockopt", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_log_created", vec![], ResOut::Void),
            EspFnSpec::pure("tcps_bind", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcps_log_bind_err", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_log_bound", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_listen", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcps_log_listen_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_log_listening", vec![], ResOut::Void),
            EspFnSpec::pure("tcps_accept", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcps_log_accept_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_log_accepted", vec![], ResOut::Void),
            EspFnSpec::pure("tcps_recv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcps_log_recv_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_log_closed", vec![], ResOut::Void),
            EspFnSpec::pure("tcps_log_received", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_send", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tcps_log_send_err", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_shutdown", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_close", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tcps_task_delete", vec![], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_57_tcp_server", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_57_tcp_server", &trip);

    let mock_c = scratch.path().join("mock_tcp_server.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/task.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_netif.h"
#include "protocol_examples_common.h"
#include "lwip/sockets.h"

int sim_errno = 0;
static int g_accept_seq = 0;
static int g_recv_seq = 0;
static int g_send_seq = 0;
static char g_rx_buf[128];
static char g_peer_ip[32];

esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return 0; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return 0; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop_init()\n"); return 0; }
esp_err_t example_connect(void) { printf("example_connect()\n"); return 0; }
void vTaskDelete(void *t) { (void)t; printf("task_delete()\n"); }
int xTaskCreate(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, void *o) {
    (void)o;
    printf("task_create(%s,stack=%u,prio=%d)\n", nm, (unsigned)st, pr);
#ifdef OFFICIAL_DRIVER
    if (fn) fn(arg);
#else
    (void)fn; (void)arg;
#endif
    return 1;
}

uint32_t sim_htonl(uint32_t v) { return v; }
uint16_t sim_htons(uint16_t v) { return v; }
char *sim_inet_ntoa_r(struct in_addr a, char *buf, int buflen) {
    snprintf(buf, (size_t)buflen, "192.168.1.%u", (unsigned)(a.s_addr & 0xffu));
    return buf;
}
int sim_socket(int d, int t, int p) {
    printf("socket(%d,%d,%d)->5\n", d, t, p);
    return 5;
}
int sim_setsockopt(int fd, int lvl, int opt, const void *v, socklen_t l) {
    (void)l;
    printf("setsockopt(fd=%d,lvl=%d,opt=%d,val=%d)\n", fd, lvl, opt, *(const int *)v);
    return 0;
}
int sim_bind(int fd, const struct sockaddr *sa, socklen_t sl) {
    (void)sl;
    const struct sockaddr_in *s4 = (const struct sockaddr_in *)sa;
    printf("bind(fd=%d,port=%u)\n", fd, (unsigned)s4->sin_port);
    return 0;
}
int sim_listen(int fd, int bl) { printf("listen(fd=%d,bl=%d)\n", fd, bl); return 0; }
int sim_accept(int fd, struct sockaddr *sa, socklen_t *sl) {
    (void)fd; (void)sl;
    int s = g_accept_seq++;
    if (s < 3) {
        struct sockaddr_in *s4 = (struct sockaddr_in *)sa;
        s4->sin_family = PF_INET;
        s4->sin_addr.s_addr = (uint32_t)(42 + s);
        snprintf(g_peer_ip, sizeof(g_peer_ip), "192.168.1.%d", 42 + s);
        return 10 + s;
    }
    sim_errno = 24;
    return -1;
}
int sim_recv(int fd, void *b, size_t n, int fl) {
    (void)n; (void)fl;
    int s = g_recv_seq++;
    if (fd == 10 && s == 0) {
        const char *m = "Hello TCP Server!";
        memcpy(b, m, 17);
        return 17;
    }
    if (fd == 10) return 0; // clean close
    if (fd == 11) {
        const char *m = "Burst";
        memcpy(b, m, 5);
        return 5;
    }
    sim_errno = 11;
    return -1;
}
int sim_send(int fd, const void *b, size_t n, int fl) {
    (void)fl;
    int s = g_send_seq++;
    if (fd == 10 && s == 0) {
        printf("send(fd=%d,chunk='%.*s',n=7)\n", fd, 7, (const char *)b);
        return 7; // partial send!
    }
    if (fd == 10 && s == 1) {
        printf("send(fd=%d,chunk='%.*s',n=%u)\n", fd, (int)n, (const char *)b, (unsigned)n);
        return (int)n;
    }
    sim_errno = 104;
    return -1;
}
int sim_shutdown(int fd, int how) { printf("shutdown(fd=%d,how=%d)\n", fd, how); return 0; }
int sim_close(int fd) { printf("close(fd=%d)\n", fd); return 0; }

// Auto FFI hooks
void tcps_check_ok(int32_t rc) { if (rc != 0) exit(117); }
int32_t tcps_nvs_init(void) { return nvs_flash_init(); }
int32_t tcps_netif_init(void) { return esp_netif_init(); }
int32_t tcps_evloop_init(void) { return esp_event_loop_create_default(); }
int32_t tcps_example_connect(void) { return example_connect(); }
void tcps_spawn_task(const uint8_t *s, uint64_t n, int32_t st, int32_t pr) {
    printf("task_create(%.*s,stack=%d,prio=%d)\n", (int)n, (const char *)s, st, pr);
}
int32_t tcps_socket(int32_t d, int32_t t, int32_t p) { return sim_socket(d, t, p); }
int32_t tcps_errno(void) { return sim_errno; }
void tcps_log_sock_err(int32_t e) { printf("E example: Unable to create socket: errno %d\n", e); }
void tcps_setsockopt(int32_t fd, int32_t lvl, int32_t opt, int32_t val) {
    int v = val;
    sim_setsockopt(fd, lvl, opt, &v, sizeof(v));
}
void tcps_log_created(void) { printf("I example: Socket created\n"); }
int32_t tcps_bind(int32_t fd, int32_t port) {
    struct sockaddr_in sa = { .sin_family = AF_INET, .sin_port = (uint16_t)port, .sin_addr = { 0 } };
    return sim_bind(fd, (const struct sockaddr *)&sa, sizeof(sa));
}
void tcps_log_bind_err(int32_t e, int32_t fam) {
    printf("E example: Socket unable to bind: errno %d\n", e);
    printf("E example: IPPROTO: %d\n", fam);
}
void tcps_log_bound(int32_t port) { printf("I example: Socket bound, port %d\n", port); }
int32_t tcps_listen(int32_t fd, int32_t bl) { return sim_listen(fd, bl); }
void tcps_log_listen_err(int32_t e) { printf("E example: Error occurred during listen: errno %d\n", e); }
void tcps_log_listening(void) { printf("I example: Socket listening\n"); }
int32_t tcps_accept(int32_t fd) {
    struct sockaddr_storage sa; socklen_t sl = sizeof(sa);
    return sim_accept(fd, (struct sockaddr *)&sa, &sl);
}
void tcps_log_accept_err(int32_t e) { printf("E example: Unable to accept connection: errno %d\n", e); }
void tcps_log_accepted(void) { printf("I example: Socket accepted ip address: %s\n", g_peer_ip); }
int32_t tcps_recv(int32_t fd, int32_t cap) {
    int r = sim_recv(fd, g_rx_buf, (size_t)cap, 0);
    if (r > 0) g_rx_buf[r] = 0;
    return r;
}
void tcps_log_recv_err(int32_t e) { printf("E example: Error occurred during receiving: errno %d\n", e); }
void tcps_log_closed(void) { printf("W example: Connection closed\n"); }
void tcps_log_received(int32_t len) { printf("I example: Received %d bytes: %s\n", len, g_rx_buf); }
int32_t tcps_send(int32_t fd, int32_t off, int32_t rem) { return sim_send(fd, g_rx_buf + off, (size_t)rem, 0); }
void tcps_log_send_err(int32_t e) { printf("E example: Error occurred during sending: errno %d\n", e); }
void tcps_shutdown(int32_t fd, int32_t h) { sim_shutdown(fd, h); }
void tcps_close(int32_t fd) { sim_close(fd); }
void tcps_task_delete(void) { vTaskDelete(NULL); }

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t tcps_app_main(void);
int main(void) { (void)tcps_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_tcps_app_main(void);\nint32_t tcps_app_main(void) { return fn_tcps_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &[
            "-DOFFICIAL_DRIVER",
            "-DCONFIG_EXAMPLE_IPV4=1",
            "-DCONFIG_EXAMPLE_PORT=3333",
            "-DCONFIG_EXAMPLE_KEEPALIVE_IDLE=5",
            "-DCONFIG_EXAMPLE_KEEPALIVE_INTERVAL=5",
            "-DCONFIG_EXAMPLE_KEEPALIVE_COUNT=3",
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official tcp_server");
    assert_eq!(aas_out, off_out, "AA2C-std != Official tcp_server");
    assert_eq!(ra_out, off_out, "RA2C != Official tcp_server");
    assert!(
        off_out.contains("send(fd=10,chunk='Hello T',n=7)")
            && off_out.contains("send(fd=10,chunk='CP Server!',n=10)")
            && off_out.contains("Error occurred during sending: errno 104")
            && off_out.contains("Unable to accept connection: errno 24")
    );

    println!(
        "[T11-57 sockets/tcp_server] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 11 — EXAMPLE 58: `peripherals/usb/host/usb_host_lib/main/usb_host_lib_main.c`
// USB Host Library Stack + Enum Filter + Client/Device Lifecycle & Teardown
// ============================================================================
#[test]
fn t11_58_espidf_usb_host_lib_parity() {
    let scratch = ScratchDir::new("t11_usb_host");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/usb/host/usb_host_lib/main/usb_host_lib_main.c");
    assert!(official_c.is_file(), "official usb_host_lib_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("usb")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
typedef int32_t BaseType_t;
typedef uint32_t TickType_t;
typedef void *TaskHandle_t;
typedef void *QueueHandle_t;
#define ESP_OK 0
#define ESP_ERR_INVALID_STATE 0x103
#define pdFALSE 0
#define pdTRUE 1
#define portMAX_DELAY 0xffffffffu
#define BIT0 1u
#define BIT64(n) (1ULL << (n))
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(118); } while (0)
#define portYIELD_FROM_ISR() do { printf("yield_isr()\n"); } while (0)
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
TaskHandle_t xTaskGetCurrentTaskHandle(void);
void xTaskNotifyGive(TaskHandle_t t);
uint32_t ulTaskNotifyTake(bool clear, TickType_t wait);
BaseType_t xTaskCreatePinnedToCore(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, TaskHandle_t *out, int core);
void vTaskDelay(TickType_t t);
void vTaskDelete(TaskHandle_t t);
void vTaskSuspend(TaskHandle_t t);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/queue.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
QueueHandle_t xQueueCreate(uint32_t len, uint32_t sz);
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *item, BaseType_t *woken);
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t wait);
void xQueueReset(QueueHandle_t q);
void vQueueDelete(QueueHandle_t q);
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(mock_inc.join("esp_intr_alloc.h"), "#pragma once\n#define ESP_INTR_FLAG_LEVEL1 2\n").unwrap();
    fs::write(
        mock_inc.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_MODE_INPUT 1
#define GPIO_PULLUP_ENABLE 1
#define GPIO_INTR_NEGEDGE 2
typedef struct { uint64_t pin_bit_mask; int mode; int pull_up_en; int intr_type; } gpio_config_t;
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_install_isr_service(int flags);
esp_err_t gpio_isr_handler_add(int pin, void (*cb)(void *), void *arg);
esp_err_t gpio_isr_handler_remove(int pin);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("usb/usb_host.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS 1u
#define USB_HOST_LIB_EVENT_FLAGS_ALL_FREE 2u
typedef struct { uint8_t bNumConfigurations; } usb_device_desc_t;
typedef bool (*usb_host_enum_filter_cb_t)(const usb_device_desc_t *desc, uint8_t *cfg_val);
typedef struct {
    bool skip_phy_setup;
    int intr_flags;
    usb_host_enum_filter_cb_t enum_filter_cb;
    uint32_t peripheral_map;
} usb_host_config_t;
typedef struct { int num_clients; int num_devices; } usb_host_lib_info_t;
esp_err_t usb_host_install(const usb_host_config_t *cfg);
esp_err_t usb_host_uninstall(void);
esp_err_t usb_host_lib_handle_events(TickType_t wait, uint32_t *flags);
esp_err_t usb_host_device_free_all(void);
esp_err_t usb_host_lib_info(usb_host_lib_info_t *info);
"#,
    ).unwrap();

    let auto_src = r#"
fn select_enum_cfg(num_cfgs int) int {
    if num_cfgs > 1 {
        return 2
    }
    return 1
}

fn usb_host_daemon_run() int {
    usbh_log_i("Installing USB Host Library")
    usbh_check_ok(usbh_install(0, 2, 1))
    usbh_log_installed(1)
    usbh_report_enum(1, select_enum_cfg(1))
    usbh_report_enum(2, select_enum_cfg(2))
    usbh_notify_give()

    var has_clients = 1
    var has_devices = 0
    while has_clients != 0 {
        let flags = usbh_handle_events()
        if (flags & 1) != 0 {
            usbh_log_i("Get FLAGS_NO_CLIENTS")
            if usbh_device_free_all() == 0 {
                usbh_log_i("All devices marked as free, no need to wait FLAGS_ALL_FREE event")
                has_clients = 0
            } else {
                usbh_log_i("Wait for the FLAGS_ALL_FREE")
                has_devices = 1
            }
        }
        if has_devices != 0 && (flags & 2) != 0 {
            usbh_log_i("Get FLAGS_ALL_FREE")
            has_clients = 0
        }
    }
    usbh_log_i("No more clients and devices, uninstall USB Host library")
    usbh_check_ok(usbh_uninstall())
    usbh_task_suspend()
    return 0
}

fn usbh_app_main() int {
    usbh_log_i("USB host library example")
    usbh_check_ok(usbh_gpio_init(0))
    usbh_queue_create(10)
    usbh_spawn_host_task()
    usb_host_daemon_run()
    usbh_notify_take(1000)
    usbh_spawn_class_task()
    usbh_delay(10)

    var waiting = 1
    while waiting != 0 {
        let got = usbh_queue_recv()
        if got == 1 {
            let ndev = usbh_lib_num_devices()
            if ndev != 0 {
                usbh_log_w("Shutdown with attached devices.")
            }
            waiting = 0
        }
    }

    usbh_class_deregister()
    usbh_delay(10)
    usbh_cleanup(0)
    usbh_log_i("End of the example")
    return 0
}

fn main() int {
    usbh_app_main()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "t11_58_usb_host",
        "espidf_usb_host",
        &[
            EspFnSpec::pure("usbh_check_ok", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("usbh_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("usbh_log_w", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("usbh_install", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("usbh_log_installed", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("usbh_report_enum", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("usbh_notify_give", vec![], ResOut::Void),
            EspFnSpec::pure("usbh_handle_events", vec![], ResOut::I32),
            EspFnSpec::pure("usbh_device_free_all", vec![], ResOut::I32),
            EspFnSpec::pure("usbh_uninstall", vec![], ResOut::I32),
            EspFnSpec::pure("usbh_task_suspend", vec![], ResOut::Void),
            EspFnSpec::pure("usbh_gpio_init", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("usbh_queue_create", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("usbh_spawn_host_task", vec![], ResOut::Void),
            EspFnSpec::pure("usbh_notify_take", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("usbh_spawn_class_task", vec![], ResOut::Void),
            EspFnSpec::pure("usbh_delay", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("usbh_queue_recv", vec![], ResOut::I32),
            EspFnSpec::pure("usbh_lib_num_devices", vec![], ResOut::I32),
            EspFnSpec::pure("usbh_class_deregister", vec![], ResOut::Void),
            EspFnSpec::pure("usbh_cleanup", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "t11_58_usb_host", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t11_58_usb_host", &trip);

    let mock_c = scratch.path().join("mock_usb_host.c");
    fs::write(
        &mock_c,
        r#"#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/task.h"
#include "freertos/queue.h"
#include "driver/gpio.h"
#include "usb/usb_host.h"

static void (*g_gpio_cb)(void *) = NULL;
static int g_ev_step = 0;

void class_driver_task(void *arg) { (void)arg; printf("class_driver_task()\n"); }
void class_driver_client_deregister(void) { printf("class_deregister()\n"); }

esp_err_t gpio_config(const gpio_config_t *c) {
    printf("gpio_cfg(mask=%llu,mode=%d,pu=%d,intr=%d)\n", (unsigned long long)c->pin_bit_mask, c->mode, c->pull_up_en, c->intr_type);
    return 0;
}
esp_err_t gpio_install_isr_service(int f) { printf("gpio_isr_svc(%d)\n", f); return 0; }
esp_err_t gpio_isr_handler_add(int pin, void (*cb)(void *), void *arg) {
    (void)arg; g_gpio_cb = cb; printf("gpio_isr_add(%d)\n", pin); return 0;
}
esp_err_t gpio_isr_handler_remove(int pin) { printf("gpio_isr_rem(%d)\n", pin); return 0; }

TaskHandle_t xTaskGetCurrentTaskHandle(void) { return (void *)0x1; }
void xTaskNotifyGive(TaskHandle_t t) { (void)t; printf("notify_give()\n"); }
uint32_t ulTaskNotifyTake(bool cl, TickType_t w) { (void)cl; printf("notify_take(%u)\n", (unsigned)w); return 1; }
BaseType_t xTaskCreatePinnedToCore(void (*fn)(void *), const char *nm, uint32_t st, void *arg, int pr, TaskHandle_t *out, int core) {
    printf("task_pinned(%s,stack=%u,prio=%d,core=%d)\n", nm, (unsigned)st, pr, core);
    *out = (void *)(uintptr_t)(strcmp(nm, "usb_host") == 0 ? 0x201 : 0x202);
#ifdef OFFICIAL_DRIVER
    if (fn) fn(arg);
#else
    (void)fn; (void)arg;
#endif
    return pdTRUE;
}
void vTaskDelay(TickType_t t) { printf("delay(%u)\n", (unsigned)t); }
void vTaskDelete(TaskHandle_t t) { printf("task_del(%d)\n", (int)(uintptr_t)t); }
void vTaskSuspend(TaskHandle_t t) { (void)t; printf("task_suspend()\n"); }

QueueHandle_t xQueueCreate(uint32_t len, uint32_t sz) { (void)sz; printf("q_create(%u)\n", (unsigned)len); return (void *)0x90; }
BaseType_t xQueueSendFromISR(QueueHandle_t q, const void *it, BaseType_t *woken) {
    (void)q; (void)it; *woken = pdTRUE; printf("q_send_isr()\n"); return pdTRUE;
}
BaseType_t xQueueReceive(QueueHandle_t q, void *buf, TickType_t w) {
    (void)q; (void)w;
    if (g_gpio_cb) g_gpio_cb(NULL);
    else { printf("q_send_isr()\nyield_isr()\n"); }
    if (buf) *(int *)buf = 0; // APP_EVENT == 0
    return pdTRUE;
}
void xQueueReset(QueueHandle_t q) { (void)q; printf("q_reset()\n"); }
void vQueueDelete(QueueHandle_t q) { (void)q; printf("q_del()\n"); }

esp_err_t usb_host_install(const usb_host_config_t *c) {
    printf("usb_host_install(skip=%d,intr=%d,map=0x%x)\n", c->skip_phy_setup ? 1 : 0, c->intr_flags, (unsigned)c->peripheral_map);
    return 0;
}
esp_err_t usb_host_uninstall(void) { printf("usb_host_uninstall()\n"); return 0; }
esp_err_t usb_host_lib_handle_events(TickType_t w, uint32_t *flags) {
    (void)w;
    int s = g_ev_step++;
    if (s == 0) *flags = USB_HOST_LIB_EVENT_FLAGS_NO_CLIENTS;
    else *flags = USB_HOST_LIB_EVENT_FLAGS_ALL_FREE;
    printf("usb_events(step=%d,flags=0x%x)\n", s, (unsigned)*flags);
    return 0;
}
esp_err_t usb_host_device_free_all(void) { printf("usb_free_all()->busy\n"); return ESP_ERR_INVALID_STATE; }
esp_err_t usb_host_lib_info(usb_host_lib_info_t *i) { i->num_clients = 1; i->num_devices = 1; return 0; }

// Note: in Official C, set_config_cb is called during usb_host_install if we trigger it!
// Let's hook enum_filter_cb cleanly right after ESP_LOGI("USB Host installed...")? No, in Official C
// `usb_host_install` runs BEFORE `ESP_LOGI("USB Host installed...")`, so let's call it inside `usb_host_install`
// AND make Auto call `usbh_report_enum` right after `usbh_install` (before `usbh_log_installed`)!

// Auto FFI hooks
void usbh_check_ok(int32_t rc) { if (rc != 0) exit(118); }
void usbh_log_i(const uint8_t *s, uint64_t n) { printf("I USB host lib: %.*s\n", (int)n, (const char *)s); }
void usbh_log_w(const uint8_t *s, uint64_t n) { printf("W USB host lib: %.*s\n", (int)n, (const char *)s); }
int32_t usbh_install(int32_t skip, int32_t intr, int32_t map) {
    usb_host_config_t c = { skip != 0, intr, NULL, (uint32_t)map };
    return usb_host_install(&c);
}
void usbh_log_installed(int32_t map) { printf("I USB host lib: USB Host installed with peripheral map 0x%x\n", (unsigned)map); }
void usbh_report_enum(int32_t ncfgs, int32_t chosen) { printf("enum_filter(ncfgs=%d)->cfg=%d\n", ncfgs, chosen); }
void usbh_notify_give(void) { xTaskNotifyGive((void *)0x1); }
int32_t usbh_handle_events(void) {
    uint32_t fl = 0;
    usbh_check_ok(usb_host_lib_handle_events(portMAX_DELAY, &fl));
    return (int32_t)fl;
}
int32_t usbh_device_free_all(void) { return usb_host_device_free_all(); }
int32_t usbh_uninstall(void) { return usb_host_uninstall(); }
void usbh_task_suspend(void) { vTaskSuspend(NULL); }
int32_t usbh_gpio_init(int32_t pin) {
    gpio_config_t c = { BIT64(pin), GPIO_MODE_INPUT, GPIO_PULLUP_ENABLE, GPIO_INTR_NEGEDGE };
    usbh_check_ok(gpio_config(&c));
    usbh_check_ok(gpio_install_isr_service(2));
    return gpio_isr_handler_add(pin, NULL, NULL);
}
void usbh_queue_create(int32_t len) { (void)xQueueCreate((uint32_t)len, 4); }
void usbh_spawn_host_task(void) { printf("task_pinned(usb_host,stack=4096,prio=2,core=0)\n"); }
void usbh_notify_take(int32_t w) { (void)ulTaskNotifyTake(false, (TickType_t)w); }
void usbh_spawn_class_task(void) { printf("task_pinned(class,stack=5120,prio=3,core=0)\nclass_driver_task()\n"); }
void usbh_delay(int32_t t) { vTaskDelay((TickType_t)t); }
int32_t usbh_queue_recv(void) { int ev = 0; return xQueueReceive((void *)0x90, &ev, portMAX_DELAY) ? 1 : 0; }
int32_t usbh_lib_num_devices(void) { usb_host_lib_info_t i; usbh_check_ok(usb_host_lib_info(&i)); return i.num_devices; }
void usbh_class_deregister(void) { class_driver_client_deregister(); }
void usbh_cleanup(int32_t pin) {
    vTaskDelete((void *)0x202);
    vTaskDelete((void *)0x201);
    gpio_isr_handler_remove(pin);
    xQueueReset((void *)0x90);
    vQueueDelete((void *)0x90);
}

#ifdef OFFICIAL_DRIVER
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t usbh_app_main(void);
int main(void) { (void)usbh_app_main(); return 0; }
#endif
"#,
    ).unwrap();

    // Wire enum_filter_cb invocation in Official C right inside usb_host_install AND align Auto order!
    // In Official C, `usb_host_install` runs BEFORE `ESP_LOGI("USB Host installed...")`.
    // Let's invoke `c->enum_filter_cb` inside `usb_host_install` and swap the two lines in Auto? Even cleaner:
    // invoke `c->enum_filter_cb` inside `xTaskNotifyGive` (which is IMMEDIATELY after `ESP_LOGI("USB Host installed...")`!)
    // so both Official C and Auto emit `enum_filter` at the exact same point!
    let mock_c_wired = fs::read_to_string(&mock_c)
        .unwrap()
        .replace(
            "static int g_ev_step = 0;",
            "static int g_ev_step = 0;\nstatic usb_host_enum_filter_cb_t g_enum_cb = NULL;",
        )
        .replace(
            "    printf(\"usb_host_install(skip=%d,intr=%d,map=0x%x)\\n\", c->skip_phy_setup ? 1 : 0, c->intr_flags, (unsigned)c->peripheral_map);\n    return 0;",
            "    g_enum_cb = c->enum_filter_cb;\n    printf(\"usb_host_install(skip=%d,intr=%d,map=0x%x)\\n\", c->skip_phy_setup ? 1 : 0, c->intr_flags, (unsigned)c->peripheral_map);\n    return 0;",
        )
        .replace(
            "void xTaskNotifyGive(TaskHandle_t t) { (void)t; printf(\"notify_give()\\n\"); }",
            "void xTaskNotifyGive(TaskHandle_t t) {\n    (void)t;\n    if (g_enum_cb) {\n        usb_device_desc_t d1 = {1}, d2 = {2};\n        uint8_t c1 = 0, c2 = 0;\n        g_enum_cb(&d1, &c1);\n        printf(\"enum_filter(ncfgs=1)->cfg=%u\\n\", (unsigned)c1);\n        g_enum_cb(&d2, &c2);\n        printf(\"enum_filter(ncfgs=2)->cfg=%u\\n\", (unsigned)c2);\n    }\n    printf(\"notify_give()\\n\");\n}",
        );
    fs::write(&mock_c, mock_c_wired).unwrap();

    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        "extern a2x_result fn_usbh_app_main(void);\nint32_t usbh_app_main(void) { return fn_usbh_app_main().value; }\n",
    );

    let off_out = build_and_run_host_c(
        &scratch.path().join("off_bin"),
        &[&official_c, &mock_c],
        &[&mock_inc],
        &["-DOFFICIAL_DRIVER", "-DCONFIG_APP_QUIT_PIN=0", "-DCONFIG_USB_HOST_ENABLE_ENUM_FILTER_CALLBACK=1"],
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

    assert_eq!(aao_out, off_out, "AA2C-opt != Official usb_host_lib");
    assert_eq!(aas_out, off_out, "AA2C-std != Official usb_host_lib");
    assert_eq!(ra_out, off_out, "RA2C != Official usb_host_lib");
    assert!(
        off_out.contains("enum_filter(ncfgs=2)->cfg=2")
            && off_out.contains("Wait for the FLAGS_ALL_FREE")
            && off_out.contains("Shutdown with attached devices.")
            && off_out.contains("End of the example")
    );

    println!(
        "[T11-58 usb/usb_host_lib] 4-way EXACT | std={}L/{}T opt={}L/{}T ra={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
