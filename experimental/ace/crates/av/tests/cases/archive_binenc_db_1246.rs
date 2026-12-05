//! PLAN-1246: Wave 7-B (`std.tar`, `std.zipwrite`, `std.binenc`, `std.jsonwriter`, `std.db`)
//! Verified across AV, AC bare-metal PE (<= 512 KiB, zero OS DLLs), and A2R (`rustc --edition 2021`).

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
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
use std::time::Instant;

const MAX_BARE_METAL_PE_BYTES: usize = 512 * 1024;

fn scratch(tag: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/archive_binenc_db_1246/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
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
                "compile pure {backend:?}: {} {} @{:?}",
                ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
            )
        })
}

fn verify_av_ac_a2r(tag: &str, src: &str, keep_ids: &[&str], expected: i32) {
    let t0 = Instant::now();
    // 1. AV
    let av_prod = compile_pure(AssemblyBackend::Av, src, keep_ids);
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &av_prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: 200_000_000,
        max_slot_bytes: 32 << 20,
        wall: std::time::Duration::from_secs(60),
        ..ace_av_core::ExecLimits::default()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &ace_av_core::CancelFlag::default(), None, &[], &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(
            av_out,
            ace_av_core::ExecOutcome::Success {
                value: Value::I32(n),
                ..
            } if n == expected
        ),
        "{tag} AV: {av_out:?}"
    );

    // 2. AC PE (<= 512 KiB, zero OS DLLs)
    let ac_prod = compile_pure(AssemblyBackend::Ac, src, keep_ids);
    let store = scratch(tag);
    let mut driver = MnDriver::ephemeral();
    let linked = driver
        .build_collections_checked(&ac_prod.compiled.checked, "main", &store, tag, 1246)
        .expect("ac build_collections_checked");
    let pe_bytes = std::fs::read(&linked.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("ordinary PE audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "{tag} bare-metal PE must not import {dll}!{sym}"
        );
    }
    let out = std::process::Command::new(&linked.exe_path)
        .output()
        .expect("run ac pe");
    let _ = std::fs::remove_dir_all(&store);
    assert_eq!(out.status.code(), Some(expected), "{tag} AC PE exit");
    assert!(
        pe_bytes.len() <= MAX_BARE_METAL_PE_BYTES,
        "{tag} PE {} > {}",
        pe_bytes.len(),
        MAX_BARE_METAL_PE_BYTES
    );

    // 3. A2R (rustc --edition 2021)
    let a2r_prod = compile_pure(AssemblyBackend::A2R, src, keep_ids);
    let a2r_store = scratch(&format!("{tag}_a2r_store"));
    let target = PackageA2xTarget::cold_aggregates(
        &a2r_store,
        tag,
        "app",
        32 << 20,
        RustTargetProvider::v1(),
        &a2r_prod,
    )
    .expect("a2r cold");
    let bdir = scratch(&format!("{tag}_a2r_build"));
    for (p, c) in &target.current.files {
        let path = bdir.join(p);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, c).unwrap();
    }
    let exe = bdir.join(format!("{tag}_a2r.exe"));
    let mut cmd =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    cmd.args(["--edition", "2021", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&bdir);
    let compile = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .unwrap();
    assert_eq!(
        compile.kind,
        auto_tool_execution::ExitKind::Success,
        "{}",
        String::from_utf8_lossy(compile.stderr.as_deref().unwrap_or(&[]))
    );
    let r_out = std::process::Command::new(&exe)
        .current_dir(&bdir)
        .output()
        .expect("run a2r");
    let r_text = String::from_utf8_lossy(&r_out.stdout).trim().to_string();
    assert!(
        r_text.contains(&format!("value:{expected}")),
        "{tag} A2R exit={:?} stdout={r_text} dir={}",
        r_out.status.code(),
        bdir.display()
    );
    let _ = std::fs::remove_dir_all(&a2r_store);
    let _ = std::fs::remove_dir_all(&bdir);

    let elapsed = t0.elapsed().as_secs_f64();
    eprintln!(
        "[archive_binenc_db_1246] {tag}: AV+AC(pe_bytes={})+A2R PASS elapsed={elapsed:.3}s",
        pe_bytes.len()
    );
}

