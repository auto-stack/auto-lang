//! PLAN-1224 T-02 (`V-01`): Direct AC package-lane real PE verification for
//! `D-01..D-09` (`std.file`, `std.path`, `std.env`, `std.process`, `std.storage`,
//! `std.zip`) using the exact `PLAN-1064` oracles and permission-denial controls.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/acstdlib1224/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fwd(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn full_sys_grants() -> Vec<String> {
    vec![
        "platform.io.stdout".into(),
        "platform.io.stderr".into(),
        "platform.io.stdin".into(),
        "platform.io.write".into(),
        "platform.mem".into(),
        "platform.file".into(),
        "platform.file.path".into(),
        "platform.env".into(),
        "platform.clock".into(),
        "platform.entropy".into(),
        "platform.process".into(),
        "platform.process.argv".into(),
    ]
}

fn compile_ac_pkg(main_src: &str) -> PackageProduct {
    let files = vec![("main.at".to_string(), main_src.to_string())];
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx).unwrap();
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "compile_ac_pkg failed: {} @{}..{}: {}",
                ds[0].module,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end,
                ds[0].diagnostic.message
            )
        })
}

fn build_and_run_ac_args(
    tag: &str,
    main_src: &str,
    grants: &[String],
    args: &[&str],
) -> (Option<i32>, String) {
    let dir = scratch(tag);
    let product = compile_ac_pkg(main_src);
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_checked_with_capabilities(
            &product.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1224,
            grants,
        )
        .unwrap_or_else(|e| panic!("{tag}: build_checked_with_capabilities failed: {e:?}"));
    let pe_bytes = std::fs::read(&built.exe_path).expect("read linked PE");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("audit ordinary PE imports");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll"),
            "{tag}: non-net stdlib PE must not import {dll}!{sym}"
        );
    }
    let out = std::process::Command::new(&built.exe_path)
        .current_dir(&dir)
        .args(args)
        .output()
        .expect("run AC PE");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let _ = std::fs::remove_dir_all(&dir);
    (out.status.code(), stderr)
}

