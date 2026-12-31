//! PLAN-1549: Official ESP-IDF v5.5.2 Examples Wave 2 (Tiers 4 & 5, AA2C + RA2C).
//!
//! Expands 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2
//! support from 10 to 18 examples:
//!   - Tier 4 (`peripherals`):
//!       10. `peripherals/i2c/i2c_basic/main/i2c_basic_example_main.c` (MPU9250 I2C bus/reg R/W)
//!       11. `peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c`
//!       12. `peripherals/uart/uart_echo/main/uart_echo_example_main.c`
//!       13. `peripherals/adc/oneshot_read/main/oneshot_read_main.c`
//!       14. `peripherals/lcd/tjpgd/main/pretty_effect.c` (320x240 RGB565 trig pixel shader)
//!   - Tier 5 (`storage`, `wifi`, `system`):
//!       15. `storage/nvs/nvs_rw_value/main/nvs_value_example_main.c`
//!       16. `wifi/getting_started/station/main/station_example_main.c`
//!       17. `system/esp_event/default_event_loop/main/main.c`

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
            "/home/zpm/autostack/plan-artifacts/plan-1549/run/{tag}_{}_{id}",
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
    cmd.arg("-lm").arg("-o").arg(exe);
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

// ============================================================================
// TIER 4 — EXAMPLE 10: `peripherals/i2c/i2c_basic/main/i2c_basic_example_main.c`
// MPU9250 I2C Master Bus/Device Lifecycle + Register Read/Write + Reset Bit
// ============================================================================
#[test]
fn t4_10_espidf_i2c_mpu9250_parity() {
    let scratch = ScratchDir::new("t4_i2c_mpu9250");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/i2c/i2c_basic/main/i2c_basic_example_main.c");
    assert!(official_c.is_file(), "official i2c_basic_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_I2C_MASTER_SCL 9\n#define CONFIG_I2C_MASTER_SDA 8\n#define CONFIG_I2C_MASTER_FREQUENCY 400000\n",
    ).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define portTICK_PERIOD_MS 10\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("driver/i2c_master.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
#define I2C_NUM_0 0
#define I2C_CLK_SRC_DEFAULT 0
#define I2C_ADDR_BIT_LEN_7 7
typedef int32_t i2c_master_bus_handle_t;
typedef int32_t i2c_master_dev_handle_t;
typedef struct {
    int i2c_port;
    int sda_io_num;
    int scl_io_num;
    int clk_source;
    int glitch_ignore_cnt;
    struct { bool enable_internal_pullup; } flags;
} i2c_master_bus_config_t;
typedef struct {
    int dev_addr_length;
    uint16_t device_address;
    uint32_t scl_speed_hz;
} i2c_device_config_t;
esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *cfg, i2c_master_bus_handle_t *out);
esp_err_t i2c_master_bus_add_device(i2c_master_bus_handle_t bus, const i2c_device_config_t *cfg, i2c_master_dev_handle_t *out);
esp_err_t i2c_master_transmit_receive(i2c_master_dev_handle_t dev, const uint8_t *tx, size_t tx_len, uint8_t *rx, size_t rx_len, int timeout);
esp_err_t i2c_master_transmit(i2c_master_dev_handle_t dev, const uint8_t *tx, size_t tx_len, int timeout);
esp_err_t i2c_master_bus_rm_device(i2c_master_dev_handle_t dev);
esp_err_t i2c_del_master_bus(i2c_master_bus_handle_t bus);
"#,
    ).unwrap();

    let auto_src = r#"
fn mpu9250_reg_read_u8(dev int, reg_addr int) int {
    return i2c_tx_rx_u8(dev, reg_addr, 100)
}

fn mpu9250_reg_write_u8(dev int, reg_addr int, val int) int {
    return i2c_tx_reg_u8(dev, reg_addr, val, 100)
}

