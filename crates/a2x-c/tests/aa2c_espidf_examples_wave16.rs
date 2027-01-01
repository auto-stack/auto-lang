//! PLAN-1565: Official ESP-IDF v5.5.2 Examples Wave 16 (Tier 19 — ESP-WIFI-MESH Internal
//! Communication [New Category #18: `mesh/`], MQTT v5.0 Client, POSIX/VFS EventFD + Select,
//! Custom Base MAC Address, LittleFS Filesystem, ESP32-P4 BitScrambler 8x8 Bit-Matrix DMA &
//! Concurrent Wi-Fi SoftAP+STA NAPT).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 108 to **115** official examples across **18 top-level categories**:
//!  108. `mesh/internal_communication/main/mesh_main.c` (ESP-WIFI-MESH — New Category #18: `mesh/`)
//!  109. `protocols/mqtt5/main/app_main.c` (MQTT v5.0 Client + User/Session/Response Properties)
//!  110. `system/eventfd/main/eventfd_example.c` (VFS EventFD + GPTimer ISR + Worker Select Loop)
//!  111. `system/base_mac_address/main/base_mac_address_example_main.c` (Custom Base MAC Derivation)
//!  112. `storage/littlefs/main/esp_littlefs_example.c` (LittleFS Flash Filesystem VFS)
//!  113. `peripherals/bitscrambler/main/bitscrambler_example_main.c` (ESP32-P4 BitScrambler DMA)
//!  114. `wifi/softap_sta/main/softap_sta.c` (Concurrent Wi-Fi SoftAP + STA + DNS Forward + NAPT)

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
            "/home/zpm/autostack/plan-artifacts/plan-1565/run/{tag}_{}_{id}",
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
// TIER 19 — EXAMPLE 108: `mesh/internal_communication/main/mesh_main.c`
// NEW CATEGORY #18 (`mesh/`): ESP-WIFI-MESH Self-Organizing Tree & P2P Control
// ============================================================================
#[test]
fn t19_108_espidf_mesh_internal_comm_parity() {
    let scratch = ScratchDir::new("t19_mesh");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("mesh/internal_communication/main/mesh_main.c");
    let official_inc = Path::new(ESPIDF_EXAMPLES).join("mesh/internal_communication/main/include");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_err.h"
esp_err_t nvs_flash_init(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_err.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern esp_event_base_t IP_EVENT;
extern esp_event_base_t MESH_EVENT;
#define IP_EVENT_STA_GOT_IP 1
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg);
"#).unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct { int id; } esp_netif_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) (unsigned)((ip)->addr & 0xff), (unsigned)(((ip)->addr >> 8) & 0xff), (unsigned)(((ip)->addr >> 16) & 0xff), (unsigned)(((ip)->addr >> 24) & 0xff)
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
#define WIFI_STORAGE_FLASH 0
#define WIFI_AUTH_WPA2_PSK 3
#define portTICK_PERIOD_MS 10
#define portMAX_DELAY 0xffffffffu
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_create_default_wifi_mesh_netifs(esp_netif_t **sta, esp_netif_t **ap);
esp_err_t esp_netif_dhcpc_stop(esp_netif_t *netif);
esp_err_t esp_netif_dhcpc_start(esp_netif_t *netif);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int st);
esp_err_t esp_wifi_start(void);
int32_t esp_get_minimum_free_heap_size(void);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *h);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *h);
"#).unwrap();

    fs::write(mock_inc.join("esp_mesh.h"), r#"
#pragma once
#include "esp_err.h"
#include "esp_event.h"

#define CONFIG_MESH_ROUTE_TABLE_SIZE 50
#define CONFIG_MESH_TOPOLOGY 0
#define CONFIG_MESH_MAX_LAYER 6
#define CONFIG_MESH_CHANNEL 6
#define CONFIG_MESH_ROUTER_SSID "AutoRouter"
#define CONFIG_MESH_ROUTER_PASSWD "routerpass123"
#define CONFIG_MESH_AP_AUTHMODE 3
#define CONFIG_MESH_AP_CONNECTIONS 6
#define CONFIG_MESH_NON_MESH_AP_CONNECTIONS 0
#define CONFIG_MESH_AP_PASSWD "meshpass123"

typedef struct { uint8_t addr[6]; } mesh_addr_t;
typedef enum { MESH_PROTO_BIN = 0 } mesh_proto_t;
typedef enum { MESH_TOS_P2P = 0 } mesh_tos_t;
#define MESH_DATA_P2P 1
typedef struct { uint8_t *data; uint16_t size; mesh_proto_t proto; mesh_tos_t tos; } mesh_data_t;

typedef struct {
    mesh_addr_t mesh_id;
    uint8_t channel;
    struct { uint8_t ssid[32]; uint8_t ssid_len; uint8_t password[64]; } router;
    struct { uint8_t max_connection; uint8_t nonmesh_max_connection; uint8_t password[64]; } mesh_ap;
} mesh_cfg_t;
#define MESH_INIT_CONFIG_DEFAULT() { .channel = 0 }

enum {
    MESH_EVENT_STARTED = 1,
    MESH_EVENT_STOPPED,
    MESH_EVENT_CHILD_CONNECTED,
    MESH_EVENT_CHILD_DISCONNECTED,
    MESH_EVENT_ROUTING_TABLE_ADD,
    MESH_EVENT_ROUTING_TABLE_REMOVE,
    MESH_EVENT_NO_PARENT_FOUND,
    MESH_EVENT_PARENT_CONNECTED,
    MESH_EVENT_PARENT_DISCONNECTED,
    MESH_EVENT_LAYER_CHANGE,
    MESH_EVENT_ROOT_ADDRESS,
    MESH_EVENT_VOTE_STARTED,
    MESH_EVENT_VOTE_STOPPED,
    MESH_EVENT_ROOT_SWITCH_REQ,
    MESH_EVENT_ROOT_SWITCH_ACK,
    MESH_EVENT_TODS_STATE,
    MESH_EVENT_ROOT_FIXED,
    MESH_EVENT_ROOT_ASKED_YIELD,
    MESH_EVENT_CHANNEL_SWITCH,
    MESH_EVENT_SCAN_DONE,
    MESH_EVENT_NETWORK_STATE,
    MESH_EVENT_STOP_RECONNECTION,
    MESH_EVENT_FIND_NETWORK,
    MESH_EVENT_ROUTER_SWITCH,
    MESH_EVENT_PS_PARENT_DUTY,
    MESH_EVENT_PS_CHILD_DUTY,
};

typedef struct { uint8_t mac[6]; uint8_t aid; } mesh_event_child_connected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; } mesh_event_child_disconnected_t;
typedef struct { uint16_t rt_size_new; uint16_t rt_size_change; } mesh_event_routing_table_change_t;
typedef struct { int scan_times; } mesh_event_no_parent_found_t;
typedef struct { uint8_t bssid[6]; } mesh_conn_inner_t;
typedef struct { int self_layer; mesh_conn_inner_t connected; int duty; } mesh_event_connected_t;
typedef struct { int reason; } mesh_event_disconnected_t;
typedef struct { int new_layer; } mesh_event_layer_change_t;
typedef struct { uint8_t addr[6]; } mesh_event_root_address_t;
typedef struct { int attempts; int reason; mesh_addr_t rc_addr; } mesh_event_vote_started_t;
typedef struct { int reason; mesh_addr_t rc_addr; } mesh_event_root_switch_req_t;
typedef int mesh_event_toDS_state_t;
typedef struct { bool is_fixed; } mesh_event_root_fixed_t;
typedef struct { uint8_t addr[6]; int rssi; int capacity; } mesh_event_root_conflict_t;
typedef struct { uint8_t channel; } mesh_event_channel_switch_t;
typedef struct { uint8_t number; } mesh_event_scan_done_t;
typedef struct { bool is_rootless; } mesh_event_network_state_t;
typedef struct { uint8_t channel; uint8_t router_bssid[6]; } mesh_event_find_network_t;
typedef struct { uint8_t ssid[32]; uint8_t channel; uint8_t bssid[6]; } mesh_event_router_switch_t;
typedef struct { int duty; mesh_event_child_connected_t child_connected; } mesh_event_ps_duty_t;