#[test]
fn ac_1224_v01_d01_d02_file_text_range_and_dir_names_pe() {
    let tmp = scratch("d01_d02_tmp");
    let tp = fwd(&tmp);
    let sub = tmp.join("sub");
    let empty_sub = tmp.join("empty_sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&empty_sub).unwrap();
    std::fs::write(tmp.join("ascii.txt"), "abcdefghij").unwrap();
    std::fs::write(tmp.join("cjk.txt"), "你好世界").unwrap();
    std::fs::write(tmp.join("empty.txt"), "").unwrap();
    std::fs::write(tmp.join("bad.bin"), &[0xFF, 0xFE, 0xFD]).unwrap();
    std::fs::write(tmp.join("nul.bin"), b"a\x00b\r\nc").unwrap();
    std::fs::write(tmp.join("esc.txt"), "a\"b\\c\nd\te").unwrap();
    std::fs::write(tmp.join(".hidden"), "h").unwrap();
    std::fs::write(tmp.join("中文.txt"), "ok").unwrap();

    let report_path = tmp.join("report.txt");
    let rp = fwd(&report_path);

    let src = format!(
        r#"
use std.file.read_text
use std.file.read_text_range
use std.file.write_text
use std.file.delete
use std.file.dir_names

fn check_names_sum(xs List<Str>) int {{
    if (xs.len() == 0) {{ return 0 }}
    let item Str = xs.remove(0)
    if (item == "." || item == "..") {{ return -10000 }}
    var w = 0
    if (item == "ascii.txt") {{ w = 1 }}
    if (item == ".hidden") {{ w = 10 }}
    if (item == "中文.txt") {{ w = 100 }}
    if (item == "sub") {{ w = 1000 }}
    let rest = check_names_sum(xs)
    if (rest < 0) {{ return rest }}
    return w + rest
}}

fn main() int {{
    let d = "{tp}"
    let t_asc = read_text(d + "/ascii.txt")
    if (t_asc != "abcdefghij") {{ return 101 }}
    let t_cjk = read_text(d + "/cjk.txt")
    if (t_cjk != "你好世界") {{ return 102 }}
    if (read_text(d + "/empty.txt") != "") {{ return 103 }}
    if (read_text(d + "/no_such.txt") != "") {{ return 104 }}
    if (read_text(d + "/bad.bin") != "") {{ return 105 }}
    let t_nul = read_text(d + "/nul.bin")
    if (t_nul.len() != 6) {{ return 106 }}

    let l1 = read_text_range(d + "/ascii.txt", 2, 4)
    let l2 = read_text_range(d + "/ascii.txt", 6, 10)
    let l3 = read_text_range(d + "/ascii.txt", 100, 4)
    let l4 = read_text_range(d + "/ascii.txt", 0, 0)
    let l5 = read_text_range(d + "/no_such.txt", 0, 4)
    let l6 = read_text_range(d + "/cjk.txt", 2, 4)
    let l7 = read_text_range(d + "/cjk.txt", 0, 4)
    let l8 = read_text_range(d + "/cjk.txt", 3, 3)
    let l9 = read_text_range(d + "/cjk.txt", 9, 10)
    let l10 = read_text_range(d + "/empty.txt", 0, 10)

    let l_bad = read_text_range(d + "/bad.bin", 0, 3)
    let l_neg = read_text_range(d + "/ascii.txt", -1, 4)
    let l_esc = read_text_range(d + "/esc.txt", 0, 16)

    if (delete(d + "/esc.txt") != 0) {{ return 107 }}

    let names = dir_names(d.clone())
    if (names.len() != 9) {{ return 108 }}
    let sum = check_names_sum(names)
    if (sum != 1111) {{ return 109 }}

    let names_e = dir_names(d + "/empty_sub")
    if (names_e.len() != 0) {{ return 114 }}
    let names_m = dir_names(d + "/missing_dir")
    if (names_m.len() != 0) {{ return 115 }}
    let names_f = dir_names(d + "/ascii.txt")
    if (names_f.len() != 0) {{ return 116 }}

    let out = l1 + "\n" + l2 + "\n" + l3 + "\n" + l4 + "\n" + l5 + "\n" + l6 + "\n" + l7 + "\n" + l8 + "\n" + l9 + "\n" + l10 + "\n" + l_bad + "\n" + l_neg + "\n" + l_esc
    if (write_text("{rp}", out) != 0) {{ return 117 }}
    return 0
}}
"#
    );

    let (code, stderr) = build_and_run_ac_args("d01_d02_pe", &src, &full_sys_grants(), &[]);
    assert_eq!(code, Some(0), "D-01/D-02 AC PE stderr={stderr}");
    let report = std::fs::read_to_string(&report_path).unwrap();
    let lines: Vec<&str> = report.lines().collect();
    let expected_058 = [
        r#"{"text":"cdef","total":10,"next_offset":6}"#,
        r#"{"text":"ghij","total":10,"next_offset":null}"#,
        r#"{"text":"","total":10,"next_offset":null}"#,
        r#"{"text":"","total":-1,"next_offset":null}"#,
        r#"{"text":"","total":-1,"next_offset":null}"#,
        r#"{"text":"你","total":12,"next_offset":3}"#,
        r#"{"text":"你","total":12,"next_offset":3}"#,
        r#"{"text":"好","total":12,"next_offset":6}"#,
        r#"{"text":"界","total":12,"next_offset":null}"#,
        r#"{"text":"","total":0,"next_offset":null}"#,
    ];
    assert_eq!(lines.len(), 13, "report lines: {report}");
    for (i, exp) in expected_058.iter().enumerate() {
        assert_eq!(lines[i], *exp, "058 line {} mismatch", i + 1);
    }
    assert_eq!(lines[10], r#"{"text":"","total":-1,"next_offset":null}"#);
    assert_eq!(lines[11], r#"{"text":"","total":-1,"next_offset":null}"#);
    assert_eq!(lines[12], r#"{"text":"a\"b\\c\nd\te","total":9,"next_offset":null}"#);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn ac_1224_v01_d03_d06_env_path_process_pe() {
    let tmp = scratch("d03_d06_tmp");
    let tp = fwd(&tmp);
    std::fs::create_dir_all(tmp.join("sub")).unwrap();
    std::fs::write(tmp.join("canon_target.txt"), "ok").unwrap();
    let report_path = tmp.join("spawn_report.txt");
    let rp = fwd(&report_path);

    let home_exp = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    let appdata_exp = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let home_lit = home_exp.replace('\\', "\\\\");
    let appdata_lit = appdata_exp.replace('\\', "\\\\");

    let src = format!(
        r#"
use std.env.get
use std.env.get_or
use std.env.set
use std.env.remove
use std.env.home_dir
use std.env.local_data_dir
use std.path.canonicalize
use std.path.canonical
use std.path.filename
use std.process.args
use std.process.current_dir
use std.process.set_current_dir
use std.process.spawn_with_output
use std.file.write_text
use std.file.delete

fn main() int {{
    let d = "{tp}"

    // D-03: 046_env_get_set + unset vs empty + Unicode + home/local_data
    if (set("AUTO_TEST_VAR", "hello") != 0) {{ return 201 }}
    if (get("AUTO_TEST_VAR") != "hello") {{ return 202 }}
    let rr1 = remove("AUTO_TEST_VAR")
    if (get("AUTO_TEST_VAR") != "") {{ return 203 }}

    if (set("AUTO_1064_EMPTY", "") != 0) {{ return 204 }}
    if (get("AUTO_1064_EMPTY") != "") {{ return 205 }}
    if (get_or("AUTO_1064_EMPTY", "FALLBACK") != "") {{ return 206 }}
    let rr2 = remove("AUTO_1064_EMPTY")

    let rr3 = remove("AUTO_1064_UNSET")
    if (get("AUTO_1064_UNSET") != "") {{ return 207 }}
    if (get_or("AUTO_1064_UNSET", "FALLBACK") != "FALLBACK") {{ return 208 }}

    let rs3 = set("AUTO_1064_UNI", "你好-1064")
    if (rs3 != 0 || get("AUTO_1064_UNI") != "你好-1064") {{ return 209 }}
    let rr4 = remove("AUTO_1064_UNI")

    if (home_dir() != "{home_lit}") {{ return 210 }}
    if (local_data_dir() != "{appdata_lit}") {{ return 211 }}

    // D-04: canonicalize / canonical + missing-path negative
    let c1 = canonicalize(d + "/sub/../canon_target.txt")
    let c2 = canonical(d + "/canon_target.txt")
    if (c1.len() == 0 || c1 != c2) {{ return 220 }}
    if (filename(c1) != "canon_target.txt") {{ return 221 }}
    if (canonicalize(d + "/definitely_missing_1064.txt") != "") {{ return 222 }}
    if (canonical(d + "/definitely_missing_1064.txt") != "") {{ return 223 }}
    if (canonicalize("") != "") {{ return 224 }}
    if (delete(d + "/canon_target.txt") != 0) {{ return 225 }}

    // D-05: real CLI args (quoted spaces, empty, quote, Unicode) + cwd roundtrip
    var argv = args()
    let argc = argv.len()
    if (argc < 6) {{ return 230 }}
    let tail4 Str = argv.remove(argc - 1)
    let tail3 Str = argv.remove(argc - 2)
    let tail2 Str = argv.remove(argc - 3)
    let tail1 Str = argv.remove(argc - 4)
    let tail0 Str = argv.remove(argc - 5)
    if (tail0 != "alpha" || tail1 != "two words" || tail2 != "" || tail3 != "a\"b" || tail4 != "中文-1064") {{ return 231 }}

    let orig_cwd = current_dir()
    if (orig_cwd.len() == 0) {{ return 232 }}
    if (set_current_dir(d + "/sub") != 0) {{ return 233 }}
    let sub_cwd = current_dir()
    if (set_current_dir(orig_cwd.clone()) != 0) {{ return 234 }}
    if (current_dir() != orig_cwd) {{ return 235 }}
    if (filename(sub_cwd) != "sub") {{ return 236 }}

    // D-06: spawn_with_output + negative controls
    let sw1 = spawn_with_output("[\"python\", \"-c\", \"import sys; sys.stdout.write('ok\\\\n\\\\\\\"q\\\\\\\"'); sys.stderr.write('ew'); sys.exit(7)\"]")
    if (write_text("{rp}", sw1) != 0) {{ return 241 }}
    if (spawn_with_output("not json") != "") {{ return 242 }}
    if (spawn_with_output("[]") != "") {{ return 243 }}
    if (spawn_with_output("[\"no_such_cmd_1064_xyz.exe\"]") != "") {{ return 244 }}
    if (spawn_with_output("[\"python\", \"-c\", \"import sys; sys.stdout.write('a'*70000)\"]") != "") {{ return 245 }}
    return 0
}}
"#
    );

    let args = ["alpha", "two words", "", "a\"b", "中文-1064"];
    let (code, stderr) = build_and_run_ac_args("d03_d06_pe", &src, &full_sys_grants(), &args);
    assert_eq!(code, Some(0), "D-03..D-06 AC PE stderr={stderr}");
    let sw1 = std::fs::read_to_string(&report_path).unwrap();
    assert!(
        sw1.contains(r#""exit_code":7"#) && sw1.contains(r#""stderr":"ew""#) && sw1.contains(r#"\"q\""#),
        "unexpected spawn_with_output JSON: {sw1}"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

fn kv_record(key: &[u8], val: &[u8]) -> Vec<u8> {
    let mut out = format!("{} {}\n", key.len(), val.len()).into_bytes();
    out.extend_from_slice(key);
    out.extend_from_slice(val);
    out.push(b'\n');
    out
}

fn plan897_logo_bytes() -> Vec<u8> {
    let mut v = vec![0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    for i in 0..64u32 {
        v.push((i % 251) as u8);
    }
    v
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn build_raw_zip(entries: &[(&[u8], u16, u16, u32, u32, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, method, flags, crc, uncomp_len, payload) in entries {
        let local_off = out.len() as u32;
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&uncomp_len.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(payload);

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&flags.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        central.extend_from_slice(&uncomp_len.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_off.to_le_bytes());
        central.extend_from_slice(name);
    }
    let cd_off = out.len() as u32;
    let cd_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn make_python_zip_fixture(zip_path: &Path) -> Vec<u8> {
    let logo_hex: String = plan897_logo_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let dyn_text = "alpha-0 beta-1 gamma-2\n".repeat(20);
    let rt = ace_a2x_python::python_runtime_source(&[]);
    let rt_hash = ace_core::runtime_contract::sha256_hex(rt.as_bytes());
    let tool = ace_a2x_worker::pyrun::resolve_python(&rt_hash)
        .expect("OS Python required to generate external ZIP test fixture");
    let py_script = format!(
        r#"import zipfile
p = r"{}"
with zipfile.ZipFile(p, "w") as zf:
    zf.writestr("ascii.txt", "The quick brown fox", compress_type=zipfile.ZIP_DEFLATED)
    zf.writestr("cjk.txt", "山月不知心底事，水调歌头。".encode("utf-8"), compress_type=zipfile.ZIP_DEFLATED)
    zf.writestr("bin/logo.png", bytes.fromhex("{}"), compress_type=zipfile.ZIP_STORED)
    zf.writestr("dyn.txt", ("alpha-0 beta-1 gamma-2\n" * 20).encode("utf-8"), compress_type=zipfile.ZIP_DEFLATED)
    zf.writestr("empty.txt", b"", compress_type=zipfile.ZIP_STORED)
"#,
        zip_path.display(),
        logo_hex
    );
    let script_path = zip_path.with_extension("gen.py");
    std::fs::write(&script_path, py_script).unwrap();
    let out = std::process::Command::new(&tool.program)
        .args(&tool.pre_args)
        .arg(&script_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "python zip gen failed: {}", String::from_utf8_lossy(&out.stderr));
    dyn_text.into_bytes()
}

#[test]
fn ac_1224_v01_d07_d08_kv_and_zip_pe() {
    let dir = scratch("d07_d08_tmp");
    let oracle_db = dir.join("oracle.kv");
    let fresh_db = dir.join("fresh.kv");
    let os = fwd(&oracle_db);
    let fs = fwd(&fresh_db);

    let mut raw = b"ACE-KV/1\n".to_vec();
    raw.extend(kv_record(b"", b""));
    raw.extend(kv_record(b"dup", b"old"));
    raw.extend(kv_record(b"dup", b"new"));
    raw.extend(kv_record(b"k\x00\n 1", "v\x00\n A中😀".as_bytes()));
    std::fs::write(&oracle_db, &raw).unwrap();

    let prog_kv1 = format!(
        r#"
use std.storage.KVRead
use std.storage.kv_get
use std.storage.get
use std.storage.kv_set
use std.storage.set
use std.storage.remove

fn main() int {{
    let r_empty KVRead = kv_get("{os}", "")
    if (r_empty.status != 0 || !r_empty.found || r_empty.value != "") {{ return 101 }}
    let r_miss KVRead = get("{os}", "absent")
    if (r_miss.status != 0 || r_miss.found || r_miss.value != "") {{ return 102 }}
    let r_dup KVRead = kv_get("{os}", "dup")
    if (r_dup.status != 0 || !r_dup.found || r_dup.value != "new") {{ return 103 }}
    let r_bin KVRead = kv_get("{os}", "k\0\n 1")
    if (r_bin.status != 0 || !r_bin.found || r_bin.value != "v\0\n A中😀") {{ return 104 }}

    if (kv_set("{fs}", "alpha", "A中😀\n\0z") != 0) {{ return 105 }}
    if (set("{fs}", "beta", "v1") != 0) {{ return 106 }}
    if (kv_set("{fs}", "beta", "v2") != 0) {{ return 107 }}
    if (remove("{fs}", "absent") != 0) {{ return 108 }}
    return 0
}}
"#
    );
    let (code, stderr) = build_and_run_ac_args("d07_kv1_pe", &prog_kv1, &full_sys_grants(), &[]);
    assert_eq!(code, Some(0), "D-07 kv1 AC PE stderr={stderr}");

    let disk_bytes = std::fs::read(&fresh_db).unwrap();
    let mut want = b"ACE-KV/1\n".to_vec();
    want.extend(kv_record(b"alpha", "A中😀\n\0z".as_bytes()));
    want.extend(kv_record(b"beta", b"v2"));
    assert_eq!(disk_bytes, want, "disk ACE-KV/1 wire mismatch after AC PE");

    // Reopen fresh.kv in a separate AC PE process
    let prog_kv2 = format!(
        r#"
use std.storage.KVRead
use std.storage.kv_get
use std.storage.kv_remove

fn main() int {{
    let a KVRead = kv_get("{fs}", "alpha")
    if (a.status != 0 || !a.found || a.value != "A中😀\n\0z") {{ return 111 }}
    let b KVRead = kv_get("{fs}", "beta")
    if (b.status != 0 || !b.found || b.value != "v2") {{ return 112 }}
    if (kv_remove("{fs}", "alpha") != 1) {{ return 113 }}
    if (kv_remove("{fs}", "alpha") != 0) {{ return 114 }}
    if (kv_remove("{fs}", "beta") != 1) {{ return 115 }}
    return 0
}}
"#
    );
    let (code2, stderr2) = build_and_run_ac_args("d07_kv2_pe", &prog_kv2, &full_sys_grants(), &[]);
    assert_eq!(code2, Some(0), "D-07 kv2 reopen AC PE stderr={stderr2}");
    assert_eq!(std::fs::read(&fresh_db).unwrap(), b"ACE-KV/1\n");

    // D-08 std.zip
    let py_zip = dir.join("oracle.zip");
    let dyn_bytes = make_python_zip_fixture(&py_zip);
    let bad_crc_z = dir.join("badcrc.zip");
    let ok_crc = crc32_ieee(b"ok");
    assert_ne!(ok_crc, 0xDEAD_BEEF);
    std::fs::write(&bad_crc_z, build_raw_zip(&[(b"a.txt", 0, 0, 0xDEAD_BEEF, 2, b"ok")])).unwrap();
    let zs = fwd(&py_zip);
    let bcs = fwd(&bad_crc_z);
    let out_logo = dir.join("out_logo.png");
    let ols = fwd(&out_logo);
    let dyn_str = std::str::from_utf8(&dyn_bytes).unwrap();

    let prog_zip = format!(
        r#"
use std.zip.list_json
use std.zip.read_text
use std.zip.extract_entry

fn main() int {{
    let js Str = list_json("{zs}")
    if (js == "") {{ return 121 }}
    if (read_text("{zs}", "ascii.txt", 19) != "The quick brown fox") {{ return 122 }}
    if (read_text("{zs}", "cjk.txt", 256) != "山月不知心底事，水调歌头。") {{ return 123 }}
    if (read_text("{zs}", "dyn.txt", 460) != "{dyn_str}") {{ return 124 }}
    if (read_text("{zs}", "bin/logo.png", 1024) != "") {{ return 125 }}
    if (extract_entry("{zs}", "dyn.txt", "{ols}", 459) != -2) {{ return 126 }}
    if (extract_entry("{bcs}", "a.txt", "{ols}", 16) != -1) {{ return 127 }}
    if (extract_entry("{zs}", "bin/logo.png", "{ols}", 72) != 0) {{ return 128 }}
    return 0
}}
"#
    );
    let (code3, stderr3) = build_and_run_ac_args("d08_zip_pe", &prog_zip, &full_sys_grants(), &[]);
    assert_eq!(code3, Some(0), "D-08 zip AC PE stderr={stderr3}");
    assert_eq!(std::fs::read(&out_logo).unwrap(), plan897_logo_bytes());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ac_1224_v01_d09_file_read_bytes_pe() {
    let dir = scratch("d09_tmp");
    let tp = fwd(&dir);
    let src = format!(
        r#"
use std.file.write_bytes
use std.file.read_bytes
use std.file.read_bytes_or_empty
use std.file.read_bytes_len
use std.file.delete

fn main() int {{
    let prefix = "{tp}"
    if write_bytes(prefix + "/empty.bin", List<int>.new()) != 0 {{ return 101 }}
    let r_empty = read_bytes(prefix + "/empty.bin")
    is r_empty {{
        None -> {{ return 102 }}
        Some(xs) -> {{
            if (xs.len() != 0) {{ return 103 }}
        }}
    }}
    let d1_del = delete(prefix + "/empty.bin")

    var payload = List<int>.new()
    payload.push(0)
    payload.push(255)
    payload.push(65)
    payload.push(0)
    payload.push(128)
    if write_bytes(prefix + "/bin.bin", payload) != 0 {{ return 104 }}
    let r_bin = read_bytes(prefix + "/bin.bin")
    is r_bin {{
        None -> {{ return 105 }}
        Some(xs) -> {{
            if (xs.len() != 5) {{ return 106 }}
            if (xs.get(0) != 0) {{ return 107 }}
            if (xs.get(1) != 255) {{ return 108 }}
            if (xs.get(2) != 65) {{ return 109 }}
            if (xs.get(3) != 0) {{ return 110 }}
            if (xs.get(4) != 128) {{ return 111 }}
        }}
    }}
    let d2_del = delete(prefix + "/bin.bin")

    let r_miss = read_bytes(prefix + "/missing.bin")
    is r_miss {{
        Some(xs) -> {{ return 112 }}
        None -> {{}}
    }}
    let empty_ro = read_bytes_or_empty(prefix + "/missing.bin")
    if (empty_ro.len() != 0) {{ return 113 }}
    if (read_bytes_len(prefix + "/missing.bin") != -1) {{ return 114 }}
    return 0
}}
"#
    );
    let (code, stderr) = build_and_run_ac_args("d09_pe", &src, &full_sys_grants(), &[]);
    assert_eq!(code, Some(0), "D-09 AC PE stderr={stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ac_1224_v01_permission_denials_preserve_external_state() {
    let dir = scratch("neg_perm");
    let target = dir.join("untouched.txt");
    std::fs::write(&target, "preserve-me").unwrap();
    let ts = fwd(&target);

    // 1. File write without `platform.file` grant -> host.unauthorized before PE
    let file_src = format!(
        r#"
use std.file.write_text
fn main() int {{
    return write_text("{ts}", "clobbered")
}}
"#
    );
    let prod_file = compile_ac_pkg(&file_src);
    let mut grants_no_file = full_sys_grants();
    grants_no_file.retain(|g| g != "platform.file");
    let mut driver = MnDriver::ephemeral();
    let err_file = driver
        .build_checked_with_capabilities(
            &prod_file.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1224,
            &grants_no_file,
        )
        .err()
        .expect("missing platform.file must reject");
    assert_eq!(err_file.code(), "mn.unsupported.host.unauthorized", "got {err_file:?}");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "preserve-me");

    // 2. Env set without `platform.env` grant -> host.unauthorized
    let env_src = r#"
use std.env.set
fn main() int {
    return set("AUTO_DENIED_1224", "v")
}
"#;
    let prod_env = compile_ac_pkg(env_src);
    let mut grants_no_env = full_sys_grants();
    grants_no_env.retain(|g| g != "platform.env");
    let err_env = driver
        .build_checked_with_capabilities(
            &prod_env.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1224,
            &grants_no_env,
        )
        .err()
        .expect("missing platform.env must reject");
    assert_eq!(err_env.code(), "mn.unsupported.host.unauthorized", "got {err_env:?}");

    // 3. Process spawn without `platform.process` grant -> host.unauthorized
    let proc_src = r#"
use std.process.spawn_with_output
fn main() int {
    let s = spawn_with_output("[\"python\", \"-c\", \"print(1)\"]")
    return s.len()
}
"#;
    let prod_proc = compile_ac_pkg(proc_src);
    let mut grants_no_proc = full_sys_grants();
    grants_no_proc.retain(|g| g != "platform.process");
    let err_proc = driver
        .build_checked_with_capabilities(
            &prod_proc.compiled.checked,
            "d_main",
            &dir,
            None,
            None,
            1224,
            &grants_no_proc,
        )
        .err()
        .expect("missing platform.process must reject");
    assert_eq!(err_proc.code(), "mn.unsupported.host.unauthorized", "got {err_proc:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
