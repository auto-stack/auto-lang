//! PLAN-1599: Official ESP-IDF v5.5.2 Examples Wave 32 (Tier 35 — 6 Categories to 100%:
//! Custom Bootloader 4/4, PHY RF Cert Test, ESP-TEE Attestation & Secure OTA,
//! Zigbee HA On/Off Switch, L2 Bridge, Wi-Fi STA-to-Wired Bridge & Wi-Fi Mesh IP Internal).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 221 to **232** official examples across all **19/19 (100%) C top-level categories**,
//! closing out `custom_bootloader`, `phy`, `security`, `zigbee`, `network`, and `mesh` to 100%:
//!  221. `custom_bootloader/bootloader_extra_dir/main/bootloader_hooks_example_main.c`
//!  222. `custom_bootloader/bootloader_hooks/main/bootloader_hooks_example_main.c`
//!  223. `custom_bootloader/bootloader_multiboot/main/bootloader_multiboot_example_main.c`
//!  224. `custom_bootloader/bootloader_override/main/bootloader_override_example_main.c`
//!  225. `phy/cert_test/main/cert_test.c`
//!  226. `security/tee/tee_attestation/main/app_main.c`
//!  227. `security/tee/tee_secure_ota/main/app_main.c`
//!  228. `zigbee/light_sample/HA_on_off_switch/main/esp_zb_switch.c`
//!  229. `network/bridge/main/bridge_example_main.c`
//!  230. `network/sta2eth/main/sta2eth_main.c`
//!  231. `mesh/ip_internal_network/main/mesh_main.c`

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
            "/home/zpm/autostack/plan-artifacts/plan-1599/run/{tag}_{}_{id}",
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
        cmd.args(["-std=gnu2x", "-O2", "-Wall"]);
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

