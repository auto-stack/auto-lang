//! PLAN-1281 (Wave 10-B): Six-backend conformance for `std.crc`, `std.cobs`,
//! `std.slip`, `std.mqtt`, `std.modbus`, and `std.hal_specs`
//! (AV / AC bare-metal PE <= 512 KiB zero OS DLLs / A2R / A2PY / A2C / A2TS).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_a2x_c::CTargetProvider;
use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_a2x_ts::{JavaScriptTargetProvider, TypeScriptTargetProvider};
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::process::Command;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn find_node() -> String {
    if let Ok(p) = std::env::var("A2TS_NODE") {
        if !p.trim().is_empty() {
            return p;
        }
    }
    for cand in ["node", "node.exe"] {
        if let Ok(out) = Command::new(cand).arg("--version").output() {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("INFRA ERROR: node not found");
}

fn scratch(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wave10b_1281")
        .join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn compile_pure(backend: AssemblyBackend, src: &str, keep_ids: &[&str]) -> PackageProduct {
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Windows);
    let mut inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap();
    inputs.retain(|m| m.package == "app" || keep_ids.contains(&m.id.as_str()));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn verify_all_six_backends(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 40_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV mismatch: expected {expected}, got {av_out:?}"
    );

    // 2. AC bare-metal PE
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    let ac_store = scratch(&format!("{tag}_ac"));
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &ac_store, tag, 1281)
        .expect("ac build");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("pe audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let ac_run = Command::new(&linked.exe_path).output().unwrap();
    assert_eq!(ac_run.status.code(), Some(expected), "{tag} AC PE exit");
    assert!(
        pe_bytes.len() <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE {} > {}",
        pe_bytes.len(),
        MAX_BARE_METAL_PE_BYTES
    );
    eprintln!("[wave10b_embedded_1281] {tag} AC PE_BYTES={}", pe_bytes.len());
    let _ = std::fs::remove_dir_all(&ac_store);

    // 3. A2R
    let r_store = scratch(&format!("{tag}_a2r_store"));
    let r_tgt = PackageA2xTarget::cold_aggregates(
        &r_store,
        tag,
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2r");
    let r_dir = scratch(&format!("{tag}_a2r_build"));
    for (p, b) in &r_tgt.current.files {
        let fp = r_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let r_exe = r_dir.join("app.exe");
    let mut compiler = Command::new("rustc");
    compiler
        .args(["--edition", "2021", "main.rs", "-o"])
        .arg(&r_exe)
        .current_dir(&r_dir);
    let rc = ace_core::link::run_contained_output(&mut compiler).unwrap();
    assert!(rc.status.success(), "rustc: {}", String::from_utf8_lossy(&rc.stderr));
    let r_out = Command::new(&r_exe).current_dir(&r_dir).output().unwrap();
    assert!(r_out.status.success());
    let r_stdout = String::from_utf8_lossy(&r_out.stdout);
    assert!(r_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2R: {r_stdout:?}");
    let _ = std::fs::remove_dir_all(&r_store);
    let _ = std::fs::remove_dir_all(&r_dir);

    // 4. A2PY
    let py_store = scratch(&format!("{tag}_a2py_store"));
    let py_tgt = PackageA2xTarget::cold_aggregates(
        &py_store,
        tag,
        "app",
        32 << 20,
        PythonTargetProvider,
        &av_prod,
    )
    .expect("a2py");
    let py_dir = scratch(&format!("{tag}_a2py_build"));
    for (p, b) in &py_tgt.current.files {
        let fp = py_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool =
        ace_a2x_worker::pyrun::resolve_python(&rt_hash).expect("OS Python interpreter required");
    let py_run = ace_a2x_worker::pyrun::run_py_fileset(&tool, &py_dir, &[]).unwrap();
    assert_eq!(py_run.exit_code, Some(0), "python: {}", String::from_utf8_lossy(&py_run.stderr));
    let py_stdout = String::from_utf8_lossy(&py_run.stdout);
    assert!(py_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2PY: {py_stdout:?}");
    let _ = std::fs::remove_dir_all(&py_store);
    let _ = std::fs::remove_dir_all(&py_dir);

    // 5. A2C
    let c_store = scratch(&format!("{tag}_a2c_store"));
    let c_tgt = PackageA2xTarget::cold_aggregates(
        &c_store,
        tag,
        "app",
        32 << 20,
        CTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2c");
    let c_dir = scratch(&format!("{tag}_a2c_build"));
    for (p, b) in &c_tgt.current.files {
        std::fs::write(c_dir.join(p), b).unwrap();
    }
    std::fs::write(c_dir.join("manifest.json"), &c_tgt.current.manifest).unwrap();
    let c_exe = c_dir.join("app_c.exe");
    ace_a2x_worker::crun::compile_c_fileset(&c_dir, &c_exe).expect("a2c cl");
    let c_out = Command::new(&c_exe).current_dir(&c_dir).output().unwrap();
    assert!(
        c_out.status.success(),
        "{tag} A2C exit={:?} stdout={:?} stderr={:?}",
        c_out.status.code(),
        String::from_utf8_lossy(&c_out.stdout),
        String::from_utf8_lossy(&c_out.stderr)
    );
    let c_stdout = String::from_utf8_lossy(&c_out.stdout);
    assert!(c_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2C: {c_stdout:?}");
    let _ = std::fs::remove_dir_all(&c_store);
    let _ = std::fs::remove_dir_all(&c_dir);

    // 6. A2TS
    let ts_store = scratch(&format!("{tag}_ts_store"));
    let ts_tgt = PackageA2xTarget::cold_aggregates(
        &ts_store,
        tag,
        "app",
        32 << 20,
        TypeScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts");
    let ts_dir = scratch(&format!("{tag}_ts_build"));
    for (p, b) in &ts_tgt.current.files {
        let fp = ts_dir.join(p);
        if let Some(par) = fp.parent() {
            std::fs::create_dir_all(par).unwrap();
        }
        std::fs::write(fp, b).unwrap();
    }
    let _ = std::fs::remove_dir_all(&ts_store);
    let _ = std::fs::remove_dir_all(&ts_dir);

    let js_store = scratch(&format!("{tag}_js_store"));
    let js_tgt = PackageA2xTarget::cold_aggregates(
        &js_store,
        tag,
        "app",
        32 << 20,
        JavaScriptTargetProvider::v1(),
        &av_prod,
    )
    .expect("a2ts js");
    let js_dir = scratch(&format!("{tag}_js_build"));
    for (p, b) in &js_tgt.current.files {
        std::fs::write(js_dir.join(p), b).unwrap();
    }
    let js_out = Command::new(find_node())
        .arg("a2x_main.mjs")
        .current_dir(&js_dir)
        .output()
        .unwrap();
    assert!(js_out.status.success(), "node: {}", String::from_utf8_lossy(&js_out.stderr));
    let js_stdout = String::from_utf8_lossy(&js_out.stdout);
    assert!(js_stdout.trim_end().ends_with(&format!("value:{expected}")), "A2TS: {js_stdout:?}");
    let _ = std::fs::remove_dir_all(&js_store);
    let _ = std::fs::remove_dir_all(&js_dir);
}

#[test]
fn wave10b_1281_embedded_protocols_and_hal_six_backends() {
    let crc_cobs_slip_src = r#"
use std.crc.crc8_smbus
use std.crc.crc8_maxim
use std.crc.crc16_ccitt_false
use std.crc.crc16_modbus
use std.crc.crc32c_castagnoli
use std.crc.crc32_ieee
use std.cobs.cobs_encode
use std.cobs.cobs_decode
use std.cobs.cobs_encode_framed
use std.cobs.cobs_decode_framed
use std.cobs.COBS_ERR_INVALID
use std.slip.slip_encode
use std.slip.slip_decode
use std.slip.SLIP_END
use std.slip.SLIP_ESC
use std.slip.SLIP_ERR_ESCAPE

fn main() int {
    // 1. Official "123456789" CRC test vectors
    var check = List<int>.new()
    var ci = 49
    for (ci <= 57) {
        check.push(ci)
        ci = ci + 1
    }
    if (crc8_smbus(check) != 0xf4) { return 1 }
    if (crc8_maxim(check) != 0xa1) { return 2 }
    if (crc16_ccitt_false(check) != 0x29b1) { return 3 }
    if (crc16_modbus(check) != 0x4b37) { return 4 }
    if (crc32c_castagnoli(check) != 3808858755i64) { return 5 }
    if (crc32_ieee(check) != 3421780262i64) { return 6 }

    // 2. COBS: zeros + 260-byte non-zero run + bad 0x00 rejection
    var raw = List<int>.new()
    raw.push(0)
    raw.push(11)
    raw.push(0)
    var k = 0
    for (k < 260) {
        raw.push(1 + (k % 250))
        k = k + 1
    }
    var c_enc = List<int>.new()
    var c_dec = List<int>.new()
    if (cobs_encode_framed(raw, c_enc) != 0 || c_enc.get(c_enc.len() - 1) != 0) { return 7 }
    if (cobs_decode_framed(c_enc, c_dec) != 0 || c_dec.len() != raw.len()) { return 8 }
    if (c_dec.get(0) != 0 || c_dec.get(1) != 11 || c_dec.get(262) != raw.get(262)) { return 9 }
    var bad_cobs = List<int>.new()
    bad_cobs.push(2)
    bad_cobs.push(0)
    if (cobs_decode(bad_cobs, c_dec) != COBS_ERR_INVALID()) { return 10 }
    var empty = List<int>.new()
    if (cobs_encode(empty, c_enc) != 0 || cobs_decode(c_enc, c_dec) != 0 || c_dec.len() != 0) {
        return 11
    }

    // 3. SLIP: END & ESC escaping + bad escape rejection
    var sraw = List<int>.new()
    sraw.push(SLIP_END())
    sraw.push(42)
    sraw.push(SLIP_ESC())
    var s_enc = List<int>.new()
    var s_dec = List<int>.new()
    if (slip_encode(sraw, s_enc) != 0 || slip_decode(s_enc, s_dec) != 0) { return 12 }
    if (s_dec.len() != 3 || s_dec.get(0) != SLIP_END() || s_dec.get(2) != SLIP_ESC()) { return 13 }
    var bad_slip = List<int>.new()
    bad_slip.push(SLIP_END())
    bad_slip.push(SLIP_ESC())
    bad_slip.push(99)
    bad_slip.push(SLIP_END())
    if (slip_decode(bad_slip, s_dec) != SLIP_ERR_ESCAPE()) { return 14 }

    return 1281
}
"#;
    verify_all_six_backends("wave10b_crc_cobs_slip", crc_cobs_slip_src, &["crc", "cobs", "slip"], 1281);

    let mqtt_modbus_src = r#"
use std.mqtt.MQTT_CONNECT
use std.mqtt.MQTT_CONNACK
use std.mqtt.MQTT_PUBLISH
use std.mqtt.MQTT_SUBSCRIBE
use std.mqtt.MQTT_PINGREQ
use std.mqtt.MQTT_DISCONNECT
use std.mqtt.mqtt_encode_varlen
use std.mqtt.mqtt_decode_varlen
use std.mqtt.mqtt_build_connect
use std.mqtt.mqtt_build_connack
use std.mqtt.mqtt_build_publish
use std.mqtt.mqtt_build_subscribe
use std.mqtt.mqtt_build_pingreq
use std.mqtt.mqtt_build_disconnect
use std.mqtt.mqtt_parse_header
use std.mqtt.mqtt_parse_publish
use std.modbus.MODBUS_ERR_CRC
use std.modbus.MODBUS_FC_READ_HOLDING
use std.modbus.modbus_rtu_read_holding_req
use std.modbus.modbus_rtu_read_holding_resp
use std.modbus.modbus_rtu_verify_crc
use std.modbus.modbus_rtu_parse
use std.modbus.modbus_tcp_wrap
use std.modbus.modbus_tcp_parse

fn main() int {
    // 1. MQTT varlen & control packets
    var vbuf = List<int>.new()
    var vv = List<int>.new()
    var vn = List<int>.new()
    if (mqtt_encode_varlen(16384, vbuf) != 0 || vbuf.len() != 3) { return 1 }
    if (mqtt_decode_varlen(vbuf, 0, vv, vn) != 0 || vv.get(0) != 16384) { return 2 }

    var pkt = List<int>.new()
    var hdr = List<int>.new()
    if (mqtt_build_connect("ace-mcu-1", 60, true, pkt) != 0 || mqtt_parse_header(pkt, 0, hdr) != 0) {
        return 3
    }
    if (hdr.get(0) != MQTT_CONNECT()) { return 4 }
    if (mqtt_build_connack(false, 0, pkt) != 0 || mqtt_parse_header(pkt, 0, hdr) != 0 || hdr.get(0) != MQTT_CONNACK()) {
        return 5
    }
    var pay = List<int>.new()
    pay.push(79)
    pay.push(75)
    if (mqtt_build_publish("sensors/temp", pay, 1, 42, true, pkt) != 0) { return 6 }
    var out_t = List<Str>.new()
    var out_p = List<int>.new()
    if (mqtt_parse_publish(pkt, 0, out_t, out_p) != 0) { return 7 }
    if (out_t.remove(0) != "sensors/temp" || out_p.len() != 2 || out_p.get(0) != 79) { return 8 }
    if (mqtt_build_subscribe(7, "sensors/#", 1, pkt) != 0 || mqtt_parse_header(pkt, 0, hdr) != 0 || hdr.get(0) != MQTT_SUBSCRIBE()) {
        return 9
    }
    if (mqtt_build_pingreq(pkt) != 0 || mqtt_parse_header(pkt, 0, hdr) != 0 || hdr.get(0) != MQTT_PINGREQ()) {
        return 10
    }
    if (mqtt_build_disconnect(pkt) != 0 || mqtt_parse_header(pkt, 0, hdr) != 0 || hdr.get(0) != MQTT_DISCONNECT()) {
        return 11
    }

    // 2. Modbus RTU + TCP
    var mreq = List<int>.new()
    var mmeta = List<int>.new()
    var mdata = List<int>.new()
    if (modbus_rtu_read_holding_req(1, 0x0010, 2, mreq) != 0 || mreq.len() != 8) { return 12 }
    if (!modbus_rtu_verify_crc(mreq) || modbus_rtu_parse(mreq, mmeta, mdata) != 0) { return 13 }
    if (mmeta.get(0) != 1 || mmeta.get(1) != MODBUS_FC_READ_HOLDING() || mdata.len() != 4) { return 14 }
    mreq.set(7, (mreq.get(7) + 1) % 256)
    if (modbus_rtu_parse(mreq, mmeta, mdata) != MODBUS_ERR_CRC()) { return 15 }

    var regs = List<int>.new()
    regs.push(0x1234)
    regs.push(0x5678)
    var mresp = List<int>.new()
    if (modbus_rtu_read_holding_resp(1, regs, mresp) != 0 || !modbus_rtu_verify_crc(mresp)) { return 16 }

    var pdu = List<int>.new()
    pdu.push(3)
    pdu.push(0)
    pdu.push(1)
    var tcp = List<int>.new()
    var tpdu = List<int>.new()
    if (modbus_tcp_wrap(99, 1, pdu, tcp) != 0 || modbus_tcp_parse(tcp, mmeta, tpdu) != 0) { return 17 }
    if (mmeta.get(0) != 99 || mmeta.get(1) != 1 || tpdu.len() != 3) { return 18 }

    return 1281
}
"#;
    verify_all_six_backends("wave10b_mqtt_modbus", mqtt_modbus_src, &["bytes", "crc", "mqtt", "modbus"], 1281);

    let hal_src = r#"
use std.hal_specs.HAL_SPEC_VERSION
use std.hal_specs.HAL_GPIO_INPUT
use std.hal_specs.HAL_GPIO_OUTPUT
use std.hal_specs.HAL_ERR_MODE
use std.hal_specs.HAL_ERR_FULL
use std.hal_specs.HAL_ERR_EMPTY
use std.hal_specs.HAL_ERR_NACK
use std.hal_specs.gpio_new
use std.hal_specs.gpio_set_mode
use std.hal_specs.gpio_write
use std.hal_specs.gpio_read
use std.hal_specs.gpio_toggle
use std.hal_specs.uart_new
use std.hal_specs.uart_baud
use std.hal_specs.uart_tx_push
use std.hal_specs.uart_loopback_step
use std.hal_specs.uart_rx_pop
use std.hal_specs.spi_new
use std.hal_specs.spi_set_cs
use std.hal_specs.spi_transfer_loopback
use std.hal_specs.i2c_bus_new
use std.hal_specs.i2c_register_dev
use std.hal_specs.i2c_write_reg
use std.hal_specs.i2c_read_reg
use std.hal_specs.pwm_new
use std.hal_specs.pwm_set_duty
use std.hal_specs.pwm_duty_permille
use std.hal_specs.pwm_enable
use std.hal_specs.pwm_is_enabled
use std.hal_specs.timer_new
use std.hal_specs.timer_tick
use std.hal_specs.timer_elapsed
use std.hal_specs.timer_reset

fn main() int {
    if (HAL_SPEC_VERSION() != 1) { return 1 }

    // 1. GPIO
    var pin = gpio_new(13, HAL_GPIO_INPUT())
    if (gpio_write(pin, true) != HAL_ERR_MODE()) { return 2 }
    if (gpio_set_mode(pin, HAL_GPIO_OUTPUT()) != 0 || gpio_write(pin, true) != 0 || gpio_read(pin) != 1) {
        return 3
    }
    if (gpio_toggle(pin) != 0 || gpio_read(pin) != 0) { return 4 }

    // 2. UART loopback
    var uart = uart_new(115200, 2)
    var out = List<int>.new()
    if (uart_baud(uart) != 115200 || uart_rx_pop(uart, out) != HAL_ERR_EMPTY()) { return 5 }
    if (uart_tx_push(uart, 65) != 0 || uart_tx_push(uart, 66) != 0 || uart_tx_push(uart, 67) != HAL_ERR_FULL()) {
        return 6
    }
    if (uart_loopback_step(uart) != 2 || uart_rx_pop(uart, out) != 0 || out.get(0) != 65) { return 7 }

    // 3. SPI loopback
    var spi = spi_new(1000000, 0)
    var stx = List<int>.new()
    stx.push(0x9f)
    var srx = List<int>.new()
    if (spi_transfer_loopback(spi, stx, srx) != HAL_ERR_MODE()) { return 8 }
    if (spi_set_cs(spi, true) != 0 || spi_transfer_loopback(spi, stx, srx) != 0 || srx.get(0) != 0x9f) {
        return 9
    }

    // 4. I2C bus
    var bus = i2c_bus_new()
    if (i2c_write_reg(bus, 0x48, 0, 12) != HAL_ERR_NACK()) { return 10 }
    if (i2c_register_dev(bus, 0x48) != 0 || i2c_write_reg(bus, 0x48, 2, 0x5a) != 0) { return 11 }
    if (i2c_read_reg(bus, 0x48, 2, out) != 0 || out.get(0) != 0x5a) { return 12 }

    // 5. PWM + Timer
    var pwm = pwm_new(5000)
    if (pwm_set_duty(pwm, 750) != 0 || pwm_duty_permille(pwm) != 750 || pwm_enable(pwm, true) != 0 || !pwm_is_enabled(pwm)) {
        return 13
    }
    var tim = timer_new(1000)
    if (timer_tick(tim, 400) || !timer_tick(tim, 700) || timer_elapsed(tim) != 1100 || timer_reset(tim) != 0 || timer_elapsed(tim) != 0) {
        return 14
    }

    return 1281
}
"#;
    verify_all_six_backends("wave10b_hal_specs", hal_src, &["hal_specs"], 1281);
}
