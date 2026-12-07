//! PLAN-1194（V-01 / T-02）：包级 A2R 按需装配标准库（`std.httpclient` / `std.file` /
//! `std.fs` / `std.path` / `std.digest` / `std.bytes` / `std.env` / `std.time` / `std.json`）
//! 并在隔离两级工程上干净目录 `rustc` 冷构建运行，核对：
//! 1. 明文 TCP 回环 HTTP POST 头/体/状态；
//! 2. 本地临时目录 file/fs/path/walk 与内容；
//! 3. 已知字节 SHA-256 与 Base64；
//! 4. 负控：缺失导入具名拒、错误平台具名拒、仅文件工程不含 `a2x_net_`。

use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use auto_lang_ace_host::rust_transpile::{
    transpile_package_rust, transpile_package_rust_with_context, AceRustFileSet,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;

fn write_and_build_exe(tag: &str, fileset: &AceRustFileSet) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "p1194-a2r-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir).expect("mkdir src");
    for f in &fileset.files {
        std::fs::write(src_dir.join(&f.name), &f.text).expect("write generated");
    }
    let exe = dir.join(if cfg!(windows) { "app.exe" } else { "app" });
    let mut rustc = Command::new("rustc");
    rustc
        .arg("--edition")
        .arg("2021")
        .arg(src_dir.join("main.rs"))
        .arg("-o")
        .arg(&exe);
    let out = ace_core::link::run_contained_output(&mut rustc).expect("invoke rustc");
    assert!(
        out.status.success(),
        "rustc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (dir, exe)
}

#[test]
fn p1194_v01_file_only_project_has_zero_net_imports_and_runs_fs_digest_bytes() {
    let modules = vec![
        ("tools".into(), String::new()),
        (
            "tools.io_probe".into(),
            r#"use std.file.write_text
use std.file.read_text
use std.path.join
use std.fs.fs_walk
use std.fs.fs_walk_count
use std.digest.sha256_hex
use std.bytes.to_base64

pub fn run_probe(root Str) Str {
    let f = join(root.clone(), "hello.txt")
    write_text(f.clone(), "abc")
    let content = read_text(f)
    let walk = fs_walk(root, 4, 32)
    let cnt = fs_walk_count(walk)
    let h = sha256_hex(content.clone())
    let b64 = to_base64(content)
    return `${cnt}|${h}|${b64}`
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use tools.io_probe.run_probe
use std.env.get

fn main() int {
    let root = get("P1194_PROBE_DIR")
    let res = run_probe(root)
    print(res)
    return 0
}
"#
            .into(),
        ),
    ];
    let fileset = transpile_package_rust(&modules, "main").expect("file-only package transpiles");
    let runtime = fileset
        .files
        .iter()
        .find(|f| f.name == "a2x_runtime.rs")
        .expect("a2x_runtime.rs");
    let generated = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .expect("generated.rs");
    assert!(
        !generated.text.contains("a2x_net_") && !runtime.text.contains("a2x_net_tcp_connect(")
            || !generated.text.contains("a2x_net_"),
        "file-only project must not emit network calls in generated.rs"
    );
    assert!(
        !generated.text.contains("a2x_net_"),
        "file-only generated.rs must contain zero a2x_net_ calls"
    );

    let (dir, exe) = write_and_build_exe("file-only", &fileset);
    let probe_dir = dir.join("probe_fs");
    std::fs::create_dir_all(&probe_dir).expect("mkdir probe_fs");
    let run = Command::new(&exe)
        .env("P1194_PROBE_DIR", &probe_dir)
        .output()
        .expect("run file-only exe");
    assert!(
        run.status.success(),
        "exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    // sha256("abc") = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
    // base64("abc") = YWJj
    assert!(
        stdout.contains("1|ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad|YWJj"),
        "unexpected stdout: {stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn p1194_v01_http_post_loopback_cold_builds_and_runs() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();

    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut req_bytes = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = stream.read(&mut buf).expect("read req");
            if n == 0 {
                break;
            }
            req_bytes.extend_from_slice(&buf[..n]);
            let s = String::from_utf8_lossy(&req_bytes);
            if let Some(hdr_end) = s.find("\r\n\r\n") {
                if s[hdr_end + 4..].len() >= 11 {
                    break;
                }
            }
        }
        let req_text = String::from_utf8_lossy(&req_bytes).to_string();
        let resp = "HTTP/1.1 201 Created\r\nContent-Length: 7\r\nConnection: close\r\n\r\nok-post";
        stream.write_all(resp.as_bytes()).expect("write resp");
        stream.flush().ok();
        req_text
    });

    let modules = vec![
        ("net".into(), String::new()),
        (
            "net.client".into(),
            r#"use std.httpclient.http_request
use std.httpclient.http_req_header
use std.httpclient.http_req_body_text
use std.httpclient.http_send
use std.httpclient.http_body_read_text
use std.httpclient.http_body_close

pub fn post_json(url Str, payload Str) Str {
    let r0 = http_request("POST", url)
    let r1 = http_req_header(r0, "X-Test", "p1194")
    let r2 = http_req_body_text(r1, payload)
    let resp = http_send(r2)
    let body = http_body_read_text(resp.body_handle, 4096)
    http_body_close(resp.body_handle)
    return `${resp.status}|${body.text}`
}
"#
            .into(),
        ),
        (
            "main".into(),
            format!(
                r#"use net.client.post_json

fn main() int {{
    let out = post_json("http://127.0.0.1:{port}/api/test", "{{\"hello\":1}}")
    print(out)
    return 0
}}
"#
            ),
        ),
    ];

    let fileset = transpile_package_rust(&modules, "main").expect("http package transpiles");
    let (dir, exe) = write_and_build_exe("http-post", &fileset);
    let run = Command::new(&exe).output().expect("run http exe");
    assert!(
        run.status.success(),
        "http exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("201|ok-post"),
        "unexpected stdout: {stdout:?}"
    );

    let req_text = server.join().expect("server thread");
    assert!(
        req_text.starts_with("POST /api/test HTTP/1.1"),
        "{req_text:?}"
    );
    assert!(
        req_text.to_ascii_lowercase().contains("x-test: p1194"),
        "{req_text:?}"
    );
    assert!(req_text.contains("{\"hello\":1}"), "{req_text:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn p1194_v01_negative_controls_missing_import_and_wrong_platform() {
    // 1. Missing std module import -> named reject
    let missing_mod = vec![(
        "main".into(),
        "use std.nonexistent.foo\nfn main() int { return foo() }\n".into(),
    )];
    let err = transpile_package_rust(&missing_mod, "main").unwrap_err();
    assert_eq!(err.0, "ace.rust/compile");
    assert!(
        err.1.contains("source.module-missing") || err.1.contains("nonexistent"),
        "{err:?}"
    );

    // 2. Wrong platform (TargetOs::Macos when std.file only has Windows/Linux #in arms) -> named reject
    let sys_mod = vec![(
        "main".into(),
        "use std.file.exists\nfn main() int { if exists(\".\") { return 1 }\n return 0 }\n".into(),
    )];
    let bad_ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Macos);
    let err_plat = transpile_package_rust_with_context(&sys_mod, "main", &bad_ctx).unwrap_err();
    assert_eq!(err_plat.0, "ace.rust/compile", "{err_plat:?}");
}

#[test]
fn p1194_v02_shared_map_str_str_cross_module_cold_builds_and_rejects_bad_types() {
    let modules = vec![
        ("tools".into(), String::new()),
        (
            "settings".into(),
            r#"pub type Settings {
    vars Map<str, str>

    static fn empty() Settings {
        return Settings { vars: Map.new() }
    }
}

pub fn build_settings() Settings {
    var s = Settings.empty()
    s.vars.insert("API_KEY", "k1")
    s.vars.insert("BASE_URL", "http://localhost")
    s.vars.set("API_KEY", "k2")
    return s
}
"#
            .into(),
        ),
        (
            "tools.registry".into(),
            r#"pub type ToolRegistry {
    defs Map<str, str>

    static fn new() ToolRegistry {
        return ToolRegistry { defs: Map.new() }
    }

    mut fn register(name str, def str) void {
        self.defs.set(name, def)
    }

    fn has_tool(name str) bool {
        return self.defs.contains(name)
    }

    fn get_or_empty(name str) Str {
        return self.defs.get_or(name, "")
    }
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use settings.build_settings
use tools.registry.ToolRegistry

fn main() int {
    let s = build_settings()
    var r1 = ToolRegistry.new()
    var r2 = ToolRegistry.new()
    r1.register("Bash", "run")
    r1.register("Read", "cat")
    r2.register("Bash", "other")
    let removed = r1.defs.remove("Read")
    let missing_ok = is r1.defs.get("Missing") {
        Some(_) -> false,
        None -> true
    }
    let keys = s.vars.keys()
    let k0 = keys.get(0).clone()
    let k1 = keys.get(1).clone()
    let v_api = s.vars.get_or("API_KEY", "none")
    let v_r1 = r1.get_or_empty("Bash")
    let v_r2 = r2.get_or_empty("Bash")
    let rm_i = if removed { 1 } else { 0 }
    let miss_i = if missing_ok { 1 } else { 0 }
    print(`${v_api}|${k0},${k1}|${v_r1},${v_r2}|${rm_i}|${miss_i}|${r1.defs.len()}`)
    return 0
}
"#
            .into(),
        ),
    ];

    let fileset = transpile_package_rust(&modules, "main").expect("V-02 Map<str,str> transpiles");
    let (dir, exe) = write_and_build_exe("v02-map", &fileset);
    let run = Command::new(&exe).output().expect("run v02 exe");
    assert!(
        run.status.success(),
        "v02 exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("k2|API_KEY,BASE_URL|run,other|1|1|1"),
        "unexpected v02 stdout: {stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    // Negative control 1: bad value type (int passed to Map<str, str>.set) -> named reject
    let bad_val = vec![(
        "main".into(),
        "fn main() int {\n    var m Map<str, str> = Map.new()\n    m.set(\"k\", 42)\n    return 0\n}\n".into(),
    )];
    let err_val = transpile_package_rust(&bad_val, "main").unwrap_err();
    assert_eq!(err_val.0, "ace.rust/compile", "{err_val:?}");

    // Negative control 2: non-string key (Map<int, str>) -> named reject source.map-key-type
    let bad_key = vec![(
        "main".into(),
        "fn main() int {\n    var m Map<int, str> = Map.new()\n    return 0\n}\n".into(),
    )];
    let err_key = transpile_package_rust(&bad_key, "main").unwrap_err();
    assert_eq!(err_key.0, "ace.rust/compile", "{err_key:?}");
    assert!(err_key.1.contains("source.map-key-type"), "{err_key:?}");
}

#[test]
fn p1194_v03_json_and_fs_compat_cold_builds_and_runs() {
    let probe_dir = std::env::temp_dir().join(format!("p1194-v03-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&probe_dir);
    std::fs::create_dir_all(&probe_dir).expect("mkdir probe_dir");
    std::fs::write(probe_dir.join("note.txt"), b"hello utf8 text\n").expect("write note.txt");
    std::fs::write(probe_dir.join("bin.dat"), b"ELF\x00\x01\x02").expect("write bin.dat");

    let modules = vec![(
        "main".into(),
        r#"use std.json
use std.fs.mkdir_all
use std.fs.list_dir
use std.fs.is_binary
use std.fs.fs_walk
use std.fs.fs_walk_count
use std.fs.fs_dir_open
use std.env.get as env_get

fn main() int {
    let root = env_get("P1194_V03_DIR")
    let nested = root.clone() + "/sub/deep"
    let mk = mkdir_all(nested.clone())
    let names = list_dir(root.clone())
    let walk = fs_walk(root.clone(), 4, 32)
    let wcnt = fs_walk_count(walk)
    let bad_dir = fs_dir_open(root.clone() + "/no_such_dir")
    let bad_ok = if bad_dir.ok { 1 } else { 0 }
    let txt_bin = if is_binary(root.clone() + "/note.txt") { 1 } else { 0 }
    let dat_bin = if is_binary(root + "/bin.dat") { 1 } else { 0 }

    let raw = "{\"model\":\"auto-1\",\"tokens\":5000000000,\"extra\":null}"
    let parsed = json.parse(raw)
    var j_out = ""
    is parsed {
        Some(v) -> {
            let model = v.get_str("model")
            let tok = v.get_i64("tokens")
            let ser = v.to_string()
            var is_n = 0
            let ex = v.get("extra")
            is ex {
                Some(ev) -> {
                    if ev.is_null() { is_n = 1 }
                }
                None -> {}
            }
            var miss_n = 0
            let ms = v.get("missing")
            is ms {
                Some(_) -> {}
                None -> { miss_n = 1 }
            }
            j_out = `${model}|${tok}|${is_n}|${miss_n}|${ser.len()}`
        }
        None -> { j_out = "parse-err" }
    }
    let bad_j = json.parse("{\"broken\":")
    var bad_j_none = 0
    is bad_j {
        Some(_) -> {}
        None -> { bad_j_none = 1 }
    }

    print(`${mk}|${names.len()}|${wcnt}|${bad_ok}|${txt_bin}|${dat_bin}|${j_out}|${bad_j_none}`)
    return 0
}
"#
        .into(),
    )];

    let fileset = transpile_package_rust(&modules, "main").expect("V-03 transpiles");
    let (dir, exe) = write_and_build_exe("v03-json-fs", &fileset);
    let run = Command::new(&exe)
        .env("P1194_V03_DIR", &probe_dir)
        .output()
        .expect("run v03 exe");
    assert!(
        run.status.success(),
        "v03 exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    // mk=0, names=3 (note.txt, bin.dat, sub), wcnt>=4 (note.txt, bin.dat, sub, sub/deep),
    // bad_ok=0, txt_bin=0, dat_bin=1, model=auto-1, tok=5000000000, is_n=1, miss_n=1, bad_j_none=1
    assert!(
        stdout.contains("0|3|4|0|0|1|auto-1|5000000000|1|1|") && stdout.contains("|1\n"),
        "unexpected v03 stdout: {stdout:?}"
    );
    assert!(probe_dir.join("sub/deep").is_dir());

    let _ = std::fs::remove_dir_all(&probe_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn p1194_v04_extended_map_shapes_cold_builds_and_runs() {
    let modules = vec![
        (
            "schema".into(),
            r#"pub type ToolMeta {
    desc Str
    cost u32
}

pub fn maybe_env(ok bool) ?Map<str, str> {
    if !ok {
        return None
    }
    var m Map<str, str> = Map.new()
    m.set("MODE", "fast")
    return Some(m)
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use schema.ToolMeta
use schema.maybe_env

fn main() int {
    var meta_map Map<str, ToolMeta> = Map.new()
    meta_map.set("bash", ToolMeta { desc: "shell", cost: 3u32 })
    meta_map.set("read", ToolMeta { desc: "file", cost: 1u32 })
    meta_map.set("bash", ToolMeta { desc: "exec", cost: 5u32 })
    var bash_out = ""
    let got_bash = meta_map.get("bash")
    is got_bash {
        Some(tm) -> { bash_out = `${tm.desc}:${tm.cost}` }
        None -> { bash_out = "none" }
    }
    let rm_read = meta_map.remove("read")
    var rm_i = 0
    if rm_read { rm_i = 1 }

    var tags_map Map<str, List<str>> = Map.new()
    var ts List<Str> = List.new()
    ts.push("a")
    ts.push("b")
    tags_map.set("k1", ts.move)
    var tag_len = 0
    let got_tags = tags_map.get("k1")
    is got_tags {
        Some(xs) -> { tag_len = xs.len() }
        None -> {}
    }

    var counts Map<str, u32> = Map.new()
    counts.set("hits", 42u32)
    let c_hits = counts.get_or("hits", 0u32)

    var flags Map<str, bool> = Map.new()
    flags.set("enabled", true)
    let f_en = flags.get_or("enabled", false)
    var f_i = 0
    if f_en { f_i = 1 }

    var env_val = ""
    let opt_m = maybe_env(true)
    is opt_m {
        Some(em) -> { env_val = em.get_or("MODE", "none") }
        None -> { env_val = "none" }
    }
    var miss_env = 0
    let opt_none = maybe_env(false)
    is opt_none {
        Some(_) -> {}
        None -> { miss_env = 1 }
    }

    counts.clear()
    print(`${bash_out}|${rm_i}|${meta_map.len()}|${tag_len}|${c_hits}|${counts.len()}|${f_i}|${env_val}|${miss_env}`)
    return 0
}
"#
            .into(),
        ),
    ];

    let fileset = transpile_package_rust(&modules, "main").expect("V-04 transpiles");
    let (dir, exe) = write_and_build_exe("v04-coder-data", &fileset);
    let run = Command::new(&exe).output().expect("run v04 exe");
    assert!(
        run.status.success(),
        "v04 exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("exec:5|1|1|2|42|0|1|fast|1"),
        "unexpected v04 stdout: {stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn p1194_v02_json_and_map_coexist_with_generic_templates() {
    let modules = vec![
        (
            "settings".into(),
            r#"use std.json: parse

pub type Settings {
    vars Map<str, str>

    static fn from_json(raw str) Settings {
        var vars Map<str, str> = Map.new()
        is parse(raw) {
            Some(v) -> {
                if v.is_object() {
                    vars.insert("MODEL", v.get_str("model"))
                }
            }
            None -> {}
        }
        return Settings { vars: vars }
    }
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use settings.Settings

fn main() int {
    let s = Settings.from_json("{\"model\":\"auto-1\"}")
    print(s.vars.get_or("MODEL", "none"))
    return 0
}
"#
            .into(),
        ),
    ];

    let fileset = transpile_package_rust(&modules, "main")
        .expect("std.json + Map<str, str> must compile cleanly together");
    let (dir, exe) = write_and_build_exe("json-map", &fileset);
    let run = Command::new(&exe).output().expect("run json-map exe");
    assert!(
        run.status.success(),
        "json-map exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("auto-1"), "unexpected stdout: {stdout:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a2x_rust_loop_continue_clone_and_variant_move_cold_build() {
    let modules = vec![(
        "main".into(),
        r#"enum Mode {
    Fast
    Named str
}

type Bag {
    items List<str>
    mode Mode
}

enum Entry {
    Pair(str, str, str)
}

fn take_bag(b Bag) int {
    return b.items.len()
}

fn main() int {
    // 1. for loop with early continue before a later owned Str local (E0425)
    var i int = 0
    var sum int = 0
    for i < 4 {
        let head = `k${i}`
        if i == 1 {
            i = i + 1
            continue
        }
        let later = `${head}_tail`
        if later != "" {
            sum = sum + 1
        }
        i = i + 1
    }

    // 2. Record.clone() with List<Str> and Variant field (E0507)
    var items List<Str> = List<Str>.new()
    let s1 = "a".to(Str)
    items.push(s1.move)
    let bag = Bag(items, Mode.Named("ok".to(Str)))
    let bag_copy_len = take_bag(bag.clone())

    // 3. for loop moving owned Str locals into multi-field variant pushed to List (E0382)
    var entries List<Entry> = List<Entry>.new()
    var j int = 0
    for j < 2 {
        let a = `x${j}`
        let b = `y${j}`
        let c = `z${j}`
        entries.push(Entry.Pair(a, b, c))
        j = j + 1
    }

    print(`${sum}|${bag_copy_len}|${entries.len()}`)
    return 0
}
"#
        .into(),
    )];

    let fileset = transpile_package_rust(&modules, "main").expect("transpile must succeed");
    let (dir, exe) = write_and_build_exe("a2x-loop-clone-move", &fileset);
    let run = Command::new(&exe).output().expect("run exe");
    assert!(
        run.status.success(),
        "exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("3|1|2"), "unexpected stdout: {stdout:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collections_facts_loop_move_then_reinit_survives_nested_break() {
    let modules = vec![(
        "main".into(),
        r#"fn main() int {
    var out List<Str> = List<Str>.new()
    var buf = ""
    var outer int = 0
    var idx int = 0
    for outer < 3 {
        var inner int = 0
        for inner < 40 {
            if idx >= 90 {
                break
            }
            if idx == 45 {
                out.push(buf.move)
                buf = ""
            } else {
                buf = `${buf}x`
            }
            idx = idx + 1
            inner = inner + 1
        }
        outer = outer + 1
    }
    if buf != "" {
        out.push(buf.move)
    }
    print(`${out.len()}|${out.get(0).len()}|${out.get(1).len()}`)
    return 0
}
"#
        .into(),
    )];

    let fileset = transpile_package_rust(&modules, "main").expect("transpile must succeed");
    let (dir, exe) = write_and_build_exe("loop-move-reinit", &fileset);
    let run = Command::new(&exe).output().expect("run exe");
    assert!(
        run.status.success(),
        "exe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("2|45|44"), "unexpected stdout: {stdout:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