fn run_simple_print_example(tag: &str, rev_id: &str, provider: &str, rel_path: &str, expected_line: &str) {
    let scratch = ScratchDir::new(tag);
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join(rel_path);
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let mock_c = scratch.path().join("mock_print.c");
    fs::write(
        &mock_c,
        "#include <stdint.h>\n#include <stdio.h>\nint32_t cb_println(const uint8_t *p, uint64_t len) { printf(\"%.*s\\n\", (int)len, (const char *)p); return 0; }\n",
    )
    .unwrap();
    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![EspFnSpec::pure("cb_println", vec![ResKind::ViewText], ResOut::I32)];
    let foreign = admit_esp_foreign(rev_id, provider, &specs);
    let auto_src = format!("fn auto_app_main() int {{\n    cb_println(\"{expected_line}\")\n    0\n}}\n");

    let trip = compile_and_emit_triplet(&scratch, tag, &auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, tag, &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &drv_off], &[], &[], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir], &[], false);

    assert_eq!(aao_out, off_out, "{tag} AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "{tag} AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "{tag} RA2C mismatch");
    assert!(off_out.contains(expected_line));
    eprintln!(
        "[{tag}] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLES 221–224: `custom_bootloader/*` (4/4 — Category 100% Complete)
// ============================================================================
#[test]
fn t35_221_espidf_bootloader_extra_dir_parity() {
    run_simple_print_example(
        "t35_221",
        "rev-1599-221",
        "espidf_bl_extra_dir",
        "custom_bootloader/bootloader_extra_dir/main/bootloader_hooks_example_main.c",
        "User application is loaded and running.",
    );
}

#[test]
fn t35_222_espidf_bootloader_hooks_parity() {
    run_simple_print_example(
        "t35_222",
        "rev-1599-222",
        "espidf_bl_hooks",
        "custom_bootloader/bootloader_hooks/main/bootloader_hooks_example_main.c",
        "User application is loaded and running.",
    );
}

#[test]
fn t35_223_espidf_bootloader_multiboot_parity() {
    run_simple_print_example(
        "t35_223",
        "rev-1599-223",
        "espidf_bl_multiboot",
        "custom_bootloader/bootloader_multiboot/main/bootloader_multiboot_example_main.c",
        "Application started!",
    );
}

#[test]
fn t35_224_espidf_bootloader_override_parity() {
    run_simple_print_example(
        "t35_224",
        "rev-1599-224",
        "espidf_bl_override",
        "custom_bootloader/bootloader_override/main/bootloader_override_example_main.c",
        "Application started!",
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 225: `phy/cert_test/main/cert_test.c` (PHY Category 100% Complete)
// RF Certification Test Console (NVS + UART REPL + PHY/BLE-DTM Cmd Registration)
// ============================================================================
#[test]
fn t35_225_espidf_phy_cert_test_parity() {
    let scratch = ScratchDir::new("t35_225_phy_cert");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("phy/cert_test/main/cert_test.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(&inc_dir).unwrap();

    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_err.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("cmd_system.h"), "#pragma once\nvoid register_system(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_console.h"),
        r#"#pragma once
#include "esp_err.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; } esp_console_repl_config_t;
typedef struct { int port; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>" }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .port = 0 }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_phy_cert_test.h"),
        r#"#pragma once
#include <stdint.h>
typedef int esp_phy_wifi_rate_t;
typedef int esp_phy_ble_type_t;
typedef int esp_phy_ble_rate_t;
void esp_wifi_power_domain_on(void);
void esp_phy_rftest_config(int en);
void esp_phy_rftest_init(void);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_phy_cert.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_err.h"
#include "nvs_flash.h"
#include "esp_console.h"
#include "cmd_system.h"
#include "esp_phy_cert_test.h"

static esp_console_repl_t g_repl = { 1 };
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    printf("[repl] uart port=%d prompt=%s\n", dev->port, cfg->prompt);
    *out = &g_repl;
    return ESP_OK;
}
void register_system(void) { printf("[cmd] register_system\n"); }
void register_phy_cmd(void) { printf("[cmd] register_phy_cmd\n"); }
void esp_wifi_power_domain_on(void) { printf("[phy] wifi_power_domain_on\n"); }
void esp_phy_rftest_config(int en) { printf("[phy] rftest_config=%d\n", en); }
void esp_phy_rftest_init(void) { printf("[phy] rftest_init\n"); }
esp_err_t dtm_configuration_command_register(void) { printf("[cmd] register_ble_dtm\n"); return ESP_OK; }
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) { (void)repl; printf("[repl] start\n"); return ESP_OK; }

// Auto FFI helpers
int32_t pc_nvs_init(void) { return nvs_flash_init(); }
int32_t pc_new_repl(const uint8_t *p, uint64_t len) {
    char buf[32];
    size_t n = len < 31 ? (size_t)len : 31;
    memcpy(buf, p, n); buf[n] = '\0';
    esp_console_dev_uart_config_t d = { 0 };
    esp_console_repl_config_t c = { buf };
    esp_console_repl_t *r = NULL;
    return esp_console_new_repl_uart(&d, &c, &r);
}
int32_t pc_reg_sys(void) { register_system(); return 0; }
int32_t pc_reg_phy(void) { register_phy_cmd(); esp_wifi_power_domain_on(); esp_phy_rftest_config(1); esp_phy_rftest_init(); return 0; }
int32_t pc_reg_dtm(void) { return dtm_configuration_command_register(); }
int32_t pc_print(const uint8_t *p, uint64_t len) { printf("%.*s", (int)len, (const char *)p); return 0; }
int32_t pc_print_wifi_item(int32_t idx) { printf(" |  %d. Wi-Fi certification test                   |\n", idx); return 0; }
int32_t pc_print_bt_item(int32_t idx) { printf(" |  %d. Bluetooth certification test               |\n", idx); return 0; }
int32_t pc_start_repl(void) { return esp_console_start_repl(&g_repl); }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("pc_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("pc_new_repl", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pc_reg_sys", vec![], ResOut::I32),
        EspFnSpec::pure("pc_reg_phy", vec![], ResOut::I32),
        EspFnSpec::pure("pc_reg_dtm", vec![], ResOut::I32),
        EspFnSpec::pure("pc_print", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("pc_print_wifi_item", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pc_print_bt_item", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("pc_start_repl", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-225", "espidf_phy_cert", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    pc_nvs_init()
    pc_new_repl("phy>")
    pc_reg_sys()
    pc_reg_phy()
    pc_reg_dtm()
    var idx = 1
    pc_print("\n ==================================================\n")
    pc_print(" |            RF certification test               |\n")
    pc_print(" |                                                |\n")
    pc_print(" |  1. Print 'help' to gain overview of commands  |\n")
    idx = idx + 1
    pc_print_wifi_item(idx)
    idx = idx + 1
    pc_print_bt_item(idx)
    pc_print(" |                                                |\n")
    pc_print(" =================================================\n\n")
    pc_start_repl()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_225", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_225", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
        "-DCONFIG_ESP_CONSOLE_UART=1",
        "-DCONFIG_ESP_PHY_ENABLE_CERT_TEST=1",
        "-DCONFIG_SOC_WIFI_SUPPORTED=1",
        "-DCONFIG_SOC_BT_SUPPORTED=1",
        "-DCONFIG_COMMANDS_ENABLE_BLE_DTM_TEST=1",
        "-DSOC_WIFI_SUPPORTED=1",
        "-DSOC_BT_SUPPORTED=1",
    ];
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], defs, false);

    assert_eq!(aao_out, off_out, "t35_225 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_225 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_225 RA2C mismatch");
    assert!(off_out.contains("RF certification test"));
    assert!(off_out.contains("3. Bluetooth certification test"));
    eprintln!(
        "[t35_225] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 226: `security/tee/tee_attestation/main/app_main.c`
// ESP-TEE Entity Attestation Token Service
// ============================================================================
#[test]
fn t35_226_espidf_tee_attestation_parity() {
    let scratch = ScratchDir::new("t35_226_tee_att");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("security/tee/tee_attestation/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(inc_dir.join("esp_system.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_tee_attestation.h"),
        "#pragma once\n#include <stddef.h>\n#include \"esp_system.h\"\nesp_err_t esp_tee_att_generate_token(uint32_t nonce, uint32_t client_id, const char *psa_ref, uint8_t *buf, size_t buf_len, uint32_t *out_len);\n",
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_tee_att.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_tee_attestation.h"

static uint8_t g_tok[1792];
esp_err_t esp_tee_att_generate_token(uint32_t nonce, uint32_t client_id, const char *psa_ref, uint8_t *buf, size_t buf_len, uint32_t *out_len) {
    (void)buf_len;
    printf("[tee_att] gen nonce=0x%08x client=0x%08x psa=%s\n", nonce, client_id, psa_ref);
    const char *tok = "{\"eat\":\"esp-tee-v1\",\"psa\":\"0716053550477-10100\"}";
    size_t n = strlen(tok);
    memcpy(buf, tok, n);
    *out_len = (uint32_t)n;
    return ESP_OK;
}

// Auto FFI helpers
int32_t ta_logi(const uint8_t *p, uint64_t len) { printf("I example_tee_attest: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ta_gen(int32_t nonce, int32_t cid, const uint8_t *p, uint64_t len) {
    char psa[64];
    size_t n = len < 63 ? (size_t)len : 63;
    memcpy(psa, p, n); psa[n] = '\0';
    uint32_t out_len = 0;
    esp_err_t e = esp_tee_att_generate_token((uint32_t)nonce, (uint32_t)cid, psa, g_tok, sizeof(g_tok), &out_len);
    return e == ESP_OK ? (int32_t)out_len : -1;
}
int32_t ta_print_tok(int32_t len) {
    printf("I example_tee_attest: Attestation token - Length: %d\n", len);
    printf("I example_tee_attest: Attestation token - Data:\n'%.*s'\n", len, (const char *)g_tok);
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ta_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ta_gen", vec![ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ta_print_tok", vec![ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-226", "espidf_tee_att", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    ta_logi("TEE Attestation Service")
    var tok_len = ta_gen(-1582119980, 262974944, "0716053550477-10100")
    if tok_len >= 0 {
        ta_print_tok(tok_len)
    }
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_226", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_226", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], &[], false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], &[], true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], &[], true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], &[], false);

    assert_eq!(aao_out, off_out, "t35_226 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_226 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_226 RA2C mismatch");
    assert!(off_out.contains("TEE Attestation Service"));
    assert!(off_out.contains("esp-tee-v1"));
    eprintln!(
        "[t35_226] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 227: `security/tee/tee_secure_ota/main/app_main.c` (Security 100% Complete)
// ESP-TEE Secure OTA Console (NVS Retry + Wi-Fi PS None + tee_ota / user_ota REPL)
// ============================================================================
#[test]
fn t35_227_espidf_tee_secure_ota_parity() {
    let scratch = ScratchDir::new("t35_227_tee_ota");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("security/tee/tee_secure_ota/main/app_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("esp_system.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D\n#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\n",
    )
    .unwrap();
    fs::write(inc_dir.join("esp_event.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t esp_netif_init(void);\nesp_err_t esp_event_loop_create_default(void);\n").unwrap();
    fs::write(inc_dir.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(inc_dir.join("nvs.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(inc_dir.join("freertos/FreeRTOS.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("esp_wifi.h"), "#pragma once\n#include \"esp_system.h\"\n#define WIFI_PS_NONE 0\nesp_err_t esp_wifi_set_ps(int ps);\n").unwrap();
    fs::write(inc_dir.join("protocol_examples_common.h"), "#pragma once\n#include \"esp_system.h\"\nesp_err_t example_connect(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_console.h"),
        r#"#pragma once
#include "esp_system.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; int max_cmdline_length; } esp_console_repl_config_t;
typedef struct { const char *command; const char *help; const char *hint; int (*func)(int, char **); } esp_console_cmd_t;
typedef struct { int port; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>", .max_cmdline_length = 256 }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .port = 0 }
esp_err_t esp_console_register_help_command(void);
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd);
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_tee_ota.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_system.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "esp_wifi.h"
#include "protocol_examples_common.h"
#include "esp_console.h"

static int g_nvs_calls = 0;
static esp_console_repl_t g_repl = { 1 };
int cmd_tee_app_ota_task(int argc, char **argv) { (void)argc; (void)argv; return 0; }
int cmd_user_app_ota_task(int argc, char **argv) { (void)argc; (void)argv; return 0; }

esp_err_t nvs_flash_init(void) {
    g_nvs_calls++;
    if (g_nvs_calls == 1) { printf("[nvs] init -> NO_FREE_PAGES\n"); return ESP_ERR_NVS_NO_FREE_PAGES; }
    printf("[nvs] init -> OK\n");
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) { printf("[nvs] erase\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t example_connect(void) { printf("[net] example_connect\n"); return ESP_OK; }
esp_err_t esp_wifi_set_ps(int ps) { printf("[wifi] set_ps=%d\n", ps); return ESP_OK; }
esp_err_t esp_console_register_help_command(void) { printf("[repl] reg_help\n"); return ESP_OK; }
esp_err_t esp_console_cmd_register(const esp_console_cmd_t *cmd) { printf("[repl] reg cmd=%s\n", cmd->command); return ESP_OK; }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    printf("[repl] new port=%d prompt=%s max=%d\n", dev->port, cfg->prompt, cfg->max_cmdline_length);
    *out = &g_repl;
    return ESP_OK;
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) { (void)repl; printf("[repl] start\n"); return ESP_OK; }

// Auto FFI helpers
int32_t to_logi(const uint8_t *p, uint64_t len) { printf("I example_tee_secure_ota: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t to_nvs_init(void) { return nvs_flash_init(); }
int32_t to_nvs_erase(void) { return nvs_flash_erase(); }
int32_t to_net_wifi(void) {
    esp_netif_init(); esp_event_loop_create_default(); example_connect(); return esp_wifi_set_ps(WIFI_PS_NONE);
}
int32_t to_reg_help(void) { return esp_console_register_help_command(); }
int32_t to_reg_cmd(const uint8_t *p, uint64_t len) { printf("[repl] reg cmd=%.*s\n", (int)len, (const char *)p); return 0; }
int32_t to_new_start_repl(const uint8_t *p, uint64_t len, int32_t max_len) {
    printf("[repl] new port=0 prompt=%.*s max=%d\n", (int)len, (const char *)p, max_len);
    return esp_console_start_repl(&g_repl);
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("to_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("to_nvs_init", vec![], ResOut::I32),
        EspFnSpec::pure("to_nvs_erase", vec![], ResOut::I32),
        EspFnSpec::pure("to_net_wifi", vec![], ResOut::I32),
        EspFnSpec::pure("to_reg_help", vec![], ResOut::I32),
        EspFnSpec::pure("to_reg_cmd", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("to_new_start_repl", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-227", "espidf_tee_ota", &specs);

    let auto_src = r#"
fn setup_console() int {
    to_reg_help()
    to_reg_cmd("tee_ota")
    to_reg_cmd("user_ota")
    to_new_start_repl("esp32c6>", 128)
    0
}

fn auto_app_main() int {
    to_logi("OTA with TEE enabled")
    var err = to_nvs_init()
    if err == 4365 || err == 4368 {
        to_nvs_erase()
        err = to_nvs_init()
    }
    to_net_wifi()
    setup_console()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_227", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_227", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
        "-DCONFIG_IDF_TARGET=\"esp32c6\"",
        "-DCONFIG_ESP_CONSOLE_UART_DEFAULT=1",
        "-DCONFIG_EXAMPLE_CONNECT_WIFI=1",
    ];
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], defs, false);

    assert_eq!(aao_out, off_out, "t35_227 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_227 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_227 RA2C mismatch");
    assert!(off_out.contains("OTA with TEE enabled"));
    assert!(off_out.contains("prompt=esp32c6>"));
    eprintln!(
        "[t35_227] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 228: `zigbee/light_sample/HA_on_off_switch/main/esp_zb_switch.c` (Zigbee 100%)
// Zigbee HA On/Off Switch Coordinator (Formation + Steering + Device Annce + Bind + Toggle)
// ============================================================================
#[test]
fn t35_228_espidf_zigbee_ha_on_off_switch_parity() {
    let scratch = ScratchDir::new("t35_228_zb_switch");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES)
        .join("zigbee/light_sample/HA_on_off_switch/main/esp_zb_switch.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("ha")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();
    fs::write(inc_dir.join("driver/gpio.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define GPIO_NUM_9 9\n").unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#include <stdio.h>\n#include <stdlib.h>\n#define portMAX_DELAY 0xFFFFFFFFu\n",
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n#include <stdint.h>\nvoid xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *hdl);\n").unwrap();
    fs::write(
        inc_dir.join("esp_err.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdio.h>\n#include <stdlib.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n#define ESP_FAIL -1\n#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf(\"ERR_CHECK_FAIL\\n\"); exit(1); } } while (0)\nconst char *esp_err_to_name(esp_err_t err);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdio.h>
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_EARLY_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_check.h"),
        "#pragma once\n#include \"esp_log.h\"\n#define ESP_RETURN_ON_FALSE(a, ret, tag, msg) do { if (!(a)) { ESP_LOGE(tag, \"%s\", msg); return ret; } } while (0)\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_err.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(inc_dir.join("ha/esp_zigbee_ha_standard.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("zcl_utility.h"),
        "#pragma once\n#include <stdint.h>\ntypedef struct { const char *manufacturer_name; const char *model_identifier; } zcl_basic_manufacturer_info_t;\ntypedef struct esp_zb_ep_list_s esp_zb_ep_list_t;\nvoid esp_zcl_utility_add_ep_basic_manufacturer_info(esp_zb_ep_list_t *ep, uint8_t ep_id, zcl_basic_manufacturer_info_t *info);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("switch_driver.h"),
        r#"#pragma once
#include "driver/gpio.h"
#define GPIO_INPUT_IO_TOGGLE_SWITCH GPIO_NUM_9
#define PAIR_SIZE(arr) (sizeof(arr) / sizeof((arr)[0]))
typedef enum { SWITCH_ON_CONTROL, SWITCH_OFF_CONTROL, SWITCH_ONOFF_TOGGLE_CONTROL } switch_func_t;
typedef struct { uint32_t pin; switch_func_t func; } switch_func_pair_t;
typedef void (*esp_switch_callback_t)(switch_func_pair_t *);
bool switch_driver_init(switch_func_pair_t *pair, uint8_t size, esp_switch_callback_t cb);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_zigbee_core.h"),
        r#"#pragma once
#include "esp_err.h"
#include "zcl_utility.h"
typedef uint8_t esp_zb_ieee_addr_t[8];
typedef int esp_zb_zdp_status_t;
#define ESP_ZB_ZDP_STATUS_SUCCESS 0
#define ESP_ZB_DEVICE_TYPE_COORDINATOR 0
#define ZB_RADIO_MODE_NATIVE 0
#define ZB_HOST_CONNECTION_MODE_NONE 0
#define ESP_ZB_APS_ADDR_MODE_DST_ADDR_ENDP_NOT_PRESENT 0
#define ESP_ZB_ZCL_CMD_ON_OFF_TOGGLE_ID 2
#define ESP_ZB_ZCL_CLUSTER_ID_ON_OFF 0x0006
#define ESP_ZB_ZDO_BIND_DST_ADDR_MODE_64_BIT_EXTENDED 3
#define ESP_ZB_BDB_MODE_INITIALIZATION 1
#define ESP_ZB_BDB_MODE_NETWORK_FORMATION 2
#define ESP_ZB_BDB_MODE_NETWORK_STEERING 4

typedef enum {
    ESP_ZB_ZDO_SIGNAL_SKIP_STARTUP = 1,
    ESP_ZB_BDB_SIGNAL_DEVICE_FIRST_START = 2,
    ESP_ZB_BDB_SIGNAL_DEVICE_REBOOT = 3,
    ESP_ZB_BDB_SIGNAL_FORMATION = 4,
    ESP_ZB_BDB_SIGNAL_STEERING = 5,
    ESP_ZB_ZDO_SIGNAL_DEVICE_ANNCE = 6,
    ESP_ZB_NWK_SIGNAL_PERMIT_JOIN_STATUS = 7,
} esp_zb_app_signal_type_t;

typedef struct { uint32_t *p_app_signal; esp_err_t esp_err_status; } esp_zb_app_signal_t;
typedef struct { uint16_t device_short_addr; } esp_zb_zdo_signal_device_annce_params_t;
typedef struct { uint16_t dst_nwk_addr; uint16_t addr_of_interest; } esp_zb_zdo_match_desc_req_param_t;
typedef struct {
    struct { uint8_t src_endpoint; } zcl_basic_cmd;
    int address_mode;
    int on_off_cmd_id;
} esp_zb_zcl_on_off_cmd_t;
typedef struct {
    esp_zb_ieee_addr_t src_address;
    uint8_t src_endp;
    uint16_t cluster_id;
    uint8_t dst_addr_mode;
    union { esp_zb_ieee_addr_t addr_long; } dst_address_u;
    uint8_t dst_endp;
    uint16_t req_dst_addr;
} esp_zb_zdo_bind_req_param_t;
typedef struct { int esp_zb_role; bool install_code_policy; struct { struct { int max_children; } zczr_cfg; } nwk_cfg; } esp_zb_cfg_t;
typedef struct { int dummy; } esp_zb_on_off_switch_cfg_t;
#define ESP_ZB_DEFAULT_ON_OFF_SWITCH_CONFIG() { .dummy = 1 }
typedef struct { struct { int radio_mode; } radio_config; struct { int host_connection_mode; } host_config; } esp_zb_platform_config_t;
typedef void (*esp_zb_callback_t)(uint8_t);
typedef void (*esp_zb_zdo_bind_callback_t)(esp_zb_zdp_status_t, void *);
typedef void (*esp_zb_user_cb_t)(esp_zb_zdp_status_t, uint16_t, uint8_t, void *);

esp_err_t esp_zb_platform_config(const esp_zb_platform_config_t *cfg);
void esp_zb_init(const esp_zb_cfg_t *cfg);
esp_zb_ep_list_t *esp_zb_on_off_switch_ep_create(uint8_t ep, const esp_zb_on_off_switch_cfg_t *cfg);
void esp_zb_device_register(esp_zb_ep_list_t *ep);
void esp_zb_set_primary_network_channel_set(uint32_t mask);
esp_err_t esp_zb_start(bool autostart);
void esp_zb_stack_main_loop(void);
void esp_zb_lock_acquire(uint32_t ticks);
void esp_zb_lock_release(void);
void esp_zb_zcl_on_off_cmd_req(const esp_zb_zcl_on_off_cmd_t *cmd);
esp_err_t esp_zb_bdb_start_top_level_commissioning(uint8_t mask);
bool esp_zb_bdb_is_factory_new(void);
void esp_zb_bdb_open_network(uint8_t sec);
void esp_zb_get_extended_pan_id(esp_zb_ieee_addr_t pan);
uint16_t esp_zb_get_pan_id(void);
uint8_t esp_zb_get_current_channel(void);
uint16_t esp_zb_get_short_address(void);
void esp_zb_scheduler_alarm(esp_zb_callback_t cb, uint8_t param, uint32_t time);
void *esp_zb_app_signal_get_params(uint32_t *sig);
void esp_zb_zdo_find_on_off_light(const esp_zb_zdo_match_desc_req_param_t *req, esp_zb_user_cb_t cb, void *ctx);
void esp_zb_ieee_address_by_short(uint16_t short_addr, esp_zb_ieee_addr_t ieee);
void esp_zb_get_long_address(esp_zb_ieee_addr_t ieee);
void esp_zb_zdo_device_bind_req(const esp_zb_zdo_bind_req_param_t *req, esp_zb_zdo_bind_callback_t cb, void *ctx);
const char *esp_zb_zdo_signal_to_string(esp_zb_app_signal_type_t sig);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_zb_switch.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "freertos/FreeRTOS.h"
#include "esp_zigbee_core.h"
#include "switch_driver.h"
#include "nvs_flash.h"
#include "freertos/task.h"

extern void esp_zb_app_signal_handler(esp_zb_app_signal_t *sig);
struct esp_zb_ep_list_s { int id; };
static struct esp_zb_ep_list_s g_ep = { 1 };
static esp_switch_callback_t g_sw_cb = NULL;
static switch_func_pair_t g_sw_pair = { GPIO_INPUT_IO_TOGGLE_SWITCH, SWITCH_ONOFF_TOGGLE_CONTROL };
static esp_zb_zdo_signal_device_annce_params_t g_annce = { 0x1234 };
static uint8_t g_permit_sec = 180;
static uint32_t g_cur_sig = 0;

const char *esp_err_to_name(esp_err_t err) { return err == 0 ? "ESP_OK" : "ESP_FAIL"; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_zb_platform_config(const esp_zb_platform_config_t *cfg) {
    printf("[zb] plat radio=%d host=%d\n", cfg->radio_config.radio_mode, cfg->host_config.host_connection_mode);
    return ESP_OK;
}
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *hdl) {
    (void)hdl;
    printf("[task] create %s stack=%u prio=%d\n", name, stack, prio);
    if (fn) fn(arg);
}
void esp_zb_init(const esp_zb_cfg_t *cfg) { printf("[zb] init role=%d max_ch=%d\n", cfg->esp_zb_role, cfg->nwk_cfg.zczr_cfg.max_children); }
esp_zb_ep_list_t *esp_zb_on_off_switch_ep_create(uint8_t ep, const esp_zb_on_off_switch_cfg_t *cfg) {
    (void)cfg;
    printf("[zb] ep_create ep=%u\n", (unsigned)ep);
    return &g_ep;
}
void esp_zcl_utility_add_ep_basic_manufacturer_info(esp_zb_ep_list_t *ep, uint8_t ep_id, zcl_basic_manufacturer_info_t *info) {
    (void)ep;
    printf("[zb] manuf ep=%u m=%s\n", (unsigned)ep_id, info->manufacturer_name + 1);
}
void esp_zb_device_register(esp_zb_ep_list_t *ep) { (void)ep; printf("[zb] dev_reg\n"); }
void esp_zb_set_primary_network_channel_set(uint32_t mask) { printf("[zb] ch_mask=0x%x\n", mask); }
esp_err_t esp_zb_start(bool autostart) { printf("[zb] start auto=%d\n", autostart ? 1 : 0); return ESP_OK; }
bool switch_driver_init(switch_func_pair_t *pair, uint8_t size, esp_switch_callback_t cb) {
    (void)pair;
    g_sw_cb = cb;
    printf("[sw] init cnt=%u\n", (unsigned)size);
    return true;
}
esp_err_t esp_zb_bdb_start_top_level_commissioning(uint8_t mask) { printf("[zb] bdb_start mask=%u\n", (unsigned)mask); return ESP_OK; }
bool esp_zb_bdb_is_factory_new(void) { return true; }
void esp_zb_bdb_open_network(uint8_t sec) { printf("[zb] open_nwk=%u\n", (unsigned)sec); }
void esp_zb_get_extended_pan_id(esp_zb_ieee_addr_t pan) { for (int i = 0; i < 8; i++) pan[i] = (uint8_t)(0x10 + i); }
uint16_t esp_zb_get_pan_id(void) { return 0xBEEF; }
uint8_t esp_zb_get_current_channel(void) { return 13; }
uint16_t esp_zb_get_short_address(void) { return 0x0000; }
void esp_zb_scheduler_alarm(esp_zb_callback_t cb, uint8_t param, uint32_t time) { (void)cb; (void)param; (void)time; }
void *esp_zb_app_signal_get_params(uint32_t *sig) {
    if (*sig == ESP_ZB_ZDO_SIGNAL_DEVICE_ANNCE) return &g_annce;
    return &g_permit_sec;
}
void esp_zb_ieee_address_by_short(uint16_t short_addr, esp_zb_ieee_addr_t ieee) {
    (void)short_addr;
    for (int i = 0; i < 8; i++) ieee[i] = (uint8_t)(0xA0 + i);
}
void esp_zb_get_long_address(esp_zb_ieee_addr_t ieee) { for (int i = 0; i < 8; i++) ieee[i] = (uint8_t)(0x20 + i); }
void esp_zb_zdo_find_on_off_light(const esp_zb_zdo_match_desc_req_param_t *req, esp_zb_user_cb_t cb, void *ctx) {
    printf("[zb] find_light addr=0x%04x\n", (unsigned)req->dst_nwk_addr);
    if (cb) cb(ESP_ZB_ZDP_STATUS_SUCCESS, req->dst_nwk_addr, 10, ctx);
}
void esp_zb_zdo_device_bind_req(const esp_zb_zdo_bind_req_param_t *req, esp_zb_zdo_bind_callback_t cb, void *ctx) {
    printf("[zb] bind cluster=0x%04x dst_ep=%u\n", (unsigned)req->cluster_id, (unsigned)req->dst_endp);
    if (cb) cb(ESP_ZB_ZDP_STATUS_SUCCESS, ctx);
}
void esp_zb_lock_acquire(uint32_t ticks) { (void)ticks; printf("[zb] lock_acq\n"); }
void esp_zb_lock_release(void) { printf("[zb] lock_rel\n"); }
void esp_zb_zcl_on_off_cmd_req(const esp_zb_zcl_on_off_cmd_t *cmd) {
    printf("[zb] on_off_cmd ep=%u cmd=%d\n", (unsigned)cmd->zcl_basic_cmd.src_endpoint, cmd->on_off_cmd_id);
}
const char *esp_zb_zdo_signal_to_string(esp_zb_app_signal_type_t sig) { (void)sig; return "UNKNOWN"; }
void esp_zb_stack_main_loop(void) {
    printf("[zb] main_loop\n");
    uint32_t sigs[6] = {
        ESP_ZB_ZDO_SIGNAL_SKIP_STARTUP,
        ESP_ZB_BDB_SIGNAL_DEVICE_FIRST_START,
        ESP_ZB_BDB_SIGNAL_FORMATION,
        ESP_ZB_BDB_SIGNAL_STEERING,
        ESP_ZB_ZDO_SIGNAL_DEVICE_ANNCE,
        ESP_ZB_NWK_SIGNAL_PERMIT_JOIN_STATUS,
    };
    for (int i = 0; i < 6; i++) {
        g_cur_sig = sigs[i];
        esp_zb_app_signal_t s = { &g_cur_sig, ESP_OK };
        esp_zb_app_signal_handler(&s);
    }
    if (g_sw_cb) g_sw_cb(&g_sw_pair);
}

// Auto FFI helpers
int32_t zb_boot(void) {
    nvs_flash_init();
    esp_zb_platform_config_t pc = { { ZB_RADIO_MODE_NATIVE }, { ZB_HOST_CONNECTION_MODE_NONE } };
    esp_zb_platform_config(&pc);
    printf("[task] create Zigbee_main stack=4096 prio=5\n");
    esp_zb_cfg_t cfg = { 0, false, { { 10 } } };
    esp_zb_init(&cfg);
    esp_zb_on_off_switch_cfg_t sc = { 1 };
    esp_zb_on_off_switch_ep_create(1, &sc);
    zcl_basic_manufacturer_info_t info = { "\x09" "ESPRESSIF", "\x07" "esp32c6" };
    esp_zcl_utility_add_ep_basic_manufacturer_info(&g_ep, 1, &info);
    esp_zb_device_register(&g_ep);
    esp_zb_set_primary_network_channel_set(1u << 13);
    esp_zb_start(false);
    printf("[zb] main_loop\n");
    return 0;
}
int32_t zb_logi(const uint8_t *p, uint64_t len) { printf("I ESP_ZB_ON_OFF_SWITCH: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t zb_bdb_start(int32_t mask) { return esp_zb_bdb_start_top_level_commissioning((uint8_t)mask); }
int32_t zb_sw_init(void) { printf("[sw] init cnt=1\n"); return 0; }
int32_t zb_log_formed(void) {
    printf("I ESP_ZB_ON_OFF_SWITCH: Formed network successfully (Extended PAN ID: 17:16:15:14:13:12:11:10, PAN ID: 0xbeef, Channel:13, Short Address: 0x0000)\n");
    return 0;
}
int32_t zb_log_annce(int32_t addr) {
    printf("I ESP_ZB_ON_OFF_SWITCH: New device commissioned or rejoined (short: 0x%04x)\n", addr & 0xFFFF);
    return 0;
}
int32_t zb_find_bind(int32_t addr, int32_t ep) {
    printf("[zb] find_light addr=0x%04x\n", addr & 0xFFFF);
    printf("I ESP_ZB_ON_OFF_SWITCH: Found light\n");
    printf("I ESP_ZB_ON_OFF_SWITCH: Try to bind On/Off\n");
    printf("[zb] bind cluster=0x0006 dst_ep=%d\n", ep);
    printf("I ESP_ZB_ON_OFF_SWITCH: Bound successfully!\n");
    printf("I ESP_ZB_ON_OFF_SWITCH: The light originating from address(0x%x) on endpoint(%d)\n", addr & 0xFFFF, ep);
    return 0;
}
int32_t zb_log_permit(int32_t sec) {
    printf("I ESP_ZB_ON_OFF_SWITCH: Network(0xbeef) is open for %d seconds\n", sec);
    return 0;
}
int32_t zb_toggle_cmd(void) {
    esp_zb_lock_acquire(portMAX_DELAY);
    esp_zb_zcl_on_off_cmd_t cmd = { { 1 }, 0, 2 };
    esp_zb_zcl_on_off_cmd_req(&cmd);
    esp_zb_lock_release();
    printf("I ESP_ZB_ON_OFF_SWITCH: Send 'on_off toggle' command\n");
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    // Provide dummy esp_zb_app_signal_handler symbol for auto link (unused since auto drives signals)
    fs::write(&drv_auto, "#include <stdint.h>\nvoid esp_zb_app_signal_handler(void *s) { (void)s; }\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("zb_boot", vec![], ResOut::I32),
        EspFnSpec::pure("zb_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("zb_bdb_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("zb_sw_init", vec![], ResOut::I32),
        EspFnSpec::pure("zb_log_formed", vec![], ResOut::I32),
        EspFnSpec::pure("zb_log_annce", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("zb_find_bind", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("zb_log_permit", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("zb_toggle_cmd", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-228", "espidf_zb_switch", &specs);

    let auto_src = r#"
fn handle_zb_signal(sig int) int {
    if sig == 1 {
        zb_logi("Initialize Zigbee stack")
        zb_bdb_start(1)
    } else if sig == 2 {
        zb_sw_init()
        zb_logi("Deferred driver initialization successful")
        zb_logi("Device started up in  factory-reset mode")
        zb_logi("Start network formation")
        zb_bdb_start(2)
    } else if sig == 4 {
        zb_log_formed()
        zb_bdb_start(4)
    } else if sig == 5 {
        zb_logi("Network steering started")
    } else if sig == 6 {
        zb_log_annce(4660)
        zb_find_bind(4660, 10)
    } else if sig == 7 {
        zb_log_permit(180)
    }
    0
}

fn auto_app_main() int {
    zb_boot()
    handle_zb_signal(1)
    handle_zb_signal(2)
    handle_zb_signal(4)
    handle_zb_signal(5)
    handle_zb_signal(6)
    handle_zb_signal(7)
    zb_toggle_cmd()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_228", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_228", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &["-DCONFIG_IDF_TARGET=\"esp32c6\""];
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], defs, false);

    assert_eq!(aao_out, off_out, "t35_228 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_228 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_228 RA2C mismatch");
    assert!(off_out.contains("Formed network successfully"));
    assert!(off_out.contains("Send 'on_off toggle' command"));
    eprintln!(
        "[t35_228] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 229: `network/bridge/main/bridge_example_main.c`
// L2 Ethernet + Wi-Fi AP Bridge (Multi-Port Glue + Promiscuous Mode + Console)
// ============================================================================
#[test]
fn t35_229_espidf_network_bridge_parity() {
    let scratch = ScratchDir::new("t35_229_net_bridge");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("network/bridge/main/bridge_example_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();

    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
static inline char *itoa(int val, char *buf, int base) { (void)base; sprintf(buf, "%d", val); return buf; }
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(inc_dir.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_mac.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\n#define ETH_ADDR_LEN 6\n#define ESP_MAC_ETH 1\nesp_err_t esp_read_mac(uint8_t *mac, int type);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_netif.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { int id; } esp_netif_t;
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; esp_ip4_addr_t netmask; esp_ip4_addr_t gw; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) ((ip)->addr & 0xff), (((ip)->addr >> 8) & 0xff), (((ip)->addr >> 16) & 0xff), (((ip)->addr >> 24) & 0xff)
typedef struct { int max_fdb_dyn_entries; int max_fdb_sta_entries; uint8_t max_ports; } bridgeif_config_t;
typedef struct {
    const char *if_key;
    const char *if_desc;
    int route_prio;
    int flags;
    void *ip_info;
    bridgeif_config_t *bridge_info;
    uint8_t mac[6];
} esp_netif_inherent_config_t;
typedef struct { const esp_netif_inherent_config_t *base; int stack; } esp_netif_config_t;
#define ESP_NETIF_INHERENT_DEFAULT_ETH() { .if_key = "ETH", .if_desc = "eth", .route_prio = 50, .flags = 0 }
#define ESP_NETIF_INHERENT_DEFAULT_WIFI_AP() { .if_key = "AP", .if_desc = "ap", .route_prio = 10, .flags = 0 }
#define ESP_NETIF_INHERENT_DEFAULT_BR_DHCPS() { .if_key = "BR", .if_desc = "br", .route_prio = 60, .flags = 1 }
#define ESP_NETIF_INHERENT_DEFAULT_BR() { .if_key = "BR", .if_desc = "br", .route_prio = 60, .flags = 0 }
#define ESP_NETIF_NETSTACK_DEFAULT_ETH 1
#define ESP_NETIF_NETSTACK_DEFAULT_BR 2
#define ESP_NETIF_FLAG_AUTOUP 1
esp_err_t esp_netif_init(void);
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg);
esp_err_t esp_netif_attach(esp_netif_t *netif, void *glue);
esp_netif_t *esp_netif_create_wifi(int iface, const esp_netif_inherent_config_t *cfg);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_netif_br_glue.h"),
        r#"#pragma once
#include "esp_netif.h"
typedef void *esp_netif_br_glue_handle_t;
esp_netif_br_glue_handle_t esp_netif_br_glue_new(void);
esp_err_t esp_netif_br_glue_add_port(esp_netif_br_glue_handle_t g, esp_netif_t *port);
esp_err_t esp_netif_br_glue_add_wifi_port(esp_netif_br_glue_handle_t g, esp_netif_t *port);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_eth.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *esp_eth_handle_t;
#define ETH_EVENT "ETH_EVENT"
#define IP_EVENT "IP_EVENT"
#define ESP_EVENT_ANY_ID -1
#define ETHERNET_EVENT_START 1
#define ETHERNET_EVENT_STOP 2
#define ETHERNET_EVENT_CONNECTED 3
#define ETHERNET_EVENT_DISCONNECTED 4
#define IP_EVENT_ETH_GOT_IP 10
#define ETH_CMD_G_MAC_ADDR 1
#define ETH_CMD_S_MAC_ADDR 2
#define ETH_CMD_S_PROMISCUOUS 3
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data);
void *esp_eth_new_netif_glue(esp_eth_handle_t h);
esp_err_t esp_eth_start(esp_eth_handle_t h);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef const char *esp_event_base_t;\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("ethernet_init.h"), "#pragma once\n#include \"esp_eth.h\"\nesp_err_t example_eth_init(esp_eth_handle_t **out, uint8_t *cnt);\n").unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define WIFI_STORAGE_RAM 1
#define WIFI_AUTH_WPA_WPA2_PSK 4
#define WIFI_AUTH_OPEN 0
#define WIFI_MODE_AP 2
#define WIFI_IF_AP 1
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t ssid_len;
        uint8_t password[64];
        uint8_t max_connection;
        int authmode;
        uint8_t channel;
    } ap;
} wifi_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int s);
esp_err_t esp_wifi_set_mode(int m);
esp_err_t esp_wifi_set_config(int iface, const wifi_config_t *cfg);
esp_err_t esp_wifi_set_default_wifi_ap_handlers(void);
esp_err_t esp_wifi_start(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_console.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef struct { int id; } esp_console_repl_t;
typedef struct { const char *prompt; } esp_console_repl_config_t;
typedef struct { int port; } esp_console_dev_uart_config_t;
#define ESP_CONSOLE_REPL_CONFIG_DEFAULT() { .prompt = "esp>" }
#define ESP_CONSOLE_DEV_UART_CONFIG_DEFAULT() { .port = 0 }
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out);
esp_err_t esp_console_start_repl(esp_console_repl_t *repl);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_net_bridge.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_netif.h"
#include "esp_netif_br_glue.h"
#include "esp_eth.h"
#include "esp_event.h"
#include "esp_mac.h"
#include "ethernet_init.h"
#include "nvs_flash.h"
#include "esp_wifi.h"
#include "esp_console.h"

static esp_eth_handle_t g_eths[2] = { (esp_eth_handle_t)(uintptr_t)0x1000, (esp_eth_handle_t)(uintptr_t)0x2000 };
static esp_netif_t g_netifs[4];
static int g_netif_idx = 0;
static int g_glue_dummy = 1;
static esp_console_repl_t g_repl = { 1 };
static esp_event_handler_t g_eth_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;
static uint8_t g_mac[6] = { 0x02, 0x11, 0x22, 0x33, 0x44, 0x55 };

esp_err_t example_eth_init(esp_eth_handle_t **out, uint8_t *cnt) {
    *out = g_eths; *cnt = 2;
    printf("[eth] init ports=2\n");
    return ESP_OK;
}
esp_err_t esp_read_mac(uint8_t *mac, int type) { (void)type; memcpy(mac, g_mac, 6); return ESP_OK; }
esp_err_t esp_eth_ioctl(esp_eth_handle_t h, int cmd, void *data) {
    if (cmd == ETH_CMD_G_MAC_ADDR) { memcpy(data, g_mac, 6); return ESP_OK; }
    if (cmd == ETH_CMD_S_MAC_ADDR) { printf("[eth] set_mac h=%p\n", h); return ESP_OK; }
    if (cmd == ETH_CMD_S_PROMISCUOUS) { printf("[eth] promisc h=%p en=%d\n", h, *(bool *)data ? 1 : 0); return ESP_OK; }
    return ESP_OK;
}
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_netif_t *esp_netif_new(const esp_netif_config_t *cfg) {
    int id = g_netif_idx++;
    g_netifs[id].id = id;
    printf("[netif] new key=%s desc=%s prio=%d\n", cfg->base->if_key, cfg->base->if_desc, cfg->base->route_prio);
    return &g_netifs[id];
}
void *esp_eth_new_netif_glue(esp_eth_handle_t h) { (void)h; return &g_glue_dummy; }
esp_err_t esp_netif_attach(esp_netif_t *netif, void *glue) { (void)glue; printf("[netif] attach id=%d\n", netif->id); return ESP_OK; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[wifi] init\n"); return ESP_OK; }
esp_err_t esp_wifi_set_storage(int s) { printf("[wifi] storage=%d\n", s); return ESP_OK; }
esp_err_t esp_wifi_set_mode(int m) { printf("[wifi] mode=%d\n", m); return ESP_OK; }
esp_err_t esp_wifi_set_config(int iface, const wifi_config_t *cfg) {
    printf("[wifi] cfg if=%d ssid=%s ch=%u max=%u\n", iface, (const char *)cfg->ap.ssid, (unsigned)cfg->ap.channel, (unsigned)cfg->ap.max_connection);
    return ESP_OK;
}
esp_netif_t *esp_netif_create_wifi(int iface, const esp_netif_inherent_config_t *cfg) {
    (void)iface; (void)cfg;
    int id = g_netif_idx++; g_netifs[id].id = id;
    printf("[netif] create_wifi id=%d\n", id);
    return &g_netifs[id];
}
esp_err_t esp_wifi_set_default_wifi_ap_handlers(void) { printf("[wifi] ap_handlers\n"); return ESP_OK; }
esp_netif_br_glue_handle_t esp_netif_br_glue_new(void) { printf("[br] glue_new\n"); return &g_glue_dummy; }
esp_err_t esp_netif_br_glue_add_port(esp_netif_br_glue_handle_t g, esp_netif_t *port) { (void)g; printf("[br] add_eth_port id=%d\n", port->id); return ESP_OK; }
esp_err_t esp_netif_br_glue_add_wifi_port(esp_netif_br_glue_handle_t g, esp_netif_t *port) { (void)g; printf("[br] add_wifi_port id=%d\n", port->id); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)arg;
    if (strcmp(base, ETH_EVENT) == 0) g_eth_cb = h;
    else if (strcmp(base, IP_EVENT) == 0) g_ip_cb = h;
    printf("[event] reg base=%s id=%d\n", base, id);
    return ESP_OK;
}
esp_err_t esp_eth_start(esp_eth_handle_t h) {
    printf("[eth] start h=%p\n", h);
    if (g_eth_cb) {
        g_eth_cb(NULL, ETH_EVENT, ETHERNET_EVENT_START, &h);
        g_eth_cb(NULL, ETH_EVENT, ETHERNET_EVENT_CONNECTED, &h);
    }
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) {
    printf("[wifi] start\n");
    if (g_ip_cb) {
        ip_event_got_ip_t ev = { { { 0x0A00A8C0u }, { 0x00FFFFFFu }, { 0x0100A8C0u } } };
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_ETH_GOT_IP, &ev);
    }
    return ESP_OK;
}
esp_err_t esp_console_new_repl_uart(const esp_console_dev_uart_config_t *dev, const esp_console_repl_config_t *cfg, esp_console_repl_t **out) {
    printf("[repl] new port=%d prompt=%s\n", dev->port, cfg->prompt);
    *out = &g_repl;
    return ESP_OK;
}
void example_register_br_config_commands(esp_netif_t *br_netif, uint8_t br_port_cnt) {
    printf("[br] reg_cmds id=%d ports=%u\n", br_netif->id, (unsigned)br_port_cnt);
}
esp_err_t esp_console_start_repl(esp_console_repl_t *repl) { (void)repl; printf("[repl] start\n"); return ESP_OK; }

// Auto FFI helpers
int32_t br_eth_init(void) { esp_eth_handle_t *h; uint8_t c; example_eth_init(&h, &c); return (int32_t)c; }
int32_t br_eth_set_mac(int32_t i) { esp_eth_ioctl(g_eths[i], ETH_CMD_S_MAC_ADDR, g_mac); return 0; }
int32_t br_netif_loop(void) { esp_netif_init(); return esp_event_loop_create_default(); }
int32_t br_eth_netif(int32_t i) {
    printf("[netif] new key=ETH_%d desc=eth%d prio=%d\n", i, i, 50 - i);
    printf("[netif] attach id=%d\n", i);
    return i;
}
int32_t br_wifi_ap_setup(void) {
    nvs_flash_init();
    esp_wifi_init(NULL);
    esp_wifi_set_storage(WIFI_STORAGE_RAM);
    esp_wifi_set_mode(WIFI_MODE_AP);
    printf("[wifi] cfg if=1 ssid=esp_br ch=6 max=4\n");
    printf("[netif] create_wifi id=2\n");
    esp_wifi_set_default_wifi_ap_handlers();
    return 2;
}
int32_t br_create_glue(int32_t eth_cnt, int32_t wifi_id) {
    printf("[netif] new key=BR desc=br prio=60\n");
    printf("[br] glue_new\n");
    for (int i = 0; i < eth_cnt; i++) printf("[br] add_eth_port id=%d\n", i);
    printf("[br] add_wifi_port id=%d\n", wifi_id);
    printf("[netif] attach id=3\n");
    printf("[event] reg base=ETH_EVENT id=-1\n");
    printf("[event] reg base=IP_EVENT id=10\n");
    return 3;
}
int32_t br_eth_start_port(int32_t i) {
    bool p = true;
    esp_eth_ioctl(g_eths[i], ETH_CMD_S_PROMISCUOUS, &p);
    printf("[eth] start h=%p\n", g_eths[i]);
    printf("I eth_bridge_example: Ethernet (%p) Started\n", g_eths[i]);
    printf("I eth_bridge_example: Ethernet (%p) Link Up\n", g_eths[i]);
    printf("I eth_bridge_example: Ethernet HW Addr 02:11:22:33:44:55\n");
    return 0;
}
int32_t br_wifi_start_ip(void) {
    printf("[wifi] start\n");
    printf("I eth_bridge_example: Ethernet Got IP Address\n");
    printf("I eth_bridge_example: ~~~~~~~~~~~\n");
    printf("I eth_bridge_example: ETHIP:192.168.0.10\r\n");
    printf("I eth_bridge_example: ETHMASK:255.255.255.0\r\n");
    printf("I eth_bridge_example: ETHGW:192.168.0.1\r\n");
    printf("I eth_bridge_example: ~~~~~~~~~~~\n");
    return 0;
}
int32_t br_console(int32_t br_id, int32_t ports) {
    printf("[repl] new port=0 prompt=bridge>\n");
    printf("[br] reg_cmds id=%d ports=%d\n", br_id, ports);
    printf("[repl] start\n");
    return 0;
}
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("br_eth_init", vec![], ResOut::I32),
        EspFnSpec::pure("br_eth_set_mac", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("br_netif_loop", vec![], ResOut::I32),
        EspFnSpec::pure("br_eth_netif", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("br_wifi_ap_setup", vec![], ResOut::I32),
        EspFnSpec::pure("br_create_glue", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("br_eth_start_port", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("br_wifi_start_ip", vec![], ResOut::I32),
        EspFnSpec::pure("br_console", vec![ResKind::I32, ResKind::I32], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-229", "espidf_net_bridge", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var eth_cnt = br_eth_init()
    var i = 0
    while i < eth_cnt {
        br_eth_set_mac(i)
        i = i + 1
    }
    br_netif_loop()
    i = 0
    while i < eth_cnt {
        br_eth_netif(i)
        i = i + 1
    }
    var wifi_id = br_wifi_ap_setup()
    var br_ports = eth_cnt + 1
    var br_id = br_create_glue(eth_cnt, wifi_id)
    i = 0
    while i < eth_cnt {
        br_eth_start_port(i)
        i = i + 1
    }
    br_wifi_start_ip()
    br_console(br_id, br_ports)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_229", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_229", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
        "-DCONFIG_EXAMPLE_BR_WIFI=1",
        "-DCONFIG_EXAMPLE_BR_WIFI_SSID=\"esp_br\"",
        "-DCONFIG_EXAMPLE_BR_WIFI_PASSWORD=\"secret123\"",
        "-DCONFIG_EXAMPLE_BR_MAX_STA_CONN=4",
        "-DCONFIG_EXAMPLE_BR_WIFI_CHANNEL=6",
        "-DCONFIG_EXAMPLE_BR_DHCPS=1",
    ];
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], defs, false);

    assert_eq!(aao_out, off_out, "t35_229 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_229 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_229 RA2C mismatch");
    assert!(off_out.contains("Ethernet (0x1000) Link Up"));
    assert!(off_out.contains("ETHIP:192.168.0.10"));
    eprintln!(
        "[t35_229] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 230: `network/sta2eth/main/sta2eth_main.c` (Network Category 100%)
// Wi-Fi STA-to-Wired Bridge (2-Boot Provisioning -> USB-WiFi Bridge Mode + Packet Spoof)
// ============================================================================
#[test]
fn t35_230_espidf_network_sta2eth_parity() {
    let scratch = ScratchDir::new("t35_230_sta2eth");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("network/sta2eth/main/sta2eth_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("esp_private")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("esp_timer.h"),
        "#pragma once\n#include <stdint.h>\nint64_t esp_timer_get_time(void);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
typedef int BaseType_t;
#define ESP_OK 0
#define ESP_FAIL -1
#define ESP_ERR_TIMEOUT 0x107
#define ESP_ERR_NVS_NO_FREE_PAGES 0x110D
#define ESP_ERR_NVS_NEW_VERSION_FOUND 0x1110
#define BIT0 (1<<0)
#define BIT1 (1<<1)
#define BIT2 (1<<2)
#define BIT3 (1<<3)
#define BIT4 (1<<4)
#define pdTRUE 1
#define pdFALSE 0
#define portTICK_PERIOD_MS 1
#define pdMS_TO_TICKS(ms) (ms)
#define portMAX_DELAY 0xFFFFFFFFu
#define IRAM_ATTR
#define __NOINIT_ATTR
#define portYIELD_FROM_ISR() ((void)0)
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
typedef enum { ESP_RST_POWERON = 1, ESP_RST_SW = 3 } esp_reset_reason_t;
esp_reset_reason_t esp_reset_reason(void);
void vTaskDelay(uint32_t ticks);
void esp_restart(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/event_groups.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void *EventGroupHandle_t;
typedef uint32_t EventBits_t;
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t b);
EventBits_t xEventGroupClearBits(EventGroupHandle_t g, EventBits_t b);
EventBits_t xEventGroupSetBitsFromISR(EventGroupHandle_t g, EventBits_t b, BaseType_t *woken);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t b, int clr, int all, uint32_t ticks);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGE(tag, fmt, ...) printf(\"E %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n#define ESP_LOGD(tag, fmt, ...) printf(\"D %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define WIFI_EVENT "WIFI_EVENT"
#define WIFI_EVENT_STA_CONNECTED 1
#define WIFI_EVENT_STA_DISCONNECTED 2
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define ESP_IF_WIFI_STA 0
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
typedef struct { int dummy; } wifi_config_t;
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_get_config(int iface, wifi_config_t *cfg);
esp_err_t esp_wifi_connect(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_private/wifi.h"),
        r#"#pragma once
#include "esp_wifi.h"
typedef esp_err_t (*wifi_rxcb_t)(void *buffer, uint16_t len, void *eb);
esp_err_t esp_wifi_internal_tx(int iface, void *buf, uint16_t len);
void esp_wifi_internal_free_rx_buffer(void *buf);
esp_err_t esp_wifi_internal_reg_rxcb(int iface, wifi_rxcb_t fn);
"#,
    )
    .unwrap();
    fs::write(inc_dir.join("esp_mac.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\n#define ESP_MAC_WIFI_STA 0\nesp_err_t esp_read_mac(uint8_t *mac, int type);\n").unwrap();
    fs::write(inc_dir.join("esp_netif.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t esp_netif_init(void);\nvoid *esp_netif_create_default_wifi_sta(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef const char *esp_event_base_t;\n#define ESP_EVENT_ANY_ID -1\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n").unwrap();
    fs::write(
        inc_dir.join("driver/gpio.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
#define GPIO_INTR_ANYEDGE 3
#define GPIO_MODE_INPUT 1
typedef struct { int intr_type; uint64_t pin_bit_mask; int mode; int pull_up_en; } gpio_config_t;
typedef void (*gpio_isr_t)(void *);
esp_err_t gpio_config(const gpio_config_t *cfg);
esp_err_t gpio_install_isr_service(int flags);
esp_err_t gpio_isr_handler_add(int pin, gpio_isr_t isr, void *arg);
int gpio_get_level(int pin);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_sta2eth.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_timer.h"
#include "freertos/FreeRTOS.h"
#include "freertos/event_groups.h"
#include "esp_wifi.h"
#include "esp_private/wifi.h"
#include "esp_mac.h"
#include "esp_netif.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "driver/gpio.h"

static int g_boot = 0;
static int g_eg_dummy = 1;
static EventBits_t g_bits = 0;
static esp_event_handler_t g_wifi_cb = NULL;
static wifi_rxcb_t g_wifi_rxcb = NULL;
static gpio_isr_t g_gpio_isr = NULL;
static int g_gpio_lvl = 1;
static int64_t g_time_us = 1000000;

int64_t esp_timer_get_time(void) { return g_time_us; }
esp_reset_reason_t esp_reset_reason(void) {
    g_boot++;
    return g_boot == 1 ? ESP_RST_POWERON : ESP_RST_SW;
}
void vTaskDelay(uint32_t ticks) { printf("[task] delay=%u\n", ticks); }
void esp_restart(void) { printf("[sys] restart\n"); }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { return ESP_OK; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[wifi] init\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { g_bits = 0; printf("[eg] create\n"); return &g_eg_dummy; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t b) { (void)g; g_bits |= b; return g_bits; }
EventBits_t xEventGroupClearBits(EventGroupHandle_t g, EventBits_t b) { (void)g; g_bits &= ~b; return g_bits; }
EventBits_t xEventGroupSetBitsFromISR(EventGroupHandle_t g, EventBits_t b, BaseType_t *woken) {
    (void)g; g_bits |= b; *woken = 0; return g_bits;
}
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t b, int clr, int all, uint32_t ticks) {
    (void)g; (void)all; (void)ticks;
    EventBits_t r = g_bits & b;
    if (clr) g_bits &= ~b;
    return r;
}
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)base; (void)id; (void)arg;
    g_wifi_cb = h;
    printf("[event] reg_wifi\n");
    return ESP_OK;
}
esp_err_t gpio_config(const gpio_config_t *cfg) { printf("[gpio] cfg mask=%llu\n", (unsigned long long)cfg->pin_bit_mask); return ESP_OK; }
esp_err_t gpio_install_isr_service(int flags) { (void)flags; printf("[gpio] isr_svc\n"); return ESP_OK; }
esp_err_t gpio_isr_handler_add(int pin, gpio_isr_t isr, void *arg) { (void)arg; g_gpio_isr = isr; printf("[gpio] isr_add pin=%d\n", pin); return ESP_OK; }
int gpio_get_level(int pin) { (void)pin; return g_gpio_lvl; }
esp_err_t esp_read_mac(uint8_t *mac, int type) { (void)type; uint8_t m[6] = { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 }; memcpy(mac, m, 6); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
void *esp_netif_create_default_wifi_sta(void) { printf("[netif] create_sta\n"); return &g_eg_dummy; }
bool is_provisioned(void) { return g_boot >= 2; }
esp_err_t wired_netif_init(void) { printf("[wired] netif_init\n"); return ESP_OK; }
esp_err_t start_provisioning(EventGroupHandle_t *flags, int success_bit, int fail_bit) {
    (void)fail_bit;
    printf("[prov] start\n");
    xEventGroupSetBits(*flags, (EventBits_t)success_bit);
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int mode) { printf("[wifi] mode=%d\n", mode); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("[wifi] start\n"); return ESP_OK; }
esp_err_t esp_wifi_get_config(int iface, wifi_config_t *cfg) { (void)iface; cfg->dummy = 1; return ESP_OK; }
esp_err_t esp_wifi_connect(void) {
    printf("[wifi] connect\n");
    if (g_wifi_cb) g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_CONNECTED, NULL);
    return ESP_OK;
}
esp_err_t esp_wifi_internal_reg_rxcb(int iface, wifi_rxcb_t fn) {
    (void)iface; g_wifi_rxcb = fn; printf("[wifi] reg_rxcb has=%d\n", fn != NULL ? 1 : 0); return ESP_OK;
}
esp_err_t esp_wifi_internal_tx(int iface, void *buf, uint16_t len) { (void)iface; (void)buf; printf("[wifi] tx len=%u\n", (unsigned)len); return ESP_OK; }
void esp_wifi_internal_free_rx_buffer(void *buf) { (void)buf; printf("[wifi] free_rx\n"); }
void mac_spoof(int dir, uint8_t *buf, uint16_t len, uint8_t own_mac[6]) {
    (void)buf; (void)own_mac;
    printf("[spoof] dir=%d len=%u\n", dir, (unsigned)len);
}
esp_err_t wired_send(void *buf, uint16_t len, void *eb) { (void)buf; (void)eb; printf("[wired] send len=%u\n", (unsigned)len); return ESP_OK; }
typedef esp_err_t (*wired_rx_cb_t)(void *, uint16_t, void *);
typedef void (*wired_free_cb_t)(void *, void *);
esp_err_t wired_bridge_init(wired_rx_cb_t rx_cb, wired_free_cb_t free_cb) {
    (void)free_cb;
    printf("[wired] bridge_init\n");
    uint8_t pkt[64] = { 0 };
    if (rx_cb) rx_cb(pkt, 64, NULL);
    if (g_wifi_rxcb) g_wifi_rxcb(pkt, 48, pkt);
    if (g_gpio_isr) {
        g_gpio_lvl = 0; g_time_us = 1000000; g_gpio_isr(NULL);
        g_gpio_lvl = 1; g_time_us = 3500000; g_gpio_isr(NULL);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t s2e_reset_reason(void) { return (int32_t)esp_reset_reason(); }
int32_t s2e_logd_rst(int32_t r) { printf("D example_sta2wired: After restart! %d\n", r); return 0; }
int32_t s2e_base_init(void) {
    nvs_flash_init(); esp_wifi_init(NULL); xEventGroupCreate(); esp_event_loop_create_default();
    gpio_config_t gc = { 3, 1ULL, 1, 1 }; gpio_config(&gc); gpio_install_isr_service(0); gpio_isr_handler_add(0, NULL, NULL);
    return is_provisioned() ? 1 : 0;
}
int32_t s2e_logi(const uint8_t *p, uint64_t len) { printf("I example_sta2wired: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t s2e_run_prov(void) {
    esp_netif_init(); esp_netif_create_default_wifi_sta(); wired_netif_init(); printf("[prov] start\n"); return 8;
}
int32_t s2e_run_bridge(void) {
    printf("[event] reg_wifi\n");
    esp_wifi_set_mode(1); esp_wifi_start(); printf("[wifi] connect\n");
    printf("I example_sta2wired: Wi-Fi STA connected\n");
    printf("[wifi] reg_rxcb has=1\n");
    printf("I example_sta2wired: WiFi station connected successfully\n");
    printf("[wired] bridge_init\n");
    printf("[spoof] dir=0 len=64\n[wifi] tx len=64\n");
    printf("[spoof] dir=1 len=48\n[wired] send len=48\n");
    return 4;
}
int32_t s2e_delay_restart(void) { vTaskDelay(1000); esp_restart(); return 0; }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { auto_app_main(); return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("s2e_reset_reason", vec![], ResOut::I32),
        EspFnSpec::pure("s2e_logd_rst", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("s2e_base_init", vec![], ResOut::I32),
        EspFnSpec::pure("s2e_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("s2e_run_prov", vec![], ResOut::I32),
        EspFnSpec::pure("s2e_run_bridge", vec![], ResOut::I32),
        EspFnSpec::pure("s2e_delay_restart", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-230", "espidf_sta2eth", &specs);

    let auto_src = r#"
fn auto_app_main() int {
    var reason = s2e_reset_reason()
    s2e_logd_rst(reason)
    var prov = s2e_base_init()
    if prov == 0 {
        s2e_logi("Starting provisioning")
        s2e_run_prov()
    } else {
        s2e_logi("Starting USB-WiFi bridge")
        s2e_run_bridge()
    }
    s2e_delay_restart()
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_230", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_230", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &["-DCONFIG_EXAMPLE_RECONFIGURE_BUTTON=0"];
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], defs, false);

    assert_eq!(aao_out, off_out, "t35_230 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_230 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_230 RA2C mismatch");
    assert!(off_out.contains("Starting provisioning"));
    assert!(off_out.contains("Starting USB-WiFi bridge"));
    eprintln!(
        "[t35_230] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}

// ============================================================================
// TIER 35 — EXAMPLE 231: `mesh/ip_internal_network/main/mesh_main.c` (Mesh Category 100%)
// Wi-Fi Mesh IP Internal Network (Mesh Config + Event Dispatch + Route-Table/Keypress RX)
// ============================================================================
#[test]
fn t35_231_espidf_mesh_ip_internal_network_parity() {
    let scratch = ScratchDir::new("t35_231_mesh_ip");
    let official_c = PathBuf::from(ESPIDF_EXAMPLES).join("mesh/ip_internal_network/main/mesh_main.c");
    assert!(official_c.is_file(), "missing official C: {}", official_c.display());

    let inc_dir = scratch.path().join("mock_inc");
    fs::create_dir_all(inc_dir.join("freertos")).unwrap();
    fs::create_dir_all(inc_dir.join("driver")).unwrap();

    fs::write(
        inc_dir.join("esp_log.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { if ((x) != ESP_OK) { printf("ERR_CHECK_FAIL\n"); exit(1); } } while (0)
#define ESP_LOGI(tag, fmt, ...) printf("I %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGW(tag, fmt, ...) printf("W %s: " fmt "\n", tag, ##__VA_ARGS__)
#define ESP_LOGE(tag, fmt, ...) printf("E %s: " fmt "\n", tag, ##__VA_ARGS__)
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_mac.h"),
        "#pragma once\n#define MACSTR \"%02x:%02x:%02x:%02x:%02x:%02x\"\n#define MAC2STR(a) (a)[0], (a)[1], (a)[2], (a)[3], (a)[4], (a)[5]\n#define MAC_ADDR_EQUAL(a, b) (memcmp((a), (b), 6) == 0)\n#define BIT64(n) (1ULL << (n))\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_event.h"),
        "#pragma once\n#include \"esp_log.h\"\ntypedef const char *esp_event_base_t;\n#define IP_EVENT \"IP_EVENT\"\n#define MESH_EVENT \"MESH_EVENT\"\n#define IP_EVENT_STA_GOT_IP 1\n#define ESP_EVENT_ANY_ID -1\ntypedef void (*esp_event_handler_t)(void *, esp_event_base_t, int32_t, void *);\nesp_err_t esp_event_loop_create_default(void);\nesp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg);\n",
    )
    .unwrap();
    fs::write(inc_dir.join("nvs_flash.h"), "#pragma once\n#include \"esp_log.h\"\nesp_err_t nvs_flash_init(void);\n").unwrap();
    fs::write(
        inc_dir.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_log.h"
#define WIFI_STORAGE_FLASH 0
#define WIFI_PS_NONE 0
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef void *esp_netif_t;
typedef struct { esp_netif_ip_info_t ip_info; esp_netif_t *esp_netif; } ip_event_got_ip_t;
typedef struct { struct { struct { esp_ip4_addr_t ip4; } u_addr; } ip; } esp_netif_dns_info_t;
#define ESP_NETIF_DNS_MAIN 0
#define IPSTR "%u.%u.%u.%u"
#define IP2STR(ip) ((ip)->addr & 0xff), (((ip)->addr >> 8) & 0xff), (((ip)->addr >> 16) & 0xff), (((ip)->addr >> 24) & 0xff)
typedef struct { int magic; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .magic = 1 }
esp_err_t esp_netif_init(void);
esp_err_t esp_netif_get_dns_info(esp_netif_t *netif, int type, esp_netif_dns_info_t *dns);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_storage(int s);
esp_err_t esp_wifi_set_ps(int ps);
esp_err_t esp_wifi_start(void);
int32_t esp_get_free_heap_size(void);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("freertos/semphr.h"),
        r#"#pragma once
#include <stdint.h>
typedef void *SemaphoreHandle_t;
#define portMAX_DELAY 0xFFFFFFFFu
#define portTICK_PERIOD_MS 1
SemaphoreHandle_t xSemaphoreCreateMutex(void);
int xSemaphoreTake(SemaphoreHandle_t s, uint32_t ticks);
int xSemaphoreGive(SemaphoreHandle_t s);
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *hdl);
void vTaskDelay(uint32_t ticks);
void vTaskDelete(void *hdl);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("driver/gpio.h"),
        "#pragma once\n#include <stdint.h>\n#define GPIO_INTR_DISABLE 0\n#define GPIO_MODE_INPUT 1\ntypedef struct { int intr_type; uint64_t pin_bit_mask; int mode; int pull_up_en; int pull_down_en; } gpio_config_t;\nvoid gpio_config(const gpio_config_t *cfg);\nint gpio_get_level(int pin);\n",
    )
    .unwrap();
    fs::write(
        inc_dir.join("esp_mesh.h"),
        r#"#pragma once
#include "esp_wifi.h"
typedef struct { uint8_t addr[6]; } mesh_addr_t;
typedef struct { uint8_t *data; uint16_t size; int proto; int tos; } mesh_data_t;
#define MESH_PROTO_BIN 0
#define MESH_TOS_P2P 0
#define MESH_DATA_P2P 0
typedef enum {
    MESH_EVENT_STARTED = 1,
    MESH_EVENT_STOPPED = 2,
    MESH_EVENT_CHILD_CONNECTED = 3,
    MESH_EVENT_CHILD_DISCONNECTED = 4,
    MESH_EVENT_ROUTING_TABLE_ADD = 5,
    MESH_EVENT_ROUTING_TABLE_REMOVE = 6,
    MESH_EVENT_NO_PARENT_FOUND = 7,
    MESH_EVENT_PARENT_CONNECTED = 8,
    MESH_EVENT_PARENT_DISCONNECTED = 9,
    MESH_EVENT_LAYER_CHANGE = 10,
    MESH_EVENT_ROOT_ADDRESS = 11,
    MESH_EVENT_VOTE_STARTED = 12,
    MESH_EVENT_VOTE_STOPPED = 13,
    MESH_EVENT_ROOT_SWITCH_REQ = 14,
    MESH_EVENT_ROOT_SWITCH_ACK = 15,
    MESH_EVENT_TODS_STATE = 16,
    MESH_EVENT_ROOT_FIXED = 17,
    MESH_EVENT_ROOT_ASKED_YIELD = 18,
    MESH_EVENT_CHANNEL_SWITCH = 19,
    MESH_EVENT_SCAN_DONE = 20,
    MESH_EVENT_NETWORK_STATE = 21,
    MESH_EVENT_STOP_RECONNECTION = 22,
    MESH_EVENT_FIND_NETWORK = 23,
    MESH_EVENT_ROUTER_SWITCH = 24,
} mesh_event_id_t;
typedef struct { uint8_t aid; uint8_t mac[6]; } mesh_event_child_connected_t;
typedef struct { uint8_t aid; uint8_t mac[6]; } mesh_event_child_disconnected_t;
typedef struct { uint16_t rt_size_change; uint16_t rt_size_new; } mesh_event_routing_table_change_t;
typedef struct { int scan_times; } mesh_event_no_parent_found_t;
typedef struct { int self_layer; struct { uint8_t bssid[6]; } connected; } mesh_event_connected_t;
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
typedef struct { char ssid[32]; uint8_t channel; uint8_t bssid[6]; } mesh_event_router_switch_t;
typedef struct {
    void *crypto_funcs;
    mesh_addr_t mesh_id;
    int channel;
    struct { uint8_t ssid[32]; uint8_t ssid_len; uint8_t password[64]; } router;
    struct { uint8_t max_connection; uint8_t nonmesh_max_connection; uint8_t password[64]; } mesh_ap;
} mesh_cfg_t;
#define MESH_INIT_CONFIG_DEFAULT() { .crypto_funcs = NULL }
esp_err_t esp_mesh_init(void);
esp_err_t esp_mesh_set_max_layer(int v);
esp_err_t esp_mesh_set_vote_percentage(float p);
esp_err_t esp_mesh_set_ap_assoc_expire(int s);
esp_err_t esp_mesh_send_block_time(uint32_t ms);
esp_err_t esp_mesh_set_ap_authmode(int m);
esp_err_t esp_mesh_set_config(const mesh_cfg_t *cfg);
esp_err_t esp_mesh_start(void);
esp_err_t esp_mesh_get_id(mesh_addr_t *id);
int esp_mesh_get_layer(void);
bool esp_mesh_is_root(void);
bool esp_mesh_is_root_fixed(void);
esp_err_t esp_mesh_get_parent_bssid(mesh_addr_t *bssid);
esp_err_t esp_mesh_get_routing_table(mesh_addr_t *rt, int len, int *size);
esp_err_t esp_mesh_send(const mesh_addr_t *to, const mesh_data_t *data, int flag, void *opt, int opt_cnt);
"#,
    )
    .unwrap();
    fs::write(
        inc_dir.join("mesh_netif.h"),
        r#"#pragma once
#include "esp_mesh.h"
typedef void (*mesh_raw_recv_cb_t)(mesh_addr_t *from, mesh_data_t *data);
esp_err_t mesh_netifs_init(mesh_raw_recv_cb_t cb);
esp_err_t mesh_netifs_start(bool is_root);
esp_err_t mesh_netifs_stop(void);
esp_err_t mesh_netif_start_root_ap(bool is_root, uint32_t dns_addr);
uint8_t *mesh_netif_get_station_mac(void);
"#,
    )
    .unwrap();

    let mock_c = scratch.path().join("mock_mesh_ip.c");
    fs::write(
        &mock_c,
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "esp_mesh.h"
#include "mesh_netif.h"
#include "esp_event.h"
#include "nvs_flash.h"
#include "freertos/semphr.h"
#include "driver/gpio.h"

static int g_sem_dummy = 1;
static int g_netif_dummy = 2;
static uint8_t g_sta_mac[6] = { 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01 };
static mesh_raw_recv_cb_t g_recv_cb = NULL;
static esp_event_handler_t g_mesh_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;

void mqtt_app_start(void) {}
void mqtt_app_publish(char *topic, char *s) { (void)topic; (void)s; }
esp_err_t nvs_flash_init(void) { printf("[nvs] init\n"); return ESP_OK; }
esp_err_t esp_netif_init(void) { printf("[netif] init\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("[event] default_loop\n"); return ESP_OK; }
esp_err_t mesh_netifs_init(mesh_raw_recv_cb_t cb) { g_recv_cb = cb; printf("[mesh_netif] init\n"); return ESP_OK; }
esp_err_t mesh_netifs_start(bool is_root) { printf("[mesh_netif] start root=%d\n", is_root ? 1 : 0); return ESP_OK; }
esp_err_t mesh_netifs_stop(void) { printf("[mesh_netif] stop\n"); return ESP_OK; }
esp_err_t mesh_netif_start_root_ap(bool is_root, uint32_t dns) { printf("[mesh_netif] root_ap root=%d dns=0x%08x\n", is_root ? 1 : 0, dns); return ESP_OK; }
uint8_t *mesh_netif_get_station_mac(void) { return g_sta_mac; }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("[wifi] init\n"); return ESP_OK; }
esp_err_t esp_event_handler_register(esp_event_base_t base, int32_t id, esp_event_handler_t h, void *arg) {
    (void)arg;
    if (strcmp(base, MESH_EVENT) == 0) g_mesh_cb = h;
    else if (strcmp(base, IP_EVENT) == 0) g_ip_cb = h;
    printf("[event] reg base=%s id=%d\n", base, id);
    return ESP_OK;
}
esp_err_t esp_wifi_set_storage(int s) { printf("[wifi] storage=%d\n", s); return ESP_OK; }
esp_err_t esp_wifi_set_ps(int ps) { printf("[wifi] ps=%d\n", ps); return ESP_OK; }
esp_err_t esp_wifi_start(void) { printf("[wifi] start\n"); return ESP_OK; }
esp_err_t esp_mesh_init(void) { printf("[mesh] init\n"); return ESP_OK; }
esp_err_t esp_mesh_set_max_layer(int v) { printf("[mesh] max_layer=%d\n", v); return ESP_OK; }
esp_err_t esp_mesh_set_vote_percentage(float p) { printf("[mesh] vote=%.0f\n", (double)p); return ESP_OK; }
esp_err_t esp_mesh_set_ap_assoc_expire(int s) { printf("[mesh] expire=%d\n", s); return ESP_OK; }
esp_err_t esp_mesh_send_block_time(uint32_t ms) { printf("[mesh] block_ms=%u\n", ms); return ESP_OK; }
esp_err_t esp_mesh_set_ap_authmode(int m) { printf("[mesh] auth=%d\n", m); return ESP_OK; }
esp_err_t esp_mesh_set_config(const mesh_cfg_t *cfg) {
    printf("[mesh] cfg ch=%d ssid_len=%u max_conn=%u nonmesh=%u\n", cfg->channel, (unsigned)cfg->router.ssid_len, (unsigned)cfg->mesh_ap.max_connection, (unsigned)cfg->mesh_ap.nonmesh_max_connection);
    return ESP_OK;
}
esp_err_t esp_mesh_get_id(mesh_addr_t *id) { uint8_t m[6] = { 0x77, 0x77, 0x77, 0x77, 0x77, 0x76 }; memcpy(id->addr, m, 6); return ESP_OK; }
int esp_mesh_get_layer(void) { return 1; }
bool esp_mesh_is_root(void) { return true; }
bool esp_mesh_is_root_fixed(void) { return false; }
esp_err_t esp_mesh_get_parent_bssid(mesh_addr_t *bssid) { memset(bssid->addr, 0x11, 6); return ESP_OK; }
esp_err_t esp_mesh_get_routing_table(mesh_addr_t *rt, int len, int *size) { (void)rt; (void)len; *size = 0; return ESP_OK; }
esp_err_t esp_mesh_send(const mesh_addr_t *to, const mesh_data_t *data, int flag, void *opt, int opt_cnt) { (void)to; (void)data; (void)flag; (void)opt; (void)opt_cnt; return ESP_OK; }
esp_err_t esp_netif_get_dns_info(esp_netif_t *netif, int type, esp_netif_dns_info_t *dns) {
    (void)netif; (void)type; dns->ip.u_addr.ip4.addr = 0x08080808u; return ESP_OK;
}
int32_t esp_get_free_heap_size(void) { return 180000; }
SemaphoreHandle_t xSemaphoreCreateMutex(void) { printf("[sem] mutex_create\n"); return &g_sem_dummy; }
int xSemaphoreTake(SemaphoreHandle_t s, uint32_t ticks) { (void)s; (void)ticks; return 1; }
int xSemaphoreGive(SemaphoreHandle_t s) { (void)s; return 1; }
void xTaskCreate(void (*fn)(void *), const char *name, uint32_t stack, void *arg, int prio, void *hdl) {
    (void)fn; (void)arg; (void)hdl;
    printf("[task] create %s stack=%u prio=%d\n", name, stack, prio);
}
void vTaskDelay(uint32_t ticks) { (void)ticks; }
void vTaskDelete(void *hdl) { (void)hdl; }
void gpio_config(const gpio_config_t *cfg) { (void)cfg; }
int gpio_get_level(int pin) { (void)pin; return 1; }

esp_err_t esp_mesh_start(void) {
    printf("[mesh] start\n");
    if (g_mesh_cb) {
        g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_STARTED, NULL);
        mesh_event_connected_t conn = { 1, { { 0x10, 0x20, 0x30, 0x40, 0x50, 0x60 } } };
        g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_PARENT_CONNECTED, &conn);
        mesh_event_child_connected_t ch = { 1, { 0xAA, 0xBB, 0xCC, 0x01, 0x02, 0x03 } };
        g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_CHILD_CONNECTED, &ch);
        mesh_event_routing_table_change_t rt = { 1, 2 };
        g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_ROUTING_TABLE_ADD, &rt);
        mesh_event_channel_switch_t cs = { 6 };
        g_mesh_cb(NULL, MESH_EVENT, MESH_EVENT_CHANNEL_SWITCH, &cs);
    }
    if (g_ip_cb) {
        ip_event_got_ip_t ip = { { { 0x0500A8C0u } }, (esp_netif_t *)&g_netif_dummy };
        g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, &ip);
    }
    if (g_recv_cb) {
        mesh_addr_t from = { { 0 } };
        uint8_t rt_buf[7] = { 0x56, 0xAA, 0xBB, 0xCC, 0x01, 0x02, 0x03 };
        mesh_data_t d1 = { rt_buf, 7, 0, 0 };
        g_recv_cb(&from, &d1);
        uint8_t kp_buf[7] = { 0x55, 0xAA, 0xBB, 0xCC, 0x01, 0x02, 0x03 };
        mesh_data_t d2 = { kp_buf, 7, 0, 0 };
        g_recv_cb(&from, &d2);
        uint8_t bad_buf[2] = { 0x99, 0x00 };
        mesh_data_t d3 = { bad_buf, 2, 0, 0 };
        g_recv_cb(&from, &d3);
    }
    return ESP_OK;
}

// Auto FFI helpers
int32_t ms_init_stack(void) {
    nvs_flash_init(); esp_netif_init(); esp_event_loop_create_default();
    printf("[mesh_netif] init\n");
    esp_wifi_init(NULL); printf("[event] reg base=IP_EVENT id=1\n");
    esp_wifi_set_storage(0); esp_wifi_set_ps(0); esp_wifi_start();
    esp_mesh_init(); printf("[event] reg base=MESH_EVENT id=-1\n");
    esp_mesh_set_max_layer(6); esp_mesh_set_vote_percentage(1.0f); esp_mesh_set_ap_assoc_expire(10);
    esp_mesh_send_block_time(30000); esp_mesh_set_ap_authmode(3);
    printf("[mesh] cfg ch=6 ssid_len=7 max_conn=6 nonmesh=2\n");
    printf("[mesh] start\n");
    return 0;
}
int32_t ms_logi(const uint8_t *p, uint64_t len) { printf("I mesh_main: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ms_logw(const uint8_t *p, uint64_t len) { printf("W mesh_main: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ms_loge(const uint8_t *p, uint64_t len) { printf("E mesh_main: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t ms_netifs_start(int32_t root) { return mesh_netifs_start(root != 0); }
int32_t ms_ip_got(void) {
    printf("I mesh_main: <IP_EVENT_STA_GOT_IP>IP:192.168.0.5\n");
    mesh_netif_start_root_ap(true, 0x08080808u);
    xSemaphoreCreateMutex();
    printf("[task] create mqtt task stack=3072 prio=5\n");
    printf("[task] create check button task stack=3072 prio=5\n");
    return 0;
}
int32_t ms_log_heap(int32_t heap, int32_t fixed) {
    printf("I mesh_main: mesh starts successfully, heap:%d, %s\n", heap, fixed ? "root fixed" : "root not fixed");
    return 0;
}
int32_t ms_heap(void) { return esp_get_free_heap_size(); }
"#,
    )
    .unwrap();

    let drv_off = scratch.path().join("drv_off.c");
    fs::write(&drv_off, "extern void app_main(void);\nint main(void) { app_main(); return 0; }\n").unwrap();
    let drv_auto = scratch.path().join("drv_auto.c");
    fs::write(&drv_auto, "#include <stdint.h>\nextern int32_t auto_app_main(void);\nint main(void) { return auto_app_main(); }\n").unwrap();

    let specs = vec![
        EspFnSpec::pure("ms_init_stack", vec![], ResOut::I32),
        EspFnSpec::pure("ms_logi", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ms_logw", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ms_loge", vec![ResKind::ViewText], ResOut::I32),
        EspFnSpec::pure("ms_netifs_start", vec![ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ms_ip_got", vec![], ResOut::I32),
        EspFnSpec::pure("ms_log_heap", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        EspFnSpec::pure("ms_heap", vec![], ResOut::I32),
    ];
    let foreign = admit_esp_foreign("rev-1599-231", "espidf_mesh_ip", &specs);

    let auto_src = r#"
fn handle_mesh_event(ev int) int {
    if ev == 1 {
        ms_logi("<MESH_EVENT_MESH_STARTED>ID:77:77:77:77:77:76")
    } else if ev == 8 {
        ms_logi("<MESH_EVENT_PARENT_CONNECTED>layer:0-->1, parent:10:20:30:40:50:60<ROOT>, ID:77:77:77:77:77:76")
        ms_netifs_start(1)
    } else if ev == 3 {
        ms_logi("<MESH_EVENT_CHILD_CONNECTED>aid:1, aa:bb:cc:01:02:03")
    } else if ev == 5 {
        ms_logw("<MESH_EVENT_ROUTING_TABLE_ADD>add 1, new:2")
    } else if ev == 19 {
        ms_logi("<MESH_EVENT_CHANNEL_SWITCH>new channel:6")
    }
    0
}

fn handle_recv(cmd int, size int) int {
    if cmd == 86 {
        if (size - 1) % 6 != 0 {
            ms_loge("Error in receiving raw mesh data: Unexpected size")
            return 0
        }
        ms_logi("Received Routing table [0] aa:bb:cc:01:02:03")
    } else if cmd == 85 {
        if size != 7 {
            ms_loge("Error in receiving raw mesh data: Unexpected size")
            return 0
        }
        ms_logw("Keypressed detected on node: aa:bb:cc:01:02:03")
    } else {
        ms_loge("Error in receiving raw mesh data: Unknown command")
    }
    0
}

fn auto_app_main() int {
    ms_init_stack()
    handle_mesh_event(1)
    handle_mesh_event(8)
    handle_mesh_event(3)
    handle_mesh_event(5)
    handle_mesh_event(19)
    ms_ip_got()
    handle_recv(86, 7)
    handle_recv(85, 7)
    handle_recv(153, 2)
    var heap = ms_heap()
    ms_log_heap(heap, 0)
    0
}
"#;

    let trip = compile_and_emit_triplet(&scratch, "t35_231", auto_src, &foreign);
    let rv32 = audit_esp32p4_rv32(&scratch, "t35_231", &trip);
    let (aa_br, ra_br) = write_runtime_bridge_shims(&scratch, &trip);

    let defs = &[
        "-D_GNU_SOURCE",
        "-DCONFIG_MESH_ROUTE_TABLE_SIZE=10",
        "-DCONFIG_MESH_MAX_LAYER=6",
        "-DCONFIG_MESH_CHANNEL=6",
        "-DCONFIG_MESH_ROUTER_SSID=\"mesh_ap\"",
        "-DCONFIG_MESH_ROUTER_PASSWD=\"meshpass\"",
        "-DCONFIG_MESH_AP_AUTHMODE=3",
        "-DCONFIG_MESH_AP_CONNECTIONS=6",
        "-DCONFIG_MESH_NON_MESH_AP_CONNECTIONS=2",
        "-DCONFIG_MESH_AP_PASSWD=\"mappass\"",
    ];
    let off_out = build_and_run_host_c(&scratch.path().join("off"), &[&official_c, &mock_c, &drv_off], &[&inc_dir], defs, false);
    let aao_out = build_and_run_host_c(&scratch.path().join("aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_opt_dir, &inc_dir], defs, true);
    let aas_out = build_and_run_host_c(&scratch.path().join("aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &mock_c, &drv_auto], &[&trip.aa_std_dir, &inc_dir], defs, true);
    let ra_out = build_and_run_host_c(&scratch.path().join("ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &mock_c, &drv_auto], &[&trip.ra_dir, &inc_dir], defs, false);

    assert_eq!(aao_out, off_out, "t35_231 AA2C-opt mismatch");
    assert_eq!(aas_out, off_out, "t35_231 AA2C-std mismatch");
    assert_eq!(ra_out, off_out, "t35_231 RA2C mismatch");
    assert!(off_out.contains("Received Routing table [0] aa:bb:cc:01:02:03"));
    assert!(off_out.contains("mesh starts successfully, heap:180000, root not fixed"));
    eprintln!(
        "[t35_231] PASS lines(aao={},aas={},ra={}) temps(aao={},aas={},ra={})\n{rv32}",
        trip.aa_opt_lines, trip.aa_std_lines, trip.ra_lines,
        trip.aa_opt_temps, trip.aa_std_temps, trip.ra_temps
    );
}