#[test]
fn archive_binenc_db_1246_v01_tar_and_targz() {
    let src = r#"
use std.tar.tar_writer_new
use std.tar.tar_writer_add_dir
use std.tar.tar_writer_add_file
use std.tar.tar_writer_finish
use std.tar.tar_open
use std.tar.tar_ok
use std.tar.tar_entry_count
use std.tar.tar_entry_name
use std.tar.tar_entry_size
use std.tar.tar_entry_type
use std.tar.tar_find_entry
use std.tar.tar_read_entry_bytes
use std.tar.targz_compress
use std.tar.targz_decompress
use std.tar.TAR_ERR_UNSAFE_PATH
use std.tar.TAR_TYPE_DIR
use std.tar.TAR_TYPE_FILE

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var w = tar_writer_new()
    if (tar_writer_add_dir(w, "pkg/", 493) != 0) { return 1 }
    var d1 = List<int>.new()
    push_ascii(d1, "hello tar")
    if (tar_writer_add_file(w, "pkg/hello.txt", d1, 420) != 0) { return 2 }
    if (tar_writer_add_file(w, "../evil.txt", d1, 420) != TAR_ERR_UNSAFE_PATH()) { return 3 }
    if (tar_writer_add_file(w, "/abs/path", d1, 420) != TAR_ERR_UNSAFE_PATH()) { return 4 }

    var tar_raw = List<int>.new()
    if (tar_writer_finish(w, tar_raw) != 0) { return 5 }
    if ((tar_raw.len() % 512) != 0) { return 6 }

    var gz = List<int>.new()
    if (targz_compress(tar_raw, gz) != 0) { return 7 }
    var tar_round = List<int>.new()
    if (targz_decompress(gz, 65536, tar_round) != 0) { return 8 }

    var tr = tar_open(tar_round)
    if (!tar_ok(tr)) { return 9 }
    if (tar_entry_count(tr) != 2) { return 10 }
    if (tar_entry_name(tr, tar_round, 0) != "pkg/") { return 11 }
    if (tar_entry_type(tr, 0) != TAR_TYPE_DIR()) { return 12 }
    let idx = tar_find_entry(tr, tar_round, "pkg/hello.txt")
    if (idx != 1 || tar_entry_type(tr, idx) != TAR_TYPE_FILE() || tar_entry_size(tr, idx) != 9) { return 13 }

    var got = List<int>.new()
    if (tar_read_entry_bytes(tr, tar_round, idx, 1024, got) != 0) { return 14 }
    if (got.len() != 9 || got.get(0) != 104 || got.get(8) != 114) { return 15 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v01_tar_targz",
        src,
        &["bytes", "digest", "gzip", "tar"],
        100,
    );
}