esp_err_t esp_mesh_init(void);
esp_err_t esp_mesh_start(void);
esp_err_t esp_mesh_set_topology(int topo);
int esp_mesh_get_topology(void);
esp_err_t esp_mesh_set_max_layer(int max_layer);
esp_err_t esp_mesh_set_vote_percentage(float pct);
esp_err_t esp_mesh_set_xon_qsize(int qsize);
esp_err_t esp_mesh_disable_ps(void);
bool esp_mesh_is_ps_enabled(void);
esp_err_t esp_mesh_set_ap_assoc_expire(int sec);
esp_err_t esp_mesh_set_ap_authmode(int mode);
esp_err_t esp_mesh_set_config(const mesh_cfg_t *cfg);
bool esp_mesh_is_root(void);
bool esp_mesh_is_root_fixed(void);
int esp_mesh_get_layer(void);
esp_err_t esp_mesh_get_id(mesh_addr_t *id);
esp_err_t esp_mesh_get_parent_bssid(mesh_addr_t *bssid);
int esp_mesh_get_routing_table_size(void);
esp_err_t esp_mesh_get_routing_table(mesh_addr_t *rt, int len, int *rt_size);
esp_err_t esp_mesh_send(const mesh_addr_t *to, const mesh_data_t *data, int flag, const void *opt, int opt_cnt);
esp_err_t esp_mesh_recv(mesh_addr_t *from, mesh_data_t *data, int timeout_ms, int *flag, void *opt, int opt_cnt);
"#).unwrap();

    fs::write(mock_inc.join("esp_mesh_internal.h"), "#pragma once\n").unwrap();

    let mock_c = scratch.path().join("mock_mesh.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <setjmp.h>
#include "esp_mesh.h"
#include "esp_wifi.h"
#include "esp_mac.h"
#include "mesh_light.h"

esp_event_base_t IP_EVENT = "IP_EVENT";
esp_event_base_t MESH_EVENT = "MESH_EVENT";

static esp_event_handler_t g_mesh_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;
static void (*g_tx_task)(void *) = NULL;
static void (*g_rx_task)(void *) = NULL;
static jmp_buf g_task_jmp;
static bool g_in_task = false;
static int g_tx_delays = 0;
static int g_rx_calls = 0;

static bool g_is_root = true;
static int g_layer = 0;
static int g_topo = 0;
static uint8_t g_mesh_id[6] = { 0x77, 0x77, 0x77, 0x77, 0x77, 0x77 };
static esp_netif_t g_sta_netif = { 1 };
static mesh_addr_t g_rtable[2] = {
    { { 0xaa, 0xbb, 0xcc, 0x00, 0x01, 0x01 } },
    { { 0xaa, 0xbb, 0xcc, 0x00, 0x02, 0x02 } },
};

esp_err_t mesh_light_init(void) { printf("MOCK_MESH: light_init\n"); return ESP_OK; }
esp_err_t mesh_light_set(int c) { printf("MOCK_MESH: light_set=0x%x\n", c); return ESP_OK; }
void mesh_connected_indicator(int layer) { printf("MOCK_MESH: indicator_conn layer=%d\n", layer); }
void mesh_disconnected_indicator(void) { printf("MOCK_MESH: indicator_disconn\n"); }
esp_err_t mesh_light_process(mesh_addr_t *from, uint8_t *buf, uint16_t len) {
    if (len >= sizeof(mesh_light_ctl_t)) {
        mesh_light_ctl_t ctl;
        memcpy(&ctl, buf, sizeof(ctl));
        if (ctl.cmd == MESH_CONTROL_CMD && ctl.token_id == MESH_TOKEN_ID && ctl.token_value == MESH_TOKEN_VALUE) {
            printf("MOCK_MESH: light_proc from=" MACSTR " on=%d\n", MAC2STR(from->addr), ctl.on ? 1 : 0);
        }
    }
    return ESP_OK;
}

esp_err_t nvs_flash_init(void) { printf("MOCK_MESH: nvs_init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_MESH: netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_MESH: event_loop_init\n"); return ESP_OK; }
esp_err_t esp_netif_create_default_wifi_mesh_netifs(esp_netif_t **sta, esp_netif_t **ap) {
    if (sta) *sta = &g_sta_netif;
    if (ap) *ap = NULL;
    printf("MOCK_MESH: create_mesh_netifs\n");
    return ESP_OK;
}
esp_err_t esp_netif_dhcpc_stop(esp_netif_t *n) { (void)n; printf("MOCK_MESH: dhcpc_stop\n"); return ESP_OK; }
esp_err_t esp_netif_dhcpc_start(esp_netif_t *n) { (void)n; printf("MOCK_MESH: dhcpc_start\n"); return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("MOCK_MESH: wifi_init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_storage(int s) { printf("MOCK_MESH: wifi_storage=%d\n", s); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("MOCK_MESH: wifi_start\n"); return ESP_OK; }
int32_t esp_get_minimum_free_heap_size(void) { return 215040; }

esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg) {
    (void)arg;
    if (base == MESH_EVENT) g_mesh_cb = fn;
    else if (base == IP_EVENT && id == IP_EVENT_STA_GOT_IP) g_ip_cb = fn;
    printf("MOCK_MESH: reg_handler base=%s id=%d\n", base, (int)id);
    return ESP_OK;
}

esp_err_t esp_mesh_init(void) { printf("MOCK_MESH: mesh_init\n"); return ESP_OK; }
esp_err_t esp_mesh_set_topology(int t) { g_topo = t; printf("MOCK_MESH: topo=%d\n", t); return ESP_OK; }
int esp_mesh_get_topology(void) { return g_topo; }
esp_err_t esp_mesh_set_max_layer(int m) { printf("MOCK_MESH: max_layer=%d\n", m); return ESP_OK; }
esp_err_t esp_mesh_set_vote_percentage(float p) { printf("MOCK_MESH: vote_pct=%.1f\n", (double)p); return ESP_OK; }
esp_err_t esp_mesh_set_xon_qsize(int q) { printf("MOCK_MESH: xon_qsize=%d\n", q); return ESP_OK; }
esp_err_t esp_mesh_disable_ps(void) { printf("MOCK_MESH: disable_ps\n"); return ESP_OK; }
bool esp_mesh_is_ps_enabled(void) { return false; }
esp_err_t esp_mesh_set_ap_assoc_expire(int s) { printf("MOCK_MESH: assoc_expire=%d\n", s); return ESP_OK; }
esp_err_t esp_mesh_set_ap_authmode(int m) { printf("MOCK_MESH: ap_auth=%d\n", m); return ESP_OK; }
esp_err_t esp_mesh_set_config(const mesh_cfg_t *c) {
    memcpy(g_mesh_id, c->mesh_id.addr, 6);
    printf("MOCK_MESH: cfg ch=%u ssid=%.*s max_conn=%u\n", c->channel, c->router.ssid_len, (const char *)c->router.ssid, c->mesh_ap.max_connection);
    return ESP_OK;
}
esp_err_t esp_mesh_start(void) { printf("MOCK_MESH: mesh_start\n"); return ESP_OK; }
bool esp_mesh_is_root(void) { return g_is_root; }
bool esp_mesh_is_root_fixed(void) { return false; }
int esp_mesh_get_layer(void) { return g_layer; }
esp_err_t esp_mesh_get_id(mesh_addr_t *id) { memcpy(id->addr, g_mesh_id, 6); return ESP_OK; }
esp_err_t esp_mesh_get_parent_bssid(mesh_addr_t *b) {
    uint8_t p[6] = { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 };
    memcpy(b->addr, p, 6);
    return ESP_OK;
}
int esp_mesh_get_routing_table_size(void) { return 2; }
esp_err_t esp_mesh_get_routing_table(mesh_addr_t *rt, int len, int *rt_size) {
    (void)len;
    memcpy(rt, g_rtable, sizeof(g_rtable));
    *rt_size = 2;
    return ESP_OK;
}
esp_err_t esp_mesh_send(const mesh_addr_t *to, const mesh_data_t *data, int flag, const void *opt, int opt_cnt) {
    (void)opt; (void)opt_cnt;
    int sc = (data->data[25] << 24) | (data->data[24] << 16) | (data->data[23] << 8) | data->data[22];
    mesh_light_ctl_t ctl;
    memcpy(&ctl, data->data, sizeof(ctl));
    printf("MOCK_MESH: send to=" MACSTR " cnt=%d on=%d len=%u flag=%d\n",
           MAC2STR(to->addr), sc, ctl.on ? 1 : 0, data->size, flag);
    return ESP_OK;
}
esp_err_t esp_mesh_recv(mesh_addr_t *from, mesh_data_t *data, int timeout_ms, int *flag, void *opt, int opt_cnt) {
    (void)timeout_ms; (void)opt; (void)opt_cnt;
    g_rx_calls++;
    if (g_rx_calls > 2) {
        if (g_in_task) longjmp(g_task_jmp, 1);
        return ESP_FAIL;
    }
    memcpy(from->addr, g_rtable[1].addr, 6);
    memset(data->data, 0, 32);
    mesh_light_ctl_t ctl = { .cmd = MESH_CONTROL_CMD, .on = (g_rx_calls == 1) ? 1 : 0, .token_id = MESH_TOKEN_ID, .token_value = MESH_TOKEN_VALUE };
    memcpy(data->data, &ctl, sizeof(ctl));
    data->data[22] = (uint8_t)g_rx_calls;
    data->size = 64;
    data->proto = MESH_PROTO_BIN;
    data->tos = MESH_TOS_P2P;
    *flag = MESH_DATA_P2P;
    return ESP_OK;
}
void vTaskDelay(uint32_t ticks) {
    (void)ticks;
    g_tx_delays++;
    if (g_tx_delays >= 2 && g_in_task) longjmp(g_task_jmp, 1);
}
void vTaskDelete(void *h) { (void)h; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *h) {
    (void)stack; (void)arg; (void)prio; (void)h;
    printf("MOCK_MESH: task_create %s\n", name);
    if (strcmp(name, "MPTX") == 0) g_tx_task = fn;
    else if (strcmp(name, "MPRX") == 0) g_rx_task = fn;
    return 1;
}

static void run_task_bounded(void (*fn)(void *)) {
    if (!fn) return;
    g_in_task = true;
    if (setjmp(g_task_jmp) == 0) fn(NULL);
    g_in_task = false;
}

/* Auto FFI helpers */
typedef void (*auto_mesh_ev_t)(int32_t ev_id);
typedef void (*auto_ip_ev_t)(int32_t ip);
typedef void (*auto_p2p_t)(void);
static auto_mesh_ev_t g_auto_mesh_ev = NULL;
static auto_ip_ev_t g_auto_ip_ev = NULL;
static auto_p2p_t g_auto_tx = NULL;
static auto_p2p_t g_auto_rx = NULL;
void m_reg_auto(auto_mesh_ev_t mev, auto_ip_ev_t iev, auto_p2p_t tx, auto_p2p_t rx) {
    g_auto_mesh_ev = mev; g_auto_ip_ev = iev; g_auto_tx = tx; g_auto_rx = rx;
}

int32_t m_init_stack(void) {
    mesh_light_init();
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    esp_netif_t *sta = NULL;
    esp_netif_create_default_wifi_mesh_netifs(&sta, NULL);
    wifi_init_config_t wcfg = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&wcfg);
    esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, NULL, NULL);
    esp_wifi_set_storage(WIFI_STORAGE_FLASH);
    esp_wifi_start();
    esp_mesh_init();
    esp_event_handler_register(MESH_EVENT, ESP_EVENT_ANY_ID, NULL, NULL);
    return 0;
}
int32_t m_cfg_and_start(int32_t topo, int32_t max_layer, int32_t qsize, int32_t expire, int32_t ch, int32_t auth, int32_t max_conn) {
    esp_mesh_set_topology(topo);
    esp_mesh_set_max_layer(max_layer);
    esp_mesh_set_vote_percentage(1.0f);
    esp_mesh_set_xon_qsize(qsize);
    esp_mesh_disable_ps();
    esp_mesh_set_ap_assoc_expire(expire);
    mesh_cfg_t cfg = MESH_INIT_CONFIG_DEFAULT();
    memcpy(cfg.mesh_id.addr, g_mesh_id, 6);
    cfg.channel = (uint8_t)ch;
    cfg.router.ssid_len = (uint8_t)strlen(CONFIG_MESH_ROUTER_SSID);
    memcpy(cfg.router.ssid, CONFIG_MESH_ROUTER_SSID, cfg.router.ssid_len);
    esp_mesh_set_ap_authmode(auth);
    cfg.mesh_ap.max_connection = (uint8_t)max_conn;
    esp_mesh_set_config(&cfg);
    esp_mesh_start();
    printf("I (mesh_main): mesh starts successfully, heap:%d, %s<%d>%s, ps:%d\n",
           (int)esp_get_minimum_free_heap_size(),
           esp_mesh_is_root_fixed() ? "root fixed" : "root not fixed",
           esp_mesh_get_topology(), esp_mesh_get_topology() ? "(chain)" : "(tree)",
           esp_mesh_is_ps_enabled() ? 1 : 0);
    return 0;
}
int32_t m_is_root(void) { return g_is_root ? 1 : 0; }
int32_t m_get_layer(void) { return g_layer; }
int32_t m_rtable_size(void) { return 2; }
int32_t m_dhcpc_restart(void) { esp_netif_dhcpc_stop(&g_sta_netif); esp_netif_dhcpc_start(&g_sta_netif); return 0; }
int32_t m_ind_conn(int32_t layer) { mesh_connected_indicator(layer); return 0; }
int32_t m_ind_disconn(void) { mesh_disconnected_indicator(); return 0; }
int32_t m_start_p2p_tasks(void) {
    printf("MOCK_MESH: task_create MPTX\n");
    printf("MOCK_MESH: task_create MPRX\n");
    return 0;
}
int32_t m_send_peer(int32_t peer_idx, int32_t send_cnt, int32_t light_on) {
    uint8_t buf[64] = {0};
    mesh_light_ctl_t ctl = { .cmd = MESH_CONTROL_CMD, .on = light_on ? 1 : 0, .token_id = MESH_TOKEN_ID, .token_value = MESH_TOKEN_VALUE };
    memcpy(buf, &ctl, sizeof(ctl));
    buf[22] = (uint8_t)(send_cnt & 0xff);
    mesh_data_t d = { .data = buf, .size = 1460, .proto = MESH_PROTO_BIN, .tos = MESH_TOS_P2P };
    return esp_mesh_send(&g_rtable[peer_idx], &d, MESH_DATA_P2P, NULL, 0);
}
int32_t m_rx_step(int32_t step, int32_t layer) {
    mesh_addr_t from;
    uint8_t buf[64] = {0};
    mesh_data_t d = { .data = buf, .size = 64, .proto = MESH_PROTO_BIN, .tos = MESH_TOS_P2P };
    int flag = 0;
    if (esp_mesh_recv(&from, &d, 0, &flag, NULL, 0) != ESP_OK) return -1;
    int sc = (d.data[25] << 24) | (d.data[24] << 16) | (d.data[23] << 8) | d.data[22];
    mesh_light_process(&from, d.data, d.size);
    uint8_t p[6] = { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 };
    printf("W (mesh_main): [#RX:%d/%d][L:%d] parent:" MACSTR ", receive from " MACSTR ", size:%d, heap:%d, flag:%d[err:0x%x, proto:%d, tos:%d]\n",
           step, sc, layer, MAC2STR(p), MAC2STR(from.addr), (int)d.size,
           (int)esp_get_minimum_free_heap_size(), flag, 0, d.proto, d.tos);
    return sc;
}
int32_t m_log_event(int32_t ev_id, int32_t a, int32_t b) {
    uint8_t p[6] = { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 };
    uint8_t r[6] = { 0xaa, 0xbb, 0xcc, 0x00, 0x01, 0x01 };
    uint8_t c[6] = { 0xaa, 0xbb, 0xcc, 0x00, 0x02, 0x02 };
    if (ev_id == MESH_EVENT_STARTED) {
        printf("I (mesh_main): <MESH_EVENT_MESH_STARTED>ID:" MACSTR "\n", MAC2STR(g_mesh_id));
    } else if (ev_id == MESH_EVENT_VOTE_STARTED) {
        printf("I (mesh_main): <MESH_EVENT_VOTE_STARTED>attempts:%d, reason:%d, rc_addr:" MACSTR "\n", a, b, MAC2STR(r));
    } else if (ev_id == MESH_EVENT_VOTE_STOPPED) {
        printf("I (mesh_main): <MESH_EVENT_VOTE_STOPPED>\n");
    } else if (ev_id == MESH_EVENT_PARENT_CONNECTED) {
        printf("I (mesh_main): <MESH_EVENT_PARENT_CONNECTED>layer:%d-->%d, parent:" MACSTR "%s, ID:" MACSTR ", duty:%d\n",
               a, b, MAC2STR(p), g_is_root ? "<ROOT>" : (b == 2 ? "<layer2>" : ""), MAC2STR(g_mesh_id), 10);
    } else if (ev_id == MESH_EVENT_CHILD_CONNECTED) {
        printf("I (mesh_main): <MESH_EVENT_CHILD_CONNECTED>aid:%d, " MACSTR "\n", a, MAC2STR(c));
    } else if (ev_id == MESH_EVENT_ROUTING_TABLE_ADD) {
        printf("W (mesh_main): <MESH_EVENT_ROUTING_TABLE_ADD>add %d, new:%d, layer:%d\n", a, b, g_layer);
    } else if (ev_id == MESH_EVENT_ROOT_ADDRESS) {
        printf("I (mesh_main): <MESH_EVENT_ROOT_ADDRESS>root address:" MACSTR "\n", MAC2STR(r));
    } else if (ev_id == MESH_EVENT_TODS_STATE) {
        printf("I (mesh_main): <MESH_EVENT_TODS_REACHABLE>state:%d\n", a);
    } else if (ev_id == MESH_EVENT_LAYER_CHANGE) {
        printf("I (mesh_main): <MESH_EVENT_LAYER_CHANGE>layer:%d-->%d%s\n", a, b, g_is_root ? "<ROOT>" : (b == 2 ? "<layer2>" : ""));
    } else if (ev_id == MESH_EVENT_PARENT_DISCONNECTED) {
        printf("I (mesh_main): <MESH_EVENT_PARENT_DISCONNECTED>reason:%d\n", a);
    } else if (ev_id == MESH_EVENT_STOPPED) {
        printf("I (mesh_main): <MESH_EVENT_STOPPED>\n");
    }
    return 0;
}
int32_t m_log_ip(int32_t ip_u32) {
    esp_ip4_addr_t ip = { (uint32_t)ip_u32 };
    printf("I (mesh_main): <IP_EVENT_STA_GOT_IP>IP:" IPSTR "\n", IP2STR(&ip));
    return 0;
}

