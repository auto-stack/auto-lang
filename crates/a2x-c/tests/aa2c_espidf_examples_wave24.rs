//! PLAN-1591: Official ESP-IDF v5.5.2 Examples Wave 24 (Tier 27 — POSIX TCP Client, Ethernet iperf
//! Console, Zigbee HA On/Off Light, ESP-TEE AES-256-CBC, NimBLE HCI over UART, OpenThread TREL
//! & Deep-Sleep Wake Stub).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 164 to **171** official examples across all **19/19 (100%) C top-level categories**:
//!  164. `protocols/sockets/tcp_client/main/tcp_client_v4.c` (POSIX TCP Client)
//!  165. `ethernet/iperf/main/ethernet_iperf_main.c` (Ethernet iperf Console)
//!  166. `zigbee/light_sample/HA_on_off_light/main/esp_zb_light.c` (Zigbee HA On/Off Light)
//!  167. `security/tee/tee_basic/main/tee_main.c` (ESP-TEE AES-256-CBC)
//!  168. `bluetooth/nimble/hci/main/main.c` (NimBLE HCI over UART)
//!  169. `openthread/ot_trel/main/esp_ot_trel.c` (OpenThread TREL)
//!  170. `system/deep_sleep_wake_stub/main/wake_stub_example_main.c` (Deep-Sleep Wake Stub)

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
            "/home/zpm/autostack/plan-artifacts/plan-1591/run/{tag}_{}_{id}",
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
// TIER 27 — EXAMPLE 164: `protocols/sockets/tcp_client/main/tcp_client_v4.c`
// POSIX TCP Client (socket/connect/send/recv Loop, errno Error Paths, shutdown/close)
// ============================================================================
#[test]
fn t27_164_espidf_tcp_client_v4_parity() {
    let scratch = ScratchDir::new("t27_tcp_client");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("protocols/sockets/tcp_client/main/tcp_client_v4.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_IPV4 1
#define CONFIG_EXAMPLE_IPV4_ADDR "192.168.0.165"
#define CONFIG_EXAMPLE_PORT 3333
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    // Deterministic POSIX socket shims: the real socket API is redirected to mock_* so the
    // official file (unmodified) and the Auto port observe the identical scripted network.
    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <sys/socket.h>
#include <netdb.h>
#include <arpa/inet.h>
int mock_socket(int domain, int type, int protocol);
int mock_connect(int fd, const struct sockaddr *addr, socklen_t len);
ssize_t mock_send(int fd, const void *buf, size_t n, int flags);
ssize_t mock_recv(int fd, void *buf, size_t n, int flags);
int mock_shutdown(int fd, int how);
int mock_close(int fd);
#define socket mock_socket
#define connect mock_connect
#define send mock_send
#define recv mock_recv
#define shutdown mock_shutdown
#define close mock_close
"#).unwrap();

    let mock_c = scratch.path().join("mock_tcp_client.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include "esp_log.h"
#include "esp_netif.h"

static int g_sock_calls = 0;
static int g_recv_calls = 0;
static char g_rx[128];
static const char *g_host = "192.168.0.165";
static const char *g_payload = "Message from ESP32 ";

int mock_socket(int domain, int type, int protocol) {
    (void)domain; (void)type; (void)protocol;
    g_sock_calls++;
    printf("[NET] socket call=%d\n", g_sock_calls);
    if (g_sock_calls >= 2) { errno = 12; return -1; }
    return 3;
}
int mock_connect(int fd, const struct sockaddr *addr, socklen_t len) {
    (void)addr; (void)len;
    printf("[NET] connect fd=%d\n", fd);
    return 0;
}
ssize_t mock_send(int fd, const void *buf, size_t n, int flags) {
    (void)buf; (void)flags;
    printf("[NET] send fd=%d len=%zu\n", fd, n);
    return (ssize_t)strlen(g_payload);
}
ssize_t mock_recv(int fd, void *buf, size_t n, int flags) {
    (void)fd; (void)n; (void)flags;
    g_recv_calls++;
    if (g_recv_calls == 1) { memcpy(buf, "Echo", 4); printf("[NET] recv len=4\n"); return 4; }
    if (g_recv_calls == 2) { memcpy(buf, "Message from ESP32 ", 19); printf("[NET] recv len=19\n"); return 19; }
    errno = 11; printf("[NET] recv errno=11\n"); return -1;
}
int mock_shutdown(int fd, int how) { printf("[NET] shutdown fd=%d how=%d\n", fd, how); return 0; }
int mock_close(int fd) { printf("[NET] close fd=%d\n", fd); return 0; }

/* Auto FFI helpers */
void tc_log_i(const uint8_t *m, uint64_t ml) { printf("I (example): %.*s\n", (int)ml, (const char *)m); }
void tc_log_e_errno(const uint8_t *m, uint64_t ml, int32_t e) {
    char fmt[160];
    snprintf(fmt, sizeof fmt, "E (example): %.*s\n", (int)ml, (const char *)m);
    printf(fmt, (int)e);
}
int32_t tc_errno(void) { return (int32_t)errno; }
int32_t tc_socket(void) {
    struct sockaddr_in d;
    inet_pton(AF_INET, g_host, &d.sin_addr);
    d.sin_family = AF_INET;
    d.sin_port = htons(3333);
    int s = mock_socket(AF_INET, SOCK_STREAM, IPPROTO_IP);
    if (s >= 0) printf("I (example): Socket created, connecting to %s:%d\n", g_host, 3333);
    return s;
}
int32_t tc_connect(int32_t s) {
    struct sockaddr_in d;
    inet_pton(AF_INET, g_host, &d.sin_addr);
    d.sin_family = AF_INET;
    d.sin_port = htons(3333);
    return mock_connect((int)s, (struct sockaddr *)&d, sizeof(d));
}
int32_t tc_send(int32_t s) { return (int32_t)mock_send((int)s, g_payload, strlen(g_payload), 0); }
int32_t tc_recv(int32_t s, int32_t maxlen) {
    memset(g_rx, 0, sizeof(g_rx));
    return (int32_t)mock_recv((int)s, g_rx, (size_t)maxlen, 0);
}
void tc_rx_term(int32_t len) { g_rx[len] = 0; }
void tc_log_received(int32_t len) { printf("I (example): Received %d bytes from %s:\n", (int)len, g_host); }
void tc_log_rx(void) { printf("I (example): %s\n", g_rx); }
void tc_shutdown_close(int32_t s) {
    printf("E (example): Shutting down socket and restarting...\n");
    mock_shutdown((int)s, 0);
    mock_close((int)s);
}

#ifndef USE_AUTO_ENTRY
extern void tcp_client(void);
int main(void) { tcp_client(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t27-tcp-client-v1",
        "esp_tcp_client",
        &[
            EspFnSpec::pure("tc_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tc_log_e_errno", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tc_errno", vec![], ResOut::I32),
            EspFnSpec::pure("tc_socket", vec![], ResOut::I32),
            EspFnSpec::pure("tc_connect", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tc_send", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tc_recv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("tc_rx_term", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tc_log_received", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("tc_log_rx", vec![], ResOut::Void),
            EspFnSpec::pure("tc_shutdown_close", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    var running = 1
    while running == 1 {
        var sock = 0
        var e = 0
        sock = tc_socket()
        if sock < 0 {
            e = tc_errno()
            tc_log_e_errno("Unable to create socket: errno %d", e)
            running = 0
        } else {
            if tc_connect(sock) != 0 {
                e = tc_errno()
                tc_log_e_errno("Socket unable to connect: errno %d", e)
                running = 0
            } else {
                tc_log_i("Successfully connected")
                var rx = 1
                var len = 0
                while rx == 1 {
                    if tc_send(sock) < 0 {
                        e = tc_errno()
                        tc_log_e_errno("Error occurred during sending: errno %d", e)
                        rx = 0
                    } else {
                        len = tc_recv(sock, 127)
                        if len < 0 {
                            e = tc_errno()
                            tc_log_e_errno("recv failed: errno %d", e)
                            rx = 0
                        } else {
                            tc_rx_term(len)
                            tc_log_received(len)
                            tc_log_rx()
                        }
                    }
                }
                tc_shutdown_close(sock)
            }
        }
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_tcp_client", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_tcp_client", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("I (example): Socket created, connecting to 192.168.0.165:3333"));
    assert!(out_official.contains("E (example): recv failed: errno 11"));
    assert!(out_official.contains("E (example): Unable to create socket: errno 12"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official tcp_client_v4");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official tcp_client_v4");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official tcp_client_v4");

    println!(
        "[TIER27-164 tcp_client] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 27 — EXAMPLE 165: `ethernet/iperf/main/ethernet_iperf_main.c`
// Ethernet iperf Console (FATFS History Mount, Multi-Port esp_netif_new + Console REPL Banner)
// ============================================================================
#[test]
fn t27_165_espidf_ethernet_iperf_console_parity() {
    let scratch = ScratchDir::new("t27_eth_iperf");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("ethernet/iperf/main/ethernet_iperf_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n#define CONFIG_EXAMPLE_STORE_HISTORY 1\n").unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
const char *esp_err_to_name(esp_err_t code);
char *itoa(int value, char *buf, int base);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include "esp_err.h"
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_console.h"), r#"
#pragma once
#include "esp_err.h"
typedef struct esp_console_repl esp_console_repl_t;
typedef struct { const char *prompt; const char *history_save_path; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { int uart_num; int baud_rate; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 256 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .uart_num = 0, .baud_rate = 115200 }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *uart, const esp_console_repl_config_t *repl, esp_console_repl_t **ret);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#).unwrap();
    fs::write(mock_inc.join("esp_eth.h"), "#pragma once\n#include \"esp_err.h\"\ntypedef void *esp_eth_handle_t;\nesp_err_t esp_eth_start(esp_eth_handle_t h);\nvoid *esp_eth_new_netif_glue(esp_eth_handle_t h);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), r#"
#pragma once
#include "esp_err.h"
#include "esp_eth.h"
typedef void esp_netif_t;
typedef struct { int route_prio; const char *if_key; const char *if_desc; } esp_netif_inherent_config_t;
typedef struct { const esp_netif_inherent_config_t *base; const void *stack; } esp_netif_config_t;
#define ESP_NETIF_INHERENT_DEFAULT_ETH() { .route_prio = 50 }
#define ESP_NETIF_NETSTACK_DEFAULT_ETH NULL
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg);
esp_err_t esp_netif_attach(esp_netif_t *n, void *glue);
"#).unwrap();
    fs::write(mock_inc.join("ethernet_init.h"), "#pragma once\n#include \"esp_err.h\"\n#include \"esp_eth.h\"\nesp_err_t example_eth_init(esp_eth_handle_t **handles, uint8_t *port_cnt);\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_fat.h"), r#"
#pragma once
#include "esp_err.h"
typedef int wl_handle_t;
typedef struct { int max_files; bool format_if_mount_failed; } esp_vfs_fat_mount_config_t;
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base_path, const char *part, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl);
"#).unwrap();
    fs::write(mock_inc.join("cmd_system.h"), "#pragma once\nvoid register_system_common(void);\n").unwrap();
    fs::write(mock_inc.join("cmd_ethernet.h"), "#pragma once\nvoid register_ethernet_commands(void);\n").unwrap();
    fs::write(mock_inc.join("iperf_cmd.h"), "#pragma once\nvoid app_register_iperf_commands(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_eth_iperf.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "sdkconfig.h"
#include "esp_log.h"
#include "esp_event.h"
#include "esp_console.h"
#include "esp_eth.h"
#include "esp_netif.h"
#include "ethernet_init.h"
#include "esp_vfs_fat.h"
#include "cmd_system.h"
#include "cmd_ethernet.h"
#include "iperf_cmd.h"

static esp_eth_handle_t g_handles[2] = { (esp_eth_handle_t)(uintptr_t)0x11, (esp_eth_handle_t)(uintptr_t)0x22 };

const char *esp_err_to_name(esp_err_t code) { (void)code; return "ESP_FAIL"; }
char *itoa(int value, char *buf, int base) {
    (void)base;
    buf[0] = (char)('0' + value); buf[1] = 0; return buf;
}
esp_err_t esp_vfs_fat_spiflash_mount_rw_wl(const char *base_path, const char *part, const esp_vfs_fat_mount_config_t *cfg, wl_handle_t *wl) {
    printf("[FAT] mount_rw_wl path=%s base=%s max_files=%d\n", base_path, part, cfg->max_files);
    *wl = 1;
    return ESP_OK;
}
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *uart, const esp_console_repl_config_t *repl, esp_console_repl_t **ret) {
    printf("[CONSOLE] new_repl_uart uart=%d baud=%d prompt=%s history=%s\n", uart->uart_num, uart->baud_rate, repl->prompt,
           repl->history_save_path ? repl->history_save_path : "(none)");
    *ret = (esp_console_repl_t *)(uintptr_t)1;
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) { (void)repl; printf("[CONSOLE] start_repl\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t example_eth_init(esp_eth_handle_t **handles, uint8_t *port_cnt) {
    *handles = g_handles;
    *port_cnt = 2;
    printf("[ETH] example_eth_init ports=2\n");
    return ESP_OK;
}
void *esp_eth_new_netif_glue(esp_eth_handle_t h) { return (void *)h; }
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg) {
    printf("[NETIF] new if_key=%s if_desc=%s route_prio=%d stack=%d\n", cfg->base->if_key, cfg->base->if_desc, cfg->base->route_prio, cfg->stack ? 1 : 0);
    return (esp_netif_t *)(uintptr_t)2;
}
esp_err_t esp_netif_attach(esp_netif_t *n, void *glue) {
    (void)n;
    printf("[ETH] attach handle=0x%llx\n", (unsigned long long)(uintptr_t)glue);
    return ESP_OK;
}
esp_err_t esp_eth_start(esp_eth_handle_t h) { printf("[ETH] start handle=0x%llx\n", (unsigned long long)(uintptr_t)h); return ESP_OK; }
void register_system_common(void) { printf("[CMD] register_system_common\n"); }
void register_ethernet_commands(void) { printf("[CMD] register_ethernet\n"); }
void app_register_iperf_commands(void) { printf("[CMD] register_iperf\n"); }

/* Auto FFI helpers */
void eth_mount_fs(void) {
    static wl_handle_t wl_handle;
    const esp_vfs_fat_mount_config_t mount_config = { .max_files = 4, .format_if_mount_failed = true };
    esp_err_t err = esp_vfs_fat_spiflash_mount_rw_wl("/data", "storage", &mount_config, &wl_handle);
    if (err != ESP_OK) printf("E (eth_example): Failed to mount FATFS (%s)\n", esp_err_to_name(err));
}
static esp_eth_handle_t *s_eth_handles = NULL;
static uint8_t s_eth_port_cnt = 0;
static esp_netif_inherent_config_t g_inh;
void eth_init_begin(void) {
    esp_event_loop_create_default();
    example_eth_init(&s_eth_handles, &s_eth_port_cnt);
    esp_netif_init();
    g_inh = (esp_netif_inherent_config_t)ESP_NETIF_INHERENT_DEFAULT_ETH();
}
int32_t eth_port_cnt(void) { return (int32_t)s_eth_port_cnt; }
void eth_new_netif(int32_t i) {
    esp_netif_config_t cfg = { .base = &g_inh, .stack = ESP_NETIF_NETSTACK_DEFAULT_ETH };
    char if_key_str[10];
    char if_desc_str[10];
    char num_str[3];
    itoa((int)i, num_str, 10);
    strcat(strcpy(if_key_str, "ETH_"), num_str);
    strcat(strcpy(if_desc_str, "eth"), num_str);
    g_inh.if_key = if_key_str;
    g_inh.if_desc = if_desc_str;
    g_inh.route_prio -= (int)i * 5;
    esp_netif_new(&cfg);
}
void eth_attach(int32_t i) { esp_netif_attach((esp_netif_t *)(uintptr_t)2, esp_eth_new_netif_glue(s_eth_handles[i])); }
void eth_start(int32_t i) { esp_eth_start(s_eth_handles[i]); }
void eth_repl_create(void) {
    esp_console_repl_t *repl = NULL;
    esp_console_repl_config_t repl_config = ESP_CONSOLE_REPL_CONFIG_DEFAULT();
    esp_console_dev_uart_config_t uart_config = ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT();
    repl_config.history_save_path = "/data/history.txt";
    repl_config.prompt = "iperf>";
    esp_console_new_repl_uart(&uart_config, &repl_config, &repl);
}
void eth_register_cmds(void) { register_system_common(); app_register_iperf_commands(); register_ethernet_commands(); }
void eth_print_banner(void) {
    printf("\n =======================================================\n");
    printf(" |       Steps to Test Ethernet Bandwidth              |\n");
    printf(" |                                                     |\n");
    printf(" |  1. Enter 'help', check all supported commands      |\n");
    printf(" |  2. Wait ESP32 to get IP from DHCP                  |\n");
    printf(" |  3. Enter 'ethernet info', optional                 |\n");
    printf(" |  4. Server: 'iperf -u -s -i 3'                      |\n");
    printf(" |  5. Client: 'iperf -u -c SERVER_IP -t 60 -i 3'      |\n");
    printf(" |                                                     |\n");
    printf(" =======================================================\n\n");
}
void eth_start_repl(void) { esp_console_start_repl((esp_console_repl_t *)(uintptr_t)1); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) { app_main(); return 0; }
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t27-eth-iperf-v1",
        "esp_eth_iperf",
        &[
            EspFnSpec::pure("eth_mount_fs", vec![], ResOut::Void),
            EspFnSpec::pure("eth_repl_create", vec![], ResOut::Void),
            EspFnSpec::pure("eth_init_begin", vec![], ResOut::Void),
            EspFnSpec::pure("eth_port_cnt", vec![], ResOut::I32),
            EspFnSpec::pure("eth_new_netif", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_attach", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_start", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("eth_register_cmds", vec![], ResOut::Void),
            EspFnSpec::pure("eth_print_banner", vec![], ResOut::Void),
            EspFnSpec::pure("eth_start_repl", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    eth_mount_fs()
    eth_repl_create()
    eth_init_begin()
    let n = eth_port_cnt()
    var i = 0
    while i < n {
        eth_new_netif(i)
        eth_attach(i)
        i = i + 1
    }
    i = 0
    while i < n {
        eth_start(i)
        i = i + 1
    }
    eth_register_cmds()
    eth_print_banner()
    eth_start_repl()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_eth_iperf", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_eth_iperf", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[FAT] mount_rw_wl path=/data base=storage max_files=4"));
    assert!(out_official.contains("[NETIF] new if_key=ETH_1 if_desc=eth1 route_prio=45 stack=0"));
    assert!(out_official.contains(" |  5. Client: 'iperf -u -c SERVER_IP -t 60 -i 3'      |"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official ethernet_iperf_main");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official ethernet_iperf_main");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official ethernet_iperf_main");

    println!(
        "[TIER27-165 ethernet_iperf] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 27 — EXAMPLE 166: `zigbee/light_sample/HA_on_off_light/main/esp_zb_light.c`
// Zigbee HA On/Off Light (BDB Commissioning Signals, Factory-New Steering, ZCL On/Off Attribute,
// ESP_RETURN_ON_FALSE Error Paths & Scheduler Alarm Retry)
// ============================================================================
#[test]
fn t27_166_espidf_zigbee_ha_on_off_light_parity() {
    let scratch = ScratchDir::new("t27_zb_light");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("zigbee/light_sample/HA_on_off_light/main/esp_zb_light.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("ha")).unwrap();

    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#define ZB_ED_ROLE 1
#define CONFIG_IDF_TARGET "esp32c6"
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), r#"
#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out);
"#).unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_INVALID_ARG 0x102
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
const char *esp_err_to_name(esp_err_t code);
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGW(t, fmt, ...) printf("W (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
"#).unwrap();
    fs::write(mock_inc.join("esp_check.h"), r#"
#pragma once
#include "esp_err.h"
#include "esp_log.h"
#define unlikely(x) (x)
#define ESP_RETURN_ON_FALSE(a, err_code, log_tag, format, ...) do { \
        if (unlikely(!(a))) { \
            ESP_LOGE(log_tag, "%s(%d): " format, __FUNCTION__, __LINE__, ##__VA_ARGS__); \
            return err_code; \
        } \
    } while(0)
"#).unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("esp_zigbee_core.h"), r#"
#pragma once
#include "esp_err.h"
#include "freertos/FreeRTOS.h"
typedef enum { ESP_ZB_DEVICE_TYPE_ED = 2 } esp_zb_device_type_t;
typedef enum { ESP_ZB_ED_AGING_TIMEOUT_64MIN = 3 } esp_zb_ed_aging_timeout_t;
typedef struct { esp_zb_ed_aging_timeout_t ed_timeout; uint32_t keep_alive; } esp_zb_zed_cfg_t;
typedef struct { esp_zb_zed_cfg_t zed_cfg; } esp_zb_nwk_cfg_t;
typedef struct { esp_zb_device_type_t esp_zb_role; bool install_code_policy; esp_zb_nwk_cfg_t nwk_cfg; } esp_zb_cfg_t;
typedef uint8_t esp_zb_ieee_addr_t[8];
typedef uint32_t esp_zb_app_signal_type_t;
typedef struct { void *p_app_signal; esp_err_t esp_err_status; } esp_zb_app_signal_t;
typedef void (*esp_zb_callback_t)(uintptr_t param);
typedef int esp_zb_core_action_callback_id_t;
#define ESP_ZB_TRANSCEIVER_ALL_CHANNELS_MASK 0x07FFF800u
#define ZB_RADIO_MODE_NATIVE 0
#define ZB_HOST_CONNECTION_MODE_NONE 0
#define ESP_ZB_ZDO_SIGNAL_SKIP_STARTUP 0x0100
#define ESP_ZB_BDB_SIGNAL_DEVICE_FIRST_START 0x0200
#define ESP_ZB_BDB_SIGNAL_DEVICE_REBOOT 0x0201
#define ESP_ZB_BDB_SIGNAL_STEERING 0x0202
#define ESP_ZB_BDB_MODE_INITIALIZATION 0x01
#define ESP_ZB_BDB_MODE_NETWORK_STEERING 0x02
#define ESP_ZB_ZCL_STATUS_SUCCESS 0
#define ESP_ZB_ZCL_CLUSTER_ID_ON_OFF 0x0006
#define ESP_ZB_ZCL_ATTR_ON_OFF_ON_OFF_ID 0x0000
#define ESP_ZB_ZCL_ATTR_TYPE_BOOL 0x0010
#define ESP_ZB_CORE_SET_ATTR_VALUE_CB_ID 0x0001
typedef struct { int status; int dst_endpoint; uint32_t cluster; } esp_zb_zcl_set_attr_value_info_t;
typedef struct { uint16_t id; struct { uint16_t type; uint8_t size; void *value; } data; } esp_zb_zcl_attr_t;
typedef struct { esp_zb_zcl_set_attr_value_info_t info; esp_zb_zcl_attr_t attribute; } esp_zb_zcl_set_attr_value_message_t;
typedef struct { int on_off; } esp_zb_on_off_light_cfg_t;
#define ESP_ZB_DEFAULT_ON_OFF_LIGHT_CONFIG() { .on_off = 0 }
typedef struct esp_zb_ep_list_s esp_zb_ep_list_t;
typedef struct { int radio_mode; int install_code_policy; } zb_radio_cfg_t;
esp_err_t esp_zb_init(esp_zb_cfg_t *cfg);
esp_zb_ep_list_t *esp_zb_on_off_light_ep_create(uint8_t endpoint, esp_zb_on_off_light_cfg_t *cfg);
void esp_zb_device_register(esp_zb_ep_list_t *ep_list);
void esp_zb_core_action_handler_register(esp_err_t (*handler)(esp_zb_core_action_callback_id_t callback_id, const void *message));
void esp_zb_set_primary_network_channel_set(uint32_t channel_mask);
esp_err_t esp_zb_start(bool install_files);
void esp_zb_stack_main_loop(void);
esp_err_t esp_zb_bdb_start_top_level_commissioning(uint8_t mode_mask);
bool esp_zb_bdb_is_factory_new(void);
void esp_zb_get_extended_pan_id(esp_zb_ieee_addr_t addr);
uint16_t esp_zb_get_pan_id(void);
uint8_t esp_zb_get_current_channel(void);
uint16_t esp_zb_get_short_address(void);
void esp_zb_scheduler_alarm(esp_zb_callback_t cb, uintptr_t param, uint32_t ms);
const char *esp_zb_zdo_signal_to_string(esp_zb_app_signal_type_t sig);
typedef struct { int radio_mode; } esp_zb_radio_config_t;
typedef struct { int host_connection_mode; } esp_zb_host_config_t;
typedef struct { esp_zb_radio_config_t radio_config; esp_zb_host_config_t host_config; } esp_zb_platform_config_t;
esp_err_t esp_zb_platform_config(const esp_zb_platform_config_t *cfg);
"#).unwrap();
    fs::write(mock_inc.join("ha/esp_zigbee_ha_standard.h"), "#pragma once\n#include \"esp_zigbee_core.h\"\n").unwrap();
    fs::write(mock_inc.join("zcl_utility.h"), r#"
#pragma once
#include "esp_zigbee_core.h"
typedef struct { const char *manufacturer_name; const char *model_identifier; } zcl_basic_manufacturer_info_t;
void esp_zcl_utility_add_ep_basic_manufacturer_info(esp_zb_ep_list_t *ep_list, uint8_t endpoint, zcl_basic_manufacturer_info_t *info);
"#).unwrap();

    let mock_c = scratch.path().join("mock_zb_light.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "esp_check.h"
#include "esp_log.h"
#include "nvs_flash.h"
#include "ha/esp_zigbee_ha_standard.h"
#include "zcl_utility.h"
#include "esp_zb_light.h"

#ifndef USE_AUTO_ENTRY
static TaskFunction_t g_task = NULL;
#endif
static bool g_factory_new = false;
static esp_zb_ieee_addr_t g_epan = { 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08 };
static uint16_t g_pan = 0x2AAA, g_short = 0x1234;
static uint8_t g_chan = 15;
static bool g_light = false;
#ifndef USE_AUTO_ENTRY
static esp_zb_callback_t g_alarm_cb = NULL;
static uintptr_t g_alarm_param = 0;
static esp_err_t (*g_action_cb)(esp_zb_core_action_callback_id_t, const void *) = NULL;
static bool g_msg_val = false;
static esp_zb_zcl_set_attr_value_message_t g_msg;
#endif
static jmp_buf g_loop_done;

const char *esp_err_to_name(esp_err_t code) { return code == ESP_OK ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_zb_platform_config(const esp_zb_platform_config_t *cfg) {
    printf("[ZB] platform radio=%d host=%d\n", cfg->radio_config.radio_mode, cfg->host_config.host_connection_mode);
    return ESP_OK;
}
int xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stk, void *arg, int prio, void *out) {
    (void)arg; (void)prio; (void)out;
    printf("[TASK] create %s stack=%u\n", name, (unsigned)stk);
#ifndef USE_AUTO_ENTRY
    g_task = fn;
#else
    (void)fn;
#endif
    return 1;
}
esp_err_t esp_zb_init(esp_zb_cfg_t *cfg) {
    printf("[ZB] init role=%d policy=%d ed_timeout=%d keep_alive=%u\n", (int)cfg->esp_zb_role, cfg->install_code_policy ? 1 : 0,
           (int)cfg->nwk_cfg.zed_cfg.ed_timeout, (unsigned)cfg->nwk_cfg.zed_cfg.keep_alive);
    return ESP_OK;
}
esp_zb_ep_list_t *esp_zb_on_off_light_ep_create(uint8_t endpoint, esp_zb_on_off_light_cfg_t *cfg) {
    printf("[ZB] on_off_light_ep_create ep=%u\n", (unsigned)endpoint);
    (void)cfg;
    return (esp_zb_ep_list_t *)(uintptr_t)1;
}
void esp_zcl_utility_add_ep_basic_manufacturer_info(esp_zb_ep_list_t *ep_list, uint8_t endpoint, zcl_basic_manufacturer_info_t *info) {
    (void)ep_list;
    printf("[ZB] add_ep_basic_mfr ep=%u mfr=%s model=%s\n", (unsigned)endpoint, info->manufacturer_name + 1, info->model_identifier + 1);
}
void esp_zb_device_register(esp_zb_ep_list_t *ep_list) { (void)ep_list; printf("[ZB] device_register\n"); }
void esp_zb_core_action_handler_register(esp_err_t (*handler)(esp_zb_core_action_callback_id_t, const void *)) {
#ifndef USE_AUTO_ENTRY
    g_action_cb = handler;
#else
    (void)handler;
#endif
    printf("[ZB] core_action_handler_register\n");
}
void esp_zb_set_primary_network_channel_set(uint32_t channel_mask) { printf("[ZB] primary_channel_mask=0x%08x\n", (unsigned)channel_mask); }
esp_err_t esp_zb_start(bool install_files) { printf("[ZB] start install_files=%d\n", install_files ? 1 : 0); return ESP_OK; }
void esp_zb_stack_main_loop(void) { printf("[ZB] stack_main_loop\n"); longjmp(g_loop_done, 1); }
esp_err_t esp_zb_bdb_start_top_level_commissioning(uint8_t mode_mask) {
    printf("[ZB] start_top_level_commissioning mode=0x%02x\n", (unsigned)mode_mask);
    return ESP_OK;
}
bool esp_zb_bdb_is_factory_new(void) { return g_factory_new; }
void esp_zb_get_extended_pan_id(esp_zb_ieee_addr_t addr) { memcpy(addr, g_epan, 8); }
uint16_t esp_zb_get_pan_id(void) { return g_pan; }
uint8_t esp_zb_get_current_channel(void) { return g_chan; }
uint16_t esp_zb_get_short_address(void) { return g_short; }
void esp_zb_scheduler_alarm(esp_zb_callback_t cb, uintptr_t param, uint32_t ms) {
    printf("[ZB] scheduler_alarm param=0x%lx ms=%u\n", (unsigned long)param, (unsigned)ms);
#ifndef USE_AUTO_ENTRY
    g_alarm_cb = cb; g_alarm_param = param;
#else
    (void)cb;
#endif
}
const char *esp_zb_zdo_signal_to_string(esp_zb_app_signal_type_t sig) { static char b[32]; snprintf(b, sizeof b, "Zigbee signal(0x%02x)", (unsigned)sig); return b; }
void light_driver_init(bool power) { g_light = power; printf("[LIGHT] init power=%d\n", power ? 1 : 0); }
void light_driver_set_power(bool power) { g_light = power; printf("[LIGHT] set_power=%d\n", power ? 1 : 0); }

/* Auto FFI helpers */
static esp_err_t zb_deferred_driver_init_impl(void) { light_driver_init(LIGHT_DEFAULT_OFF); return ESP_OK; }
int32_t zb_deferred_driver_init(void) { return zb_deferred_driver_init_impl(); }
void zb_log_i(const uint8_t *m, uint64_t ml) { printf("I (ESP_ZB_ON_OFF_LIGHT): %.*s\n", (int)ml, (const char *)m); }
void zb_log_w(const uint8_t *m, uint64_t ml) { printf("W (ESP_ZB_ON_OFF_LIGHT): %.*s\n", (int)ml, (const char *)m); }
void zb_log_deferred(int32_t r) { printf("I (ESP_ZB_ON_OFF_LIGHT): Deferred driver initialization %s\n", r ? "failed" : "successful"); }
void zb_log_factory_new(int32_t fn_) { printf("I (ESP_ZB_ON_OFF_LIGHT): Device started up in %s factory-reset mode\n", fn_ ? "" : "non"); }
int32_t zb_is_factory_new(void) { return esp_zb_bdb_is_factory_new() ? 1 : 0; }
void zb_commission(int32_t mode) { esp_zb_bdb_start_top_level_commissioning((uint8_t)mode); }
void zb_log_joined(void) {
    esp_zb_ieee_addr_t a; esp_zb_get_extended_pan_id(a);
    printf("I (ESP_ZB_ON_OFF_LIGHT): Joined network successfully (Extended PAN ID: %02x:%02x:%02x:%02x:%02x:%02x:%02x:%02x, PAN ID: 0x%04hx, Channel:%d, Short Address: 0x%04hx)\n",
           a[7], a[6], a[5], a[4], a[3], a[2], a[1], a[0], esp_zb_get_pan_id(), esp_zb_get_current_channel(), esp_zb_get_short_address());
}
void zb_log_w_status(const uint8_t *m, uint64_t ml, int32_t e) {
    char fmt[160];
    snprintf(fmt, sizeof fmt, "W (ESP_ZB_ON_OFF_LIGHT): %.*s (status: %%s)\n", (int)ml, (const char *)m);
    printf(fmt, esp_err_to_name((esp_err_t)e));
}
void zb_log_i_status(const uint8_t *m, uint64_t ml, int32_t e) {
    char fmt[160];
    snprintf(fmt, sizeof fmt, "I (ESP_ZB_ON_OFF_LIGHT): %.*s (status: %%s)\n", (int)ml, (const char *)m);
    printf(fmt, esp_err_to_name((esp_err_t)e));
}
void zb_alarm_retry(void) { esp_zb_scheduler_alarm((esp_zb_callback_t)(uintptr_t)0x5A5A, ESP_ZB_BDB_MODE_NETWORK_STEERING, 1000); }
void zb_log_default(int32_t st, int32_t e) {
    printf("I (ESP_ZB_ON_OFF_LIGHT): ZDO signal: %s (0x%x), status: %s\n", esp_zb_zdo_signal_to_string((esp_zb_app_signal_type_t)st), (unsigned)st, esp_err_to_name((esp_err_t)e));
}
void zb_nvs_init(void) { nvs_flash_init(); }
void zb_platform_config(void) {
    esp_zb_platform_config_t config = { .radio_config = ESP_ZB_DEFAULT_RADIO_CONFIG(), .host_config = ESP_ZB_DEFAULT_HOST_CONFIG() };
    esp_zb_platform_config(&config);
}
void zb_task_create_and_run(void) {
    xTaskCreate(NULL, "Zigbee_main", 4096, NULL, 5, NULL);
    if (setjmp(g_loop_done) == 0) {
        esp_zb_cfg_t zb_nwk_cfg = ESP_ZB_ZED_CONFIG();
        esp_zb_init(&zb_nwk_cfg);
        esp_zb_on_off_light_cfg_t light_cfg = ESP_ZB_DEFAULT_ON_OFF_LIGHT_CONFIG();
        esp_zb_ep_list_t *ep = esp_zb_on_off_light_ep_create(HA_ESP_LIGHT_ENDPOINT, &light_cfg);
        zcl_basic_manufacturer_info_t info = { .manufacturer_name = ESP_MANUFACTURER_NAME, .model_identifier = ESP_MODEL_IDENTIFIER };
        esp_zcl_utility_add_ep_basic_manufacturer_info(ep, HA_ESP_LIGHT_ENDPOINT, &info);
        esp_zb_device_register(ep);
        esp_zb_core_action_handler_register(NULL);
        esp_zb_set_primary_network_channel_set(ESP_ZB_PRIMARY_CHANNEL_MASK);
        esp_err_t r = esp_zb_start(false);
        if (r != ESP_OK) exit(1);
        esp_zb_stack_main_loop();
    }
}
static const uint32_t g_sigs[7] = { ESP_ZB_ZDO_SIGNAL_SKIP_STARTUP, ESP_ZB_BDB_SIGNAL_DEVICE_FIRST_START, ESP_ZB_BDB_SIGNAL_STEERING,
                                     ESP_ZB_BDB_SIGNAL_STEERING, ESP_ZB_BDB_SIGNAL_DEVICE_REBOOT, ESP_ZB_BDB_SIGNAL_DEVICE_FIRST_START, 0x77 };
static const esp_err_t g_sig_err[7] = { ESP_OK, ESP_OK, ESP_OK, ESP_FAIL, ESP_OK, ESP_FAIL, ESP_OK };
static const bool g_sig_fn[7] = { false, true, false, false, false, false, false };
int32_t zb_sig_type(int32_t i) { g_factory_new = g_sig_fn[i]; return (int32_t)g_sigs[i]; }
int32_t zb_sig_err(int32_t i) { return (int32_t)g_sig_err[i]; }

static const int g_act_ids[8] = { 1, 1, 1, 1, 1, 1, 1, 0x42 };
/* msg kinds: 0=NULL, 1=bad status, 2=on, 3=off, 4=wrong ep, 5=wrong type, 6=wrong cluster */
static const int g_msg_kind[8] = { 0, 1, 2, 3, 4, 5, 6, 0 };
int32_t zb_action_count(void) { return 8; }
int32_t zb_action_id(int32_t i) { return g_act_ids[i]; }
int32_t zb_msg_valid(int32_t i) { return g_msg_kind[i] == 0 ? 0 : 1; }
int32_t zb_msg_status_ok(int32_t i) { return g_msg_kind[i] == 1 ? 0 : 1; }
int32_t zb_msg_status(int32_t i) { return 1; }
int32_t zb_msg_endpoint(int32_t i) { return g_msg_kind[i] == 4 ? 11 : HA_ESP_LIGHT_ENDPOINT; }
int32_t zb_msg_cluster(int32_t i) { return g_msg_kind[i] == 6 ? 8 : ESP_ZB_ZCL_CLUSTER_ID_ON_OFF; }
int32_t zb_msg_attr(int32_t i) { return ESP_ZB_ZCL_ATTR_ON_OFF_ON_OFF_ID; }
int32_t zb_msg_type(int32_t i) { return g_msg_kind[i] == 5 ? 0x20 : ESP_ZB_ZCL_ATTR_TYPE_BOOL; }
int32_t zb_msg_value(int32_t i) { return g_msg_kind[i] == 2 ? 1 : 0; }
void zb_log_return_false(int32_t line, const uint8_t *m, uint64_t ml) { printf("E (ESP_ZB_ON_OFF_LIGHT): zb_attribute_handler(%d): %.*s\n", (int)line, (int)ml, (const char *)m); }
void zb_log_return_false_d(int32_t line, const uint8_t *m, uint64_t ml, int32_t st) {
    char fmt[160];
    snprintf(fmt, sizeof fmt, "E (ESP_ZB_ON_OFF_LIGHT): zb_attribute_handler(%d): %.*s\n", (int)line, (int)ml, (const char *)m);
    printf(fmt, (int)st);
}
void zb_log_received(int32_t i) {
    printf("I (ESP_ZB_ON_OFF_LIGHT): Received message: endpoint(%d), cluster(0x%x), attribute(0x%x), data size(%d)\n",
           (int)zb_msg_endpoint(i), (unsigned)zb_msg_cluster(i), (unsigned)zb_msg_attr(i), zb_msg_type(i) == ESP_ZB_ZCL_ATTR_TYPE_BOOL ? 1 : 2);
}
void zb_log_light(int32_t st) { printf("I (ESP_ZB_ON_OFF_LIGHT): Light sets to %s\n", st ? "On" : "Off"); }
void zb_light_set_power(int32_t st) { light_driver_set_power(st != 0); }
void zb_log_unknown_action(int32_t id) { printf("W (ESP_ZB_ON_OFF_LIGHT): Receive Zigbee action(0x%x) callback\n", (unsigned)id); }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
extern void esp_zb_app_signal_handler(esp_zb_app_signal_t *signal_struct);
static void deliver(int i) {
    uint32_t sig = g_sigs[i];
    esp_zb_app_signal_t s = { .p_app_signal = &sig, .esp_err_status = g_sig_err[i] };
    g_factory_new = g_sig_fn[i];
    esp_zb_app_signal_handler(&s);
}
static esp_zb_zcl_set_attr_value_message_t make_msg(int kind) {
    esp_zb_zcl_set_attr_value_message_t m;
    memset(&m, 0, sizeof m);
    m.info.status = kind == 1 ? 1 : 0;
    m.info.dst_endpoint = kind == 4 ? 11 : HA_ESP_LIGHT_ENDPOINT;
    m.info.cluster = kind == 6 ? 8 : ESP_ZB_ZCL_CLUSTER_ID_ON_OFF;
    m.attribute.id = ESP_ZB_ZCL_ATTR_ON_OFF_ON_OFF_ID;
    m.attribute.data.type = kind == 5 ? 0x20 : ESP_ZB_ZCL_ATTR_TYPE_BOOL;
    m.attribute.data.size = kind == 5 ? 2 : 1;
    g_msg_val = kind == 2;
    m.attribute.data.value = &g_msg_val;
    return m;
}
int main(void) {
    app_main();
    if (setjmp(g_loop_done) == 0) g_task(NULL);
    int i;
    for (i = 0; i < 7; i++) deliver(i);
    if (g_alarm_cb) g_alarm_cb(g_alarm_param);
    for (i = 0; i < 8; i++) {
        if (g_msg_kind[i] == 0) g_action_cb((esp_zb_core_action_callback_id_t)g_act_ids[i], NULL);
        else { g_msg = make_msg(g_msg_kind[i]); g_action_cb((esp_zb_core_action_callback_id_t)g_act_ids[i], &g_msg); }
    }
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) { return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t27-zb-light-v1",
        "esp_zb_light",
        &[
            EspFnSpec::pure("zb_nvs_init", vec![], ResOut::Void),
            EspFnSpec::pure("zb_platform_config", vec![], ResOut::Void),
            EspFnSpec::pure("zb_task_create_and_run", vec![], ResOut::Void),
            EspFnSpec::pure("zb_sig_type", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_sig_err", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("zb_log_w", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("zb_log_deferred", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_deferred_driver_init", vec![], ResOut::I32),
            EspFnSpec::pure("zb_log_factory_new", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_is_factory_new", vec![], ResOut::I32),
            EspFnSpec::pure("zb_commission", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_log_joined", vec![], ResOut::Void),
            EspFnSpec::pure("zb_log_w_status", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_log_i_status", vec![ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_alarm_retry", vec![], ResOut::Void),
            EspFnSpec::pure("zb_log_default", vec![ResKind::I32, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_action_count", vec![], ResOut::I32),
            EspFnSpec::pure("zb_action_id", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_valid", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_status_ok", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_status", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_endpoint", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_cluster", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_attr", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_type", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_msg_value", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("zb_log_return_false", vec![ResKind::I32, ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("zb_log_return_false_d", vec![ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_log_received", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_log_light", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_light_set_power", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("zb_log_unknown_action", vec![ResKind::I32], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn zb_signal(sig_index int) int {
    let st = zb_sig_type(sig_index)
    let err = zb_sig_err(sig_index)
    if st == 256 {
        zb_log_i("Initialize Zigbee stack")
        zb_commission(1)
    } else if st == 512 {
        if err == 0 {
            let r = zb_deferred_driver_init()
            zb_log_deferred(r)
            let fn_ = zb_is_factory_new()
            zb_log_factory_new(fn_)
            if fn_ != 0 {
                zb_log_i("Start network steering")
                zb_commission(2)
            } else {
                zb_log_i("Device rebooted")
            }
        } else {
            zb_log_w_status("Failed to initialize Zigbee stack", err)
        }
    } else if st == 513 {
        if err == 0 {
            let r = zb_deferred_driver_init()
            zb_log_deferred(r)
            let fn_ = zb_is_factory_new()
            zb_log_factory_new(fn_)
            if fn_ != 0 {
                zb_log_i("Start network steering")
                zb_commission(2)
            } else {
                zb_log_i("Device rebooted")
            }
        } else {
            zb_log_w_status("Failed to initialize Zigbee stack", err)
        }
    } else if st == 514 {
        if err == 0 {
            zb_log_joined()
        } else {
            zb_log_i_status("Network steering was not successful", err)
            zb_alarm_retry()
        }
    } else {
        zb_log_default(st, err)
    }
    return 0
}

fn zb_attribute_handler(i int) int {
    if zb_msg_valid(i) == 0 {
        zb_log_return_false(91, "Empty message")
        return -1
    }
    if zb_msg_status_ok(i) == 0 {
        let st = zb_msg_status(i)
        zb_log_return_false_d(92, "Received message: error status(%d)", st)
        return 258
    }
    zb_log_received(i)
    if zb_msg_endpoint(i) == 10 {
        if zb_msg_cluster(i) == 6 {
            if zb_msg_attr(i) == 0 {
                if zb_msg_type(i) == 16 {
                    let light = zb_msg_value(i)
                    zb_log_light(light)
                    zb_light_set_power(light)
                }
            }
        }
    }
    return 0
}

fn zb_action(i int) int {
    let cb = zb_action_id(i)
    var ret = 0
    if cb == 1 {
        ret = zb_attribute_handler(i)
    } else {
        zb_log_unknown_action(cb)
    }
    return ret
}

fn auto_app_main() int {
    zb_nvs_init()
    zb_platform_config()
    zb_task_create_and_run()
    var i = 0
    while i < 7 {
        zb_signal(i)
        i = i + 1
    }
    zb_commission(2)
    let n = zb_action_count()
    i = 0
    while i < n {
        zb_action(i)
        i = i + 1
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_zb_light", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_zb_light", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("I (ESP_ZB_ON_OFF_LIGHT): Joined network successfully (Extended PAN ID: 08:07:06:05:04:03:02:01, PAN ID: 0x2aaa, Channel:15, Short Address: 0x1234)"));
    assert!(out_official.contains("E (ESP_ZB_ON_OFF_LIGHT): zb_attribute_handler(92): Received message: error status(1)"));
    assert!(out_official.contains("I (ESP_ZB_ON_OFF_LIGHT): Light sets to On"));
    assert!(out_official.contains("[LIGHT] set_power=0"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official esp_zb_light");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official esp_zb_light");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official esp_zb_light");

    println!(
        "[TIER27-166 zb_light] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 27 — EXAMPLE 167: `security/tee/tee_basic/main/tee_main.c`
// ESP-TEE AES-256-CBC (Range-Designated IV/Plaintext, Encrypt/Decrypt Service Calls,
// Expected-Cipher Verification, Hex Log Dump & Failure Paths)
// ============================================================================
#[test]
fn t27_167_espidf_tee_basic_aes_cbc_parity() {
    let scratch = ScratchDir::new("t27_tee_basic");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("security/tee/tee_basic/main/tee_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("aes")).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), r#"
#pragma once
#include <stdio.h>
#include <stdint.h>
#define ESP_LOG_INFO 3
#define ESP_LOGI(t, fmt, ...) printf("I (%s): " fmt "\n", t, ##__VA_ARGS__)
#define ESP_LOGE(t, fmt, ...) printf("E (%s): " fmt "\n", t, ##__VA_ARGS__)
void mock_log_hex(const char *tag, const void *buffer, uint16_t buff_len);
#define ESP_LOG_BUFFER_HEX_LEVEL(tag, buffer, buff_len, level) do { \
        if ((level) == ESP_LOG_INFO) mock_log_hex((tag), (buffer), (uint16_t)(buff_len)); \
    } while (0)
"#).unwrap();
    fs::write(mock_inc.join("aes/esp_aes.h"), r#"
#pragma once
#include <stdint.h>
#define IV_BYTES 16
typedef enum { ESP_AES_ENCRYPT = 0, ESP_AES_DECRYPT = 1 } esp_aes_mode_t;
"#).unwrap();
    fs::write(mock_inc.join("esp_tee.h"), r#"
#pragma once
#include <stdint.h>
uint32_t esp_tee_service_call(uint32_t service_id, uint32_t cmd_id, ...);
"#).unwrap();
    fs::write(mock_inc.join("secure_service_num.h"), "#pragma once\n#define SS_EXAMPLE_SEC_SERV_AES_OP 0x1\n").unwrap();

    let mock_c = scratch.path().join("mock_tee_basic.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdarg.h>
#include "esp_log.h"
#include "esp_err.h"
#include "aes/esp_aes.h"
#include "esp_tee.h"
#include "secure_service_num.h"

static const uint8_t expected_cipher[] = {
    0xee, 0x04, 0x9b, 0xee, 0x95, 0x6f, 0x25, 0x04,
    0x1e, 0x8c, 0xe4, 0x4e, 0x8e, 0x4e, 0x7a, 0xd3
};
static int g_mode = 0;

void mock_log_hex(const char *tag, const void *buffer, uint16_t buff_len) {
    const uint8_t *b = (const uint8_t *)buffer;
    char line[64];
    int n = 0;
    for (int i = 0; i < (int)buff_len; i++) {
        n += snprintf(line + n, sizeof line - (size_t)n, "%02x%s", b[i], i == 7 ? "  " : (i + 1 < buff_len ? " " : ""));
    }
    (void)n;
    printf("I (%s): %04x   %s\n", tag, 0, line);
}

uint32_t esp_tee_service_call(uint32_t service_id, uint32_t cmd_id, ...) {
    va_list ap;
    va_start(ap, cmd_id);
    int op = va_arg(ap, int);
    size_t len = va_arg(ap, size_t);
    uint8_t *iv = va_arg(ap, uint8_t *);
    uint8_t *in = va_arg(ap, uint8_t *);
    uint8_t *out = va_arg(ap, uint8_t *);
    va_end(ap);
    printf("[TEE] call service=%u cmd=%u op=%d len=%zu iv0=%02x in0=%02x\n", (unsigned)service_id, (unsigned)cmd_id, op, len, iv[0], in[0]);
    if (g_mode == 1) {
        for (size_t i = 0; i < len; i++) out[i] = (uint8_t)(in[i] ^ (uint8_t)i);
        return 0x105;
    }
    if (op == ESP_AES_ENCRYPT) {
        for (size_t i = 0; i < len; i++) out[i] = expected_cipher[i];
    } else {
        for (size_t i = 0; i < len; i++) out[i] = in[i];
    }
    return (uint32_t)ESP_OK;
}

/* Auto FFI helpers */
static const uint8_t g_nonce[IV_BYTES] = { [0 ... IV_BYTES - 1] = 0xFF };
static uint8_t g_plain[16], g_cipher[16], g_decrypted[16], g_iv[16];
void tb_begin(void) {
    for (int i = 0; i < 16; i++) { g_plain[i] = 0x3A; g_cipher[i] = 0; g_decrypted[i] = 0; g_iv[i] = 0; }
}
int32_t tb_encrypt(void) {
    memcpy(g_iv, g_nonce, sizeof g_iv);
    return (int32_t)esp_tee_service_call(6, SS_EXAMPLE_SEC_SERV_AES_OP, ESP_AES_ENCRYPT, sizeof g_plain, g_iv, g_plain, g_cipher);
}
int32_t tb_cipher_ok(void) { return memcmp(g_cipher, expected_cipher, sizeof expected_cipher) == 0 ? 1 : 0; }
int32_t tb_decrypt(void) {
    memcpy(g_iv, g_nonce, sizeof g_iv);
    return (int32_t)esp_tee_service_call(6, SS_EXAMPLE_SEC_SERV_AES_OP, ESP_AES_DECRYPT, sizeof g_cipher, g_iv, g_cipher, g_decrypted);
}
int32_t tb_decrypted_ok(void) { return memcmp(g_decrypted, g_plain, sizeof g_plain) == 0 ? 1 : 0; }
void tb_log_i(const uint8_t *m, uint64_t ml) { printf("I (example_tee_basic): %.*s\n", (int)ml, (const char *)m); }
void tb_log_e(const uint8_t *m, uint64_t ml) { printf("E (example_tee_basic): %.*s\n", (int)ml, (const char *)m); }
void tb_log_cipher(void) { mock_log_hex("example_tee_basic", g_cipher, sizeof g_cipher); }

static void run_official_mode(void);

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
static void run_official_mode(void) { app_main(); }
int main(void) { g_mode = 0; run_official_mode(); g_mode = 1; run_official_mode(); return 0; }
#else
static void run_official_mode(void) { }
extern int32_t auto_app_main(void);
int main(void) { g_mode = 0; run_official_mode(); auto_app_main(); g_mode = 1; run_official_mode(); return auto_app_main(); }
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t27-tee-basic-v1",
        "esp_tee_basic",
        &[
            EspFnSpec::pure("tb_begin", vec![], ResOut::Void),
            EspFnSpec::pure("tb_encrypt", vec![], ResOut::I32),
            EspFnSpec::pure("tb_cipher_ok", vec![], ResOut::I32),
            EspFnSpec::pure("tb_decrypt", vec![], ResOut::I32),
            EspFnSpec::pure("tb_decrypted_ok", vec![], ResOut::I32),
            EspFnSpec::pure("tb_log_i", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tb_log_e", vec![ResKind::ViewText], ResOut::Void),
            EspFnSpec::pure("tb_log_cipher", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    tb_begin()
    tb_log_i("AES-256-CBC operations in TEE")
    var ret = tb_encrypt()
    if ret != 0 {
        tb_log_e("Failed to encrypt data!")
    } else {
        if tb_cipher_ok() == 0 {
            tb_log_e("Failed to encrypt data!")
        } else {
            tb_log_i("AES encryption successful!")
        }
    }
    tb_log_i("Cipher text -")
    tb_log_cipher()
    ret = tb_decrypt()
    if ret != 0 {
        tb_log_e("Failed to decrypt data!")
    } else {
        if tb_decrypted_ok() == 0 {
            tb_log_e("Failed to decrypt data!")
        } else {
            tb_log_i("AES decryption successful!")
        }
    }
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_tee_basic", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_tee_basic", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("I (example_tee_basic): AES encryption successful!"));
    assert!(out_official.contains("I (example_tee_basic): 0000   ee 04 9b ee 95 6f 25 04  1e 8c e4 4e 8e 4e 7a d3"));
    assert!(out_official.contains("E (example_tee_basic): Failed to decrypt data!"));
    assert!(out_official.contains("[TEE] call service=6 cmd=1 op=1 len=16 iv0=ff in0=ee"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official tee_main");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official tee_main");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official tee_main");

    println!(
        "[TIER27-167 tee_basic] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 27 — EXAMPLE 168: `bluetooth/nimble/hci/main/main.c`
// NimBLE HCI over UART (NVS Erase-and-Retry on NO_FREE_PAGES / NEW_VERSION_FOUND, DTM Command,
// BT_CONTROLLER_INIT_CONFIG_DEFAULT, Controller Init + ESP_BT_MODE_BLE Enable)
// ============================================================================
#[test]
fn t27_168_espidf_nimble_hci_uart_parity() {
    let scratch = ScratchDir::new("t27_nimble_hci");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("bluetooth/nimble/hci/main/main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_NVS_NO_FREE_PAGES 0x1103
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1104
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGE(t, fmt, ...) printf(\"E (%s): \" fmt \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(mock_inc.join("esp_bt.h"), r#"
#pragma once
#include <stdint.h>
#include "esp_err.h"
#define CONFIG_BT_LE_HCI_INTERFACE_USE_UART 1
#define CONFIG_ENABLE_DTM_CONFIGURATION_COMMAND 1
typedef enum { ESP_BT_MODE_IDLE = 0, ESP_BT_MODE_BLE = 1 } esp_bt_mode_t;
typedef struct { int controller_task_stack_size; int controller_task_prio; int hci_uart_num; int hci_uart_baudrate; } esp_bt_controller_config_t;
#define BT_CONTROLLER_INIT_CONFIG_DEFAULT() { .controller_task_stack_size = 4096, .controller_task_prio = 10, .hci_uart_num = 1, .hci_uart_baudrate = 921600 }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg);
esp_err_t esp_bt_controller_enable(esp_bt_mode_t mode);
"#).unwrap();
    fs::write(mock_inc.join("dtm_configuration_command.h"), "#pragma once\nvoid dtm_configuration_command_enable(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_nimble_hci.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include "esp_log.h"
#include "nvs_flash.h"
#include "esp_bt.h"
#include "dtm_configuration_command.h"

static int g_nvs_call = 0;
static int g_scenario = 0;

esp_err_t nvs_flash_init(void) {
    esp_err_t r = ESP_OK;
    if (g_scenario == 1 && g_nvs_call == 0) r = ESP_ERR_NVS_NO_FREE_PAGES;
    if (g_scenario == 2 && g_nvs_call == 0) r = ESP_ERR_NVS_NEW_VERSION_FOUND;
    g_nvs_call++;
    printf("[NVS] init scenario=%d call=%d -> 0x%x\n", g_scenario, g_nvs_call, (unsigned)r);
    return r;
}
esp_err_t nvs_flash_erase(void) { printf("[NVS] erase\n"); return ESP_OK; }
void dtm_configuration_command_enable(void) { printf("[DTM] configuration_command_enable\n"); }
esp_err_t esp_bt_controller_init(esp_bt_controller_config_t *cfg) {
    printf("[BT] controller_init stack=%d prio=%d uart=%d baud=%d\n", cfg->controller_task_stack_size, cfg->controller_task_prio, cfg->hci_uart_num, cfg->hci_uart_baudrate);
    return ESP_OK;
}
esp_err_t esp_bt_controller_enable(esp_bt_mode_t mode) { printf("[BT] controller_enable mode=%d\n", (int)mode); return ESP_OK; }

/* Auto FFI helpers */
int32_t hci_nvs_init(void) { return (int32_t)nvs_flash_init(); }
void hci_nvs_erase(void) { nvs_flash_erase(); }
void hci_dtm_enable(void) { dtm_configuration_command_enable(); }
void hci_ctrl_init(void) {
    esp_bt_controller_config_t config_opts = BT_CONTROLLER_INIT_CONFIG_DEFAULT();
    esp_err_t r = esp_bt_controller_init(&config_opts);
    if (r != ESP_OK) exit(1);
}
void hci_ctrl_enable(void) {
    esp_err_t r = esp_bt_controller_enable(ESP_BT_MODE_BLE);
    if (r != ESP_OK) exit(1);
}

static void set_scenario(int s) { g_scenario = s; g_nvs_call = 0; }

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    set_scenario(0); app_main();
    set_scenario(1); app_main();
    set_scenario(2); app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) {
    int rc = 0;
    set_scenario(0); rc |= auto_app_main();
    set_scenario(1); rc |= auto_app_main();
    set_scenario(2); rc |= auto_app_main();
    return rc;
}
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t27-nimble-hci-v1",
        "esp_nimble_hci",
        &[
            EspFnSpec::pure("hci_nvs_init", vec![], ResOut::I32),
            EspFnSpec::pure("hci_nvs_erase", vec![], ResOut::Void),
            EspFnSpec::pure("hci_dtm_enable", vec![], ResOut::Void),
            EspFnSpec::pure("hci_ctrl_init", vec![], ResOut::Void),
            EspFnSpec::pure("hci_ctrl_enable", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    var ret = hci_nvs_init()
    if ret == 4355 {
        hci_nvs_erase()
        ret = hci_nvs_init()
    } else if ret == 4356 {
        hci_nvs_erase()
        ret = hci_nvs_init()
    }
    if ret != 0 {
        return 1
    }
    hci_dtm_enable()
    hci_ctrl_init()
    hci_ctrl_enable()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_nimble_hci", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_nimble_hci", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[NVS] init scenario=1 call=1 -> 0x1103"));
    assert!(out_official.contains("[NVS] init scenario=2 call=1 -> 0x1104"));
    assert!(out_official.contains("[BT] controller_init stack=4096 prio=10 uart=1 baud=921600"));
    assert!(out_official.contains("[BT] controller_enable mode=1"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official nimble hci main");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official nimble hci main");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official nimble hci main");

    println!(
        "[TIER27-168 nimble_hci] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 27 — EXAMPLE 169: `openthread/ot_trel/main/esp_ot_trel.c`
// OpenThread TREL (3 eventfds, mDNS Hostname, Wi-Fi Connect, RADIO_MODE_TREL Config, Default Netif,
// CLI Extension & Network Auto Start)
// ============================================================================
#[test]
fn t27_169_espidf_openthread_trel_parity() {
    let scratch = ScratchDir::new("t27_ot_trel");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("openthread/ot_trel/main/esp_ot_trel.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(&mock_inc).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), r#"
#pragma once
#define CONFIG_EXAMPLE_CONNECT_WIFI 1
#define CONFIG_EXAMPLE_CONNECT_ETHERNET 0
#define CONFIG_OPENTHREAD_STATE_INDICATOR_ENABLE 0
#define CONFIG_OPENTHREAD_CLI 1
#define CONFIG_OPENTHREAD_CLI_ESP_EXTENSION 1
#define CONFIG_OPENTHREAD_NETWORK_AUTO_START 1
"#).unwrap();
    fs::write(mock_inc.join("esp_err.h"), r#"
#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != ESP_OK) exit(1); } while (0)
"#).unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, fmt, ...) printf(\"I (%s): \" fmt \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(mock_inc.join("esp_event.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(mock_inc.join("esp_netif.h"), "#pragma once\n#include \"esp_err.h\"\ntypedef void esp_netif_t;\nesp_err_t esp_netif_init(void);\nesp_err_t esp_netif_set_default_netif(esp_netif_t *n);\n").unwrap();
    fs::write(mock_inc.join("esp_netif_types.h"), "#pragma once\n#include \"esp_netif.h\"\n").unwrap();
    fs::write(mock_inc.join("esp_openthread_types.h"), r#"
#pragma once
#include "esp_err.h"
#define RADIO_MODE_TREL 3
#define HOST_CONNECTION_MODE_NONE 0
typedef struct { int radio_mode; } esp_openthread_radio_config_t;
typedef struct { int host_connection_mode; } esp_openthread_host_connection_config_t;
typedef struct { const char *storage_partition_name; int netif_queue_size; int task_queue_size; } esp_openthread_port_config_t;
typedef struct {
    esp_openthread_radio_config_t radio_config;
    esp_openthread_host_connection_config_t host_config;
    esp_openthread_port_config_t port_config;
} esp_openthread_platform_config_t;
typedef struct { int kind; } esp_netif_config_t;
#define ESP_NETIF_DEFAULT_OPENTHREAD() { .kind = 42 }
typedef struct {
    esp_netif_config_t netif_config;
    esp_openthread_platform_config_t platform_config;
} esp_openthread_config_t;
"#).unwrap();
    fs::write(mock_inc.join("esp_openthread.h"), r#"
#pragma once
#include "esp_openthread_types.h"
esp_err_t esp_openthread_start(const esp_openthread_config_t *config);
esp_netif_t *esp_openthread_get_netif(void);
"#).unwrap();
    fs::write(mock_inc.join("esp_openthread_lock.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_openthread_netif_glue.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_vfs_eventfd.h"), "#pragma once\n#include \"esp_err.h\"\ntypedef struct { size_t max_fds; } esp_vfs_eventfd_config_t;\nesp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg);\n").unwrap();
    fs::write(mock_inc.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(mock_inc.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(mock_inc.join("mdns.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t mdns_init(void);\nesp_err_t mdns_hostname_set(const char *hostname);\n").unwrap();
    fs::write(mock_inc.join("ot_examples_common.h"), "#pragma once\nvoid ot_console_start(void);\nvoid ot_network_auto_start(void);\n").unwrap();
    fs::write(mock_inc.join("esp_ot_cli_extension.h"), "#pragma once\nvoid esp_cli_custom_command_init(void);\n").unwrap();

    let mock_c = scratch.path().join("mock_ot_trel.c");
    fs::write(&mock_c, r#"
#include <stdio.h>
#include <stdint.h>
#include "sdkconfig.h"
#include "esp_err.h"
#include "esp_event.h"
#include "esp_log.h"
#include "esp_netif.h"
#include "esp_openthread.h"
#include "esp_openthread_lock.h"
#include "esp_openthread_netif_glue.h"
#include "esp_ot_config.h"
#include "esp_vfs_eventfd.h"
#include "nvs_flash.h"
#include "protocol_examples_common.h"
#include "mdns.h"
#include "ot_examples_common.h"
#include "esp_ot_cli_extension.h"

esp_err_t nvs_flash_init(void) { printf("[NVS] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[EV] create_default\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[NETIF] init\n"); return ESP_OK; }
esp_err_t esp_vfs_eventfd_register(const esp_vfs_eventfd_config_t *cfg) { printf("[VFS] eventfd max_fds=%u\n", (unsigned)cfg->max_fds); return ESP_OK; }
esp_err_t mdns_init(void) { printf("[MDNS] init\n"); return ESP_OK; }
esp_err_t mdns_hostname_set(const char *hostname) { printf("[MDNS] hostname=%s\n", hostname); return ESP_OK; }
esp_err_t example_connect(void) { printf("[CONN] example_connect\n"); return ESP_OK; }
void ot_console_start(void) { printf("[OT] console_start\n"); }
esp_err_t esp_openthread_start(const esp_openthread_config_t *config) {
    printf("[OT] start netif_kind=%d radio=%d host=%d part=%s nq=%d tq=%d\n", config->netif_config.kind,
           config->platform_config.radio_config.radio_mode, config->platform_config.host_config.host_connection_mode,
           config->platform_config.port_config.storage_partition_name, config->platform_config.port_config.netif_queue_size,
           config->platform_config.port_config.task_queue_size);
    return ESP_OK;
}
esp_netif_t *esp_openthread_get_netif(void) { return (esp_netif_t *)(uintptr_t)1; }
esp_err_t esp_netif_set_default_netif(esp_netif_t *n) { (void)n; printf("[NETIF] set_default\n"); return ESP_OK; }
void esp_cli_custom_command_init(void) { printf("[CLI] custom_command_init\n"); }
void ot_network_auto_start(void) { printf("[OT] network_auto_start\n"); }

/* Auto FFI helpers */
void trel_eventfd_register(void) {
    esp_vfs_eventfd_config_t eventfd_config = { .max_fds = 3 };
    esp_vfs_eventfd_register(&eventfd_config);
}
void trel_mdns(void) {
    mdns_init();
    mdns_hostname_set("esp-ot-trel");
}
void trel_ot_start(void) {
    static esp_openthread_config_t config = {
        .netif_config = ESP_NETIF_DEFAULT_OPENTHREAD(),
        .platform_config = {
            .radio_config = ESP_OPENTHREAD_DEFAULT_RADIO_CONFIG(),
            .host_config = ESP_OPENTHREAD_DEFAULT_HOST_CONFIG(),
            .port_config = ESP_OPENTHREAD_DEFAULT_PORT_CONFIG(),
        },
    };
    esp_openthread_start(&config);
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
        "t27-ot-trel-v1",
        "esp_ot_trel",
        &[
            EspFnSpec::pure("trel_eventfd_register", vec![], ResOut::Void),
            EspFnSpec::pure("trel_mdns", vec![], ResOut::Void),
            EspFnSpec::pure("trel_ot_start", vec![], ResOut::Void),
            EspFnSpec::pure("nvs_flash_init", vec![], ResOut::I32),
            EspFnSpec::pure("esp_event_loop_create_default", vec![], ResOut::I32),
            EspFnSpec::pure("esp_netif_init", vec![], ResOut::I32),
            EspFnSpec::pure("example_connect", vec![], ResOut::I32),
            EspFnSpec::pure("ot_console_start", vec![], ResOut::Void),
            EspFnSpec::pure("esp_netif_set_default_netif", vec![], ResOut::Void),
            EspFnSpec::pure("esp_cli_custom_command_init", vec![], ResOut::Void),
            EspFnSpec::pure("ot_network_auto_start", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    if nvs_flash_init() != 0 {
        return 1
    }
    if esp_event_loop_create_default() != 0 {
        return 1
    }
    if esp_netif_init() != 0 {
        return 1
    }
    trel_eventfd_register()
    trel_mdns()
    if example_connect() != 0 {
        return 1
    }
    ot_console_start()
    trel_ot_start()
    esp_netif_set_default_netif()
    esp_cli_custom_command_init()
    ot_network_auto_start()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_ot_trel", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_ot_trel", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("[MDNS] hostname=esp-ot-trel"));
    assert!(out_official.contains("[OT] start netif_kind=42 radio=3 host=0 part=nvs nq=10 tq=10"));
    assert!(out_official.contains("[VFS] eventfd max_fds=3"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official esp_ot_trel");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official esp_ot_trel");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official esp_ot_trel");

    println!(
        "[TIER27-169 ot_trel] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}

// ============================================================================
// TIER 27 — EXAMPLE 170: `system/deep_sleep_wake_stub/main/wake_stub_example_main.c`
// Deep-Sleep Wake Stub (RTC_DATA_ATTR sleep_enter_time, Timer-Wakeup Elapsed ms,
// CONFIG_WAKE_UP_TIME Re-Arm, GPIO12 Isolate & esp_set_deep_sleep_wake_stub)
// ============================================================================
#[test]
fn t27_170_espidf_deep_sleep_wake_stub_parity() {
    let scratch = ScratchDir::new("t27_wake_stub");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("system/deep_sleep_wake_stub/main/wake_stub_example_main.c");
    assert!(official_c.is_file(), "missing {}", official_c.display());
    let official_dir = official_c.parent().unwrap();

    let mock_inc = scratch.path().join("mock_inc");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();

    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n#define CONFIG_WAKE_UP_TIME 10\n#define CONFIG_IDF_TARGET_ESP32 1\n").unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), r#"
#pragma once
#include <stdint.h>
#define portTICK_PERIOD_MS 10
#define RTC_DATA_ATTR
"#).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n#include <stdint.h>\nvoid vTaskDelay(uint32_t ticks);\n").unwrap();
    fs::write(mock_inc.join("esp_sleep.h"), r#"
#pragma once
#include <stdint.h>
#include <sys/time.h>
#include "esp_err.h"
typedef enum { ESP_SLEEP_WAKEUP_UNDEFINED = 0, ESP_SLEEP_WAKEUP_EXT1 = 3, ESP_SLEEP_WAKEUP_TIMER = 4 } esp_sleep_wakeup_cause_t;
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void);
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t time_in_us);
void esp_deep_sleep_start(void);
int mock_ws_gettimeofday(struct timeval *tv, void *tz);
#ifndef MOCK_WS_IMPL
#define gettimeofday(tv, tz) mock_ws_gettimeofday((tv), (tz))
#endif
"#).unwrap();
    fs::write(mock_inc.join("esp_err.h"), "#pragma once\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n").unwrap();
    fs::write(mock_inc.join("esp_wake_stub.h"), "#pragma once\ntypedef void (*esp_wake_stub_fn_t)(void);\nvoid esp_set_deep_sleep_wake_stub(esp_wake_stub_fn_t fn);\n").unwrap();
    fs::write(mock_inc.join("driver/rtc_io.h"), "#pragma once\ntypedef enum { GPIO_NUM_12 = 12 } gpio_num_t;\nvoid rtc_gpio_isolate(gpio_num_t gpio);\n").unwrap();

    let mock_c = scratch.path().join("mock_wake_stub.c");
    fs::write(&mock_c, r#"
#define MOCK_WS_IMPL 1
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include "sdkconfig.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "esp_sleep.h"
#include "esp_err.h"
#include "esp_wake_stub.h"
#include "driver/rtc_io.h"
#include "rtc_wake_stub_example.h"

static esp_sleep_wakeup_cause_t g_cause = ESP_SLEEP_WAKEUP_UNDEFINED;
static long g_sec = 0, g_usec = 0;
static esp_wake_stub_fn_t g_stub = NULL;

void wake_stub_example(void) { printf("[STUB] wake_stub_example\n"); }
int mock_ws_gettimeofday(struct timeval *tv, void *tz) { (void)tz; tv->tv_sec = g_sec; tv->tv_usec = g_usec; return 0; }
esp_sleep_wakeup_cause_t esp_sleep_get_wakeup_cause(void) { return g_cause; }
esp_err_t esp_sleep_enable_timer_wakeup(uint64_t us) { printf("[SLEEP] timer_us=%llu\n", (unsigned long long)us); return ESP_OK; }
void esp_deep_sleep_start(void) { printf("[SLEEP] deep_sleep_start\n"); }
void vTaskDelay(uint32_t ticks) { printf("[TASK] delay ticks=%u\n", (unsigned)ticks); }
void rtc_gpio_isolate(gpio_num_t gpio) { printf("[RTCIO] isolate gpio=%d\n", (int)gpio); }
void esp_set_deep_sleep_wake_stub(esp_wake_stub_fn_t fn) { g_stub = fn; printf("[STUB] set_deep_sleep_wake_stub=%d\n", fn == wake_stub_example ? 1 : 0); }

/* Auto FFI helpers */
static struct timeval g_auto_sleep_enter = { 0, 0 };
int32_t ws_sleep_ms(void) {
    struct timeval now;
    mock_ws_gettimeofday(&now, NULL);
    return (int32_t)((now.tv_sec - g_auto_sleep_enter.tv_sec) * 1000 + (now.tv_usec - g_auto_sleep_enter.tv_usec) / 1000);
}
int32_t ws_cause(void) { return (int32_t)esp_sleep_get_wakeup_cause(); }
void ws_delay(void) { vTaskDelay(1000 / portTICK_PERIOD_MS); }
void ws_arm_wakeup(void) {
    const int wakeup_time_sec = CONFIG_WAKE_UP_TIME;
    printf("Enabling timer wakeup, %ds\n", wakeup_time_sec);
    esp_sleep_enable_timer_wakeup((uint64_t)wakeup_time_sec * 1000000);
    rtc_gpio_isolate(GPIO_NUM_12);
}
void ws_log_wake(int32_t ms) { printf("Wake up from timer. Time spent in deep sleep: %dms\n", (int)ms); }
void ws_set_stub_and_enter(void) {
    esp_set_deep_sleep_wake_stub(wake_stub_example);
    printf("Entering deep sleep\n");
    mock_ws_gettimeofday(&g_auto_sleep_enter, NULL);
    esp_deep_sleep_start();
}

static void boot(int cause, long elapsed_ms) {
    g_cause = (esp_sleep_wakeup_cause_t)cause;
    g_sec = elapsed_ms / 1000; g_usec = (elapsed_ms % 1000) * 1000;
    printf("[BOOT] cause=%d elapsed_ms=%ld\n", cause, elapsed_ms);
}

#ifndef USE_AUTO_ENTRY
extern void app_main(void);
int main(void) {
    boot(0, 0); app_main();
    boot(4, 10005); app_main();
    boot(3, 7250); app_main();
    boot(4, 20003); app_main();
    return 0;
}
#else
extern int32_t auto_app_main(void);
int main(void) {
    boot(0, 0); auto_app_main();
    boot(4, 10005); auto_app_main();
    boot(3, 7250); auto_app_main();
    boot(4, 20003); auto_app_main();
    return 0;
}
#endif
"#).unwrap();

    let foreign = admit_esp_foreign(
        "t27-wake-stub-v1",
        "esp_wake_stub",
        &[
            EspFnSpec::pure("ws_sleep_ms", vec![], ResOut::I32),
            EspFnSpec::pure("ws_cause", vec![], ResOut::I32),
            EspFnSpec::pure("ws_delay", vec![], ResOut::Void),
            EspFnSpec::pure("ws_arm_wakeup", vec![], ResOut::Void),
            EspFnSpec::pure("ws_log_wake", vec![ResKind::I32], ResOut::Void),
            EspFnSpec::pure("ws_set_stub_and_enter", vec![], ResOut::Void),
        ],
    );

    let auto_src = r#"
fn auto_app_main() int {
    let sleep_time_ms = ws_sleep_ms()
    if ws_cause() == 4 {
        ws_log_wake(sleep_time_ms)
    }
    ws_delay()
    ws_arm_wakeup()
    ws_set_stub_and_enter()
    return 0
}

fn main() int {
    return auto_app_main()
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t27_wake_stub", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t27_wake_stub", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let out_official = build_and_run_host_c(&scratch.path().join("official"), &[&official_c, &mock_c], &[&mock_inc, official_dir], &[], false);
    let out_aao = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_opt_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_aas = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_c], &[&trip.aa_std_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], true);
    let out_ra = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_c], &[&trip.ra_dir, &mock_inc, official_dir], &["-DUSE_AUTO_ENTRY"], false);

    assert!(out_official.contains("Wake up from timer. Time spent in deep sleep: 10005ms"));
    assert!(out_official.contains("Wake up from timer. Time spent in deep sleep: 12753ms"));
    assert!(out_official.contains("Enabling timer wakeup, 10s"));
    assert!(out_official.contains("[RTCIO] isolate gpio=12"));
    assert!(out_official.contains("[STUB] set_deep_sleep_wake_stub=1"));
    assert_eq!(out_aao, out_official, "AA2C-opt mismatch vs official wake_stub_example_main");
    assert_eq!(out_aas, out_official, "AA2C-std mismatch vs official wake_stub_example_main");
    assert_eq!(out_ra, out_official, "RA2C mismatch vs official wake_stub_example_main");

    println!(
        "[TIER27-170 wake_stub] 4-way EXACT PARITY | lines: aao={} aas={} ra={} | temps: aao={} aas={} ra={}\n{}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps, rv32
    );
}