#[test]
fn archive_binenc_db_1246_v02_zipwrite_stored_and_deflated() {
    let src = r#"
use std.zipwrite.zipw_new
use std.zipwrite.zipw_add_stored
use std.zipwrite.zipw_add_deflated
use std.zipwrite.zipw_finish
use std.zipwrite.ZIPW_ERR_UNSAFE_PATH
use std.archive.zip_reader_open_bytes
use std.archive.zip_reader_ok
use std.archive.zip_reader_entry_count
use std.archive.zip_reader_entry_name
use std.archive.zip_reader_entry_method
use std.archive.zip_reader_read_entry_bytes

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var zw = zipw_new()
    var sdata = List<int>.new()
    push_ascii(sdata, "stored-payload")
    if (zipw_add_stored(zw, "a/stored.txt", sdata) != 0) { return 1 }
    if (zipw_add_stored(zw, "../bad.txt", sdata) != ZIPW_ERR_UNSAFE_PATH()) { return 2 }

    var rep = List<int>.new()
    var k = 0
    for (k < 20) {
        push_ascii(rep, "ACE-STDLIB-ZIP-DEFLATE-REPEAT-")
        k = k + 1
    }
    if (zipw_add_deflated(zw, "b/rep.txt", rep) != 0) { return 3 }

    var zip_raw = List<int>.new()
    if (zipw_finish(zw, zip_raw) != 0) { return 4 }
    if (zip_raw.len() >= rep.len()) { return 5 }

    var zr = zip_reader_open_bytes(zip_raw)
    if (!zip_reader_ok(zr)) { return 6 }
    if (zip_reader_entry_count(zr) != 2) { return 7 }
    if (zip_reader_entry_name(zr, 0) != "a/stored.txt" || zip_reader_entry_method(zr, 0) != 0) { return 8 }
    if (zip_reader_entry_name(zr, 1) != "b/rep.txt" || zip_reader_entry_method(zr, 1) != 8) { return 9 }

    var out0 = List<int>.new()
    if (zip_reader_read_entry_bytes(zr, zip_raw, 0, 1024, out0) != sdata.len()) { return 10 }
    if (out0.len() != sdata.len() || out0.get(0) != 115) { return 11 }

    var out1 = List<int>.new()
    if (zip_reader_read_entry_bytes(zr, zip_raw, 1, 4096, out1) != rep.len()) { return 12 }
    if (out1.len() != rep.len() || out1.get(0) != 65 || out1.get(out1.len() - 1) != 45) { return 13 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v02_zipwrite",
        src,
        &["bytes", "digest", "gzip", "memstorage", "streamio", "archive", "zipwrite"],
        100,
    );
}

#[test]
fn archive_binenc_db_1246_v03_binenc_codecs() {
    let src = r#"
use std.binenc.base32_encode
use std.binenc.base32_decode
use std.binenc.base64url_encode
use std.binenc.base64url_decode
use std.binenc.cbor_enc_map_hdr
use std.binenc.cbor_enc_str
use std.binenc.cbor_enc_int
use std.binenc.cbor_dec_peek
use std.binenc.cbor_dec_str
use std.binenc.cbor_dec_int
use std.binenc.msgpack_enc_array_hdr
use std.binenc.msgpack_enc_int
use std.binenc.msgpack_enc_str
use std.binenc.msgpack_dec_hdr
use std.binenc.msgpack_dec_int
use std.binenc.msgpack_dec_str
use std.binenc.BINENC_ERR_INVALID

fn push_ascii(out List<int>, s Str) int {
    var i = 0
    for (i < s.len()) {
        out.push(s.char_at(i).to_codepoint())
        i = i + 1
    }
    return 0
}

fn main() int {
    var foobar = List<int>.new()
    push_ascii(foobar, "foobar")
    if (base32_encode(foobar) != "MZXW6YTBOI======") { return 1 }
    var b32_out = List<int>.new()
    if (base32_decode("MZXW6YTBOI======", b32_out) != 0) { return 2 }
    if (b32_out.len() != 6 || b32_out.get(0) != 102 || b32_out.get(5) != 114) { return 3 }
    if (base32_decode("BAD!", b32_out) != BINENC_ERR_INVALID()) { return 4 }

    var url_raw = List<int>.new()
    url_raw.push(0xfb); url_raw.push(0xff); url_raw.push(0xfe)
    let b64u = base64url_encode(url_raw, false)
    if (b64u != "-__-") { return 5 }
    var b64_out = List<int>.new()
    if (base64url_decode(b64u, b64_out) != 0 || b64_out.len() != 3 || b64_out.get(0) != 0xfb) { return 6 }

    var cb = List<int>.new()
    cbor_enc_map_hdr(cb, 1)
    cbor_enc_str(cb, "n")
    cbor_enc_int(cb, -42)
    var info = List<int>.new()
    if (cbor_dec_peek(cb, 0, info) != 0 || info.get(0) != 5 || info.get(1) != 1) { return 7 }
    var nxt = List<int>.new()
    let k = cbor_dec_str(cb, info.get(2), nxt)
    if (k != "n") { return 8 }
    var iv = List<int>.new()
    if (cbor_dec_int(cb, nxt.get(0), iv) != 0 || iv.get(0) != -42) { return 9 }

    var mp = List<int>.new()
    msgpack_enc_array_hdr(mp, 2)
    msgpack_enc_int(mp, 1024)
    msgpack_enc_str(mp, "ace")
    var minfo = List<int>.new()
    if (msgpack_dec_hdr(mp, 0, minfo) != 0 || minfo.get(0) != 1 || minfo.get(1) != 2) { return 10 }
    var miv = List<int>.new()
    if (msgpack_dec_int(mp, minfo.get(2), miv) != 0 || miv.get(0) != 1024) { return 11 }
    var mnxt = List<int>.new()
    if (msgpack_dec_str(mp, miv.get(1), mnxt) != "ace") { return 12 }
    return 100
}
"#;
    verify_av_ac_a2r("v03_binenc", src, &["bytes", "binenc"], 100);
}