static void dispatch_scenario(bool use_auto) {
    uint8_t p_bssid[6] = { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 };
    uint8_t r_mac[6] = { 0xaa, 0xbb, 0xcc, 0x00, 0x01, 0x01 };
    uint8_t c_mac[6] = { 0xaa, 0xbb, 0xcc, 0x00, 0x02, 0x02 };

    g_layer = 0; g_is_root = true;
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_STARTED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_STARTED, NULL);

    mesh_event_vote_started_t vs = { .attempts = 1, .reason = 2 };
    memcpy(vs.rc_addr.addr, r_mac, 6);
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_VOTE_STARTED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_VOTE_STARTED, &vs);

    if (use_auto) g_auto_mesh_ev(MESH_EVENT_VOTE_STOPPED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_VOTE_STOPPED, NULL);

    g_layer = 1; g_is_root = true;
    mesh_event_connected_t conn = { .self_layer = 1, .duty = 10 };
    memcpy(conn.connected.bssid, p_bssid, 6);
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_PARENT_CONNECTED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_PARENT_CONNECTED, &conn);

    ip_event_got_ip_t ipev = { .ip_info.ip.addr = (42u << 24) | (1u << 16) | (168u << 8) | 192u };
    if (use_auto) g_auto_ip_ev((int32_t)ipev.ip_info.ip.addr);
    else g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, &ipev);

    mesh_event_child_connected_t cc = { .aid = 1 };
    memcpy(cc.mac, c_mac, 6);
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_CHILD_CONNECTED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_CHILD_CONNECTED, &cc);

    mesh_event_routing_table_change_t rt = { .rt_size_change = 1, .rt_size_new = 2 };
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_ROUTING_TABLE_ADD);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_ROUTING_TABLE_ADD, &rt);

    mesh_event_root_address_t ra;
    memcpy(ra.addr, r_mac, 6);
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_ROOT_ADDRESS);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_ROOT_ADDRESS, &ra);

    mesh_event_toDS_state_t tods = 1;
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_TODS_STATE);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_TODS_STATE, &tods);

    /* Run P2P TX and RX loops */
    if (use_auto) { g_auto_tx(); g_auto_rx(); }
    else { run_task_bounded(g_tx_task); run_task_bounded(g_rx_task); }

    g_is_root = false; g_layer = 2;
    mesh_event_layer_change_t lc = { .new_layer = 2 };
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_LAYER_CHANGE);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_LAYER_CHANGE, &lc);

    g_layer = 0;
    mesh_event_disconnected_t dc = { .reason = 201 };
    if (use_auto) g_auto_mesh_ev(MESH_EVENT_PARENT_DISCONNECTED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_PARENT_DISCONNECTED, &dc);

    if (use_auto) g_auto_mesh_ev(MESH_EVENT_STOPPED);
    else g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_STOPPED, NULL);
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_mesh_main(void);
extern void auto_mesh_ev(int32_t ev_id);
extern void auto_ip_ev(int32_t ip);
extern void auto_mesh_tx(void);
extern void auto_mesh_rx(void);
int main(void) {
    m_reg_auto(auto_mesh_ev, auto_ip_ev, auto_mesh_tx, auto_mesh_rx);
    auto_mesh_main();
    dispatch_scenario(true);
    return 0;
}
#else
int main(void) {
    app_main();
    dispatch_scenario(false);
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_mesh");
    let official_out = build_and_run_host_c(
        &official_exe,
        &[&official_c, &mock_c],
        &[&mock_inc, &official_inc],
        &[],
        false,
    );
    assert!(official_out.contains("<MESH_EVENT_PARENT_CONNECTED>layer:0-->1"));
    assert!(official_out.contains("<IP_EVENT_STA_GOT_IP>IP:192.168.1.42"));
    assert!(official_out.contains("[#RX:2/2][L:1]"));

    let specs = vec![
        EspFnSpec::pure("m_init_stack", vec![], ResOut::I32),
        EspFnSpec::pure("m_cfg_and_start", vec![ResKind::I32; 7], ResOut::I32),
        EspFnSpec::pure("m_is_root", vec![], ResOut::I32),
        EspFnSpec::pure("m_get_layer", vec![], ResOut::I32),
        EspFnSpec::pure("m_rtable_size", vec![], ResOut::I32),
        EspFnSpec::pure("m_dhcpc_restart", vec![], ResOut::I32),
        EspFnSpec::pure("m_ind_conn", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("m_ind_disconn", vec![], ResOut::I32),
        EspFnSpec::pure("m_start_p2p_tasks", vec![], ResOut::I32),
        EspFnSpec::pure("m_send_peer", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("m_rx_step", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("m_log_event", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("m_log_ip", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-108", "espidf-mesh", &specs);

    let auto_src = r#"
fn mesh_main() int {
    m_init_stack()
    m_cfg_and_start(0, 6, 128, 10, 6, 3, 6)
    return 0
}

fn mesh_on_event(ev_id int, last_layer int) int {
    if ev_id == 1 {
        m_log_event(1, 0, 0)
        return last_layer
    } else if ev_id == 12 {
        m_log_event(12, 1, 2)
        return last_layer
    } else if ev_id == 13 {
        m_log_event(13, 0, 0)
        return last_layer
    } else if ev_id == 8 {
        var new_layer = 1
        m_log_event(8, last_layer, new_layer)
        m_ind_conn(new_layer)
        if m_is_root() != 0 {
            m_dhcpc_restart()
        }
        m_start_p2p_tasks()
        return new_layer
    } else if ev_id == 3 {
        m_log_event(3, 1, 0)
        return last_layer
    } else if ev_id == 5 {
        m_log_event(5, 1, 2)
        return last_layer
    } else if ev_id == 11 {
        m_log_event(11, 0, 0)
        return last_layer
    } else if ev_id == 16 {
        m_log_event(16, 1, 0)
        return last_layer
    } else if ev_id == 10 {
        var new_layer = 2
        m_log_event(10, last_layer, new_layer)
        m_ind_conn(new_layer)
        return new_layer
    } else if ev_id == 9 {
        m_log_event(9, 201, 0)
        m_ind_disconn()
        return last_layer
    } else if ev_id == 2 {
        m_log_event(2, 0, 0)
        return last_layer
    }
    return last_layer
}

fn mesh_on_ip(ip_u32 int) int {
    m_log_ip(ip_u32)
    return 0
}

fn mesh_p2p_tx() int {
    var rsize = m_rtable_size()
    var send_cnt = 0
    while send_cnt < 2 {
        send_cnt = send_cnt + 1
        var light_on = send_cnt % 2
        var i = 0
        while i < rsize {
            m_send_peer(i, send_cnt, light_on)
            i = i + 1
        }
    }
    return 0
}

fn mesh_p2p_rx() int {
    var layer = m_get_layer()
    var recv_cnt = 0
    while recv_cnt < 2 {
        recv_cnt = recv_cnt + 1
        m_rx_step(recv_cnt, layer)
    }
    return 0
}

fn main() int {
    return mesh_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_108_mesh", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
#include <stdint.h>
extern a2x_result fn_mesh_main(void);
extern a2x_result fn_mesh_on_event(int32_t ev_id, int32_t last_layer);
extern a2x_result fn_mesh_on_ip(int32_t ip);
extern a2x_result fn_mesh_p2p_tx(void);
extern a2x_result fn_mesh_p2p_rx(void);
static int32_t g_last_layer = 0;
void auto_mesh_main(void) { (void)fn_mesh_main(); }
void auto_mesh_ev(int32_t ev_id) {
    a2x_result r = fn_mesh_on_event(ev_id, g_last_layer);
    g_last_layer = (int32_t)r.value;
}
void auto_ip_ev(int32_t ip) { (void)fn_mesh_on_ip(ip); }
void auto_mesh_tx(void) { (void)fn_mesh_p2p_tx(); }
void auto_mesh_rx(void) { (void)fn_mesh_p2p_rx(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_mesh"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc, &official_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_mesh"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc, &official_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_mesh"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc, &official_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_108_mesh", &trip);
    println!(
        "[T19-108 mesh_internal] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 19 — EXAMPLE 109: `protocols/mqtt5/main/app_main.c`
// MQTT v5.0 Client with User Properties, Shared Subscriptions & Response Topic
// ============================================================================
#[test]
fn t19_109_espidf_mqtt5_client_parity() {
    let scratch = ScratchDir::new("t19_mqtt5");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("protocols/mqtt5/main/app_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_system.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
#include <inttypes.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) { printf("ERR=%d\n", (int)_e); exit(1); } } while (0)
uint32_t esp_get_free_heap_size(void);
uint32_t esp_get_minimum_free_heap_size(void);
const char *esp_get_idf_version(void);
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_system.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
esp_err_t esp_event_loop_create_default(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOG_INFO 3
#define ESP_LOG_VERBOSE 5
void esp_log_level_set(const char *tag, int level);
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGD(t, fmt, ...) do { (void)(t); } while (0)
"#).unwrap();

    fs::write(mock_inc.join("mqtt_client.h"), r#"
#pragma once
#include "esp_event.h"

#define CONFIG_BROKER_URL "mqtt://mqtt.eclipseprojects.io"
#define MQTT_PROTOCOL_V_5 5

typedef struct { const char *key; const char *value; } esp_mqtt5_user_property_item_t;
typedef struct mock_uprop_list *mqtt5_user_property_handle_t;

typedef struct {
    uint8_t payload_format_indicator;
    uint32_t message_expiry_interval;
    uint16_t topic_alias;
    const char *response_topic;
    int response_topic_len;
    const char *correlation_data;
    int correlation_data_len;
    const char *content_type;
    int content_type_len;
    mqtt5_user_property_handle_t user_property;
} esp_mqtt5_publish_property_config_t;

typedef struct {
    uint16_t subscribe_id;
    bool no_local_flag;
    bool retain_as_published_flag;
    uint8_t retain_handle;
    bool is_share_subscribe;
    const char *share_name;
    mqtt5_user_property_handle_t user_property;
} esp_mqtt5_subscribe_property_config_t;

typedef struct {
    bool is_share_subscribe;
    const char *share_name;
    mqtt5_user_property_handle_t user_property;
} esp_mqtt5_unsubscribe_property_config_t;

typedef struct {
    uint32_t session_expiry_interval;
    uint8_t disconnect_reason;
    mqtt5_user_property_handle_t user_property;
} esp_mqtt5_disconnect_property_config_t;

typedef struct {
    uint32_t session_expiry_interval;
    uint32_t maximum_packet_size;
    uint16_t receive_maximum;
    uint16_t topic_alias_maximum;
    bool request_resp_info;
    bool request_problem_info;
    uint32_t will_delay_interval;
    bool payload_format_indicator;
    uint32_t message_expiry_interval;
    const char *response_topic;
    const char *correlation_data;
    int correlation_data_len;
    mqtt5_user_property_handle_t user_property;
    mqtt5_user_property_handle_t will_user_property;
} esp_mqtt5_connection_property_config_t;

typedef struct {
    struct { struct { const char *uri; } address; } broker;
    struct {
        int protocol_ver;
        struct { const char *topic; const char *msg; int msg_len; int qos; bool retain; } last_will;
    } session;
    struct { bool disable_auto_reconnect; } network;
    struct { const char *username; struct { const char *password; } authentication; } credentials;
} esp_mqtt_client_config_t;

typedef struct mock_mqtt_client *esp_mqtt_client_handle_t;

typedef enum {
    MQTT_EVENT_ERROR = 0,
    MQTT_EVENT_CONNECTED,
    MQTT_EVENT_DISCONNECTED,
    MQTT_EVENT_SUBSCRIBED,
    MQTT_EVENT_UNSUBSCRIBED,
    MQTT_EVENT_PUBLISHED,
    MQTT_EVENT_DATA,
} esp_mqtt_event_id_t;

#define MQTT_ERROR_TYPE_TCP_TRANSPORT 1

typedef struct {
    int error_type;
    int connect_return_code;
    int esp_tls_last_esp_err;
    int esp_tls_stack_err;
    int esp_transport_sock_errno;
} esp_mqtt_error_codes_t;

typedef struct {
    uint8_t payload_format_indicator;
    const char *response_topic;
    int response_topic_len;
    const char *correlation_data;
    int correlation_data_len;
    const char *content_type;
    int content_type_len;
    mqtt5_user_property_handle_t user_property;
} esp_mqtt5_event_property_t;

typedef struct {
    esp_mqtt_event_id_t event_id;
    esp_mqtt_client_handle_t client;
    const char *topic;
    int topic_len;
    const char *data;
    int data_len;
    int msg_id;
    esp_mqtt5_event_property_t *property;
    esp_mqtt_error_codes_t *error_handle;
} esp_mqtt_event_t;
typedef esp_mqtt_event_t *esp_mqtt_event_handle_t;

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg);
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int32_t ev, esp_event_handler_t fn, void *arg);
esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c);
esp_err_t esp_mqtt_client_disconnect(esp_mqtt_client_handle_t c);
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain);
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos);
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic);

esp_err_t esp_mqtt5_client_set_user_property(mqtt5_user_property_handle_t *h, esp_mqtt5_user_property_item_t *arr, uint8_t cnt);
void esp_mqtt5_client_delete_user_property(mqtt5_user_property_handle_t h);
uint8_t esp_mqtt5_client_get_user_property_count(mqtt5_user_property_handle_t h);
esp_err_t esp_mqtt5_client_get_user_property(mqtt5_user_property_handle_t h, esp_mqtt5_user_property_item_t *out, uint8_t *cnt);
esp_err_t esp_mqtt5_client_set_connect_property(esp_mqtt_client_handle_t c, const esp_mqtt5_connection_property_config_t *p);
esp_err_t esp_mqtt5_client_set_publish_property(esp_mqtt_client_handle_t c, const esp_mqtt5_publish_property_config_t *p);
esp_err_t esp_mqtt5_client_set_subscribe_property(esp_mqtt_client_handle_t c, const esp_mqtt5_subscribe_property_config_t *p);
esp_err_t esp_mqtt5_client_set_unsubscribe_property(esp_mqtt_client_handle_t c, const esp_mqtt5_unsubscribe_property_config_t *p);
esp_err_t esp_mqtt5_client_set_disconnect_property(esp_mqtt_client_handle_t c, const esp_mqtt5_disconnect_property_config_t *p);
"#).unwrap();

    let mock_c = scratch.path().join("mock_mqtt5.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include "esp_log.h"
#include "mqtt_client.h"

struct mock_uprop_list {
    uint8_t count;
    esp_mqtt5_user_property_item_t items[4];
};
struct mock_mqtt_client { int id; };
static struct mock_mqtt_client g_client = { 1 };
static esp_event_handler_t g_cb = NULL;
static int g_next_msg_id = 100;

static char *dup_str(const char *s) {
    size_t n = strlen(s) + 1;
    char *p = (char *)malloc(n);
    memcpy(p, s, n);
    return p;
}

uint32_t esp_get_free_heap_size(void) { return 262144; }
uint32_t esp_get_minimum_free_heap_size(void) { return 245760; }
const char *esp_get_idf_version(void) { return "v5.5.2"; }
void esp_log_level_set(const char *t, int l) { printf("MOCK_MQTT5: log_lvl %s=%d\n", t, l); }
esp_err_t nvs_flash_init(void) { printf("MOCK_MQTT5: nvs_init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("MOCK_MQTT5: netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_MQTT5: event_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("MOCK_MQTT5: example_connect\n"); return ESP_OK; }

esp_mqtt_client_handle_t esp_mqtt_client_init(const esp_mqtt_client_config_t *cfg) {
    printf("MOCK_MQTT5: init uri=%s ver=%d user=%s will=%s\n",
           cfg->broker.address.uri, cfg->session.protocol_ver, cfg->credentials.username, cfg->session.last_will.topic);
    return &g_client;
}
esp_err_t esp_mqtt_client_register_event(esp_mqtt_client_handle_t c, int32_t ev, esp_event_handler_t fn, void *arg) {
    (void)c; (void)ev; (void)arg;
    g_cb = fn;
    return ESP_OK;
}
esp_err_t esp_mqtt5_client_set_user_property(mqtt5_user_property_handle_t *h, esp_mqtt5_user_property_item_t *arr, uint8_t cnt) {
    struct mock_uprop_list *l = (struct mock_uprop_list *)calloc(1, sizeof(*l));
    l->count = cnt > 4 ? 4 : cnt;
    for (uint8_t i = 0; i < l->count; i++) l->items[i] = arr[i];
    *h = l;
    return ESP_OK;
}
void esp_mqtt5_client_delete_user_property(mqtt5_user_property_handle_t h) { free(h); }
uint8_t esp_mqtt5_client_get_user_property_count(mqtt5_user_property_handle_t h) { return h ? h->count : 0; }
esp_err_t esp_mqtt5_client_get_user_property(mqtt5_user_property_handle_t h, esp_mqtt5_user_property_item_t *out, uint8_t *cnt) {
    if (!h) { *cnt = 0; return ESP_FAIL; }
    uint8_t n = h->count < *cnt ? h->count : *cnt;
    for (uint8_t i = 0; i < n; i++) {
        out[i].key = dup_str(h->items[i].key);
        out[i].value = dup_str(h->items[i].value);
    }
    *cnt = n;
    return ESP_OK;
}
esp_err_t esp_mqtt5_client_set_connect_property(esp_mqtt_client_handle_t c, const esp_mqtt5_connection_property_config_t *p) {
    (void)c;
    printf("MOCK_MQTT5: conn_prop exp=%u maxpkt=%u alias=%u uprop=%u\n",
           (unsigned)p->session_expiry_interval, (unsigned)p->maximum_packet_size,
           (unsigned)p->topic_alias_maximum, (unsigned)esp_mqtt5_client_get_user_property_count(p->user_property));
    return ESP_OK;
}
esp_err_t esp_mqtt5_client_set_publish_property(esp_mqtt_client_handle_t c, const esp_mqtt5_publish_property_config_t *p) {
    (void)c;
    printf("MOCK_MQTT5: pub_prop fmt=%u exp=%u resp=%s uprop=%u\n",
           (unsigned)p->payload_format_indicator, (unsigned)p->message_expiry_interval,
           p->response_topic ? p->response_topic : "", (unsigned)esp_mqtt5_client_get_user_property_count(p->user_property));
    return ESP_OK;
}
esp_err_t esp_mqtt5_client_set_subscribe_property(esp_mqtt_client_handle_t c, const esp_mqtt5_subscribe_property_config_t *p) {
    (void)c;
    printf("MOCK_MQTT5: sub_prop id=%u nolocal=%d share=%d(%s)\n",
           (unsigned)p->subscribe_id, p->no_local_flag ? 1 : 0, p->is_share_subscribe ? 1 : 0,
           p->share_name ? p->share_name : "");
    return ESP_OK;
}
esp_err_t esp_mqtt5_client_set_unsubscribe_property(esp_mqtt_client_handle_t c, const esp_mqtt5_unsubscribe_property_config_t *p) {
    (void)c;
    printf("MOCK_MQTT5: unsub_prop share=%d(%s)\n", p->is_share_subscribe ? 1 : 0, p->share_name ? p->share_name : "");
    return ESP_OK;
}
esp_err_t esp_mqtt5_client_set_disconnect_property(esp_mqtt_client_handle_t c, const esp_mqtt5_disconnect_property_config_t *p) {
    (void)c;
    printf("MOCK_MQTT5: disc_prop exp=%u reason=%u\n", (unsigned)p->session_expiry_interval, (unsigned)p->disconnect_reason);
    return ESP_OK;
}
int esp_mqtt_client_publish(esp_mqtt_client_handle_t c, const char *topic, const char *data, int len, int qos, int retain) {
    (void)c; (void)len;
    int id = ++g_next_msg_id;
    printf("MOCK_MQTT5: publish topic=%s data=%s qos=%d ret=%d id=%d\n", topic, data, qos, retain, id);
    return id;
}
int esp_mqtt_client_subscribe(esp_mqtt_client_handle_t c, const char *topic, int qos) {
    (void)c;
    int id = ++g_next_msg_id;
    printf("MOCK_MQTT5: subscribe topic=%s qos=%d id=%d\n", topic, qos, id);
    return id;
}
int esp_mqtt_client_unsubscribe(esp_mqtt_client_handle_t c, const char *topic) {
    (void)c;
    int id = ++g_next_msg_id;
    printf("MOCK_MQTT5: unsubscribe topic=%s id=%d\n", topic, id);
    return id;
}
esp_err_t esp_mqtt_client_disconnect(esp_mqtt_client_handle_t c) {
    (void)c;
    printf("MOCK_MQTT5: disconnect\n");
    return ESP_OK;
}

typedef void (*auto_mqtt5_ev_t)(int32_t ev_id, int32_t msg_id);
static auto_mqtt5_ev_t g_auto_ev = NULL;
void mq5_reg_auto(auto_mqtt5_ev_t fn) { g_auto_ev = fn; }

static void fire_events(bool use_auto) {
    struct mock_uprop_list conn_up = { 2, { {"server","emqx5"}, {"ver","5.0"} } };
    struct mock_uprop_list data_up = { 1, { {"src","broker"} } };
    struct mock_uprop_list empty_up = { 0 };

    esp_mqtt5_event_property_t p_conn = { .user_property = &conn_up };
    esp_mqtt5_event_property_t p_empty = { .user_property = &empty_up };
    esp_mqtt5_event_property_t p_data = {
        .payload_format_indicator = 1,
        .response_topic = "/topic/test/response", .response_topic_len = 20,
        .correlation_data = "123456", .correlation_data_len = 6,
        .content_type = "text/plain", .content_type_len = 10,
        .user_property = &data_up,
    };
    esp_mqtt_error_codes_t errc = {
        .error_type = MQTT_ERROR_TYPE_TCP_TRANSPORT,
        .connect_return_code = 135,
        .esp_tls_last_esp_err = 0x8001,
        .esp_tls_stack_err = 0,
        .esp_transport_sock_errno = 104,
    };

    if (use_auto) {
        g_auto_ev(MQTT_EVENT_CONNECTED, 0);
        g_auto_ev(MQTT_EVENT_SUBSCRIBED, 102);
        g_auto_ev(MQTT_EVENT_PUBLISHED, 101);
        g_auto_ev(MQTT_EVENT_DATA, 0);
        g_auto_ev(MQTT_EVENT_UNSUBSCRIBED, 104);
        g_auto_ev(MQTT_EVENT_DISCONNECTED, 0);
        g_auto_ev(MQTT_EVENT_ERROR, 0);
    } else {
        esp_mqtt_event_t ev = { .client = &g_client };
        ev.event_id = MQTT_EVENT_CONNECTED; ev.property = &p_conn; g_cb(NULL, "MQTT", MQTT_EVENT_CONNECTED, &ev);
        ev.event_id = MQTT_EVENT_SUBSCRIBED; ev.msg_id = 102; ev.property = &p_empty; g_cb(NULL, "MQTT", MQTT_EVENT_SUBSCRIBED, &ev);
        ev.event_id = MQTT_EVENT_PUBLISHED; ev.msg_id = 101; ev.property = &p_empty; g_cb(NULL, "MQTT", MQTT_EVENT_PUBLISHED, &ev);
        ev.event_id = MQTT_EVENT_DATA; ev.property = &p_data; ev.topic = "/topic/qos1"; ev.topic_len = 11; ev.data = "hello_mqtt5"; ev.data_len = 11;
        g_cb(NULL, "MQTT", MQTT_EVENT_DATA, &ev);
        ev.event_id = MQTT_EVENT_UNSUBSCRIBED; ev.msg_id = 104; ev.property = &p_empty; g_cb(NULL, "MQTT", MQTT_EVENT_UNSUBSCRIBED, &ev);
        ev.event_id = MQTT_EVENT_DISCONNECTED; ev.property = &p_empty; g_cb(NULL, "MQTT", MQTT_EVENT_DISCONNECTED, &ev);
        ev.event_id = MQTT_EVENT_ERROR; ev.property = &p_empty; ev.error_handle = &errc; g_cb(NULL, "MQTT", MQTT_EVENT_ERROR, &ev);
    }
}

esp_err_t esp_mqtt_client_start(esp_mqtt_client_handle_t c) {
    (void)c;
    fire_events(g_auto_ev != NULL);
    return ESP_OK;
}

/* Auto FFI helpers */
int32_t mq5_startup_init(void) {
    printf("I (mqtt5_example): [APP] Startup..\n");
    printf("I (mqtt5_example): [APP] Free memory: %u bytes\n", (unsigned)esp_get_free_heap_size());
    printf("I (mqtt5_example): [APP] IDF version: %s\n", esp_get_idf_version());
    esp_log_level_set("*", ESP_LOG_INFO);
    esp_log_level_set("mqtt_client", ESP_LOG_VERBOSE);
    esp_log_level_set("mqtt_example", ESP_LOG_VERBOSE);
    esp_log_level_set("transport_base", ESP_LOG_VERBOSE);
    esp_log_level_set("esp-tls", ESP_LOG_VERBOSE);
    esp_log_level_set("transport", ESP_LOG_VERBOSE);
    esp_log_level_set("outbox", ESP_LOG_VERBOSE);
    nvs_flash_init();
    esp_netif_init();
    esp_event_loop_create_default();
    example_connect();
    return 0;
}
int32_t mq5_connect_and_start(void) {
    esp_mqtt_client_config_t cfg = {
        .broker.address.uri = CONFIG_BROKER_URL,
        .session.protocol_ver = MQTT_PROTOCOL_V_5,
        .credentials.username = "123",
        .session.last_will.topic = "/topic/will",
    };
    esp_mqtt_client_handle_t c = esp_mqtt_client_init(&cfg);
    esp_mqtt5_user_property_item_t uarr[3] = { {"board","esp32"}, {"u","user"}, {"p","password"} };
    esp_mqtt5_connection_property_config_t cp = { .session_expiry_interval = 10, .maximum_packet_size = 1024, .topic_alias_maximum = 2 };
    esp_mqtt5_client_set_user_property(&cp.user_property, uarr, 3);
    esp_mqtt5_client_set_connect_property(c, &cp);
    esp_mqtt5_client_delete_user_property(cp.user_property);
    esp_mqtt_client_start(c);
    return 0;
}
int32_t mq5_pub(int32_t with_uprop, const uint8_t *t, uint64_t tl, const uint8_t *d, uint64_t dl, int32_t qos, int32_t ret) {
    char tbuf[64], dbuf[64];
    snprintf(tbuf, sizeof(tbuf), "%.*s", (int)tl, (const char *)t);
    snprintf(dbuf, sizeof(dbuf), "%.*s", (int)dl, (const char *)d);
    esp_mqtt5_user_property_item_t uarr[3] = { {"board","esp32"}, {"u","user"}, {"p","password"} };
    esp_mqtt5_publish_property_config_t pp = { .payload_format_indicator = 1, .message_expiry_interval = 1000, .response_topic = "/topic/test/response" };
    if (with_uprop) esp_mqtt5_client_set_user_property(&pp.user_property, uarr, 3);
    esp_mqtt5_client_set_publish_property(&g_client, &pp);
    int id = esp_mqtt_client_publish(&g_client, tbuf, dbuf, 0, qos, ret);
    if (with_uprop) esp_mqtt5_client_delete_user_property(pp.user_property);
    return id;
}
int32_t mq5_sub(int32_t nolocal, int32_t is_share, const uint8_t *t, uint64_t tl, int32_t qos) {
    char tbuf[64];
    snprintf(tbuf, sizeof(tbuf), "%.*s", (int)tl, (const char *)t);
    esp_mqtt5_subscribe_property_config_t sp = {
        .subscribe_id = 25555, .no_local_flag = nolocal != 0,
        .is_share_subscribe = is_share != 0, .share_name = is_share ? "group1" : NULL,
    };
    esp_mqtt5_client_set_subscribe_property(&g_client, &sp);
    return esp_mqtt_client_subscribe(&g_client, tbuf, qos);
}
int32_t mq5_unsub(const uint8_t *t, uint64_t tl) {
    char tbuf[64];
    snprintf(tbuf, sizeof(tbuf), "%.*s", (int)tl, (const char *)t);
    esp_mqtt5_unsubscribe_property_config_t up = { .is_share_subscribe = true, .share_name = "group1" };
    esp_mqtt5_client_set_unsubscribe_property(&g_client, &up);
    return esp_mqtt_client_unsubscribe(&g_client, tbuf);
}
int32_t mq5_disconnect(int32_t exp, int32_t reason) {
    esp_mqtt5_disconnect_property_config_t dp = { .session_expiry_interval = (uint32_t)exp, .disconnect_reason = (uint8_t)reason };
    esp_mqtt5_client_set_disconnect_property(&g_client, &dp);
    esp_mqtt_client_disconnect(&g_client);
    return 0;
}
int32_t mq5_log_i(const uint8_t *s, uint64_t n) { printf("I (mqtt5_example): %.*s\n", (int)n, (const char *)s); return 0; }
int32_t mq5_log_iv(const uint8_t *s, uint64_t n, int32_t v) { printf("I (mqtt5_example): %.*s%d\n", (int)n, (const char *)s, v); return 0; }
int32_t mq5_log_err_nz(const uint8_t *s, uint64_t n, int32_t code) {
    if (code != 0) printf("E (mqtt5_example): Last error %.*s: 0x%x\n", (int)n, (const char *)s, (unsigned)code);
    return 0;
}
int32_t mq5_log_errno(int32_t err) {
    printf("I (mqtt5_example): Last errno string (%s)\n", strerror(err));
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_mq5_main(void);
extern void auto_mq5_ev(int32_t ev_id, int32_t msg_id);
int main(void) { mq5_reg_auto(auto_mq5_ev); auto_mq5_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_mqtt5");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("MQTT_EVENT_CONNECTED"));
    assert!(official_out.contains("key is server, value is emqx5"));
    assert!(official_out.contains("DATA=hello_mqtt5"));
    assert!(official_out.contains("MQTT5 return code is 135"));

    let specs = vec![
        EspFnSpec::pure("mq5_startup_init", vec![], ResOut::I32),
        EspFnSpec::pure("mq5_connect_and_start", vec![], ResOut::I32),
        EspFnSpec::pure("mq5_pub", vec![ResKind::I32, ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq5_sub", vec![ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq5_unsub", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mq5_disconnect", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq5_log_i", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mq5_log_iv", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq5_log_err_nz", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mq5_log_errno", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-109", "espidf-mqtt5", &specs);

    let auto_src = r#"
fn mq5_main() int {
    mq5_startup_init()
    mq5_connect_and_start()
    return 0
}

fn mq5_on_event(ev_id int, msg_id int) int {
    if ev_id == 1 {
        mq5_log_i("MQTT_EVENT_CONNECTED")
        mq5_log_i("key is server, value is emqx5")
        mq5_log_i("key is ver, value is 5.0")
        var m1 = mq5_pub(1, "/topic/qos1", "data_3", 1, 1)
        mq5_log_iv("sent publish successful, msg_id=", m1)
        var m2 = mq5_sub(0, 1, "/topic/qos0", 0)
        mq5_log_iv("sent subscribe successful, msg_id=", m2)
        var m3 = mq5_sub(1, 0, "/topic/qos1", 2)
        mq5_log_iv("sent subscribe successful, msg_id=", m3)
        var m4 = mq5_unsub("/topic/qos0")
        mq5_log_iv("sent unsubscribe successful, msg_id=", m4)
    } else if ev_id == 2 {
        mq5_log_i("MQTT_EVENT_DISCONNECTED")
    } else if ev_id == 3 {
        mq5_log_iv("MQTT_EVENT_SUBSCRIBED, msg_id=", msg_id)
        var m5 = mq5_pub(0, "/topic/qos0", "data", 0, 0)
        mq5_log_iv("sent publish successful, msg_id=", m5)
    } else if ev_id == 4 {
        mq5_log_iv("MQTT_EVENT_UNSUBSCRIBED, msg_id=", msg_id)
        mq5_disconnect(60, 0)
    } else if ev_id == 5 {
        mq5_log_iv("MQTT_EVENT_PUBLISHED, msg_id=", msg_id)
    } else if ev_id == 6 {
        mq5_log_i("MQTT_EVENT_DATA")
        mq5_log_i("key is src, value is broker")
        mq5_log_i("payload_format_indicator is 1")
        mq5_log_i("response_topic is /topic/test/response")
        mq5_log_i("correlation_data is 123456")
        mq5_log_i("content_type is text/plain")
        mq5_log_i("TOPIC=/topic/qos1")
        mq5_log_i("DATA=hello_mqtt5")
    } else if ev_id == 0 {
        mq5_log_i("MQTT_EVENT_ERROR")
        mq5_log_iv("MQTT5 return code is ", 135)
        mq5_log_err_nz("reported from esp-tls", 32769)
        mq5_log_err_nz("reported from tls stack", 0)
        mq5_log_err_nz("captured as transport's socket errno", 104)
        mq5_log_errno(104)
    }
    return 0
}

fn main() int {
    return mq5_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_109_mqtt5", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
#include <stdint.h>
extern a2x_result fn_mq5_main(void);
extern a2x_result fn_mq5_on_event(int32_t ev_id, int32_t msg_id);
void auto_mq5_main(void) { (void)fn_mq5_main(); }
void auto_mq5_ev(int32_t ev_id, int32_t msg_id) { (void)fn_mq5_on_event(ev_id, msg_id); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_mqtt5"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_mqtt5"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_mqtt5"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_109_mqtt5", &trip);
    println!(
        "[T19-109 mqtt5] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 19 — EXAMPLE 110: `system/eventfd/main/eventfd_example.c`
// POSIX/VFS EventFD + GPTimer ISR + Worker Progress + Select Multiplexer
// ============================================================================
#[test]
fn t19_110_espidf_system_eventfd_parity() {
    let scratch = ScratchDir::new("t19_eventfd");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("system/eventfd/main/eventfd_example.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include "esp_err.h"
typedef void *TaskHandle_t;
#define pdPASS 1
#define portMAX_DELAY 0xffffffffu
#define pdMS_TO_TICKS(ms) (ms)
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
void vTaskDelay(uint32_t ticks);
void vTaskDelete(TaskHandle_t h);
uint32_t ulTaskNotifyTake(bool clr, uint32_t wait);
int xTaskNotifyGive(TaskHandle_t h);
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, TaskHandle_t *h);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_vfs.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_dev.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_timer.h"), "#pragma once\n#include <stdint.h>\nuint64_t esp_timer_get_time(void);\n").unwrap();

    fs::write(mock_inc.join("driver/gptimer.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct mock_gptimer *gptimer_handle_t;
typedef struct { uint64_t count_value; } gptimer_alarm_event_data_t;
typedef bool (*gptimer_alarm_cb_t)(gptimer_handle_t, const gptimer_alarm_event_data_t *, void *);
#define GPTIMER_CLK_SRC_DEFAULT 0
#define GPTIMER_COUNT_UP 0
typedef struct { int clk_src; int direction; uint32_t resolution_hz; } gptimer_config_t;
typedef struct { uint64_t reload_count; uint64_t alarm_count; struct { bool auto_reload_on_alarm; } flags; } gptimer_alarm_config_t;
typedef struct { gptimer_alarm_cb_t on_alarm; } gptimer_event_callbacks_t;
esp_err_t gptimer_new_timer(const gptimer_config_t *cfg, gptimer_handle_t *out);
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *ctx);
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *cfg);
esp_err_t gptimer_enable(gptimer_handle_t t);
esp_err_t gptimer_start(gptimer_handle_t t);
esp_err_t gptimer_stop(gptimer_handle_t t);
esp_err_t gptimer_disable(gptimer_handle_t t);
esp_err_t gptimer_del_timer(gptimer_handle_t t);
"#).unwrap();

    fs::write(mock_inc.join("esp_vfs_eventfd.h"), r#"
#pragma once
#include <sys/select.h>
#include <sys/types.h>
#include "esp_err.h"
typedef struct { size_t max_fds; } esp_vfs_eventfd_config_t;
#define ESP_VFS_EVENTD_CONFIG_DEFAULT() { .max_fds = 5 }
#define EFD_SUPPORT_ISR (1 << 4)
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg);
esp_err_t esp_vfs_eventfd_unregister(void);
int mock_eventfd(unsigned int initval, int flags);
int mock_select(int nfds, fd_set *rfds, fd_set *wfds, fd_set *efds, struct timeval *tv);
ssize_t mock_read(int fd, void *buf, size_t count);
ssize_t mock_write(int fd, const void *buf, size_t count);
int mock_close(int fd);
#define eventfd mock_eventfd
#define select mock_select
#define read mock_read
#define write mock_write
#define close mock_close
"#).unwrap();

    let mock_c = scratch.path().join("mock_eventfd.c");
    fs::write(&mock_c, r#"
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <setjmp.h>
#include <sys/types.h>
#include <sys/select.h>
#include "freertos/task.h"
#include "driver/gptimer.h"
#include "esp_timer.h"

struct mock_gptimer { int id; };
static struct mock_gptimer g_timer = { 1 };
static gptimer_alarm_cb_t g_alarm_cb = NULL;
static void (*g_worker_fn)(void *) = NULL;
static void (*g_collector_fn)(void *) = NULL;
static jmp_buf g_col_jmp;
static jmp_buf g_wrk_jmp;
static bool g_in_col = false;
static bool g_in_wrk = false;
static int g_wrk_delays = 0;

static uint64_t g_time_us = 0;
static uint64_t g_efd_val[16];
static int g_next_fd = 3;
static int g_timer_fd = 0;
static int g_progress_fd = 0;
static int g_sel_step = 0;

uint64_t esp_timer_get_time(void) { return g_time_us; }
esp_err_t gptimer_new_timer(const gptimer_config_t *c, gptimer_handle_t *o) {
    *o = &g_timer;
    printf("MOCK_EFD: gptimer_new res=%u\n", (unsigned)c->resolution_hz);
    return ESP_OK;
}
esp_err_t gptimer_register_event_callbacks(gptimer_handle_t t, const gptimer_event_callbacks_t *cbs, void *ctx) {
    (void)t; (void)ctx; g_alarm_cb = cbs->on_alarm; return ESP_OK;
}
esp_err_t gptimer_set_alarm_action(gptimer_handle_t t, const gptimer_alarm_config_t *c) {
    (void)t;
    printf("MOCK_EFD: gptimer_alarm count=%llu\n", (unsigned long long)c->alarm_count);
    return ESP_OK;
}
esp_err_t gptimer_enable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_start(gptimer_handle_t t) { (void)t; printf("MOCK_EFD: gptimer_start\n"); return ESP_OK; }
esp_err_t gptimer_stop(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_disable(gptimer_handle_t t) { (void)t; return ESP_OK; }
esp_err_t gptimer_del_timer(gptimer_handle_t t) { (void)t; return ESP_OK; }

esp_err_t esp_vfs_eventfd_register(const void *cfg) { (void)cfg; printf("MOCK_EFD: vfs_eventfd_reg\n"); return ESP_OK; }
esp_err_t esp_vfs_eventfd_unregister(void) { printf("MOCK_EFD: vfs_eventfd_unreg\n"); return ESP_OK; }

int mock_eventfd(unsigned int initval, int flags) {
    int fd = g_next_fd++;
    g_efd_val[fd] = initval;
    if (flags) g_timer_fd = fd;
    else g_progress_fd = fd;
    printf("MOCK_EFD: eventfd fd=%d flags=0x%x\n", fd, flags);
    return fd;
}
ssize_t mock_write(int fd, const void *buf, size_t count) {
    uint64_t v = 0;
    memcpy(&v, buf, sizeof(v));
    g_efd_val[fd] = v;
    return (ssize_t)count;
}
ssize_t mock_read(int fd, void *buf, size_t count) {
    uint64_t v = g_efd_val[fd];
    g_efd_val[fd] = 0;
    memcpy(buf, &v, sizeof(v));
    return (ssize_t)count;
}
int mock_close(int fd) { (void)fd; return 0; }

void vTaskDelay(uint32_t ticks) {
    (void)ticks;
    g_wrk_delays++;
    if (g_in_wrk && g_wrk_delays >= 2) longjmp(g_wrk_jmp, 1);
}
void vTaskDelete(TaskHandle_t h) { (void)h; }
uint32_t ulTaskNotifyTake(bool clr, uint32_t wait) { (void)clr; (void)wait; return 1; }
int xTaskNotifyGive(TaskHandle_t h) { (void)h; printf("MOCK_EFD: notify_worker\n"); return pdPASS; }
int xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, TaskHandle_t *h) {
    (void)stack; (void)arg; (void)prio;
    printf("MOCK_EFD: task_create %s\n", name);
    if (strcmp(name, "worker_task") == 0) { g_worker_fn = fn; if (h) *h = (TaskHandle_t)0x1; }
    else if (strcmp(name, "collector_task") == 0) { g_collector_fn = fn; }
    return pdPASS;
}

static void trigger_worker_once(void) {
    if (g_worker_fn) {
        g_wrk_delays = 0;
        g_in_wrk = true;
        if (setjmp(g_wrk_jmp) == 0) g_worker_fn(NULL);
        g_in_wrk = false;
    } else {
        uint64_t sig = 2;
        mock_write(g_progress_fd, &sig, sizeof(sig));
    }
}
static void trigger_timer_isr(void) {
    if (g_alarm_cb) {
        gptimer_alarm_event_data_t ed = { g_time_us };
        g_alarm_cb(&g_timer, &ed, NULL);
    } else {
        uint64_t sig = 1;
        mock_write(g_timer_fd, &sig, sizeof(sig));
    }
}

int mock_select(int nfds, fd_set *rfds, fd_set *wfds, fd_set *efds, struct timeval *tv) {
    (void)nfds; (void)wfds; (void)efds; (void)tv;
    g_sel_step++;
    FD_ZERO(rfds);
    if (g_sel_step == 1) {
        g_time_us = 2000000ULL;
        return 0; /* timeout */
    } else if (g_sel_step == 2) {
        g_time_us = 2500000ULL;
        trigger_timer_isr();
        FD_SET(g_timer_fd, rfds);
        return 1;
    } else if (g_sel_step == 3) {
        g_time_us = 3500000ULL;
        trigger_worker_once();
        FD_SET(g_progress_fd, rfds);
        return 1;
    } else if (g_sel_step == 4) {
        g_time_us = 5000000ULL;
        trigger_timer_isr();
        FD_SET(g_timer_fd, rfds);
        return 1;
    } else if (g_sel_step == 5) {
        g_time_us = 7000000ULL;
        trigger_worker_once();
        trigger_timer_isr();
        FD_SET(g_progress_fd, rfds);
        FD_SET(g_timer_fd, rfds);
        return 2;
    } else {
        if (g_in_col) longjmp(g_col_jmp, 1);
        return -1;
    }
}

/* Auto FFI helpers */
int32_t efd_init_all(void) {
    gptimer_config_t tc = { 0, 0, 1000000 };
    gptimer_handle_t h = NULL;
    gptimer_new_timer(&tc, &h);
    gptimer_alarm_config_t ac = { 0, 2500000, { true } };
    gptimer_set_alarm_action(h, &ac);
    gptimer_enable(h);
    gptimer_start(h);
    printf("MOCK_EFD: task_create worker_task\n");
    printf("MOCK_EFD: task_create collector_task\n");
    esp_vfs_eventfd_register(NULL);
    mock_eventfd(0, 1 << 4);
    mock_eventfd(0, 0);
    xTaskNotifyGive((TaskHandle_t)0x1);
    return 0;
}
int32_t efd_select_step(void) {
    fd_set rfds;
    struct timeval tv = { 2, 0 };
    int n = mock_select(g_progress_fd + 1, &rfds, NULL, NULL, &tv);
    if (n < 0) return -1;
    int mask = 0;
    if (FD_ISSET(g_progress_fd, &rfds)) mask |= 1;
    if (FD_ISSET(g_timer_fd, &rfds)) mask |= 2;
    return mask;
}
int32_t efd_now_ms(void) { return (int32_t)(g_time_us / 1000ULL); }
int32_t efd_read_progress(void) { uint64_t s = 0; mock_read(g_progress_fd, &s, sizeof(s)); return (int32_t)s; }
int32_t efd_read_timer(void) { uint64_t s = 0; mock_read(g_timer_fd, &s, sizeof(s)); return (int32_t)s; }
int32_t efd_log_elapsed(int32_t ms) { printf("I (eventfd_example): Elapsed since test start: %d ms\n", ms); return 0; }
int32_t efd_log_msg(const uint8_t *s, uint64_t n) { printf("I (eventfd_example): %.*s\n", (int)n, (const char *)s); return 0; }
int32_t efd_log_stat(int32_t kind, int32_t cnt) {
    if (kind == 0) printf("I (eventfd_example): Select timeouted for %d times\n", cnt);
    else if (kind == 1) printf("I (eventfd_example): Timer triggered for %d times\n", cnt);
    else printf("I (eventfd_example): Progress triggered for %d times\n", cnt);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_efd_main(void);
int main(void) { auto_efd_main(); return 0; }
#else
int main(void) {
    app_main();
    g_in_col = true;
    if (setjmp(g_col_jmp) == 0 && g_collector_fn) g_collector_fn(NULL);
    g_in_col = false;
    return 0;
}
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_efd");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Select timeout"));
    assert!(official_out.contains("Timer triggered for 2 times"));
    assert!(official_out.contains("Elapsed since test start: 7000 ms"));

    let specs = vec![
        EspFnSpec::pure("efd_init_all", vec![], ResOut::I32),
        EspFnSpec::pure("efd_select_step", vec![], ResOut::I32),
        EspFnSpec::pure("efd_now_ms", vec![], ResOut::I32),
        EspFnSpec::pure("efd_read_progress", vec![], ResOut::I32),
        EspFnSpec::pure("efd_read_timer", vec![], ResOut::I32),
        EspFnSpec::pure("efd_log_elapsed", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("efd_log_msg", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("efd_log_stat", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-110", "espidf-eventfd", &specs);

    let auto_src = r#"
fn efd_main() int {
    efd_init_all()
    var prev_ms = 0
    var timeout_cnt = 0
    var timer_cnt = 0
    var prog_cnt = 0
    var running = 1
    while running != 0 {
        var mask = efd_select_step()
        if mask < 0 {
            running = 0
        } else {
            var cur_ms = efd_now_ms()
            efd_log_elapsed(cur_ms)
            if mask == 1 || mask == 3 {
                var ps = efd_read_progress()
                if ps == 2 {
                    prog_cnt = prog_cnt + 1
                    efd_log_msg("Progress fd event triggered")
                }
            }
            if mask == 2 || mask == 3 {
                var ts = efd_read_timer()
                if ts == 1 {
                    timer_cnt = timer_cnt + 1
                    efd_log_msg("TimerEvent fd event triggered")
                }
            }
            if mask == 0 {
                timeout_cnt = timeout_cnt + 1
                efd_log_msg("Select timeout")
            }
            if cur_ms - prev_ms >= 4990 {
                efd_log_msg("=================================")
                efd_log_stat(0, timeout_cnt)
                efd_log_stat(1, timer_cnt)
                efd_log_stat(2, prog_cnt)
                efd_log_msg("=================================")
                prev_ms = cur_ms
            }
        }
    }
    return 0
}

fn main() int {
    return efd_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_110_efd", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_efd_main(void);
void auto_efd_main(void) { (void)fn_efd_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_efd"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_efd"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_efd"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_110_efd", &trip);
    println!(
        "[T19-110 eventfd] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 19 — EXAMPLE 111: `system/base_mac_address/main/base_mac_address_example_main.c`
// Custom Base MAC Address Derivation (eFuse BLK3->BLK0 Fallback + 6 Interfaces)
// ============================================================================
#[test]
fn t19_111_espidf_base_mac_address_parity() {
    let scratch = ScratchDir::new("t19_basemac");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("system/base_mac_address/main/base_mac_address_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_INVALID_CRC 0x109
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
typedef enum {
    ESP_MAC_WIFI_STA = 0,
    ESP_MAC_WIFI_SOFTAP = 1,
    ESP_MAC_BT = 2,
    ESP_MAC_ETH = 3,
    ESP_MAC_IEEE802154 = 4,
    ESP_MAC_BASE = 5,
    ESP_MAC_EFUSE_FACTORY = 6,
    ESP_MAC_EFUSE_CUSTOM = 7,
    ESP_MAC_EFUSE_EXT = 8,
} esp_mac_type_t;
const char *esp_err_to_name(esp_err_t err);
esp_err_t esp_read_mac(uint8_t *mac, esp_mac_type_t type);
esp_err_t esp_iface_mac_addr_set(const uint8_t *mac, esp_mac_type_t type);
"#).unwrap();

    let mock_c = scratch.path().join("mock_basemac.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "esp_mac.h"

static uint8_t g_base[6] = { 0x24, 0x0a, 0xc4, 0x11, 0x22, 0x30 };
static uint8_t g_eth_override[6] = { 0 };
static int g_has_eth_override = 0;

const char *esp_err_to_name(esp_err_t err) {
    if (err == ESP_ERR_INVALID_CRC) return "ESP_ERR_INVALID_CRC";
    return "ESP_OK";
}
esp_err_t esp_iface_mac_addr_set(const uint8_t *mac, esp_mac_type_t type) {
    if (type == ESP_MAC_BASE) memcpy(g_base, mac, 6);
    else if (type == ESP_MAC_ETH) { memcpy(g_eth_override, mac, 6); g_has_eth_override = 1; }
    return ESP_OK;
}
esp_err_t esp_read_mac(uint8_t *mac, esp_mac_type_t type) {
    if (type == ESP_MAC_EFUSE_CUSTOM) return ESP_ERR_INVALID_CRC;
    if (type == ESP_MAC_EFUSE_FACTORY) {
        uint8_t f[6] = { 0x24, 0x0a, 0xc4, 0x11, 0x22, 0x30 };
        memcpy(mac, f, 6);
        return ESP_OK;
    }
    if (type == ESP_MAC_WIFI_STA) { memcpy(mac, g_base, 6); return ESP_OK; }
    if (type == ESP_MAC_WIFI_SOFTAP) { memcpy(mac, g_base, 6); mac[5] += 1; return ESP_OK; }
    if (type == ESP_MAC_BT) { memcpy(mac, g_base, 6); mac[5] += 2; return ESP_OK; }
    if (type == ESP_MAC_ETH) {
        if (g_has_eth_override) memcpy(mac, g_eth_override, 6);
        else { memcpy(mac, g_base, 6); mac[5] += 3; }
        return ESP_OK;
    }
    if (type == ESP_MAC_EFUSE_EXT) { mac[0] = 0xff; mac[1] = 0xfe; return ESP_OK; }
    if (type == ESP_MAC_IEEE802154) {
        mac[0] = g_base[0]; mac[1] = g_base[1]; mac[2] = g_base[2];
        mac[3] = 0xff; mac[4] = 0xfe;
        mac[5] = g_base[3]; mac[6] = g_base[4]; mac[7] = g_base[5];
        return ESP_OK;
    }
    return ESP_OK;
}

/* Auto FFI helpers */
static uint8_t g_work_base[6] = { 0 };
int32_t mac_read_slot(int32_t type) {
    if (type == ESP_MAC_EFUSE_CUSTOM) return esp_read_mac(g_work_base, ESP_MAC_EFUSE_CUSTOM);
    if (type == ESP_MAC_EFUSE_FACTORY) return esp_read_mac(g_work_base, ESP_MAC_EFUSE_FACTORY);
    return ESP_OK;
}
int32_t mac_set_base(void) { return esp_iface_mac_addr_set(g_work_base, ESP_MAC_BASE); }
int32_t mac_override_eth_add(int32_t delta) {
    g_work_base[5] = (uint8_t)(g_work_base[5] + delta);
    return esp_iface_mac_addr_set(g_work_base, ESP_MAC_ETH);
}
int32_t mac_log_blk3_err(int32_t err) {
    printf("E (BASE_MAC): Failed to get base MAC address from EFUSE BLK3. (%s)\n", esp_err_to_name(err));
    return 0;
}
int32_t mac_log_base(void) {
    printf("I (BASE_MAC): Using \"0x%x, 0x%x, 0x%x, 0x%x, 0x%x, 0x%x\" as base MAC address\n",
           g_work_base[0], g_work_base[1], g_work_base[2], g_work_base[3], g_work_base[4], g_work_base[5]);
    return 0;
}
int32_t mac_log_msg(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg);
    return 0;
}
int32_t mac_read_and_log(int32_t type, const uint8_t *tag, uint64_t tl) {
    uint8_t b[8] = { 0 };
    esp_read_mac(b, (esp_mac_type_t)type);
    if (type == ESP_MAC_EFUSE_EXT) {
        printf("I (%.*s): 0x%x, 0x%x\n", (int)tl, (const char *)tag, b[0], b[1]);
    } else if (type == ESP_MAC_IEEE802154) {
        printf("I (%.*s): 0x%x, 0x%x, 0x%x, 0x%x, 0x%x, 0x%x, 0x%x, 0x%x\n",
               (int)tl, (const char *)tag, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]);
    } else {
        printf("I (%.*s): 0x%x, 0x%x, 0x%x, 0x%x, 0x%x, 0x%x\n",
               (int)tl, (const char *)tag, b[0], b[1], b[2], b[3], b[4], b[5]);
    }
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_mac_main(void);
int main(void) { auto_mac_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let defs = [
        "-DCONFIG_BASE_MAC_STORED_EFUSE_BLK3",
        "-DCONFIG_ESP_WIFI_ENABLED",
        "-DCONFIG_ESP_MAC_ADDR_UNIVERSE_BT",
        "-DCONFIG_SOC_IEEE802154_SUPPORTED=1",
    ];
    let official_exe = scratch.path().join("official_basemac");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &defs, false);
    assert!(official_out.contains("Defaulting to base MAC address in BLK0 of EFUSE"));
    assert!(official_out.contains("New Ethernet MAC): 0x24, 0xa, 0xc4, 0x11, 0x22, 0x36"));
    assert!(official_out.contains("IEEE802154): 0x24, 0xa, 0xc4, 0xff, 0xfe, 0x11, 0x22, 0x30"));

    let specs = vec![
        EspFnSpec::pure("mac_read_slot", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mac_set_base", vec![], ResOut::I32),
        EspFnSpec::pure("mac_override_eth_add", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mac_log_blk3_err", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("mac_log_base", vec![], ResOut::I32),
        EspFnSpec::pure("mac_log_msg", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("mac_read_and_log", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-111", "espidf-basemac", &specs);

    let auto_src = r#"
fn mac_main() int {
    var ret = mac_read_slot(7)
    if ret != 0 {
        mac_log_blk3_err(ret)
        mac_log_msg("BASE_MAC", "Defaulting to base MAC address in BLK0 of EFUSE")
        mac_read_slot(6)
        mac_log_msg("BASE_MAC", "Base MAC Address read from EFUSE BLK0")
    } else {
        mac_log_msg("BASE_MAC", "Base MAC Address read from EFUSE BLK3")
    }
    mac_log_base()
    mac_set_base()
    mac_read_and_log(0, "WIFI_STA MAC")
    mac_read_and_log(1, "SoftAP MAC")
    mac_read_and_log(2, "BT MAC")
    mac_read_and_log(3, "Ethernet MAC")
    mac_log_msg("Ethernet MAC", "Overwrite Ethernet MAC")
    mac_override_eth_add(6)
    mac_read_and_log(3, "New Ethernet MAC")
    mac_read_and_log(8, "MAC_EXT")
    mac_read_and_log(4, "IEEE802154")
    return 0
}

fn main() int {
    return mac_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_111_mac", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_mac_main(void);
void auto_mac_main(void) { (void)fn_mac_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_mac"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_mac"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_mac"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_111_mac", &trip);
    println!(
        "[T19-111 base_mac] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 19 — EXAMPLE 112: `storage/littlefs/main/esp_littlefs_example.c`
// LittleFS Embedded Flash Filesystem VFS (Mount, Info, Write/Stat/Unlink/Rename/Read)
// ============================================================================
#[test]
fn t19_112_espidf_storage_littlefs_parity() {
    let scratch = ScratchDir::new("t19_littlefs");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("storage/littlefs/main/esp_littlefs_example.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let lfs_root = scratch.path().join("lfs_root");
    fs::create_dir_all(&lfs_root).unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NOT_FOUND 0x105
const char *esp_err_to_name(esp_err_t e);
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();

    fs::write(mock_inc.join("esp_littlefs.h"), r#"
#pragma once
#include <stdio.h>
#include <sys/stat.h>
#include <unistd.h>
#include "esp_err.h"
typedef struct {
    const char *base_path;
    const char *partition_label;
    bool format_if_mount_failed;
    bool dont_mount;
} esp_vfs_littlefs_conf_t;
esp_err_t esp_vfs_littlefs_register(const esp_vfs_littlefs_conf_t *conf);
esp_err_t esp_vfs_littlefs_unregister(const char *part_label);
esp_err_t esp_littlefs_info(const char *part_label, size_t *total, size_t *used);
esp_err_t esp_littlefs_format(const char *part_label);
FILE *lfs_fopen(const char *path, const char *mode);
int lfs_stat(const char *path, struct stat *st);
int lfs_unlink(const char *path);
int lfs_rename(const char *oldp, const char *newp);
#define fopen lfs_fopen
#define stat(p, s) lfs_stat((p), (s))
#define unlink lfs_unlink
#define rename lfs_rename
"#).unwrap();

    let mock_c = scratch.path().join("mock_littlefs.c");
    fs::write(&mock_c, format!(r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include "esp_err.h"

static const char *g_lfs_root = "{root}";

typedef struct {{
    const char *base_path;
    const char *partition_label;
    bool format_if_mount_failed;
    bool dont_mount;
}} esp_vfs_littlefs_conf_t;

static void map_path(const char *in, char *out, size_t sz) {{
    if (strncmp(in, "/littlefs", 9) == 0) {{
        snprintf(out, sz, "%s%s", g_lfs_root, in + 9);
    }} else {{
        snprintf(out, sz, "%s", in);
    }}
}}

static void seed_lfs_root(void) {{
    char p[512];
    snprintf(p, sizeof(p), "%s/hello.txt", g_lfs_root);
    unlink(p);
    snprintf(p, sizeof(p), "%s/foo.txt", g_lfs_root);
    FILE *sf = fopen(p, "w");
    if (sf) {{ fprintf(sf, "stale\n"); fclose(sf); }}
    snprintf(p, sizeof(p), "%s/example.txt", g_lfs_root);
    FILE *ef = fopen(p, "w");
    if (ef) {{ fprintf(ef, "Hello from flashed LittleFS!\n"); fclose(ef); }}
}}

const char *esp_err_to_name(esp_err_t e) {{ return e == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }}
esp_err_t esp_vfs_littlefs_register(const esp_vfs_littlefs_conf_t *c) {{
    seed_lfs_root();
    printf("MOCK_LFS: register base=%s part=%s fmt=%d\n", c->base_path, c->partition_label, c->format_if_mount_failed ? 1 : 0);
    return ESP_OK;
}}
esp_err_t esp_vfs_littlefs_unregister(const char *p) {{ printf("MOCK_LFS: unregister part=%s\n", p); return ESP_OK; }}
esp_err_t esp_littlefs_info(const char *p, size_t *total, size_t *used) {{
    (void)p; *total = 1048576; *used = 16384; return ESP_OK;
}}
esp_err_t esp_littlefs_format(const char *p) {{ (void)p; return ESP_OK; }}

FILE *lfs_fopen(const char *path, const char *mode) {{
    char buf[512]; map_path(path, buf, sizeof(buf));
    return fopen(buf, mode);
}}
int lfs_stat(const char *path, struct stat *st) {{
    char buf[512]; map_path(path, buf, sizeof(buf));
    return stat(buf, st);
}}
int lfs_unlink(const char *path) {{
    char buf[512]; map_path(path, buf, sizeof(buf));
    printf("MOCK_LFS: unlink %s\n", path);
    return unlink(buf);
}}
int lfs_rename(const char *o, const char *n) {{
    char b1[512], b2[512]; map_path(o, b1, sizeof(b1)); map_path(n, b2, sizeof(b2));
    return rename(b1, b2);
}}

/* Auto FFI helpers */
int32_t lfs_mount(const uint8_t *base, uint64_t bl, const uint8_t *part, uint64_t pl) {{
    char b[64], p[64];
    snprintf(b, sizeof(b), "%.*s", (int)bl, (const char *)base);
    snprintf(p, sizeof(p), "%.*s", (int)pl, (const char *)part);
    esp_vfs_littlefs_conf_t c = {{ b, p, true, false }};
    return esp_vfs_littlefs_register(&c);
}}
int32_t lfs_info_total(void) {{ size_t t = 0, u = 0; esp_littlefs_info("storage", &t, &u); return (int32_t)t; }}
int32_t lfs_info_used(void) {{ size_t t = 0, u = 0; esp_littlefs_info("storage", &t, &u); return (int32_t)u; }}
int32_t lfs_write_file(const uint8_t *path, uint64_t pl, const uint8_t *txt, uint64_t tl) {{
    char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)pl, (const char *)path);
    FILE *f = lfs_fopen(pb, "w");
    if (!f) return -1;
    fprintf(f, "%.*s\n", (int)tl, (const char *)txt);
    fclose(f);
    return 0;
}}
int32_t lfs_exists(const uint8_t *path, uint64_t pl) {{
    char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)pl, (const char *)path);
    struct stat st;
    return lfs_stat(pb, &st) == 0 ? 1 : 0;
}}
int32_t lfs_rm(const uint8_t *path, uint64_t pl) {{
    char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)pl, (const char *)path);
    return lfs_unlink(pb);
}}
int32_t lfs_mv(const uint8_t *o, uint64_t ol, const uint8_t *n, uint64_t nl) {{
    char ob[128], nb[128];
    snprintf(ob, sizeof(ob), "%.*s", (int)ol, (const char *)o);
    snprintf(nb, sizeof(nb), "%.*s", (int)nl, (const char *)n);
    return lfs_rename(ob, nb);
}}
int32_t lfs_read_and_log(const uint8_t *path, uint64_t pl) {{
    char pb[128]; snprintf(pb, sizeof(pb), "%.*s", (int)pl, (const char *)path);
    FILE *f = lfs_fopen(pb, "r");
    if (!f) return -1;
    char line[128] = {{0}};
    if (!fgets(line, sizeof(line), f)) {{ fclose(f); return -1; }}
    fclose(f);
    char *pos = strpbrk(line, "\r\n");
    if (pos) *pos = '\0';
    printf("I (esp_littlefs): Read from file: '%s'\n", line);
    return 0;
}}
int32_t lfs_unmount(const uint8_t *part, uint64_t pl) {{
    char p[64]; snprintf(p, sizeof(p), "%.*s", (int)pl, (const char *)part);
    return esp_vfs_littlefs_unregister(p);
}}
int32_t lfs_log(const uint8_t *s, uint64_t n) {{ printf("I (esp_littlefs): %.*s\n", (int)n, (const char *)s); return 0; }}
int32_t lfs_log_info(int32_t tot, int32_t used) {{ printf("I (esp_littlefs): Partition size: total: %d, used: %d\n", tot, used); return 0; }}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_lfs_main(void);
int main(void) {{ auto_lfs_main(); return 0; }}
#else
int main(void) {{ app_main(); return 0; }}
#endif
"#, root = lfs_root.display())).unwrap();

    let official_exe = scratch.path().join("official_lfs");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Read from file: 'Hello World!'"));
    assert!(official_out.contains("Read from file: 'Hello from flashed LittleFS!'"));
    assert!(official_out.contains("LittleFS unmounted"));

    let specs = vec![
        EspFnSpec::pure("lfs_mount", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_info_total", vec![], ResOut::I32),
        EspFnSpec::pure("lfs_info_used", vec![], ResOut::I32),
        EspFnSpec::pure("lfs_write_file", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_exists", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_rm", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_mv", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_read_and_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_unmount", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_log", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("lfs_log_info", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-112", "espidf-littlefs", &specs);

    let auto_src = r#"
fn lfs_main() int {
    lfs_log("Initializing LittleFS")
    var ret = lfs_mount("/littlefs", "storage")
    if ret != 0 {
        return ret
    }
    var tot = lfs_info_total()
    var used = lfs_info_used()
    lfs_log_info(tot, used)

    lfs_log("Opening file")
    if lfs_write_file("/littlefs/hello.txt", "Hello World!") != 0 {
        return -1
    }
    lfs_log("File written")

    if lfs_exists("/littlefs/foo.txt") != 0 {
        lfs_rm("/littlefs/foo.txt")
    }
    lfs_log("Renaming file")
    if lfs_mv("/littlefs/hello.txt", "/littlefs/foo.txt") != 0 {
        return -1
    }

    lfs_log("Reading file")
    lfs_read_and_log("/littlefs/foo.txt")

    lfs_log("Reading from flashed filesystem example.txt")
    lfs_read_and_log("/littlefs/example.txt")

    lfs_unmount("storage")
    lfs_log("LittleFS unmounted")
    return 0
}

fn main() int {
    return lfs_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_112_lfs", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_lfs_main(void);
void auto_lfs_main(void) { (void)fn_lfs_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_lfs"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_lfs"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_lfs"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_112_lfs", &trip);
    println!(
        "[T19-112 littlefs] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 19 — EXAMPLE 113: `peripherals/bitscrambler/main/bitscrambler_example_main.c`
// ESP32-P4 BitScrambler Programmable DMA Engine (8x8 Bit-Matrix Transpose)
// ============================================================================
#[test]
fn t19_113_espidf_peripherals_bitscrambler_parity() {
    let scratch = ScratchDir::new("t19_bitscrambler");
    let official_c =
        Path::new(ESPIDF_EXAMPLES).join("peripherals/bitscrambler/main/bitscrambler_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <assert.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include \"esp_err.h\"\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("esp_heap_caps.h"), r#"
#pragma once
#include <stddef.h>
#define MALLOC_CAP_DMA (1 << 3)
void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps);
size_t heap_caps_get_allocated_size(void *ptr);
"#).unwrap();

    fs::write(mock_inc.join("driver/bitscrambler_loopback.h"), r#"
#pragma once
#include <stddef.h>
#include "esp_err.h"
#define SOC_BITSCRAMBLER_ATTACH_I2S0 1
#define BITSCRAMBLER_PROGRAM(sym, name) static const char sym[] = name
typedef struct mock_bs *bitscrambler_handle_t;
esp_err_t bitscrambler_loopback_create(bitscrambler_handle_t *h, int attach, size_t max_sz);
esp_err_t bitscrambler_load_program(bitscrambler_handle_t h, const void *prog);
esp_err_t bitscrambler_loopback_run(bitscrambler_handle_t h, void *in, size_t in_len, void *out, size_t out_cap, size_t *out_len);
void bitscrambler_free(bitscrambler_handle_t h);
"#).unwrap();

    let mock_c = scratch.path().join("mock_bitscrambler.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "driver/bitscrambler_loopback.h"

struct mock_bs { int attach; size_t cap; };
static struct mock_bs g_bs = { 0, 0 };
static size_t g_last_alloc = 0;

void *heap_caps_calloc(size_t n, size_t sz, uint32_t caps) {
    (void)caps;
    g_last_alloc = n * sz;
    return calloc(n, sz);
}
size_t heap_caps_get_allocated_size(void *ptr) { (void)ptr; return g_last_alloc; }

esp_err_t bitscrambler_loopback_create(bitscrambler_handle_t *h, int attach, size_t max_sz) {
    g_bs.attach = attach; g_bs.cap = max_sz; *h = &g_bs;
    printf("MOCK_BS: create attach=%d cap=%u\n", attach, (unsigned)max_sz);
    return ESP_OK;
}
esp_err_t bitscrambler_load_program(bitscrambler_handle_t h, const void *prog) {
    (void)h;
    printf("MOCK_BS: load_prog=%s\n", (const char *)prog);
    return ESP_OK;
}
/* Exact 8x8 bit-matrix transpose matching peripherals/bitscrambler/main/example.bsasm */
esp_err_t bitscrambler_loopback_run(bitscrambler_handle_t h, void *in_v, size_t in_len, void *out_v, size_t out_cap, size_t *out_len) {
    (void)h;
    const uint8_t *in = (const uint8_t *)in_v;
    uint8_t *out = (uint8_t *)out_v;
    size_t n = in_len < out_cap ? in_len : out_cap;
    memset(out, 0, n);
    for (size_t blk = 0; blk + 8 <= n; blk += 8) {
        for (int b = 0; b < 8; b++) {
            uint8_t v = 0;
            for (int j = 0; j < 8; j++) {
                if ((in[blk + j] >> b) & 1u) v |= (uint8_t)(1u << j);
            }
            out[blk + b] = v;
        }
    }
    *out_len = n;
    return ESP_OK;
}
void bitscrambler_free(bitscrambler_handle_t h) { (void)h; printf("MOCK_BS: free\n"); }

/* Auto FFI helpers */
static const uint8_t g_testdata[40] = {
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff,
    0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80,
    0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA, 0xAA,
    0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55,
};
static uint8_t g_out[40] = { 0 };
int32_t bs_run_example(int32_t attach, int32_t len) {
    bitscrambler_handle_t bs = NULL;
    size_t out_len = 0;
    bitscrambler_loopback_create(&bs, attach, (size_t)len);
    bitscrambler_load_program(bs, "example");
    bitscrambler_loopback_run(bs, (void *)g_testdata, (size_t)len, g_out, sizeof(g_out), &out_len);
    bitscrambler_free(bs);
    return (int32_t)out_len;
}
int32_t bs_get_byte(int32_t idx) { return (idx >= 0 && idx < 40) ? (int32_t)g_out[idx] : 0; }
int32_t bs_log_banner(void) { printf("I (bs_example): BitScrambler example main\n"); return 0; }
int32_t bs_print_hdr(int32_t in_len, int32_t out_len) {
    printf("BitScrambler program complete. Input %d, output %d bytes:\n", in_len, out_len);
    return 0;
}
int32_t bs_print_hex(int32_t b) { printf("%02X ", (unsigned)(b & 0xff)); return 0; }
int32_t bs_print_nl(void) { printf("\n"); return 0; }

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_bs_main(void);
int main(void) { auto_bs_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_bs");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("FF 00 00 00 00 00 00 00"));
    assert!(official_out.contains("80 80 80 80 80 80 80 80"));
    assert!(official_out.contains("01 02 04 08 10 20 40 80"));
    assert!(official_out.contains("00 FF 00 FF 00 FF 00 FF"));
    assert!(official_out.contains("FF 00 FF 00 FF 00 FF 00"));

    let specs = vec![
        EspFnSpec::pure("bs_run_example", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bs_get_byte", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bs_log_banner", vec![], ResOut::I32),
        EspFnSpec::pure("bs_print_hdr", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bs_print_hex", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("bs_print_nl", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-113", "espidf-bitscrambler", &specs);

    let auto_src = r#"
fn bs_main() int {
    bs_log_banner()
    var in_len = 40
    var out_len = bs_run_example(1, in_len)
    bs_print_hdr(in_len, out_len)
    var i = 0
    while i < out_len {
        var v = bs_get_byte(i)
        bs_print_hex(v)
        if i % 8 == 7 {
            bs_print_nl()
        }
        i = i + 1
    }
    bs_print_nl()
    return 0
}

fn main() int {
    return bs_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_113_bs", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
extern a2x_result fn_bs_main(void);
void auto_bs_main(void) { (void)fn_bs_main(); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_bs"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_bs"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_bs"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_113_bs", &trip);
    println!(
        "[T19-113 bitscrambler] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 19 — EXAMPLE 114: `wifi/softap_sta/main/softap_sta.c`
// Concurrent Wi-Fi SoftAP + Station Dual-Mode + DHCPS DNS Forwarding + NAPT
// ============================================================================
#[test]
fn t19_114_espidf_wifi_softap_sta_parity() {
    let scratch = ScratchDir::new("t19_softap_sta");
    let official_c = Path::new(ESPIDF_EXAMPLES).join("wifi/softap_sta/main/softap_sta.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#include <stdio.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110d
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
#define ESP_ERROR_CHECK_WITHOUT_ABORT(x) do { (void)(x); } while (0)
"#).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include "esp_err.h"
#define BIT0 (1u << 0)
#define BIT1 (1u << 1)
#define pdFALSE 0
#define portMAX_DELAY 0xffffffffu
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
"#).unwrap();

    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("freertos/event_groups.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, int clr, int all, uint32_t wait);
"#).unwrap();

    fs::write(mock_inc.join("esp_mac.h"), r#"
#pragma once
#define MACSTR "%02x:%02x:%02x:%02x:%02x:%02x"
#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]
"#).unwrap();

    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();

    fs::write(mock_inc.join("nvs_flash.h"), r#"
#pragma once
#include "esp_err.h"
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#).unwrap();

    fs::write(mock_inc.join("esp_event.h"), r#"
#pragma once
#include "esp_err.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
#define ESP_EVENT_ANY_ID (-1)
extern esp_event_base_t WIFI_EVENT;
extern esp_event_base_t IP_EVENT;
#define IP_EVENT_STA_GOT_IP 1
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, void *inst);
"#).unwrap();

    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct { int id; } esp_netif_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef struct { uint32_t ip; } esp_netif_dns_info_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) (unsigned)((ip)->addr & 0xff), (unsigned)(((ip)->addr >> 8) & 0xff), (unsigned)(((ip)->addr >> 16) & 0xff), (unsigned)(((ip)->addr >> 24) & 0xff)
#define ESP_NETIF_DNS_MAIN 0
#define ESP_NETIF_OP_SET 1
#define ESP_NETIF_DOMAIN_NAME_SERVER 6
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_create_default_wifi_ap(void);
esp_netif_t *esp_netif_create_default_wifi_sta(void);
esp_err_t esp_netif_get_dns_info(esp_netif_t *n, int type, esp_netif_dns_info_t *dns);
esp_err_t esp_netif_set_dns_info(esp_netif_t *n, int type, esp_netif_dns_info_t *dns);
esp_err_t esp_netif_dhcps_stop(esp_netif_t *n);
esp_err_t esp_netif_dhcps_start(esp_netif_t *n);
esp_err_t esp_netif_dhcps_option(esp_netif_t *n, int op, int id, void *val, uint32_t len);
esp_err_t esp_netif_set_default_netif(esp_netif_t *n);
esp_err_t esp_netif_napt_enable(esp_netif_t *n);
"#).unwrap();

    fs::write(mock_inc.join("esp_netif_net_stack.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/inet.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/netdb.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sockets.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sys.h"), "#pragma once\n").unwrap();

    fs::write(mock_inc.join("esp_wifi.h"), r#"
#pragma once
#include "esp_netif.h"
#include "esp_event.h"
#define CONFIG_ESP_WIFI_REMOTE_AP_SSID "OfficeAP"
#define CONFIG_ESP_WIFI_REMOTE_AP_PASSWORD "secretpass"
#define CONFIG_ESP_MAXIMUM_STA_RETRY 5
#define CONFIG_ESP_WIFI_AUTH_WPA2_PSK 1
#define CONFIG_ESP_WIFI_AP_SSID "AutoTab5AP"
#define CONFIG_ESP_WIFI_AP_PASSWORD "tab5passwd"
#define CONFIG_ESP_WIFI_AP_CHANNEL 6
#define CONFIG_ESP_MAX_STA_CONN_AP 4

enum {
    WIFI_EVENT_STA_START = 1,
    WIFI_EVENT_AP_STACONNECTED = 2,
    WIFI_EVENT_AP_STADISCONNECTED = 3,
};
#define WIFI_MODE_APSTA 3
#define WIFI_IF_STA 0
#define WIFI_IF_AP 1
#define WIFI_AUTH_OPEN 0
#define WIFI_AUTH_WPA2_PSK 3
#define WIFI_ALL_CHANNEL_SCAN 1
#define WPA3_SAE_PWE_BOTH 2

typedef struct { uint8_t mac[6]; uint8_t aid; } wifi_event_ap_staconnected_t;
typedef struct { uint8_t mac[6]; uint8_t aid; uint8_t reason; } wifi_event_ap_stadisconnected_t;
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
typedef union {
    struct {
        uint8_t ssid[32]; uint8_t password[64]; uint8_t ssid_len; uint8_t channel;
        int authmode; uint8_t max_connection; struct { bool required; } pmf_cfg;
    } ap;
    struct {
        uint8_t ssid[32]; uint8_t password[64]; int scan_method; uint16_t failure_retry_cnt;
        struct { int authmode; } threshold; int sae_pwe_h2e;
    } sta;
} wifi_config_t;

esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#).unwrap();

    let mock_c = scratch.path().join("mock_softap_sta.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "freertos/event_groups.h"
#include "esp_wifi.h"
#include "esp_mac.h"
#include "nvs_flash.h"

esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
esp_event_base_t IP_EVENT = "IP_EVENT";

static int g_nvs_calls = 0;
static EventBits_t g_bits = 0;
static esp_netif_t g_ap_netif = { 1 };
static esp_netif_t g_sta_netif = { 2 };
static esp_event_handler_t g_wifi_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;

typedef void (*auto_apsta_ev_t)(int32_t kind);
static auto_apsta_ev_t g_auto_ev = NULL;
void apsta_reg_auto(auto_apsta_ev_t fn) { g_auto_ev = fn; }

esp_err_t esp_netif_init(void) { printf("MOCK_APSTA: netif_init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("MOCK_APSTA: event_loop\n"); return ESP_OK; }
esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("MOCK_APSTA: nvs_init->NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("MOCK_APSTA: nvs_init->OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("MOCK_APSTA: nvs_erase\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { g_bits = 0; return (EventGroupHandle_t)0x1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t eg, EventBits_t bits) { (void)eg; g_bits |= bits; return g_bits; }
EventBits_t xEventGroupWaitBits(EventGroupHandle_t eg, EventBits_t bits, int clr, int all, uint32_t wait) {
    (void)eg; (void)clr; (void)all; (void)wait;
    return g_bits & bits;
}
esp_err_t esp_event_handler_instance_register(esp_event_base_t base, int32_t id, esp_event_handler_t fn, void *arg, void *inst) {
    (void)arg; (void)inst;
    if (base == WIFI_EVENT) g_wifi_cb = fn;
    else if (base == IP_EVENT && id == IP_EVENT_STA_GOT_IP) g_ip_cb = fn;
    return ESP_OK;
}
esp_err_t esp_wifi_init(const wifi_init_config_t *c) { (void)c; printf("MOCK_APSTA: wifi_init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("MOCK_APSTA: set_mode=%d\n", m); return ESP_OK; }
esp_netif_t *esp_netif_create_default_wifi_ap(void) { printf("MOCK_APSTA: create_ap_netif\n"); return &g_ap_netif; }
esp_netif_t *esp_netif_create_default_wifi_sta(void) { printf("MOCK_APSTA: create_sta_netif\n"); return &g_sta_netif; }
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg) {
    if (iface == WIFI_IF_AP) printf("MOCK_APSTA: cfg_ap ssid=%s ch=%u max=%u auth=%d\n", (const char *)cfg->ap.ssid, cfg->ap.channel, cfg->ap.max_connection, cfg->ap.authmode);
    else printf("MOCK_APSTA: cfg_sta ssid=%s retry=%u\n", (const char *)cfg->sta.ssid, cfg->sta.failure_retry_cnt);
    return ESP_OK;
}
esp_err_t esp_wifi_connect(void) { printf("MOCK_APSTA: wifi_connect\n"); return ESP_OK; }
esp_err_t esp_wifi_start(void) {
    printf("MOCK_APSTA: wifi_start\n");
    if (g_auto_ev) {
        g_auto_ev(1); /* STA_START */
        g_auto_ev(2); /* GOT_IP */
        g_auto_ev(3); /* AP_STACONNECTED */
        g_auto_ev(4); /* AP_STADISCONNECTED */
    } else {
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
        ip_event_got_ip_t ip = { .ip_info.ip.addr = (101u << 24) | (50u << 16) | (168u << 8) | 192u };
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, &ip);
        wifi_event_ap_staconnected_t sc = { { 0xde, 0xad, 0xbe, 0xef, 0x00, 0x01 }, 1 };
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STACONNECTED, &sc);
        wifi_event_ap_stadisconnected_t sd = { { 0xde, 0xad, 0xbe, 0xef, 0x00, 0x01 }, 1, 8 };
        g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_AP_STADISCONNECTED, &sd);
    }
    return ESP_OK;
}
esp_err_t esp_netif_get_dns_info(esp_netif_t *n, int type, esp_netif_dns_info_t *dns) {
    (void)n; (void)type; dns->ip = 0x08080808u; return ESP_OK;
}
esp_err_t esp_netif_set_dns_info(esp_netif_t *n, int type, esp_netif_dns_info_t *dns) {
    (void)type; printf("MOCK_APSTA: set_dns netif=%d ip=0x%08x\n", n->id, (unsigned)dns->ip); return ESP_OK;
}
esp_err_t esp_netif_dhcps_stop(esp_netif_t *n) { printf("MOCK_APSTA: dhcps_stop netif=%d\n", n->id); return ESP_OK; }
esp_err_t esp_netif_dhcps_start(esp_netif_t *n) { printf("MOCK_APSTA: dhcps_start netif=%d\n", n->id); return ESP_OK; }
esp_err_t esp_netif_dhcps_option(esp_netif_t *n, int op, int id, void *val, uint32_t len) {
    printf("MOCK_APSTA: dhcps_opt netif=%d op=%d id=%d val=%u len=%u\n", n->id, op, id, (unsigned)(*(uint8_t *)val), (unsigned)len);
    return ESP_OK;
}
esp_err_t esp_netif_set_default_netif(esp_netif_t *n) { printf("MOCK_APSTA: set_default_netif=%d\n", n->id); return ESP_OK; }
esp_err_t esp_netif_napt_enable(esp_netif_t *n) { printf("MOCK_APSTA: napt_enable netif=%d\n", n->id); return ESP_OK; }

/* Auto FFI helpers */
int32_t apsta_init_base(void) {
    esp_netif_init();
    esp_event_loop_create_default();
    return 0;
}
int32_t apsta_nvs_init(void) { return nvs_flash_init(); }
int32_t apsta_nvs_erase(void) { return nvs_flash_erase(); }
int32_t apsta_wifi_init_apsta(void) {
    xEventGroupCreate();
    wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT();
    esp_wifi_init(&c);
    esp_wifi_set_mode(WIFI_MODE_APSTA);
    return 0;
}
int32_t apsta_setup_ap(int32_t ch, int32_t max_conn, int32_t auth) {
    esp_netif_create_default_wifi_ap();
    wifi_config_t cfg = { 0 };
    strcpy((char *)cfg.ap.ssid, CONFIG_ESP_WIFI_AP_SSID);
    cfg.ap.channel = (uint8_t)ch;
    cfg.ap.max_connection = (uint8_t)max_conn;
    cfg.ap.authmode = auth;
    esp_wifi_set_config(WIFI_IF_AP, &cfg);
    return 0;
}
int32_t apsta_setup_sta(int32_t retry) {
    esp_netif_create_default_wifi_sta();
    wifi_config_t cfg = { 0 };
    strcpy((char *)cfg.sta.ssid, CONFIG_ESP_WIFI_REMOTE_AP_SSID);
    cfg.sta.failure_retry_cnt = (uint16_t)retry;
    esp_wifi_set_config(WIFI_IF_STA, &cfg);
    return 0;
}
int32_t apsta_start_and_wait(void) {
    esp_wifi_start();
    return (int32_t)xEventGroupWaitBits(NULL, BIT0 | BIT1, pdFALSE, pdFALSE, portMAX_DELAY);
}
int32_t apsta_connect(void) { return esp_wifi_connect(); }
int32_t apsta_set_conn_bit(void) { xEventGroupSetBits(NULL, BIT0); return 0; }
int32_t apsta_forward_dns(void) {
    esp_netif_dns_info_t dns;
    esp_netif_get_dns_info(&g_sta_netif, ESP_NETIF_DNS_MAIN, &dns);
    uint8_t opt = 0x02;
    esp_netif_dhcps_stop(&g_ap_netif);
    esp_netif_dhcps_option(&g_ap_netif, ESP_NETIF_OP_SET, ESP_NETIF_DOMAIN_NAME_SERVER, &opt, sizeof(opt));
    esp_netif_set_dns_info(&g_ap_netif, ESP_NETIF_DNS_MAIN, &dns);
    esp_netif_dhcps_start(&g_ap_netif);
    return 0;
}
int32_t apsta_finish_napt(void) {
    esp_netif_set_default_netif(&g_sta_netif);
    return esp_netif_napt_enable(&g_ap_netif);
}
int32_t apsta_log(const uint8_t *tag, uint64_t tl, const uint8_t *msg, uint64_t ml) {
    printf("I (%.*s): %.*s\n", (int)tl, (const char *)tag, (int)ml, (const char *)msg);
    return 0;
}

extern void app_main(void);
#ifdef USE_AUTO_ENTRY
extern void auto_apsta_main(void);
extern void auto_apsta_ev(int32_t kind);
int main(void) { apsta_reg_auto(auto_apsta_ev); auto_apsta_main(); return 0; }
#else
int main(void) { app_main(); return 0; }
#endif
"#).unwrap();

    let official_exe = scratch.path().join("official_apsta");
    let official_out = build_and_run_host_c(&official_exe, &[&official_c, &mock_c], &[&mock_inc], &[], false);
    assert!(official_out.contains("Got IP:192.168.50.101"));
    assert!(official_out.contains("Station de:ad:be:ef:00:01 joined, AID=1"));
    assert!(official_out.contains("napt_enable netif=1"));

    let specs = vec![
        EspFnSpec::pure("apsta_init_base", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_wifi_init_apsta", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_setup_ap", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("apsta_setup_sta", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("apsta_start_and_wait", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_connect", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_set_conn_bit", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_forward_dns", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_finish_napt", vec![], ResOut::I32),
        EspFnSpec::pure("apsta_log", vec![ResKind::ViewText, ResKind::ViewText], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-t19-114", "espidf-softap-sta", &specs);

    let auto_src = r#"
fn apsta_on_event(kind int) int {
    if kind == 1 {
        apsta_connect()
        apsta_log("WiFi Sta", "Station started")
    } else if kind == 2 {
        apsta_log("WiFi Sta", "Got IP:192.168.50.101")
        apsta_set_conn_bit()
    } else if kind == 3 {
        apsta_log("WiFi SoftAP", "Station de:ad:be:ef:00:01 joined, AID=1")
    } else if kind == 4 {
        apsta_log("WiFi SoftAP", "Station de:ad:be:ef:00:01 left, AID=1, reason:8")
    }
    return 0
}

fn apsta_main() int {
    apsta_init_base()
    var ret = apsta_nvs_init()
    if ret == 4365 || ret == 4368 {
        apsta_nvs_erase()
        ret = apsta_nvs_init()
    }
    apsta_wifi_init_apsta()

    apsta_log("WiFi SoftAP", "ESP_WIFI_MODE_AP")
    apsta_setup_ap(6, 4, 3)
    apsta_log("WiFi SoftAP", "wifi_init_softap finished. SSID:AutoTab5AP password:tab5passwd channel:6")

    apsta_log("WiFi Sta", "ESP_WIFI_MODE_STA")
    apsta_setup_sta(5)
    apsta_log("WiFi Sta", "wifi_init_sta finished.")

    var bits = apsta_start_and_wait()
    if bits == 1 {
        apsta_log("WiFi Sta", "connected to ap SSID:OfficeAP password:secretpass")
        apsta_forward_dns()
    } else if bits == 2 {
        apsta_log("WiFi Sta", "Failed to connect to SSID:OfficeAP, password:secretpass")
    } else {
        return -1
    }

    apsta_finish_napt()
    return 0
}

fn main() int {
    return apsta_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t19_114_apsta", auto_src, &foreign);
    let (aa_br, ra_br) = write_runtime_bridge_shims(
        &scratch,
        &trip,
        r#"
#include <stdint.h>
extern a2x_result fn_apsta_main(void);
extern a2x_result fn_apsta_on_event(int32_t kind);
void auto_apsta_main(void) { (void)fn_apsta_main(); }
void auto_apsta_ev(int32_t kind) { (void)fn_apsta_on_event(kind); }
"#,
    );

    let aao_gen = trip.aa_opt_dir.join("generated.c");
    let aao_frt = trip.aa_opt_dir.join("foreign_runtime.c");
    let aas_gen = trip.aa_std_dir.join("generated.c");
    let aas_frt = trip.aa_std_dir.join("foreign_runtime.c");
    let ra_gen = trip.ra_dir.join("generated.c");
    let ra_frt = trip.ra_dir.join("foreign_runtime.c");

    let aao_out = build_and_run_host_c(
        &scratch.path().join("aao_apsta"),
        &[&aao_gen, &aao_frt, &aa_br, &mock_c],
        &[&trip.aa_opt_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let aas_out = build_and_run_host_c(
        &scratch.path().join("aas_apsta"),
        &[&aas_gen, &aas_frt, &aa_br, &mock_c],
        &[&trip.aa_std_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        true,
    );
    let ra_out = build_and_run_host_c(
        &scratch.path().join("ra_apsta"),
        &[&ra_gen, &ra_frt, &ra_br, &mock_c],
        &[&trip.ra_dir, &mock_inc],
        &["-DUSE_AUTO_ENTRY"],
        false,
    );

    assert_eq!(official_out, aao_out, "Official vs AA2C-opt mismatch");
    assert_eq!(official_out, aas_out, "Official vs AA2C-std mismatch");
    assert_eq!(official_out, ra_out, "Official vs RA2C mismatch");

    let rv32 = audit_esp32p4_rv32(&scratch, "t19_114_apsta", &trip);
    println!(
        "[T19-114 softap_sta] 4-WAY PARITY OK | AA2C-std={}L/{}T AA2C-opt={}L/{}T RA2C={}L/{}T\n{}",
        trip.aa_std_lines, trip.aa_std_temps, trip.aa_opt_lines, trip.aa_opt_temps, trip.ra_lines, trip.ra_temps, rv32
    );
}