fn run_i2c_mpu9250() int {
    let bus = i2c_bus_new(0, 8, 9, 7, true)
    let dev = i2c_bus_add_dev(bus, 7, 104, 400000)
    let _l0 = i2c_log("I2C initialized successfully")

    let who_am_i = mpu9250_reg_read_u8(dev, 117)
    let _l1 = i2c_log_who_am_i(who_am_i)

    let reset_val = 1.shl(7)
    let _w = mpu9250_reg_write_u8(dev, 107, reset_val)

    let _rm = i2c_rm_dev(dev)
    let _db = i2c_del_bus(bus)
    let _l2 = i2c_log("I2C de-initialized successfully")
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-i2c-mpu9250",
        "espidf_i2c_mpu9250",
        &[
            EspFnSpec::fallible(
                "i2c_bus_new",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::Bool],
                ResOut::I32,
            ),
            EspFnSpec::fallible(
                "i2c_bus_add_dev",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible(
                "i2c_tx_rx_u8",
                vec![ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible(
                "i2c_tx_reg_u8",
                vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible("i2c_rm_dev", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("i2c_del_bus", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("i2c_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("i2c_log_who_am_i", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "i2c_mpu9250", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include "driver/i2c_master.h"

esp_err_t i2c_new_master_bus(const i2c_master_bus_config_t *cfg, i2c_master_bus_handle_t *out) {
    printf("i2c_bus(port=%d,sda=%d,scl=%d,glitch=%d,pu=%d)\n",
           cfg->i2c_port, cfg->sda_io_num, cfg->scl_io_num, cfg->glitch_ignore_cnt, (int)cfg->flags.enable_internal_pullup);
    *out = 10;
    return ESP_OK;
}
esp_err_t i2c_master_bus_add_device(i2c_master_bus_handle_t bus, const i2c_device_config_t *cfg, i2c_master_dev_handle_t *out) {
    printf("i2c_dev(bus=%d,bits=%d,addr=0x%02X,hz=%u)\n",
           bus, cfg->dev_addr_length, (unsigned)cfg->device_address, (unsigned)cfg->scl_speed_hz);
    *out = 20;
    return ESP_OK;
}
esp_err_t i2c_master_transmit_receive(i2c_master_dev_handle_t dev, const uint8_t *tx, size_t tx_len, uint8_t *rx, size_t rx_len, int timeout) {
    printf("i2c_txrx(dev=%d,reg=0x%02X,tx=%zu,rx=%zu,to=%d)\n", dev, (unsigned)tx[0], tx_len, rx_len, timeout);
    if (rx_len >= 1 && tx[0] == 0x75) rx[0] = 0x71;
    return ESP_OK;
}
esp_err_t i2c_master_transmit(i2c_master_dev_handle_t dev, const uint8_t *tx, size_t tx_len, int timeout) {
    printf("i2c_tx(dev=%d,reg=0x%02X,val=0x%02X,len=%zu,to=%d)\n", dev, (unsigned)tx[0], (unsigned)tx[1], tx_len, timeout);
    return ESP_OK;
}
esp_err_t i2c_master_bus_rm_device(i2c_master_dev_handle_t dev) { printf("i2c_rm_dev(%d)\n", dev); return ESP_OK; }
esp_err_t i2c_del_master_bus(i2c_master_bus_handle_t bus) { printf("i2c_del_bus(%d)\n", bus); return ESP_OK; }

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_i2c_auto(void);
int32_t i2c_bus_new(int32_t port, int32_t sda, int32_t scl, int32_t glitch, uint8_t pu, int32_t *out) {
    i2c_master_bus_config_t c = { port, sda, scl, I2C_CLK_SRC_DEFAULT, glitch, { pu != 0 } };
    return i2c_new_master_bus(&c, out);
}
int32_t i2c_bus_add_dev(int32_t bus, int32_t bits, int32_t addr, int32_t hz, int32_t *out) {
    i2c_device_config_t c = { bits, (uint16_t)addr, (uint32_t)hz };
    return i2c_master_bus_add_device(bus, &c, out);
}
int32_t i2c_tx_rx_u8(int32_t dev, int32_t reg, int32_t to, int32_t *out) {
    uint8_t r = (uint8_t)reg, d = 0;
    int rc = i2c_master_transmit_receive(dev, &r, 1, &d, 1, to);
    *out = (int32_t)d;
    return rc;
}
int32_t i2c_tx_reg_u8(int32_t dev, int32_t reg, int32_t val, int32_t to, int32_t *out) {
    uint8_t buf[2] = { (uint8_t)reg, (uint8_t)val };
    *out = 0;
    return i2c_master_transmit(dev, buf, 2, to);
}
int32_t i2c_rm_dev(int32_t dev, int32_t *out) { *out = 0; return i2c_master_bus_rm_device(dev); }
int32_t i2c_del_bus(int32_t bus, int32_t *out) { *out = 0; return i2c_del_master_bus(bus); }
int32_t i2c_log(const uint8_t *p, uint64_t len) { printf("I example: %.*s\n", (int)len, (const char *)p); return 0; }
int32_t i2c_log_who_am_i(int32_t v) { printf("I example: WHO_AM_I = %X\n", (unsigned)v); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    run_i2c_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_i2c.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_i2c_mpu9250(void);\nvoid run_i2c_auto(void) { (void)fn_run_i2c_mpu9250(); }\n").unwrap();
    fs::write(&ra_br, "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_i2c_mpu9250(void);\nvoid run_i2c_auto(void) { (void)fn_run_i2c_mpu9250(); }\n").unwrap();

    let off = build_and_run_host_c(&scratch.path().join("i2c_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("i2c_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("i2c_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("i2c_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "i2c_mpu9250 AA2C-opt mismatch!");
    assert_eq!(aas, off, "i2c_mpu9250 AA2C-std mismatch!");
    assert_eq!(ra, off, "i2c_mpu9250 RA2C mismatch!");
    assert!(off.contains("WHO_AM_I = 71") && off.contains("val=0x80"));

    let rv = audit_esp32p4_rv32(&scratch, "i2c_mpu9250", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T4_10_I2C_MPU9250_PASS off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 4 — EXAMPLE 11: `peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c`
// MCPWM Servo Angle-to-Pulsewidth Linear Math + Bidirectional Sweep State Machine
// ============================================================================
#[test]
fn t4_11_espidf_mcpwm_servo_parity() {
    let scratch = ScratchDir::new("t4_mcpwm_servo");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c");
    assert!(official_c.is_file(), "official mcpwm_servo_control_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("driver/mcpwm_prelude.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
#define MCPWM_TIMER_CLK_SRC_DEFAULT 0
#define MCPWM_TIMER_COUNT_MODE_UP 1
#define MCPWM_TIMER_DIRECTION_UP 1
#define MCPWM_TIMER_EVENT_EMPTY 0
#define MCPWM_GEN_ACTION_HIGH 2
#define MCPWM_GEN_ACTION_LOW 1
#define MCPWM_TIMER_START_NO_STOP 2
typedef int32_t mcpwm_timer_handle_t;
typedef int32_t mcpwm_oper_handle_t;
typedef int32_t mcpwm_cmpr_handle_t;
typedef int32_t mcpwm_gen_handle_t;
typedef struct { int group_id; int clk_src; uint32_t resolution_hz; uint32_t period_ticks; int count_mode; } mcpwm_timer_config_t;
typedef struct { int group_id; } mcpwm_operator_config_t;
typedef struct { struct { bool update_cmp_on_tez; } flags; } mcpwm_comparator_config_t;
typedef struct { int gen_gpio_num; } mcpwm_generator_config_t;
typedef struct { int dir; int ev; int act; } mcpwm_gen_timer_event_action_t;
typedef struct { int dir; mcpwm_cmpr_handle_t cmp; int act; } mcpwm_gen_compare_event_action_t;
#define MCPWM_GEN_TIMER_EVENT_ACTION(d, e, a) ((mcpwm_gen_timer_event_action_t){ (d), (e), (a) })
#define MCPWM_GEN_COMPARE_EVENT_ACTION(d, c, a) ((mcpwm_gen_compare_event_action_t){ (d), (c), (a) })
esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *c, mcpwm_timer_handle_t *o);
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *c, mcpwm_oper_handle_t *o);
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t op, mcpwm_timer_handle_t t);
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t op, const mcpwm_comparator_config_t *c, mcpwm_cmpr_handle_t *o);
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t op, const mcpwm_generator_config_t *c, mcpwm_gen_handle_t *o);
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t c, uint32_t v);
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t g, mcpwm_gen_timer_event_action_t a);
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t g, mcpwm_gen_compare_event_action_t a);
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t t);
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t t, int cmd);
"#,
    ).unwrap();

    let auto_src = r#"
fn angle_to_compare(angle int) int {
    return (angle - (-90)) * (2500 - 500) / (90 - (-90)) + 500
}

fn run_mcpwm_servo(steps int) int {
    let _l0 = sv_log("Create timer and operator")
    let timer = sv_new_timer(0, 1000000, 20000)
    let oper = sv_new_operator(0)
    let _l1 = sv_log("Connect timer and operator")
    let _cn = sv_connect_timer(oper, timer)
    let _l2 = sv_log("Create comparator and generator from the operator")
    let cmp = sv_new_comparator(oper, true)
    let gen = sv_new_generator(oper, 0)
    let _ic = sv_set_compare(cmp, angle_to_compare(0))
    let _l3 = sv_log("Set generator action on timer and compare event")
    let _a1 = sv_gen_timer_action(gen, 1, 0, 2)
    let _a2 = sv_gen_cmp_action(gen, 1, cmp, 1)
    let _l4 = sv_log("Enable and start timer")
    let _en = sv_timer_enable(timer)
    let _st = sv_timer_start(timer, 2)

    var angle = 0
    var step = 2
    var i = 0
    while i < steps {
        let _la = sv_log_angle(angle)
        let _sc = sv_set_compare(cmp, angle_to_compare(angle))
        let _dl = sv_delay_ms(500)
        if (angle + step) > 60 || (angle + step) < -60 {
            step = step * (-1)
        }
        angle = angle + step
        i = i + 1
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-mcpwm-servo",
        "espidf_mcpwm_servo",
        &[
            EspFnSpec::pure("sv_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("sv_log_angle", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_new_timer", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_new_operator", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_connect_timer", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_new_comparator", vec![ResKind::I32, ResKind::Bool], ResOut::I32),
            EspFnSpec::fallible("sv_new_generator", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_set_compare", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_gen_timer_action", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_gen_cmp_action", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_timer_enable", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("sv_timer_start", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("sv_delay_ms", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "mcpwm_servo", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/mcpwm_prelude.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
static const int g_max_steps = 95; /* sweeps 0 -> +60 -> -60 -> back */
#endif
static int g_delay_cnt = 0;

esp_err_t mcpwm_new_timer(const mcpwm_timer_config_t *c, mcpwm_timer_handle_t *o) {
    printf("tmr(g=%d,res=%u,per=%u)\n", c->group_id, (unsigned)c->resolution_hz, (unsigned)c->period_ticks);
    *o = 1; return ESP_OK;
}
esp_err_t mcpwm_new_operator(const mcpwm_operator_config_t *c, mcpwm_oper_handle_t *o) {
    printf("op(g=%d)\n", c->group_id); *o = 2; return ESP_OK;
}
esp_err_t mcpwm_operator_connect_timer(mcpwm_oper_handle_t op, mcpwm_timer_handle_t t) {
    printf("conn(%d,%d)\n", op, t); return ESP_OK;
}
esp_err_t mcpwm_new_comparator(mcpwm_oper_handle_t op, const mcpwm_comparator_config_t *c, mcpwm_cmpr_handle_t *o) {
    printf("cmp(op=%d,tez=%d)\n", op, (int)c->flags.update_cmp_on_tez); *o = 3; return ESP_OK;
}
esp_err_t mcpwm_new_generator(mcpwm_oper_handle_t op, const mcpwm_generator_config_t *c, mcpwm_gen_handle_t *o) {
    printf("gen(op=%d,gpio=%d)\n", op, c->gen_gpio_num); *o = 4; return ESP_OK;
}
esp_err_t mcpwm_comparator_set_compare_value(mcpwm_cmpr_handle_t c, uint32_t v) {
    printf("set_cmp(%d,%u)\n", c, (unsigned)v); return ESP_OK;
}
esp_err_t mcpwm_generator_set_action_on_timer_event(mcpwm_gen_handle_t g, mcpwm_gen_timer_event_action_t a) {
    printf("act_tmr(%d,%d,%d,%d)\n", g, a.dir, a.ev, a.act); return ESP_OK;
}
esp_err_t mcpwm_generator_set_action_on_compare_event(mcpwm_gen_handle_t g, mcpwm_gen_compare_event_action_t a) {
    printf("act_cmp(%d,%d,%d,%d)\n", g, a.dir, a.cmp, a.act); return ESP_OK;
}
esp_err_t mcpwm_timer_enable(mcpwm_timer_handle_t t) { printf("en(%d)\n", t); return ESP_OK; }
esp_err_t mcpwm_timer_start_stop(mcpwm_timer_handle_t t, int cmd) { printf("start(%d,%d)\n", t, cmd); return ESP_OK; }
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
    g_delay_cnt++;
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= g_max_steps) longjmp(g_stop_jmp, 1);
#endif
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_servo_auto(void);
int32_t sv_log(const uint8_t *p, uint64_t l) { printf("I example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t sv_log_angle(int32_t a) { printf("I example: Angle of rotation: %d\n", a); return 0; }
int32_t sv_new_timer(int32_t g, int32_t res, int32_t per, int32_t *o) {
    mcpwm_timer_config_t c = { g, MCPWM_TIMER_CLK_SRC_DEFAULT, (uint32_t)res, (uint32_t)per, MCPWM_TIMER_COUNT_MODE_UP };
    return mcpwm_new_timer(&c, o);
}
int32_t sv_new_operator(int32_t g, int32_t *o) { mcpwm_operator_config_t c = { g }; return mcpwm_new_operator(&c, o); }
int32_t sv_connect_timer(int32_t op, int32_t t, int32_t *o) { *o = 0; return mcpwm_operator_connect_timer(op, t); }
int32_t sv_new_comparator(int32_t op, uint8_t tez, int32_t *o) { mcpwm_comparator_config_t c = { { tez != 0 } }; return mcpwm_new_comparator(op, &c, o); }
int32_t sv_new_generator(int32_t op, int32_t gpio, int32_t *o) { mcpwm_generator_config_t c = { gpio }; return mcpwm_new_generator(op, &c, o); }
int32_t sv_set_compare(int32_t cmp, int32_t v, int32_t *o) { *o = 0; return mcpwm_comparator_set_compare_value(cmp, (uint32_t)v); }
int32_t sv_gen_timer_action(int32_t g, int32_t d, int32_t e, int32_t a, int32_t *o) { *o = 0; return mcpwm_generator_set_action_on_timer_event(g, MCPWM_GEN_TIMER_EVENT_ACTION(d, e, a)); }
int32_t sv_gen_cmp_action(int32_t g, int32_t d, int32_t c, int32_t a, int32_t *o) { *o = 0; return mcpwm_generator_set_action_on_compare_event(g, MCPWM_GEN_COMPARE_EVENT_ACTION(d, c, a)); }
int32_t sv_timer_enable(int32_t t, int32_t *o) { *o = 0; return mcpwm_timer_enable(t); }
int32_t sv_timer_start(int32_t t, int32_t cmd, int32_t *o) { *o = 0; return mcpwm_timer_start_stop(t, cmd); }
int32_t sv_delay_ms(int32_t ms) { vTaskDelay((TickType_t)ms); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) app_main();
#else
    run_servo_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_servo.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_mcpwm_servo(int32_t s);\nvoid run_servo_auto(void) { (void)fn_run_mcpwm_servo(95); }\n").unwrap();
    fs::write(&ra_br, "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_mcpwm_servo(int32_t s);\nvoid run_servo_auto(void) { (void)fn_run_mcpwm_servo(95); }\n").unwrap();

    let off = build_and_run_host_c(&scratch.path().join("sv_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("sv_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("sv_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("sv_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "mcpwm_servo AA2C-opt mismatch!");
    assert_eq!(aas, off, "mcpwm_servo AA2C-std mismatch!");
    assert_eq!(ra, off, "mcpwm_servo RA2C mismatch!");
    assert!(off.contains("Angle of rotation: 60") && off.contains("Angle of rotation: -60") && off.contains("set_cmp(3,1500)"));

    let rv = audit_esp32p4_rv32(&scratch, "mcpwm_servo", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T4_11_MCPWM_SERVO_PASS off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 4 — EXAMPLE 12: `peripherals/uart/uart_echo/main/uart_echo_example_main.c`
// UART Driver Install, 8N1 Config, Pin Routing & Echo Framing Loop
// ============================================================================
#[test]
fn t4_12_espidf_uart_echo_parity() {
    let scratch = ScratchDir::new("t4_uart_echo");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/uart/uart_echo/main/uart_echo_example_main.c");
    assert!(official_c.is_file(), "official uart_echo_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("driver")).unwrap();
    fs::write(
        mock_inc.join("sdkconfig.h"),
        "#pragma once\n#define CONFIG_EXAMPLE_UART_TXD 4\n#define CONFIG_EXAMPLE_UART_RXD 5\n#define CONFIG_EXAMPLE_UART_PORT_NUM 1\n#define CONFIG_EXAMPLE_UART_BAUD_RATE 115200\n#define CONFIG_EXAMPLE_TASK_STACK_SIZE 2048\n",
    ).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n#define portTICK_PERIOD_MS 10\n").unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        "#pragma once\n#include \"freertos/FreeRTOS.h\"\ntypedef void (*TaskFunction_t)(void *);\nvoid xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out);\n",
    ).unwrap();
    fs::write(mock_inc.join("driver/gpio.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(tag, fmt, ...) printf(\"I %s: \" fmt \"\\n\", tag, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("driver/uart.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
#define UART_PIN_NO_CHANGE (-1)
#define UART_DATA_8_BITS 3
#define UART_PARITY_DISABLE 0
#define UART_STOP_BITS_1 1
#define UART_HW_FLOWCTRL_DISABLE 0
#define UART_SCLK_DEFAULT 0
typedef struct {
    int baud_rate;
    int data_bits;
    int parity;
    int stop_bits;
    int flow_ctrl;
    int source_clk;
} uart_config_t;
esp_err_t uart_driver_install(int port, int rx_sz, int tx_sz, int q_sz, void *q, int flags);
esp_err_t uart_param_config(int port, const uart_config_t *cfg);
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts);
int uart_read_bytes(int port, void *buf, uint32_t len, uint32_t wait_ticks);
int uart_write_bytes(int port, const void *src, size_t size);
"#,
    ).unwrap();

    let auto_src = r#"
fn uart_echo_task(port int, baud int, txd int, rxd int, rounds int) int {
    let buf_size = 1024
    let _in = ue_driver_install(port, buf_size * 2, 0, 0, 0)
    let _pc = ue_param_config(port, baud, 3, 0, 1, 0, 0)
    let _sp = ue_set_pin(port, txd, rxd, -1, -1)

    var i = 0
    while i < rounds {
        let len = ue_read_bytes(port, buf_size - 1, 2)
        let _wr = ue_write_bytes(port, len)
        if len != 0 {
            let _lg = ue_log_recv(len)
        }
        i = i + 1
    }
    return 0
}

fn run_uart_echo() int {
    let _tc = ue_task_create("uart_echo_task", 2048, 10)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-uart-echo",
        "espidf_uart_echo",
        &[
            EspFnSpec::pure("ue_task_create", vec![ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ue_driver_install", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ue_param_config", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("ue_set_pin", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ue_read_bytes", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ue_write_bytes", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("ue_log_recv", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "uart_echo", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "driver/uart.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
#endif
static const char *g_rx_frames[] = { "AT+PING", "", "HELLO_ESP32P4", "TAB5_OK" };
static int g_rx_idx = 0;
static uint8_t g_auto_buf[1024];

esp_err_t uart_driver_install(int port, int rx_sz, int tx_sz, int q_sz, void *q, int flags) {
    (void)q;
    printf("uart_install(p=%d,rx=%d,tx=%d,q=%d,f=%d)\n", port, rx_sz, tx_sz, q_sz, flags);
    return ESP_OK;
}
esp_err_t uart_param_config(int port, const uart_config_t *cfg) {
    printf("uart_cfg(p=%d,baud=%d,bits=%d,par=%d,stop=%d,fc=%d,clk=%d)\n",
           port, cfg->baud_rate, cfg->data_bits, cfg->parity, cfg->stop_bits, cfg->flow_ctrl, cfg->source_clk);
    return ESP_OK;
}
esp_err_t uart_set_pin(int port, int tx, int rx, int rts, int cts) {
    printf("uart_pin(p=%d,tx=%d,rx=%d,rts=%d,cts=%d)\n", port, tx, rx, rts, cts);
    return ESP_OK;
}
int uart_read_bytes(int port, void *buf, uint32_t len, uint32_t wait_ticks) {
    (void)port; (void)len; (void)wait_ticks;
    if (g_rx_idx >= 4) {
#ifdef OFFICIAL_DRIVER
        longjmp(g_stop_jmp, 1);
#else
        return 0;
#endif
    }
    const char *s = g_rx_frames[g_rx_idx++];
    size_t n = strlen(s);
    if (n > 0) memcpy(buf, s, n);
    return (int)n;
}
int uart_write_bytes(int port, const void *src, size_t size) {
    printf("uart_tx(p=%d,len=%zu,data=%.*s)\n", port, size, (int)size, (const char *)src);
    return (int)size;
}
void xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)out;
    printf("task(%s,stack=%u,prio=%d)\n", name, (unsigned)stack, prio);
    fn(arg);
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_uart_auto(void);
extern void run_uart_task_auto(void);
static void auto_task_tramp(void *arg) { (void)arg; run_uart_task_auto(); }
int32_t ue_task_create(const uint8_t *p, uint64_t l, int32_t stack, int32_t prio) {
    char name[64];
    if (l >= sizeof(name)) l = sizeof(name) - 1;
    memcpy(name, p, (size_t)l); name[l] = '\0';
    xTaskCreate(auto_task_tramp, name, (uint32_t)stack, NULL, prio, NULL);
    return 0;
}
int32_t ue_driver_install(int32_t p, int32_t rx, int32_t tx, int32_t q, int32_t f, int32_t *o) { *o = 0; return uart_driver_install(p, rx, tx, q, NULL, f); }
int32_t ue_param_config(int32_t p, int32_t b, int32_t db, int32_t pa, int32_t sb, int32_t fc, int32_t sc, int32_t *o) {
    uart_config_t c = { b, db, pa, sb, fc, sc }; *o = 0; return uart_param_config(p, &c);
}
int32_t ue_set_pin(int32_t p, int32_t tx, int32_t rx, int32_t rts, int32_t cts, int32_t *o) { *o = 0; return uart_set_pin(p, tx, rx, rts, cts); }
int32_t ue_read_bytes(int32_t p, int32_t max_len, int32_t ticks) { return uart_read_bytes(p, g_auto_buf, (uint32_t)max_len, (uint32_t)ticks); }
int32_t ue_write_bytes(int32_t p, int32_t len) { return uart_write_bytes(p, g_auto_buf, (size_t)len); }
int32_t ue_log_recv(int32_t len) { g_auto_buf[len] = '\0'; printf("I UART TEST: Recv str: %s\n", (char *)g_auto_buf); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    if (setjmp(g_stop_jmp) == 0) app_main();
#else
    run_uart_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_uart.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_uart_echo(void);
extern a2x_result fn_uart_echo_task(int32_t p, int32_t b, int32_t tx, int32_t rx, int32_t r);
void run_uart_auto(void) { (void)fn_run_uart_echo(); }
void run_uart_task_auto(void) { (void)fn_uart_echo_task(1, 115200, 4, 5, 4); }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("ue_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("ue_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("ue_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("ue_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "uart_echo AA2C-opt mismatch!");
    assert_eq!(aas, off, "uart_echo AA2C-std mismatch!");
    assert_eq!(ra, off, "uart_echo RA2C mismatch!");
    assert!(off.contains("Recv str: HELLO_ESP32P4") && off.contains("uart_tx(p=1,len=0,data=)"));

    let rv = audit_esp32p4_rv32(&scratch, "uart_echo", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T4_12_UART_ECHO_PASS off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 4 — EXAMPLE 13: `peripherals/adc/oneshot_read/main/oneshot_read_main.c`
// Dual-Unit ADC1/ADC2 Oneshot Sampling + Curve-Fitting Calibration (Calibrated & Uncalibrated)
// ============================================================================
#[test]
fn t4_13_espidf_adc_oneshot_parity() {
    let scratch = ScratchDir::new("t4_adc_oneshot");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("peripherals/adc/oneshot_read/main/oneshot_read_main.c");
    assert!(official_c.is_file(), "official oneshot_read_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("soc")).unwrap();
    fs::create_dir_all(mock_inc.join("esp_adc")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdbool.h>\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n#include \"freertos/FreeRTOS.h\"\nvoid vTaskDelay(TickType_t ticks);\n").unwrap();
    fs::write(mock_inc.join("soc/soc_caps.h"), "#pragma once\n#define SOC_ADC_PERIPH_NUM 2\n#define CONFIG_IDF_TARGET_ESP32 0\n#define CONFIG_IDF_TARGET_ESP32C3 0\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("esp_adc/adc_oneshot.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_FAIL (-1)
#define ESP_ERR_NOT_SUPPORTED 262
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
typedef int adc_unit_t;
typedef int adc_channel_t;
typedef int adc_atten_t;
#define ADC_UNIT_1 0
#define ADC_UNIT_2 1
#define ADC_CHANNEL_0 0
#define ADC_CHANNEL_2 2
#define ADC_CHANNEL_3 3
#define ADC_ATTEN_DB_12 3
#define ADC_BITWIDTH_DEFAULT 0
#define ADC_ULP_MODE_DISABLE 0
typedef int32_t adc_oneshot_unit_handle_t;
typedef struct { adc_unit_t unit_id; int ulp_mode; } adc_oneshot_unit_init_cfg_t;
typedef struct { adc_atten_t atten; int bitwidth; } adc_oneshot_chan_cfg_t;
esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *o);
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, adc_channel_t ch, const adc_oneshot_chan_cfg_t *c);
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, adc_channel_t ch, int *out_raw);
esp_err_t adc_oneshot_del_unit(adc_oneshot_unit_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_adc/adc_cali.h"),
        r#"#pragma once
#include "esp_adc/adc_oneshot.h"
typedef int32_t adc_cali_handle_t;
esp_err_t adc_cali_raw_to_voltage(adc_cali_handle_t h, int raw, int *voltage);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_adc/adc_cali_scheme.h"),
        r#"#pragma once
#include "esp_adc/adc_cali.h"
#define ADC_CALI_SCHEME_CURVE_FITTING_SUPPORTED 1
typedef struct { adc_unit_t unit_id; adc_channel_t chan; adc_atten_t atten; int bitwidth; } adc_cali_curve_fitting_config_t;
esp_err_t adc_cali_create_scheme_curve_fitting(const adc_cali_curve_fitting_config_t *c, adc_cali_handle_t *o);
esp_err_t adc_cali_delete_scheme_curve_fitting(adc_cali_handle_t h);
"#,
    ).unwrap();

    let auto_src = r#"
fn sample_and_log(unit_idx int, unit_h int, ch int, do_cali bool, cali_h int) int {
    let raw = adc_read_raw(unit_h, ch)
    let _l0 = adc_log_raw(unit_idx + 1, ch, raw)
    if do_cali {
        let mv = adc_cali_to_mv(cali_h, raw)
        let _l1 = adc_log_mv(unit_idx + 1, ch, mv)
    }
    let _d = adc_delay_ms(1000)
    return 0
}

fn run_adc_oneshot(cycles int) int {
    let u1 = adc_new_unit(0)
    let _c10 = adc_cfg_chan(u1, 2, 3)
    let _c11 = adc_cfg_chan(u1, 3, 3)
    let cali1_0 = adc_cali_init(0, 2, 3)
    let do_c1_0 = cali1_0 > 0
    let cali1_1 = adc_cali_init(0, 3, 3)
    let do_c1_1 = cali1_1 > 0

    let u2 = adc_new_unit(1)
    let cali2 = adc_cali_init(1, 0, 3)
    let do_c2 = cali2 > 0
    let _c20 = adc_cfg_chan(u2, 0, 3)

    var i = 0
    while i < cycles {
        let _s0 = sample_and_log(0, u1, 2, do_c1_0, cali1_0)
        let _s1 = sample_and_log(0, u1, 3, do_c1_1, cali1_1)
        let _s2 = sample_and_log(1, u2, 0, do_c2, cali2)
        i = i + 1
    }
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-adc-oneshot",
        "espidf_adc_oneshot",
        &[
            EspFnSpec::fallible("adc_new_unit", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("adc_cfg_chan", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adc_cali_init", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("adc_read_raw", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("adc_cali_to_mv", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adc_log_raw", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adc_log_mv", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("adc_delay_ms", vec![ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "adc_oneshot", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <setjmp.h>
#include "freertos/task.h"
#include "esp_adc/adc_cali_scheme.h"

#ifdef OFFICIAL_DRIVER
static jmp_buf g_stop_jmp;
static const int g_max_delays = 6; /* 2 full cycles x 3 channels */
#endif
static int g_delay_cnt = 0;
static int g_cali_enabled = 1;
static int g_next_cali = 100;
static int g_read_seq = 0;

esp_err_t adc_oneshot_new_unit(const adc_oneshot_unit_init_cfg_t *c, adc_oneshot_unit_handle_t *o) {
    printf("adc_unit(%d)\n", c->unit_id); *o = c->unit_id + 1; return ESP_OK;
}
esp_err_t adc_oneshot_config_channel(adc_oneshot_unit_handle_t h, adc_channel_t ch, const adc_oneshot_chan_cfg_t *c) {
    printf("adc_cfg(u=%d,ch=%d,atten=%d)\n", h, ch, c->atten); return ESP_OK;
}
esp_err_t adc_oneshot_read(adc_oneshot_unit_handle_t h, adc_channel_t ch, int *out_raw) {
    *out_raw = 1000 + h * 400 + ch * 130 + g_read_seq * 17;
    g_read_seq++;
    return ESP_OK;
}
esp_err_t adc_oneshot_del_unit(adc_oneshot_unit_handle_t h) { (void)h; return ESP_OK; }
esp_err_t adc_cali_create_scheme_curve_fitting(const adc_cali_curve_fitting_config_t *c, adc_cali_handle_t *o) {
    (void)c;
    if (!g_cali_enabled) return ESP_ERR_NOT_SUPPORTED;
    *o = g_next_cali++;
    return ESP_OK;
}
esp_err_t adc_cali_delete_scheme_curve_fitting(adc_cali_handle_t h) { (void)h; return ESP_OK; }
esp_err_t adc_cali_raw_to_voltage(adc_cali_handle_t h, int raw, int *voltage) {
    (void)h;
    *voltage = (raw * 3100) / 4095;
    return ESP_OK;
}
void vTaskDelay(TickType_t ticks) {
    printf("delay(%u)\n", (unsigned)ticks);
    g_delay_cnt++;
#ifdef OFFICIAL_DRIVER
    if (g_delay_cnt >= g_max_delays) longjmp(g_stop_jmp, 1);
#endif
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_adc_auto(void);
int32_t adc_new_unit(int32_t u, int32_t *o) { adc_oneshot_unit_init_cfg_t c = { u, 0 }; return adc_oneshot_new_unit(&c, o); }
int32_t adc_cfg_chan(int32_t u, int32_t ch, int32_t att, int32_t *o) { adc_oneshot_chan_cfg_t c = { att, 0 }; *o = 0; return adc_oneshot_config_channel(u, ch, &c); }
int32_t adc_cali_init(int32_t u, int32_t ch, int32_t att) {
    printf("I EXAMPLE: calibration scheme version is Curve Fitting\n");
    adc_cali_curve_fitting_config_t c = { u, ch, att, 0 };
    adc_cali_handle_t h = 0;
    esp_err_t r = adc_cali_create_scheme_curve_fitting(&c, &h);
    if (r == ESP_OK) { printf("I EXAMPLE: Calibration Success\n"); return h; }
    printf("W EXAMPLE: eFuse not burnt, skip software calibration\n");
    return 0;
}
int32_t adc_read_raw(int32_t u, int32_t ch, int32_t *o) { return adc_oneshot_read(u, ch, o); }
int32_t adc_cali_to_mv(int32_t h, int32_t raw, int32_t *o) { return adc_cali_raw_to_voltage(h, raw, o); }
int32_t adc_log_raw(int32_t u1, int32_t ch, int32_t raw) { printf("I EXAMPLE: ADC%d Channel[%d] Raw Data: %d\n", u1, ch, raw); return 0; }
int32_t adc_log_mv(int32_t u1, int32_t ch, int32_t mv) { printf("I EXAMPLE: ADC%d Channel[%d] Cali Voltage: %d mV\n", u1, ch, mv); return 0; }
int32_t adc_delay_ms(int32_t ms) { vTaskDelay((TickType_t)ms); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
    for (int mode = 0; mode < 2; mode++) {
        g_cali_enabled = (mode == 0) ? 1 : 0;
        g_delay_cnt = 0; g_read_seq = 0; g_next_cali = 100;
        printf("=== CALI=%d ===\n", g_cali_enabled);
#ifdef OFFICIAL_DRIVER
        if (setjmp(g_stop_jmp) == 0) app_main();
#else
        run_adc_auto();
#endif
    }
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_adc.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_adc_oneshot(int32_t c);\nvoid run_adc_auto(void) { (void)fn_run_adc_oneshot(2); }\n").unwrap();
    fs::write(&ra_br, "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_adc_oneshot(int32_t c);\nvoid run_adc_auto(void) { (void)fn_run_adc_oneshot(2); }\n").unwrap();

    let off = build_and_run_host_c(&scratch.path().join("adc_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1", "-Wno-int-conversion"], false);
    let aao = build_and_run_host_c(&scratch.path().join("adc_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("adc_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("adc_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "adc_oneshot AA2C-opt mismatch!");
    assert_eq!(aas, off, "adc_oneshot AA2C-std mismatch!");
    assert_eq!(ra, off, "adc_oneshot RA2C mismatch!");
    assert!(off.contains("Cali Voltage:") && off.contains("skip software calibration"));

    let rv = audit_esp32p4_rv32(&scratch, "adc_oneshot", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T4_13_ADC_ONESHOT_PASS (cali+uncali) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 4 — EXAMPLE 14: `peripherals/lcd/tjpgd/main/pretty_effect.c`
// Real-Time 320x240 RGB565 Plasma/Wave Pixel Shader (`f64` sin -> `i8` LUT, 76,800 px!)
// ============================================================================
#[test]
fn t4_14_espidf_tjpgd_pretty_effect_parity() {
    let scratch = ScratchDir::new("t4_pretty_effect");
    let tjpgd_dir = Path::new(ESPIDF_EXAMPLES).join("peripherals/lcd/tjpgd/main");
    let official_c = tjpgd_dir.join("pretty_effect.c");
    assert!(official_c.is_file(), "official pretty_effect.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(&mock_inc).unwrap();
    fs::write(mock_inc.join("sdkconfig.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_err.h"), "#pragma once\n#include <stdint.h>\ntypedef int32_t esp_err_t;\n#define ESP_OK 0\n").unwrap();

    // Auto port implementing the FULL `pretty_effect_calc_lines` algorithm:
    //   - frame-change LUT precomputation (`f64` sin -> `i8` signed truncation!)
    //   - 320x240 nested pixel loop computing `(x + yofs[y] + xcomp[x], y + xofs[x] + ycomp[y])`
    let auto_src = r#"
fn pe_calc_lines(line int, frame int, linect int) int {
    let prev = pe_get_prev_frame()
    if frame != prev {
        let ff = frame as f64
        var x = 0
        while x < 320 {
            let xf = x as f64
            let v = (pe_sin(ff * 0.15f64 + xf * 0.06f64) * 4.0f64) as i8
            let _w = pe_set_xofs(x, v as int)
            x = x + 1
        }
        var y = 0
        while y < 240 {
            let yf = y as f64
            let v = (pe_sin(ff * 0.1f64 + yf * 0.05f64) * 4.0f64) as i8
            let _w = pe_set_yofs(y, v as int)
            y = y + 1
        }
        x = 0
        while x < 320 {
            let xf = x as f64
            let v = (pe_sin(ff * 0.11f64 + xf * 0.12f64) * 4.0f64) as i8
            let _w = pe_set_xcomp(x, v as int)
            x = x + 1
        }
        y = 0
        while y < 240 {
            let yf = y as f64
            let v = (pe_sin(ff * 0.07f64 + yf * 0.15f64) * 4.0f64) as i8
            let _w = pe_set_ycomp(y, v as int)
            y = y + 1
        }
        let _sp = pe_set_prev_frame(frame)
    }

    var out_idx = 0
    var y = line
    let y_end = line + linect
    while y < y_end {
        let yo = pe_get_yofs(y)
        let yc = pe_get_ycomp(y)
        var x = 0
        while x < 320 {
            let sx = x + yo + pe_get_xcomp(x)
            let sy = y + pe_get_xofs(x) + yc
            let px = pe_get_bgnd_pixel(sx, sy)
            let _st = pe_put_dest_pixel(out_idx, px)
            out_idx = out_idx + 1
            x = x + 1
        }
        y = y + 1
    }
    return out_idx
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-pretty-effect",
        "espidf_pretty_effect",
        &[
            EspFnSpec::pure("pe_sin", vec![ResKind::F64], ResOut::F64),
            EspFnSpec::pure("pe_get_prev_frame", vec![], ResOut::I32),
            EspFnSpec::pure("pe_set_prev_frame", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_set_xofs", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_set_yofs", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_set_xcomp", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_set_ycomp", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_get_xofs", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_get_yofs", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_get_xcomp", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_get_ycomp", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_get_bgnd_pixel", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("pe_put_dest_pixel", vec![ResKind::I32, ResKind::I32], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "pretty_effect", auto_src, &foreign);

    let harness_c = r#"
#define _POSIX_C_SOURCE 199309L
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>
#include "pretty_effect.h"
#include "decode_image.h"

/* Pad background buffer by 16px margin on all sides so wave offsets (-8..+8) never OOB! */
static uint16_t g_bg_storage[(IMAGE_H + 32) * IMAGE_W];
static uint16_t g_out_fb[IMAGE_H * IMAGE_W];

esp_err_t decode_image(uint16_t **out_pixels) {
    for (int i = 0; i < (IMAGE_H + 32) * IMAGE_W; i++) {
        g_bg_storage[i] = (uint16_t)((i * 2654435761u) >> 16);
    }
    *out_pixels = &g_bg_storage[16 * IMAGE_W];
    return ESP_OK;
}

static uint64_t fnv1a_fb(void) {
    uint64_t h = 14695981039346656037ULL;
    const uint8_t *p = (const uint8_t *)g_out_fb;
    for (size_t i = 0; i < sizeof(g_out_fb); i++) { h ^= p[i]; h *= 1099511628211ULL; }
    return h;
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void auto_pretty_calc_lines(int line, int frame, int linect);
static uint16_t *g_bg_ptr = NULL;
static uint16_t *g_dest_ptr = NULL;
static int32_t g_prev_frame = -1;
static int8_t g_xofs[320], g_yofs[240], g_xcomp[320], g_ycomp[240];

double pe_sin(double x) { return sin(x); }
int32_t pe_get_prev_frame(void) { return g_prev_frame; }
int32_t pe_set_prev_frame(int32_t f) { g_prev_frame = f; return 0; }
int32_t pe_set_xofs(int32_t i, int32_t v) { g_xofs[i] = (int8_t)v; return 0; }
int32_t pe_set_yofs(int32_t i, int32_t v) { g_yofs[i] = (int8_t)v; return 0; }
int32_t pe_set_xcomp(int32_t i, int32_t v) { g_xcomp[i] = (int8_t)v; return 0; }
int32_t pe_set_ycomp(int32_t i, int32_t v) { g_ycomp[i] = (int8_t)v; return 0; }
int32_t pe_get_xofs(int32_t i) { return (int32_t)g_xofs[i]; }
int32_t pe_get_yofs(int32_t i) { return (int32_t)g_yofs[i]; }
int32_t pe_get_xcomp(int32_t i) { return (int32_t)g_xcomp[i]; }
int32_t pe_get_ycomp(int32_t i) { return (int32_t)g_ycomp[i]; }
int32_t pe_get_bgnd_pixel(int32_t x, int32_t y) { return (int32_t)g_bg_ptr[y * IMAGE_W + x]; }
int32_t pe_put_dest_pixel(int32_t idx, int32_t px) { g_dest_ptr[idx] = (uint16_t)px; return 0; }

esp_err_t pretty_effect_init(void) { g_prev_frame = -1; return decode_image(&g_bg_ptr); }
void pretty_effect_calc_lines(uint16_t *dest, int line, int frame, int linect) {
    g_dest_ptr = dest;
    auto_pretty_calc_lines(line, frame, linect);
}
#endif

int main(void) {
    pretty_effect_init();
    /* Frame 0 (in 16-line DMA strips just like real ESP32 SPI LCD!) */
    for (int y = 0; y < IMAGE_H; y += 16) pretty_effect_calc_lines(&g_out_fb[y * IMAGE_W], y, 0, 16);
    uint64_t h0 = fnv1a_fb();

    /* Frame 1 */
    for (int y = 0; y < IMAGE_H; y += 16) pretty_effect_calc_lines(&g_out_fb[y * IMAGE_W], y, 1, 16);
    uint64_t h1 = fnv1a_fb();

    /* Frame 7 */
    for (int y = 0; y < IMAGE_H; y += 16) pretty_effect_calc_lines(&g_out_fb[y * IMAGE_W], y, 7, 16);
    uint64_t h7 = fnv1a_fb();

    printf("F0=%016llx F1=%016llx F7=%016llx\n",
           (unsigned long long)h0, (unsigned long long)h1, (unsigned long long)h7);
    return 0;
}
"#;
    let harness_p = scratch.path().join("harness_pe.c");
    fs::write(&harness_p, harness_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_pe_calc_lines(int32_t line, int32_t frame, int32_t linect);
void auto_pretty_calc_lines(int line, int frame, int linect) { (void)fn_pe_calc_lines(line, frame, linect); }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("pe_off"), &[&official_c, &harness_p], &[&tjpgd_dir, &mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("pe_aao"), &[&trip.aa_opt_dir.join("generated.c"), &aa_br, &harness_p], &[&trip.aa_opt_dir, &tjpgd_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("pe_aas"), &[&trip.aa_std_dir.join("generated.c"), &aa_br, &harness_p], &[&trip.aa_std_dir, &tjpgd_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("pe_ra"), &[&trip.ra_dir.join("generated.c"), &ra_br, &harness_p], &[&trip.ra_dir, &tjpgd_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "pretty_effect AA2C-opt 76800-px mismatch!");
    assert_eq!(aas, off, "pretty_effect AA2C-std 76800-px mismatch!");
    assert_eq!(ra, off, "pretty_effect RA2C 76800-px mismatch!");
    let toks: Vec<&str> = off.trim().split_whitespace().collect();
    assert_ne!(toks[0], toks[1], "frames must animate: {off}");
    assert_ne!(toks[1], toks[2], "frames must animate: {off}");

    let i1 = format!("-I{}", tjpgd_dir.display());
    let i2 = format!("-I{}", mock_inc.display());
    let rv = audit_esp32p4_rv32(&scratch, "pretty_effect", &trip, Some((&official_c, &[&i1, &i2])));
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T4_14_TJPGD_PRETTY_EFFECT_PASS (320x240 76800px pixel-identical) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n  {}\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps, off.trim());
}

// ============================================================================
// TIER 5 — EXAMPLE 15: `storage/nvs/nvs_rw_value/main/nvs_value_example_main.c`
// NVS Flash Init + Truncated-Page Recovery + i32/Str R/W + Key Iterator + Erase + Commit
// ============================================================================
#[test]
fn t5_15_espidf_nvs_rw_value_parity() {
    let scratch = ScratchDir::new("t5_nvs_rw_value");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("storage/nvs/nvs_rw_value/main/nvs_value_example_main.c");
    assert!(official_c.is_file(), "official nvs_value_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n").unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGW(t, f, ...) printf(\"W %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\n",
    ).unwrap();
    fs::write(
        mock_inc.join("nvs.h"),
        r#"#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NOT_FOUND 4354
#define ESP_ERR_NVS_NO_FREE_PAGES 4365
#define ESP_ERR_NVS_NEW_VERSION_FOUND 4370
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
const char *esp_err_to_name(esp_err_t e);
typedef int32_t nvs_handle_t;
typedef int nvs_open_mode_t;
#define NVS_READWRITE 1
typedef enum {
    NVS_TYPE_U8 = 1, NVS_TYPE_I8 = 2, NVS_TYPE_U16 = 3, NVS_TYPE_I16 = 4,
    NVS_TYPE_U32 = 5, NVS_TYPE_I32 = 6, NVS_TYPE_U64 = 7, NVS_TYPE_I64 = 8,
    NVS_TYPE_STR = 9, NVS_TYPE_BLOB = 10, NVS_TYPE_ANY = 255
} nvs_type_t;
typedef struct { char key[16]; nvs_type_t type; } nvs_entry_info_t;
typedef void *nvs_iterator_t;
esp_err_t nvs_open(const char *ns, nvs_open_mode_t mode, nvs_handle_t *out);
esp_err_t nvs_set_i32(nvs_handle_t h, const char *k, int32_t v);
esp_err_t nvs_get_i32(nvs_handle_t h, const char *k, int32_t *out);
esp_err_t nvs_set_str(nvs_handle_t h, const char *k, const char *v);
esp_err_t nvs_get_str(nvs_handle_t h, const char *k, char *out, size_t *len);
esp_err_t nvs_entry_find(const char *part, const char *ns, nvs_type_t type, nvs_iterator_t *it);
esp_err_t nvs_entry_info(nvs_iterator_t it, nvs_entry_info_t *info);
esp_err_t nvs_entry_next(nvs_iterator_t *it);
void nvs_release_iterator(nvs_iterator_t it);
esp_err_t nvs_erase_key(nvs_handle_t h, const char *k);
esp_err_t nvs_commit(nvs_handle_t h);
void nvs_close(nvs_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        "#pragma once\n#include \"nvs.h\"\nesp_err_t nvs_flash_init(void);\nesp_err_t nvs_flash_erase(void);\n",
    ).unwrap();

    // Auto port implementing full NVS lifecycle + flash recovery + 11-type lookup + iterator loop
    let auto_src = r#"
fn log_nvs_entry_by_type(ty int) int {
    if ty == 2 { return nv_log_entry_type("i8") }
    if ty == 1 { return nv_log_entry_type("u8") }
    if ty == 3 { return nv_log_entry_type("u16") }
    if ty == 4 { return nv_log_entry_type("i16") }
    if ty == 5 { return nv_log_entry_type("u32") }
    if ty == 6 { return nv_log_entry_type("i32") }
    if ty == 7 { return nv_log_entry_type("u64") }
    if ty == 8 { return nv_log_entry_type("i64") }
    if ty == 9 { return nv_log_entry_type("str") }
    if ty == 10 { return nv_log_entry_type("blob") }
    if ty == 255 { return nv_log_entry_type("any") }
    return nv_log_entry_type("Unknown")
}

fn run_nvs_rw_value() int {
    var err = nv_flash_init()
    if err == 4365 || err == 4370 {
        let _er = nv_flash_erase()
        err = nv_flash_init()
    }
    if err != 0 {
        return err
    }

    let _l0 = nv_log_i("\nOpening Non-Volatile Storage (NVS) handle...")
    let h = nv_open("storage", 1)
    if h < 0 {
        let _le = nv_log_open_err(h)
        return 0
    }

    let counter = 42
    let _l1 = nv_log_i("\nWriting counter to NVS...")
    if nv_set_i32(h, "counter", counter) != 0 {
        let _e1 = nv_log_e("Failed to write counter!")
    }

    let _l2 = nv_log_i("\nReading counter from NVS...")
    let r_err = nv_get_i32_status(h, "counter")
    if r_err == 0 {
        let val = nv_get_i32_last()
        let _lr = nv_log_read_counter(val)
    } else if r_err == 4354 {
        let _lw = nv_log_w("The value is not initialized yet!")
    } else {
        let _le2 = nv_log_read_err(r_err)
    }

    let _l3 = nv_log_i("\nWriting string to NVS...")
    if nv_set_str(h, "message", "Hello from NVS!") != 0 {
        let _e2 = nv_log_e("Failed to write string!")
    }

    let _l4 = nv_log_i("\nReading string from NVS...")
    let _rs = nv_read_and_log_str(h, "message")

    let _l5 = nv_log_i("\nFinding keys in NVS...")
    var res = nv_iter_find("nvs", "storage", 255)
    while res == 0 {
        let ty = nv_iter_cur_type()
        let _lt = log_nvs_entry_by_type(ty)
        res = nv_iter_next()
    }
    let _rl = nv_iter_release()

    let _l6 = nv_log_i("\nDeleting key from NVS...")
    if nv_erase_key(h, "counter") != 0 {
        let _e3 = nv_log_e("Failed to erase key!")
    }

    let _l7 = nv_log_i("\nCommitting updates in NVS...")
    if nv_commit(h) != 0 {
        let _e4 = nv_log_e("Failed to commit NVS changes!")
    }

    let _cl = nv_close(h)
    let _l8 = nv_log_i("NVS handle closed.")
    let _l9 = nv_log_i("Returned to app_main")
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-nvs-rw-value",
        "espidf_nvs_rw_value",
        &[
            EspFnSpec::pure("nv_flash_init", vec![], ResOut::I32),
            EspFnSpec::fallible("nv_flash_erase", vec![], ResOut::I32),
            EspFnSpec::pure("nv_open", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_log_open_err", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_set_i32", vec![ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_get_i32_status", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_get_i32_last", vec![], ResOut::I32),
            EspFnSpec::pure("nv_log_read_counter", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_log_read_err", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_set_str", vec![ResKind::I32, ResKind::ViewText, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_read_and_log_str", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_iter_find", vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_iter_cur_type", vec![], ResOut::I32),
            EspFnSpec::pure("nv_log_entry_type", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_iter_next", vec![], ResOut::I32),
            EspFnSpec::pure("nv_iter_release", vec![], ResOut::I32),
            EspFnSpec::pure("nv_erase_key", vec![ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_commit", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_close", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("nv_log_i", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_log_w", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("nv_log_e", vec![ResKind::ViewText], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "nvs_rw_value", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "nvs_flash.h"

static int g_need_erase = 0;
static int g_has_counter = 0;
static int32_t g_counter_val = 0;
static int g_has_msg = 0;
static char g_msg_val[64];
static int g_iter_pos = 0;
static int32_t g_last_read = 0;
static nvs_entry_info_t g_cur_info;

const char *esp_err_to_name(esp_err_t e) {
    if (e == ESP_OK) return "ESP_OK";
    if (e == ESP_ERR_NVS_NOT_FOUND) return "ESP_ERR_NVS_NOT_FOUND";
    return "ESP_FAIL";
}
esp_err_t nvs_flash_init(void) {
    printf("nvs_flash_init()\n");
    if (g_need_erase) return ESP_ERR_NVS_NO_FREE_PAGES;
    return ESP_OK;
}
esp_err_t nvs_flash_erase(void) {
    printf("nvs_flash_erase()\n");
    g_need_erase = 0; g_has_counter = 0; g_has_msg = 0;
    return ESP_OK;
}
esp_err_t nvs_open(const char *ns, nvs_open_mode_t mode, nvs_handle_t *out) {
    printf("nvs_open(%s,%d)\n", ns, mode); *out = 1; return ESP_OK;
}
esp_err_t nvs_set_i32(nvs_handle_t h, const char *k, int32_t v) {
    (void)h; (void)k; g_has_counter = 1; g_counter_val = v; return ESP_OK;
}
esp_err_t nvs_get_i32(nvs_handle_t h, const char *k, int32_t *out) {
    (void)h; (void)k;
    if (!g_has_counter) return ESP_ERR_NVS_NOT_FOUND;
    *out = g_counter_val; return ESP_OK;
}
esp_err_t nvs_set_str(nvs_handle_t h, const char *k, const char *v) {
    (void)h; (void)k; g_has_msg = 1; strncpy(g_msg_val, v, sizeof(g_msg_val) - 1); g_msg_val[sizeof(g_msg_val) - 1] = '\0'; return ESP_OK;
}
esp_err_t nvs_get_str(nvs_handle_t h, const char *k, char *out, size_t *len) {
    (void)h; (void)k;
    if (!g_has_msg) return ESP_ERR_NVS_NOT_FOUND;
    size_t req = strlen(g_msg_val) + 1;
    if (out == NULL) { *len = req; return ESP_OK; }
    memcpy(out, g_msg_val, req); *len = req; return ESP_OK;
}
esp_err_t nvs_entry_find(const char *part, const char *ns, nvs_type_t type, nvs_iterator_t *it) {
    (void)part; (void)ns; (void)type;
    g_iter_pos = 0; *it = (nvs_iterator_t)1; return ESP_OK;
}
esp_err_t nvs_entry_info(nvs_iterator_t it, nvs_entry_info_t *info) {
    (void)it;
    if (g_iter_pos == 0) { strcpy(info->key, "counter"); info->type = NVS_TYPE_I32; }
    else { strcpy(info->key, "message"); info->type = NVS_TYPE_STR; }
    return ESP_OK;
}
esp_err_t nvs_entry_next(nvs_iterator_t *it) {
    g_iter_pos++;
    if (g_iter_pos >= 2) { *it = NULL; return ESP_ERR_NVS_NOT_FOUND; }
    return ESP_OK;
}
void nvs_release_iterator(nvs_iterator_t it) { (void)it; printf("nvs_rel_iter()\n"); }
esp_err_t nvs_erase_key(nvs_handle_t h, const char *k) { (void)h; printf("nvs_erase(%s)\n", k); g_has_counter = 0; return ESP_OK; }
esp_err_t nvs_commit(nvs_handle_t h) { (void)h; printf("nvs_commit()\n"); return ESP_OK; }
void nvs_close(nvs_handle_t h) { (void)h; printf("nvs_close()\n"); }

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_nvs_auto(void);
static void cstr(char *dst, size_t cap, const uint8_t *p, uint64_t l) {
    if (l >= cap) l = cap - 1;
    memcpy(dst, p, (size_t)l); dst[l] = '\0';
}
int32_t nv_flash_init(void) { return nvs_flash_init(); }
int32_t nv_flash_erase(int32_t *o) { *o = 0; return nvs_flash_erase(); }
int32_t nv_open(const uint8_t *p, uint64_t l, int32_t mode) {
    char ns[32]; cstr(ns, sizeof(ns), p, l);
    nvs_handle_t h = -1;
    if (nvs_open(ns, mode, &h) != ESP_OK) return -1;
    return h;
}
int32_t nv_log_open_err(int32_t e) { printf("E nvs_example: Error (%s) opening NVS handle!\n", esp_err_to_name(e)); return 0; }
int32_t nv_set_i32(int32_t h, const uint8_t *p, uint64_t l, int32_t v) { char k[32]; cstr(k, sizeof(k), p, l); return nvs_set_i32(h, k, v); }
int32_t nv_get_i32_status(int32_t h, const uint8_t *p, uint64_t l) { char k[32]; cstr(k, sizeof(k), p, l); return nvs_get_i32(h, k, &g_last_read); }
int32_t nv_get_i32_last(void) { return g_last_read; }
int32_t nv_log_read_counter(int32_t v) { printf("I nvs_example: Read counter = %u\n", (unsigned)v); return 0; }
int32_t nv_log_read_err(int32_t e) { printf("E nvs_example: Error (%s) reading!\n", esp_err_to_name(e)); return 0; }
int32_t nv_set_str(int32_t h, const uint8_t *kp, uint64_t kl, const uint8_t *vp, uint64_t vl) {
    char k[32], v[64]; cstr(k, sizeof(k), kp, kl); cstr(v, sizeof(v), vp, vl);
    return nvs_set_str(h, k, v);
}
int32_t nv_read_and_log_str(int32_t h, const uint8_t *kp, uint64_t kl) {
    char k[32]; cstr(k, sizeof(k), kp, kl);
    size_t req = 0;
    if (nvs_get_str(h, k, NULL, &req) == ESP_OK) {
        char buf[64];
        if (nvs_get_str(h, k, buf, &req) == ESP_OK) printf("I nvs_example: Read string: %s\n", buf);
    }
    return 0;
}
static nvs_iterator_t g_auto_it = NULL;
int32_t nv_iter_find(const uint8_t *pp, uint64_t pl, const uint8_t *np, uint64_t nl, int32_t ty) {
    char part[32], ns[32]; cstr(part, sizeof(part), pp, pl); cstr(ns, sizeof(ns), np, nl);
    return nvs_entry_find(part, ns, (nvs_type_t)ty, &g_auto_it);
}
int32_t nv_iter_cur_type(void) { nvs_entry_info(g_auto_it, &g_cur_info); return (int32_t)g_cur_info.type; }
int32_t nv_log_entry_type(const uint8_t *tp, uint64_t tl) {
    printf("I nvs_example: Key: '%s', Type: %.*s\n", g_cur_info.key, (int)tl, (const char *)tp);
    return 0;
}
int32_t nv_iter_next(void) { return nvs_entry_next(&g_auto_it); }
int32_t nv_iter_release(void) { nvs_release_iterator(g_auto_it); return 0; }
int32_t nv_erase_key(int32_t h, const uint8_t *kp, uint64_t kl) { char k[32]; cstr(k, sizeof(k), kp, kl); return nvs_erase_key(h, k); }
int32_t nv_commit(int32_t h) { return nvs_commit(h); }
int32_t nv_close(int32_t h) { nvs_close(h); return 0; }
int32_t nv_log_i(const uint8_t *p, uint64_t l) { printf("I nvs_example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t nv_log_w(const uint8_t *p, uint64_t l) { printf("W nvs_example: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t nv_log_e(const uint8_t *p, uint64_t l) { printf("E nvs_example: %.*s\n", (int)l, (const char *)p); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
    for (int sc = 0; sc < 2; sc++) {
        g_need_erase = sc; g_has_counter = 0; g_has_msg = 0;
        printf("=== NVS_SCENARIO_%d ===\n", sc);
#ifdef OFFICIAL_DRIVER
        app_main();
#else
        run_nvs_auto();
#endif
    }
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_nvs.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    fs::write(&aa_br, "#include \"a2x_c_rt_runtime.h\"\nextern a2x_result fn_run_nvs_rw_value(void);\nvoid run_nvs_auto(void) { (void)fn_run_nvs_rw_value(); }\n").unwrap();
    fs::write(&ra_br, "#include \"a2x_c_runtime.h\"\nextern a2x_result fn_run_nvs_rw_value(void);\nvoid run_nvs_auto(void) { (void)fn_run_nvs_rw_value(); }\n").unwrap();

    let off = build_and_run_host_c(&scratch.path().join("nvs_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("nvs_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("nvs_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("nvs_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "nvs_rw_value AA2C-opt mismatch!");
    assert_eq!(aas, off, "nvs_rw_value AA2C-std mismatch!");
    assert_eq!(ra, off, "nvs_rw_value RA2C mismatch!");
    assert!(off.contains("nvs_flash_erase()") && off.contains("Read string: Hello from NVS!") && off.contains("Key: 'message', Type: str"));

    let rv = audit_esp32p4_rv32(&scratch, "nvs_rw_value", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T5_15_NVS_RW_VALUE_PASS (clean+erase_recovery) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 5 — EXAMPLE 16: `wifi/getting_started/station/main/station_example_main.c`
// Wi-Fi Station Reconnect/Retry State Machine + EventGroup Bitmask (Tab5 ESP32-P4+C6 match!)
// ============================================================================
#[test]
fn t5_16_espidf_wifi_station_parity() {
    let scratch = ScratchDir::new("t5_wifi_station");
    let official_c = Path::new(ESPIDF_EXAMPLES)
        .join("wifi/getting_started/station/main/station_example_main.c");
    assert!(official_c.is_file(), "official station_example_main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::create_dir_all(mock_inc.join("lwip")).unwrap();
    fs::write(
        mock_inc.join("freertos/FreeRTOS.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stdlib.h>
#define CONFIG_ESP_WIFI_SSID "Tab5_AP"
#define CONFIG_ESP_WIFI_PASSWORD "autoos_pass"
#define CONFIG_ESP_MAXIMUM_RETRY 5
#define CONFIG_ESP_STATION_EXAMPLE_WPA3_SAE_PWE_HUNT_AND_PECK 1
#define CONFIG_ESP_WIFI_AUTH_WPA2_PSK 1
#define CONFIG_LOG_MAXIMUM_LEVEL 3
#define CONFIG_LOG_DEFAULT_LEVEL 3
#define BIT0 (1u << 0)
#define BIT1 (1u << 1)
#define pdFALSE 0
#define portMAX_DELAY 0xFFFFFFFFu
typedef uint32_t EventBits_t;
typedef void *EventGroupHandle_t;
"#,
    ).unwrap();
    fs::write(mock_inc.join("freertos/task.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("freertos/event_groups.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
EventGroupHandle_t xEventGroupCreate(void);
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits);
EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clr, int all, uint32_t ticks);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_system.h"), "#pragma once\n").unwrap();
    fs::write(
        mock_inc.join("esp_log.h"),
        "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n#define ESP_LOGE(t, f, ...) printf(\"E %s: \" f \"\\n\", t, ##__VA_ARGS__)\nvoid esp_log_level_set(const char *tag, int level);\n",
    ).unwrap();
    fs::write(
        mock_inc.join("nvs_flash.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERR_NVS_NO_FREE_PAGES 4365
#define ESP_ERR_NVS_NEW_VERSION_FOUND 4370
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
esp_err_t nvs_flash_init(void);
esp_err_t nvs_flash_erase(void);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "nvs_flash.h"
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *arg, esp_event_base_t base, int32_t id, void *data);
typedef void *esp_event_handler_instance_t;
#define ESP_EVENT_ANY_ID (-1)
extern esp_event_base_t WIFI_EVENT;
extern esp_event_base_t IP_EVENT;
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_wifi.h"),
        r#"#pragma once
#include "esp_event.h"
#define WIFI_EVENT_STA_START 2
#define WIFI_EVENT_STA_DISCONNECTED 5
#define IP_EVENT_STA_GOT_IP 100
#define WIFI_MODE_STA 1
#define WIFI_IF_STA 0
#define WIFI_AUTH_WPA2_PSK 3
#define WPA3_SAE_PWE_HUNT_AND_PECK 0
#define IPSTR "%d.%d.%d.%d"
#define IP2STR(ip) (int)((ip)->addr & 0xFF), (int)(((ip)->addr >> 8) & 0xFF), (int)(((ip)->addr >> 16) & 0xFF), (int)(((ip)->addr >> 24) & 0xFF)
typedef struct { uint32_t addr; } esp_ip4_addr_t;
typedef struct { esp_ip4_addr_t ip; } esp_netif_ip_info_t;
typedef struct { esp_netif_ip_info_t ip_info; } ip_event_got_ip_t;
typedef struct { int dummy; } wifi_init_config_t;
#define WIFI_INIT_CONFIG_DEFAULT() { .dummy = 1 }
typedef struct {
    struct {
        uint8_t ssid[32];
        uint8_t password[64];
        struct { int authmode; } threshold;
        int sae_pwe_h2e;
        uint8_t sae_h2e_identifier[32];
    } sta;
} wifi_config_t;
esp_err_t esp_netif_init(void);
void esp_netif_create_default_wifi_sta(void);
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg);
esp_err_t esp_wifi_set_mode(int mode);
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg);
esp_err_t esp_wifi_start(void);
esp_err_t esp_wifi_connect(void);
"#,
    ).unwrap();
    fs::write(mock_inc.join("lwip/err.h"), "#pragma once\n").unwrap();
    fs::write(mock_inc.join("lwip/sys.h"), "#pragma once\n").unwrap();

    // Auto port implementing full Wi-Fi STA retry state machine & EventGroup wait
    let auto_src = r#"
fn wifi_event_handler(base_id int, ev_id int, ip_addr int) int {
    let max_retry = 5
    if base_id == 1 && ev_id == 2 {
        let _c = wf_connect()
        return 0
    }
    if base_id == 1 && ev_id == 5 {
        let r = wf_get_retry()
        if r < max_retry {
            let _c = wf_connect()
            let _s = wf_set_retry(r + 1)
            let _l = wf_log_i("retry to connect to the AP")
        } else {
            let _b = wf_evgrp_set_bits(2)
        }
        let _lf = wf_log_i("connect to the AP fail")
        return 0
    }
    if base_id == 2 && ev_id == 100 {
        let _li = wf_log_got_ip(ip_addr)
        let _s = wf_set_retry(0)
        let _b = wf_evgrp_set_bits(1)
        return 0
    }
    return 0
}

fn wifi_init_sta() int {
    let _eg = wf_evgrp_create()
    let _ni = wf_netif_init()
    let _el = wf_event_loop_create()
    let _ns = wf_netif_create_sta()
    let _wi = wf_wifi_init()
    let _r1 = wf_register_handler(1, -1)
    let _r2 = wf_register_handler(2, 100)
    let _md = wf_set_mode(1)
    let _cf = wf_set_config("Tab5_AP", "autoos_pass", 3, 0)
    let _st = wf_start()
    let _l0 = wf_log_i("wifi_init_sta finished.")

    let bits = wf_evgrp_wait_bits(1 | 2)
    if (bits & 1) != 0 {
        let _lc = wf_log_i("connected to ap SSID:Tab5_AP password:autoos_pass")
    } else if (bits & 2) != 0 {
        let _lf = wf_log_i("Failed to connect to SSID:Tab5_AP, password:autoos_pass")
    } else {
        let _le = wf_log_e("UNEXPECTED EVENT")
    }
    return 0
}

fn run_wifi_station() int {
    var ret = wf_nvs_init()
    if ret == 4365 || ret == 4370 {
        let _er = wf_nvs_erase()
        ret = wf_nvs_init()
    }
    if ret != 0 { return ret }
    let _l = wf_log_i("ESP_WIFI_MODE_STA")
    let _w = wifi_init_sta()
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-wifi-station",
        "espidf_wifi_station",
        &[
            EspFnSpec::pure("wf_nvs_init", vec![], ResOut::I32),
            EspFnSpec::fallible("wf_nvs_erase", vec![], ResOut::I32),
            EspFnSpec::pure("wf_evgrp_create", vec![], ResOut::I32),
            EspFnSpec::pure("wf_evgrp_set_bits", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wf_evgrp_wait_bits", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("wf_netif_init", vec![], ResOut::I32),
            EspFnSpec::fallible("wf_event_loop_create", vec![], ResOut::I32),
            EspFnSpec::pure("wf_netif_create_sta", vec![], ResOut::I32),
            EspFnSpec::fallible("wf_wifi_init", vec![], ResOut::I32),
            EspFnSpec::fallible("wf_register_handler", vec![ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("wf_set_mode", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::fallible(
                "wf_set_config",
                vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32, ResKind::I32],
                ResOut::I32,
            ),
            EspFnSpec::fallible("wf_start", vec![], ResOut::I32),
            EspFnSpec::pure("wf_connect", vec![], ResOut::I32),
            EspFnSpec::pure("wf_get_retry", vec![], ResOut::I32),
            EspFnSpec::pure("wf_set_retry", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wf_log_got_ip", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("wf_log_i", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("wf_log_e", vec![ResKind::ViewText], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "wifi_station", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/event_groups.h"
#include "esp_wifi.h"

esp_event_base_t WIFI_EVENT = "WIFI_EVENT";
esp_event_base_t IP_EVENT = "IP_EVENT";

static EventBits_t g_ev_bits = 0;
static esp_event_handler_t g_wifi_cb = NULL;
static esp_event_handler_t g_ip_cb = NULL;
static int g_fail_count_left = 0;
static int g_scenario_succeed = 1;

void esp_log_level_set(const char *tag, int level) { (void)tag; (void)level; }
esp_err_t nvs_flash_init(void) { printf("nvs_init()\n"); return ESP_OK; }
esp_err_t nvs_flash_erase(void) { printf("nvs_erase()\n"); return ESP_OK; }
EventGroupHandle_t xEventGroupCreate(void) { g_ev_bits = 0; return (EventGroupHandle_t)1; }
EventBits_t xEventGroupSetBits(EventGroupHandle_t g, EventBits_t bits) { (void)g; g_ev_bits |= bits; return g_ev_bits; }
esp_err_t esp_netif_init(void) { printf("netif_init()\n"); return ESP_OK; }
esp_err_t esp_event_loop_create_default(void) { printf("evloop_create()\n"); return ESP_OK; }
void esp_netif_create_default_wifi_sta(void) { printf("netif_sta()\n"); }
esp_err_t esp_wifi_init(const wifi_init_config_t *cfg) { (void)cfg; printf("wifi_init()\n"); return ESP_OK; }
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst) {
    (void)arg; (void)inst;
    printf("reg(%s,%d)\n", b, (int)id);
    if (b == WIFI_EVENT) g_wifi_cb = h;
    if (b == IP_EVENT) g_ip_cb = h;
    return ESP_OK;
}
esp_err_t esp_wifi_set_mode(int mode) { printf("wifi_mode(%d)\n", mode); return ESP_OK; }
esp_err_t esp_wifi_set_config(int iface, wifi_config_t *cfg) {
    printf("wifi_cfg(if=%d,ssid=%s,auth=%d,sae=%d)\n", iface, (const char *)cfg->sta.ssid, cfg->sta.threshold.authmode, cfg->sta.sae_pwe_h2e);
    return ESP_OK;
}
esp_err_t esp_wifi_start(void) { printf("wifi_start()\n"); return ESP_OK; }
esp_err_t esp_wifi_connect(void) { printf("wifi_connect()\n"); return ESP_OK; }

EventBits_t xEventGroupWaitBits(EventGroupHandle_t g, EventBits_t bits, int clr, int all, uint32_t ticks) {
    (void)g; (void)clr; (void)all; (void)ticks;
    /* Drive deterministic Wi-Fi event sequence until EventGroup bit is set! */
    if (g_wifi_cb) g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_START, NULL);
    while ((g_ev_bits & bits) == 0) {
        if (g_fail_count_left > 0) {
            g_fail_count_left--;
            g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
        } else if (g_scenario_succeed) {
            ip_event_got_ip_t ev = { .ip_info = { .ip = { .addr = (42u << 24) | (4u << 16) | (168u << 8) | 192u } } };
            g_ip_cb(NULL, IP_EVENT, IP_EVENT_STA_GOT_IP, &ev);
        } else {
            g_wifi_cb(NULL, WIFI_EVENT, WIFI_EVENT_STA_DISCONNECTED, NULL);
        }
    }
    return g_ev_bits;
}

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
extern void run_wifi_auto(void);
extern void auto_wifi_ev_dispatch(int base_id, int ev_id, int ip_addr);
static int32_t g_auto_retry = 0;
static void auto_ev_tramp(void *arg, esp_event_base_t base, int32_t id, void *data) {
    (void)arg;
    int base_id = (base == WIFI_EVENT) ? 1 : 2;
    int ip_addr = (base_id == 2 && data != NULL) ? (int)((ip_event_got_ip_t *)data)->ip_info.ip.addr : 0;
    auto_wifi_ev_dispatch(base_id, (int)id, ip_addr);
}
int32_t wf_nvs_init(void) { return nvs_flash_init(); }
int32_t wf_nvs_erase(int32_t *o) { *o = 0; return nvs_flash_erase(); }
int32_t wf_evgrp_create(void) { (void)xEventGroupCreate(); return 0; }
int32_t wf_evgrp_set_bits(int32_t b) { return (int32_t)xEventGroupSetBits((EventGroupHandle_t)1, (EventBits_t)b); }
int32_t wf_evgrp_wait_bits(int32_t b) { return (int32_t)xEventGroupWaitBits((EventGroupHandle_t)1, (EventBits_t)b, 0, 0, portMAX_DELAY); }
int32_t wf_netif_init(int32_t *o) { *o = 0; return esp_netif_init(); }
int32_t wf_event_loop_create(int32_t *o) { *o = 0; return esp_event_loop_create_default(); }
int32_t wf_netif_create_sta(void) { esp_netif_create_default_wifi_sta(); return 0; }
int32_t wf_wifi_init(int32_t *o) { wifi_init_config_t c = WIFI_INIT_CONFIG_DEFAULT(); *o = 0; return esp_wifi_init(&c); }
int32_t wf_register_handler(int32_t base_id, int32_t ev_id, int32_t *o) {
    *o = 0;
    return esp_event_handler_instance_register(base_id == 1 ? WIFI_EVENT : IP_EVENT, ev_id, auto_ev_tramp, NULL, NULL);
}
int32_t wf_set_mode(int32_t m, int32_t *o) { *o = 0; return esp_wifi_set_mode(m); }
int32_t wf_set_config(const uint8_t *sp, uint64_t sl, const uint8_t *pp, uint64_t pl, int32_t auth, int32_t sae, int32_t *o) {
    wifi_config_t c; memset(&c, 0, sizeof(c));
    if (sl >= sizeof(c.sta.ssid)) sl = sizeof(c.sta.ssid) - 1;
    if (pl >= sizeof(c.sta.password)) pl = sizeof(c.sta.password) - 1;
    memcpy(c.sta.ssid, sp, (size_t)sl); memcpy(c.sta.password, pp, (size_t)pl);
    c.sta.threshold.authmode = auth; c.sta.sae_pwe_h2e = sae;
    *o = 0; return esp_wifi_set_config(WIFI_IF_STA, &c);
}
int32_t wf_start(int32_t *o) { *o = 0; return esp_wifi_start(); }
int32_t wf_connect(void) { return esp_wifi_connect(); }
int32_t wf_get_retry(void) { return g_auto_retry; }
int32_t wf_set_retry(int32_t r) { g_auto_retry = r; return 0; }
int32_t wf_log_got_ip(int32_t addr) {
    esp_ip4_addr_t ip = { .addr = (uint32_t)addr };
    printf("I wifi station: got ip:" IPSTR "\n", IP2STR(&ip));
    return 0;
}
int32_t wf_log_i(const uint8_t *p, uint64_t l) { printf("I wifi station: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t wf_log_e(const uint8_t *p, uint64_t l) { printf("E wifi station: %.*s\n", (int)l, (const char *)p); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
    /* Scenario 0: 2 transient disconnects (retries), then GOT_IP 192.168.4.42 -> connected */
    printf("=== SCENARIO_CONNECT_AFTER_RETRY ===\n");
    g_fail_count_left = 2; g_scenario_succeed = 1;
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    g_auto_retry = 0; run_wifi_auto();
#endif
    /* Scenario 1: 6 disconnects exceeding MAX_RETRY=5 -> WIFI_FAIL_BIT -> Failed to connect */
    printf("=== SCENARIO_MAX_RETRY_FAIL ===\n");
    g_fail_count_left = 10; g_scenario_succeed = 0;
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    g_auto_retry = 0; run_wifi_auto();
#endif
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_wifi.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_wifi_station(void);
extern a2x_result fn_wifi_event_handler(int32_t b, int32_t id, int32_t ip);
void run_wifi_auto(void) { (void)fn_run_wifi_station(); }
void auto_wifi_ev_dispatch(int b, int id, int ip) { (void)fn_wifi_event_handler(b, id, ip); }
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("wf_off"), &[&official_c, &mock_rt_p], &[&mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("wf_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("wf_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("wf_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "wifi_station AA2C-opt mismatch!");
    assert_eq!(aas, off, "wifi_station AA2C-std mismatch!");
    assert_eq!(ra, off, "wifi_station RA2C mismatch!");
    assert!(off.contains("got ip:192.168.4.42") && off.contains("connected to ap SSID:Tab5_AP") && off.contains("Failed to connect to SSID:Tab5_AP"));

    let rv = audit_esp32p4_rv32(&scratch, "wifi_station", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T5_16_WIFI_STATION_PASS (retry+connect & max_retry_fail) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}

// ============================================================================
// TIER 5 — EXAMPLE 17: `system/esp_event/default_event_loop/main/main.c`
// Multi-Subscriber Pub/Sub Event Bus: 2 Bases, 8 Handlers, Wildcards & Dynamic Unregister
// ============================================================================
#[test]
fn t5_17_espidf_default_event_loop_parity() {
    let scratch = ScratchDir::new("t5_event_loop");
    let ev_dir = Path::new(ESPIDF_EXAMPLES).join("system/esp_event/default_event_loop/main");
    let official_c = ev_dir.join("main.c");
    assert!(official_c.is_file(), "official default_event_loop/main/main.c missing");

    let mock_inc = scratch.path().join("mock_idf");
    fs::create_dir_all(mock_inc.join("freertos")).unwrap();
    fs::write(mock_inc.join("freertos/FreeRTOS.h"), "#pragma once\n#include <stdint.h>\n#include <stdlib.h>\n#define pdMS_TO_TICKS(ms) ((uint32_t)(ms))\n#define portMAX_DELAY 0xFFFFFFFFu\ntypedef uint32_t TickType_t;\n").unwrap();
    fs::write(
        mock_inc.join("freertos/task.h"),
        r#"#pragma once
#include "freertos/FreeRTOS.h"
typedef void (*TaskFunction_t)(void *);
int uxTaskPriorityGet(void *t);
void xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out);
void vTaskDelay(TickType_t ticks);
void vTaskDelete(void *t);
"#,
    ).unwrap();
    fs::write(mock_inc.join("esp_log.h"), "#pragma once\n#include <stdio.h>\n#define ESP_LOGI(t, f, ...) printf(\"I %s: \" f \"\\n\", t, ##__VA_ARGS__)\n").unwrap();
    fs::write(
        mock_inc.join("esp_timer.h"),
        r#"#pragma once
#include <stdint.h>
#include <stdlib.h>
typedef int32_t esp_err_t;
#define ESP_OK 0
#define ESP_ERROR_CHECK(x) do { esp_err_t _e = (x); if (_e != 0) exit(70); } while (0)
typedef int32_t esp_timer_handle_t;
typedef void (*esp_timer_cb_t)(void *);
typedef struct { esp_timer_cb_t callback; } esp_timer_create_args_t;
esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o);
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t period_us);
esp_err_t esp_timer_stop(esp_timer_handle_t h);
esp_err_t esp_timer_delete(esp_timer_handle_t h);
"#,
    ).unwrap();
    fs::write(
        mock_inc.join("esp_event.h"),
        r#"#pragma once
#include "esp_timer.h"
#include <stddef.h>
typedef const char *esp_event_base_t;
typedef void (*esp_event_handler_t)(void *handler_args, esp_event_base_t base, int32_t id, void *event_data);
typedef int32_t esp_event_handler_instance_t;
#define ESP_EVENT_ANY_BASE NULL
#define ESP_EVENT_ANY_ID (-1)
#define ESP_EVENT_DECLARE_BASE(b) extern esp_event_base_t b
#define ESP_EVENT_DEFINE_BASE(b) esp_event_base_t b = #b
esp_err_t esp_event_loop_create_default(void);
esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst);
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t b, int32_t id, esp_event_handler_instance_t inst);
esp_err_t esp_event_post(esp_event_base_t b, int32_t id, const void *data, size_t data_sz, uint32_t wait);
"#,
    ).unwrap();

    // Auto port implementing all 7 handlers + event source task + timer source + dynamic unregister!
    let auto_src = r#"
fn on_timer_cb() int {
    let _l = el_log_ev(1, 1, "posting to default loop")
    let _p = el_post(1, 1, 0)
    return 0
}

fn on_timer_started(inst int, base int, id int) int {
    let _l = el_log_ev_n(base, id, "timer_started_handler, instance ", inst)
    return 0
}

fn on_timer_started_2(base int, id int) int {
    let _l = el_log_ev(base, id, "timer_started_handler_2")
    return 0
}

fn on_timer_expiry(base int, id int) int {
    let count = el_inc_expiry_count()
    if count >= 3 {
        let _st = el_timer_stop()
        let _l0 = el_log_ev(base, 2, "posting to default loop")
        let _p = el_post(1, 2, 0)
    }
    let _l1 = el_log_ev_of(base, id, "timer_expiry_handler, executed ", count, 3)
    return 0
}

fn on_timer_any(base int, id int) int {
    let _l = el_log_ev(base, id, "timer_any_handler")
    return 0
}

fn on_timer_stopped(base int, id int) int {
    let _l0 = el_log_ev(base, id, "timer_stopped_handler")
    let _dl = el_timer_delete()
    let _l1 = el_log_ev(base, id, "deleted timer event source")
    return 0
}

fn on_task_iteration(base int, id int, iter int) int {
    let _l = el_log_ev_times(base, id, "task_iteration_handler, executed ", iter)
    return 0
}

fn on_all_event(base int, id int) int {
    let _l = el_log_ev(base, id, "all_event_handler")
    return 0
}

fn run_task_event_source() int {
    var iter = 1
    while iter <= 5 {
        let _l0 = el_log_ev_of(2, 0, "posting to default loop, ", iter, 5)
        let _p = el_post(2, 0, iter)
        if iter == 3 {
            let _l1 = el_log_ev(2, 0, "unregistering task_iteration_handler")
            let _un = el_unregister_task_iter()
        }
        let _d = el_delay_ms(500)
        iter = iter + 1
    }
    let _d2 = el_delay_ms(500)
    let _lf = el_log_ev(2, 0, "deleting task event source")
    let _td = el_task_delete()
    return 0
}

fn run_default_event_loop() int {
    let _l0 = el_log("setting up")
    let _cr = el_loop_create()
    let _r0 = el_reg(1, 0, 1, 0)
    let _r1 = el_reg(1, 0, 1, 1)
    let _r2 = el_reg(1, 0, 2, 0)
    let _r3 = el_reg(1, 1, 3, 0)
    let _r4 = el_reg(1, 2, 4, 0)
    let _r5 = el_reg(1, -1, 5, 0)
    let _r6 = el_reg(2, 0, 6, 0)
    let _r7 = el_reg(0, -1, 7, 0)

    let _tc = el_timer_create()
    let _l1 = el_log("starting event sources")
    let _tk = el_task_create("task_event_source", 4096)
    let _ts = el_timer_start_periodic(1000000i64)
    let _l2 = el_log_ev(1, 0, "posting to default loop")
    let _ps = el_post(1, 0, 0)
    return 0
}
"#;

    let foreign = admit_esp_foreign(
        "espidf-default-event-loop",
        "espidf_default_event_loop",
        &[
            EspFnSpec::pure("el_log", vec![ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("el_log_ev", vec![ResKind::I32, ResKind::I32, ResKind::ViewText], ResOut::I32),
            EspFnSpec::pure("el_log_ev_n", vec![ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("el_log_ev_of", vec![ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("el_log_ev_times", vec![ResKind::I32, ResKind::I32, ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("el_loop_create", vec![], ResOut::I32),
            EspFnSpec::fallible("el_reg", vec![ResKind::I32, ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("el_unregister_task_iter", vec![], ResOut::I32),
            EspFnSpec::fallible("el_post", vec![ResKind::I32, ResKind::I32, ResKind::I32], ResOut::I32),
            EspFnSpec::fallible("el_timer_create", vec![], ResOut::I32),
            EspFnSpec::fallible("el_timer_start_periodic", vec![ResKind::I64], ResOut::I32),
            EspFnSpec::fallible("el_timer_stop", vec![], ResOut::I32),
            EspFnSpec::pure("el_timer_delete", vec![], ResOut::I32),
            EspFnSpec::pure("el_inc_expiry_count", vec![], ResOut::I32),
            EspFnSpec::pure("el_task_create", vec![ResKind::ViewText, ResKind::I32], ResOut::I32),
            EspFnSpec::pure("el_delay_ms", vec![ResKind::I32], ResOut::I32),
            EspFnSpec::pure("el_task_delete", vec![], ResOut::I32),
        ],
    );

    let trip = compile_and_emit_triplet(&scratch, "default_event_loop", auto_src, &foreign);

    let mock_rt_c = r#"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include "freertos/task.h"
#include "event_source.h"

typedef struct {
    int used;
    esp_event_base_t base;
    int32_t id;
    esp_event_handler_t fn;
    void *arg;
} sub_t;

typedef struct {
    esp_event_base_t base;
    int32_t id;
    int payload;
    int has_payload;
} queued_ev_t;

static sub_t g_subs[16];
static queued_ev_t g_q[64];
static int g_qh = 0, g_qt = 0;
static esp_timer_cb_t g_tmr_cb = NULL;
static int g_tmr_active = 0;
static uint64_t g_tmr_period_ms = 0;
static uint64_t g_now_ms = 0;
static uint64_t g_next_tmr_ms = 0;
static TaskFunction_t g_task_fn = NULL;

int uxTaskPriorityGet(void *t) { (void)t; return 5; }
esp_err_t esp_event_loop_create_default(void) { memset(g_subs, 0, sizeof(g_subs)); g_qh = g_qt = 0; return ESP_OK; }

esp_err_t esp_event_handler_instance_register(esp_event_base_t b, int32_t id, esp_event_handler_t h, void *arg, esp_event_handler_instance_t *inst) {
    for (int i = 0; i < 16; i++) {
        if (!g_subs[i].used) {
            g_subs[i].used = 1; g_subs[i].base = b; g_subs[i].id = id; g_subs[i].fn = h; g_subs[i].arg = arg;
            if (inst) *inst = i + 1;
            return ESP_OK;
        }
    }
    return -1;
}
esp_err_t esp_event_handler_instance_unregister(esp_event_base_t b, int32_t id, esp_event_handler_instance_t inst) {
    (void)b; (void)id;
    if (inst >= 1 && inst <= 16) g_subs[inst - 1].used = 0;
    return ESP_OK;
}

static void drain_events(void) {
    while (g_qh != g_qt) {
        queued_ev_t ev = g_q[g_qh++ & 63];
        for (int i = 0; i < 16; i++) {
            if (!g_subs[i].used) continue;
            int base_ok = (g_subs[i].base == ESP_EVENT_ANY_BASE) || (g_subs[i].base == ev.base);
            int id_ok = (g_subs[i].id == ESP_EVENT_ANY_ID) || (g_subs[i].id == ev.id);
            if (base_ok && id_ok) {
                g_subs[i].fn(g_subs[i].arg, ev.base, ev.id, ev.has_payload ? &ev.payload : NULL);
            }
        }
    }
}

esp_err_t esp_event_post(esp_event_base_t b, int32_t id, const void *data, size_t data_sz, uint32_t wait) {
    (void)wait;
    queued_ev_t *slot = &g_q[g_qt++ & 63];
    slot->base = b; slot->id = id;
    if (data != NULL && data_sz == sizeof(int)) { slot->payload = *(const int *)data; slot->has_payload = 1; }
    else { slot->payload = 0; slot->has_payload = 0; }
    return ESP_OK;
}

esp_err_t esp_timer_create(const esp_timer_create_args_t *a, esp_timer_handle_t *o) { g_tmr_cb = a->callback; *o = 1; return ESP_OK; }
esp_err_t esp_timer_start_periodic(esp_timer_handle_t h, uint64_t period_us) {
    (void)h; g_tmr_active = 1; g_tmr_period_ms = period_us / 1000; g_next_tmr_ms = g_now_ms + g_tmr_period_ms; return ESP_OK;
}
esp_err_t esp_timer_stop(esp_timer_handle_t h) { (void)h; g_tmr_active = 0; return ESP_OK; }
esp_err_t esp_timer_delete(esp_timer_handle_t h) { (void)h; g_tmr_active = 0; return ESP_OK; }

void xTaskCreate(TaskFunction_t fn, const char *name, uint32_t stack, void *arg, int prio, void *out) {
    (void)name; (void)stack; (void)arg; (void)prio; (void)out;
    g_task_fn = fn;
}
void vTaskDelay(TickType_t ticks) {
    drain_events();
    uint64_t target = g_now_ms + ticks;
    while (g_tmr_active && g_next_tmr_ms <= target) {
        g_now_ms = g_next_tmr_ms;
        g_next_tmr_ms += g_tmr_period_ms;
        g_tmr_cb(NULL);
        drain_events();
    }
    g_now_ms = target;
}
void vTaskDelete(void *t) { (void)t; drain_events(); }

#ifndef OFFICIAL_DRIVER
#include "foreign_imports.h"
ESP_EVENT_DEFINE_BASE(TIMER_EVENTS);
ESP_EVENT_DEFINE_BASE(TASK_EVENTS);
extern void auto_run_main(void);
extern void auto_run_task(void);
extern void auto_on_timer_cb(void);
extern void auto_dispatch_handler(int kind, int arg, int base_id, int ev_id, int payload);

static esp_event_handler_instance_t g_task_iter_inst = 0;
static int g_exp_cnt = 0;
static int g_hargs[16];
static int g_hkinds[16];
static int g_nh = 0;

static const char *base_name(int b) { return (b == 1) ? TIMER_EVENTS : TASK_EVENTS; }
static const char *ev_name(int b, int id) {
    if (b == 1) {
        if (id == 0) return "TIMER_EVENT_STARTED";
        if (id == 1) return "TIMER_EVENT_EXPIRY";
        if (id == 2) return "TIMER_EVENT_STOPPED";
        return "";
    }
    return "TASK_ITERATION_EVENT";
}
static void auto_ev_tramp(void *harg, esp_event_base_t base, int32_t id, void *data) {
    int slot = (int)(intptr_t)harg;
    int b = (base == TIMER_EVENTS) ? 1 : 2;
    int pay = (data != NULL) ? *(const int *)data : 0;
    auto_dispatch_handler(g_hkinds[slot], g_hargs[slot], b, (int)id, pay);
}
static void auto_tmr_tramp(void *arg) { (void)arg; auto_on_timer_cb(); }
static void auto_task_tramp(void *arg) { (void)arg; auto_run_task(); }

int32_t el_log(const uint8_t *p, uint64_t l) { printf("I default_event_loop: %.*s\n", (int)l, (const char *)p); return 0; }
int32_t el_log_ev(int32_t b, int32_t id, const uint8_t *p, uint64_t l) {
    printf("I default_event_loop: %s:%s: %.*s\n", base_name(b), ev_name(b, id), (int)l, (const char *)p); return 0;
}
int32_t el_log_ev_n(int32_t b, int32_t id, const uint8_t *p, uint64_t l, int32_t n) {
    printf("I default_event_loop: %s:%s: %.*s%d\n", base_name(b), ev_name(b, id), (int)l, (const char *)p, n); return 0;
}
int32_t el_log_ev_of(int32_t b, int32_t id, const uint8_t *p, uint64_t l, int32_t c, int32_t tot) {
    if (b == 1) printf("I default_event_loop: %s:%s: %.*s%d out of %d times\n", base_name(b), ev_name(b, id), (int)l, (const char *)p, c, tot);
    else printf("I default_event_loop: %s:%s: %.*s%d out of %d\n", base_name(b), ev_name(b, id), (int)l, (const char *)p, c, tot);
    return 0;
}
int32_t el_log_ev_times(int32_t b, int32_t id, const uint8_t *p, uint64_t l, int32_t n) {
    printf("I default_event_loop: %s:%s: %.*s%d times\n", base_name(b), ev_name(b, id), (int)l, (const char *)p, n); return 0;
}
int32_t el_loop_create(int32_t *o) { g_nh = 0; g_exp_cnt = 0; *o = 0; return esp_event_loop_create_default(); }
int32_t el_reg(int32_t b, int32_t id, int32_t kind, int32_t arg, int32_t *o) {
    int slot = g_nh++;
    g_hkinds[slot] = kind; g_hargs[slot] = arg;
    esp_event_base_t base = (b == 0) ? ESP_EVENT_ANY_BASE : (b == 1) ? TIMER_EVENTS : TASK_EVENTS;
    esp_event_handler_instance_t inst = 0;
    int rc = esp_event_handler_instance_register(base, id, auto_ev_tramp, (void *)(intptr_t)slot, &inst);
    if (kind == 6) g_task_iter_inst = inst;
    *o = 0; return rc;
}
int32_t el_unregister_task_iter(int32_t *o) { *o = 0; return esp_event_handler_instance_unregister(TASK_EVENTS, TASK_ITERATION_EVENT, g_task_iter_inst); }
int32_t el_post(int32_t b, int32_t id, int32_t pay, int32_t *o) {
    *o = 0;
    if (b == 2) return esp_event_post(TASK_EVENTS, id, &pay, sizeof(int), portMAX_DELAY);
    return esp_event_post(TIMER_EVENTS, id, NULL, 0, portMAX_DELAY);
}
int32_t el_timer_create(int32_t *o) { esp_timer_create_args_t a = { auto_tmr_tramp }; esp_timer_handle_t h = 0; *o = 0; return esp_timer_create(&a, &h); }
int32_t el_timer_start_periodic(long long us, int32_t *o) { *o = 0; return esp_timer_start_periodic(1, (uint64_t)us); }
int32_t el_timer_stop(int32_t *o) { *o = 0; return esp_timer_stop(1); }
int32_t el_timer_delete(void) { return esp_timer_delete(1); }
int32_t el_inc_expiry_count(void) { return ++g_exp_cnt; }
int32_t el_task_create(const uint8_t *p, uint64_t l, int32_t stack) {
    char name[32]; if (l >= sizeof(name)) l = sizeof(name) - 1;
    memcpy(name, p, (size_t)l); name[l] = '\0';
    xTaskCreate(auto_task_tramp, name, (uint32_t)stack, NULL, 5, NULL); return 0;
}
int32_t el_delay_ms(int32_t ms) { vTaskDelay((TickType_t)ms); return 0; }
int32_t el_task_delete(void) { vTaskDelete(NULL); return 0; }
#else
extern void app_main(void);
#endif

int main(void) {
#ifdef OFFICIAL_DRIVER
    app_main();
#else
    auto_run_main();
#endif
    /* Run the spawned task_event_source and drain remaining timer expiries! */
    drain_events();
    if (g_task_fn != NULL) g_task_fn(NULL);
    vTaskDelay(2000);
    drain_events();
    return 0;
}
"#;
    let mock_rt_p = scratch.path().join("mock_evloop.c");
    fs::write(&mock_rt_p, mock_rt_c).unwrap();
    let aa_br = scratch.path().join("aa_br.c");
    let ra_br = scratch.path().join("ra_br.c");
    let br_body = r#"
extern a2x_result fn_run_default_event_loop(void);
extern a2x_result fn_run_task_event_source(void);
extern a2x_result fn_on_timer_cb(void);
extern a2x_result fn_on_timer_started(int32_t inst, int32_t b, int32_t id);
extern a2x_result fn_on_timer_started_2(int32_t b, int32_t id);
extern a2x_result fn_on_timer_expiry(int32_t b, int32_t id);
extern a2x_result fn_on_timer_stopped(int32_t b, int32_t id);
extern a2x_result fn_on_timer_any(int32_t b, int32_t id);
extern a2x_result fn_on_task_iteration(int32_t b, int32_t id, int32_t iter);
extern a2x_result fn_on_all_event(int32_t b, int32_t id);

void auto_run_main(void) { (void)fn_run_default_event_loop(); }
void auto_run_task(void) { (void)fn_run_task_event_source(); }
void auto_on_timer_cb(void) { (void)fn_on_timer_cb(); }
void auto_dispatch_handler(int kind, int arg, int b, int id, int pay) {
    if (kind == 1) (void)fn_on_timer_started(arg, b, id);
    else if (kind == 2) (void)fn_on_timer_started_2(b, id);
    else if (kind == 3) (void)fn_on_timer_expiry(b, id);
    else if (kind == 4) (void)fn_on_timer_stopped(b, id);
    else if (kind == 5) (void)fn_on_timer_any(b, id);
    else if (kind == 6) (void)fn_on_task_iteration(b, id, pay);
    else if (kind == 7) (void)fn_on_all_event(b, id);
}
"#;
    fs::write(&aa_br, format!("#include \"a2x_c_rt_runtime.h\"\n{br_body}")).unwrap();
    fs::write(&ra_br, format!("#include \"a2x_c_runtime.h\"\n{br_body}")).unwrap();

    let off = build_and_run_host_c(&scratch.path().join("el_off"), &[&official_c, &mock_rt_p], &[&ev_dir, &mock_inc], &["-DOFFICIAL_DRIVER=1"], false);
    let aao = build_and_run_host_c(&scratch.path().join("el_aao"), &[&trip.aa_opt_dir.join("generated.c"), &trip.aa_opt_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_opt_dir, &ev_dir, &mock_inc], &[], true);
    let aas = build_and_run_host_c(&scratch.path().join("el_aas"), &[&trip.aa_std_dir.join("generated.c"), &trip.aa_std_dir.join("foreign_runtime.c"), &aa_br, &mock_rt_p], &[&trip.aa_std_dir, &ev_dir, &mock_inc], &[], true);
    let ra = build_and_run_host_c(&scratch.path().join("el_ra"), &[&trip.ra_dir.join("generated.c"), &trip.ra_dir.join("foreign_runtime.c"), &ra_br, &mock_rt_p], &[&trip.ra_dir, &ev_dir, &mock_inc], &[], false);

    assert_eq!(aao, off, "default_event_loop AA2C-opt mismatch!");
    assert_eq!(aas, off, "default_event_loop AA2C-std mismatch!");
    assert_eq!(ra, off, "default_event_loop RA2C mismatch!");
    assert!(off.contains("timer_started_handler, instance 1")
        && off.contains("unregistering task_iteration_handler")
        && off.contains("deleted timer event source")
        && off.contains("all_event_handler"));

    let rv = audit_esp32p4_rv32(&scratch, "default_event_loop", &trip, None);
    let off_l = count_lines_and_temps(&fs::read_to_string(&official_c).unwrap()).0;
    println!("T5_17_DEFAULT_EVENT_LOOP_PASS (8_handlers+wildcards+unreg) off={off_l}L aao={}L/{}T aas={}L/{}T ra={}L/{}T\n{rv}", trip.aa_opt_lines, trip.aa_opt_temps, trip.aa_std_lines, trip.aa_std_temps, trip.ra_lines, trip.ra_temps);
}