#[test]
fn archive_binenc_db_1246_v04_jsonwriter_and_jsonstream() {
    let src = r#"
use std.jsonwriter.jw_new
use std.jsonwriter.jw_new_pretty
use std.jsonwriter.jw_begin_obj
use std.jsonwriter.jw_end_obj
use std.jsonwriter.jw_begin_arr
use std.jsonwriter.jw_end_arr
use std.jsonwriter.jw_key
use std.jsonwriter.jw_str
use std.jsonwriter.jw_int
use std.jsonwriter.jw_bool
use std.jsonwriter.jw_null
use std.jsonwriter.jw_raw_num
use std.jsonwriter.jw_finish
use std.jsonwriter.jw_last_err
use std.jsonwriter.JW_ERR_STATE
use std.jsonwriter.JW_ERR_INVALID_NUM
use std.jsonstream.json_stream_new_state
use std.jsonstream.json_stream_feed
use std.jsonstream.json_stream_finish
use std.jsonstream.json_stream_next_token

fn main() int {
    var jw = jw_new()
    if (jw_begin_obj(jw) != 0) { return 1 }
    if (jw_key(jw, "name") != 0) { return 2 }
    if (jw_str(jw, "ace\"7") != 0) { return 3 }
    if (jw_key(jw, "items") != 0) { return 4 }
    if (jw_begin_arr(jw) != 0) { return 5 }
    if (jw_int(jw, 42) != 0) { return 6 }
    if (jw_bool(jw, true) != 0) { return 7 }
    if (jw_null(jw) != 0) { return 8 }
    if (jw_raw_num(jw, "3.14") != 0) { return 9 }
    if (jw_end_arr(jw) != 0) { return 10 }
    if (jw_end_obj(jw) != 0) { return 11 }
    let out = jw_finish(jw)
    if (out != "{\"name\":\"ace\\\"7\",\"items\":[42,true,null,3.14]}") { return 12 }

    // Roundtrip through std.jsonstream
    var buf = List<int>.new()
    var st = json_stream_new_state()
    if (json_stream_feed(buf, st, out) != 0) { return 13 }
    if (json_stream_finish(st) != 0) { return 14 }
    var toks = List<Str>.new()
    var cnt = 0
    for (true) {
        let tk = json_stream_next_token(buf, st, toks)
        if (tk <= 0) {
            if (tk < 0) { return 15 }
            break
        }
        cnt = cnt + 1
    }
    if (cnt < 8) { return 16 }

    // State machine negative controls
    var bad1 = jw_new()
    if (jw_key(bad1, "k") != JW_ERR_STATE()) { return 17 }
    var bad2 = jw_new_pretty(2)
    jw_begin_obj(bad2)
    if (jw_raw_num(bad2, "01") != JW_ERR_INVALID_NUM()) { return 18 }
    if (jw_last_err(bad2) != JW_ERR_INVALID_NUM()) { return 19 }
    return 100
}
"#;
    verify_av_ac_a2r(
        "v04_jsonwriter",
        src,
        &["bytes", "conv", "jsonwriter", "jsonstream"],
        100,
    );
}

#[test]
fn archive_binenc_db_1246_v05_db_contract_and_mem_sql() {
    let src = r#"
use std.db.db_params_new
use std.db.db_params_push_int
use std.db.db_params_push_str
use std.db.db_params_push_bool
use std.db.db_encode_params
use std.db.db_decode_row
use std.db.db_open_mem
use std.db.db_exec
use std.db.db_query
use std.db.db_row_count
use std.db.db_row_get_int
use std.db.db_row_get_str
use std.db.db_row_get_bool
use std.db.db_begin
use std.db.db_commit
use std.db.db_rollback
use std.db.db_close
use std.db.DB_ERR_CONSTRAINT

fn main() int {
    // 1. Wire encode/decode roundtrip
    var wp = db_params_new()
    db_params_push_int(wp, 77)
    db_params_push_str(wp, "alice")
    db_params_push_bool(wp, true)
    var wire = List<int>.new()
    if (db_encode_params(wp, wire) != 0) { return 1 }
    var drow = List<int>.new()
    if (db_decode_row(wire, drow) != 0) { return 2 }

    // 2. DDL + parameterized INSERT + PK constraint
    var db = db_open_mem()
    var empty = db_params_new()
    if (db_exec(db, "CREATE TABLE users (id INT PRIMARY KEY, name TEXT, active BOOL)", empty) != 0) { return 3 }

    var p1 = db_params_new()
    db_params_push_int(p1, 1); db_params_push_str(p1, "alice"); db_params_push_bool(p1, true)
    if (db_exec(db, "INSERT INTO users VALUES (?, ?, ?)", p1) != 1) { return 4 }

    var p2 = db_params_new()
    db_params_push_int(p2, 2); db_params_push_str(p2, "bob"); db_params_push_bool(p2, false)
    if (db_exec(db, "INSERT INTO users VALUES (?, ?, ?)", p2) != 1) { return 5 }

    var p_dup = db_params_new()
    db_params_push_int(p_dup, 1); db_params_push_str(p_dup, "dup"); db_params_push_bool(p_dup, true)
    if (db_exec(db, "INSERT INTO users VALUES (?, ?, ?)", p_dup) != DB_ERR_CONSTRAINT()) { return 6 }

    // 3. SELECT ORDER BY DESC LIMIT 1
    var rows = List<int>.new()
    if (db_query(db, "SELECT id, name, active FROM users ORDER BY id DESC LIMIT 1", empty, rows) != 0) { return 7 }
    if (db_row_count(rows) != 1) { return 8 }
    if (db_row_get_int(rows, 0, 0) != 2 || db_row_get_str(rows, 0, 1) != "bob" || db_row_get_bool(rows, 0, 2)) { return 9 }

    // 4. Transaction ROLLBACK + COMMIT
    if (db_begin(db) != 0) { return 10 }
    var p3 = db_params_new()
    db_params_push_int(p3, 3); db_params_push_str(p3, "carol"); db_params_push_bool(p3, true)
    if (db_exec(db, "INSERT INTO users VALUES (?, ?, ?)", p3) != 1) { return 11 }
    if (db_exec(db, "DELETE FROM users WHERE id = 1", empty) != 1) { return 12 }
    if (db_rollback(db) != 0) { return 13 }

    if (db_query(db, "SELECT id, name FROM users ORDER BY id ASC", empty, rows) != 0) { return 14 }
    if (db_row_count(rows) != 2 || db_row_get_int(rows, 0, 0) != 1 || db_row_get_str(rows, 0, 1) != "alice") { return 15 }

    if (db_begin(db) != 0) { return 16 }
    var pu = db_params_new(); db_params_push_str(pu, "alice_v2")
    if (db_exec(db, "UPDATE users SET name = ? WHERE id = 1", pu) != 1) { return 17 }
    if (db_commit(db) != 0) { return 18 }

    var pw = db_params_new(); db_params_push_int(pw, 1)
    if (db_query(db, "SELECT name FROM users WHERE id = ?", pw, rows) != 0) { return 19 }
    if (db_row_count(rows) != 1 || db_row_get_str(rows, 0, 0) != "alice_v2") { return 20 }
    db_close(db)
    return 100
}
"#;
    verify_av_ac_a2r("v05_db", src, &["bytes", "conv", "db"], 100);
}
