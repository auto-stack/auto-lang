//! PLAN-1188（V-02 / V-03 / T-05）：嵌套多文件工程经公开 `transpile_package_rust`
//! 走普通语言包车道生成完整 Rust 工程，干净目录冷构建并运行，实测值与业务预期对拍：
//! 1. 两层嵌套目录、同叶不同目录（`tools.registry` / `relay.registry`）、空 `mod.at`、
//!    纯重导出 `mod.at`、`use super.*`、`use mod: A, B` 与经重导出的限定调用；
//! 2. 反引号 FStr（内置双引号、`\n`、`` \` ``、`\$`、`${expr}` 内嵌引号）与 `f"..."`；
//! 3. `pub enum` 多载荷 `str` 变体 + `is` 空格/逗号解构；
//! 4. `pub type` 含 `str` / `?str` / `List<str>` 字段 + `mut fn` 可变状态写回；
//! 5. 输入序无关确定性，及对应非法邻居（私有重导出、环、歧义、越层 `super`、畸形反引号 FStr、
//!    只读方法改写字段）具名拒绝。

use auto_lang_ace_host::rust_transpile::transpile_package_rust;

fn nested_v03_modules() -> Vec<(String, String)> {
    vec![
        (
            "errors".into(),
            r#"pub enum ApiError {
    Http str
    Api(uint, str, bool)
}

pub fn fmt_err(e ApiError) str {
    is e {
        ApiError.Http(msg) -> return f"Http: $msg",
        ApiError.Api(code msg retry) -> return `{"code":${code},"msg":"${msg}","tick":"\`","usd":"\$1"}`
    }
    return "unknown"
}
"#
            .into(),
        ),
        // 空目录入口（`runtime/mod.at` 0 字节）
        ("runtime".into(), String::new()),
        (
            "runtime.agent".into(),
            r#"use super.errors: ApiError, fmt_err

pub type AgentState {
    label str
    note ?str
    items List<str>
    turns int

    mut fn record(entry str, maybe_note ?str) void {
        self.label = entry.clone()
        self.note = maybe_note
        self.items.push(entry.clone())
        self.turns = self.turns + 1
    }

    fn summary() str {
        let joined = self.items.join(",")
        return `{"label":"${self.label}","turns":${self.turns},"items":"${joined}"}`
    }
}

pub fn run_agent() str {
    var st = AgentState { label: "init", note: None, items: List<str>.new(), turns: 0 }
    st.record("a", Some("first"))
    st.record("b", None)
    let err_json = fmt_err(ApiError.Api(429, "rate", true))
    return `${st.summary()}|${err_json}`
}
"#
            .into(),
        ),
        // 纯重导出目录入口（`relay/mod.at`）
        (
            "relay".into(),
            "pub use super.flow.GateType\npub use super.flow.gate_code\n".into(),
        ),
        (
            "relay.flow".into(),
            r#"pub enum GateType {
    Open
    Closed str
}

pub fn gate_code(g GateType) int {
    is g {
        GateType.Open -> return 10,
        GateType.Closed(reason) -> return reason.len()
    }
    return 0
}
"#
            .into(),
        ),
        // 同叶不同目录：tools.registry 与 relay.registry 互不遮蔽
        ("tools.registry".into(), "pub fn tool_weight() int { return 3 }\n".into()),
        ("relay.registry".into(), "pub fn relay_weight() int { return 7 }\n".into()),
        ("tools".into(), String::new()),
        (
            "tools.bash".into(),
            r#"use super.errors: ApiError, fmt_err

pub fn run_bash() str {
    return fmt_err(ApiError.Http("ok"))
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use relay: GateType, gate_code
use relay.registry: relay_weight
use tools.registry: tool_weight
use tools.bash: run_bash
use runtime.agent: run_agent

fn main() int {
    let agent_out = run_agent()
    let bash_out = run_bash()
    let g1 = gate_code(GateType.Open)
    let g2 = gate_code(GateType.Closed("halt"))
    let w = tool_weight() + relay_weight()
    print(agent_out)
    print(bash_out)
    return g1 + g2 + w
}
"#
            .into(),
        ),
    ]
}

#[test]
fn p1188_nested_v02_v03_package_emits_order_independent_fileset() {
    let modules = nested_v03_modules();
    let fileset = transpile_package_rust(&modules, "main").expect("nested v03 package transpiles");

    // 反转模块传入序：生成的文件集必须逐字节一致（V-02 序无关判据，零 rustc 子进程）。
    let mut reversed = modules.clone();
    reversed.reverse();
    let again = transpile_package_rust(&reversed, "main").expect("reversed order transpiles");
    assert_eq!(
        fileset.files, again.files,
        "generated Rust file set must be independent of module input order"
    );
    assert_eq!(
        fileset.manifest, again.manifest,
        "manifest identity must be independent of module input order"
    );
    let names: Vec<&str> = fileset.files.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"main.rs"), "missing main.rs: {names:?}");
    assert!(
        names.contains(&"generated.rs"),
        "missing generated.rs: {names:?}"
    );
    assert!(
        names.contains(&"a2x_runtime.rs"),
        "missing a2x_runtime.rs: {names:?}"
    );
    let generated = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .map(|f| f.text.as_str())
        .unwrap_or("");
    assert!(
        generated.contains("fn fn_main("),
        "expected lowered fn_main in generated.rs"
    );
}

#[test]
#[ignore = "explicit rustc cold-build integration lane (PLAN-1188 V-02/V-03)"]
fn p1188_nested_v02_v03_package_cold_builds_runs_and_is_order_independent() {
    let modules = nested_v03_modules();
    let fileset = transpile_package_rust(&modules, "main").expect("nested v03 package transpiles");

    // 干净目录写盘并冷构建、运行（显式 rustc 集成车道，dev 配置，单测 <=10s）。
    let dir = std::env::temp_dir().join(format!(
        "p1188-a2r-nested-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("clean dir");
    for file in &fileset.files {
        let path = dir.join(&file.name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(&path, &file.text).expect("write file");
    }

    let exe = dir.join("nested_app.exe");
    let build = std::process::Command::new("rustc")
        .args(["--edition", "2021"])
        .arg(dir.join("main.rs"))
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("rustc");
    assert!(
        build.status.success(),
        "nested A2R Rust project must cold-build:\n{}\n--- generated.rs ---\n{}",
        String::from_utf8_lossy(&build.stderr),
        fileset
            .files
            .iter()
            .find(|f| f.name == "generated.rs")
            .map(|f| f.text.as_str())
            .unwrap_or("")
    );

    let run = std::process::Command::new(&exe).output().expect("run");
    assert!(
        run.status.success(),
        "generated binary failed: stderr={}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout).to_string();

    // 验证全部业务值：
    // 1. mut fn 两次写回 label="b", turns=2, items=["a","b"] -> joined="a,b"
    // 2. pub enum 多载荷 Api(429, "rate", true) + 空格解构 + 反引号 FStr 转义 ` 和 $
    // 3. f"Http: $msg" -> "Http: ok"
    // 4. g1(10) + g2("halt".len()=4) + tools.registry(3) + relay.registry(7) = 24
    assert!(
        stdout.contains(
            r#"{"label":"b","turns":2,"items":"a,b"}|{"code":429,"msg":"rate","tick":"`","usd":"$1"}"#
        ),
        "expected mut fn + enum + backtick FStr output, got: {stdout:?}"
    );
    assert!(
        stdout.contains("Http: ok"),
        "expected f-string Http output, got: {stdout:?}"
    );
    assert!(
        stdout.contains("value:24"),
        "expected cross-module + reexport + same-leaf weight sum 24, got: {stdout:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn p1188_nested_v02_v03_negative_controls_refuse_named() {
    // 1. 私有重导出拒绝
    let err = transpile_package_rust(
        &[
            ("relay.flow".into(), "fn secret() int { return 1 }\n".into()),
            ("relay".into(), "pub use super.flow.secret\n".into()),
            (
                "main".into(),
                "use relay\nfn main() int { return relay.secret() }\n".into(),
            ),
        ],
        "main",
    )
    .expect_err("private reexport must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.module-reexport-private"), "{err:?}");

    // 2. 循环依赖拒绝
    let err = transpile_package_rust(
        &[
            (
                "a".into(),
                "use b.fb\npub fn fa() int { return fb() }\n".into(),
            ),
            (
                "b".into(),
                "use a.fa\npub fn fb() int { return fa() }\n".into(),
            ),
            (
                "main".into(),
                "use a.fa\nfn main() int { return fa() }\n".into(),
            ),
        ],
        "main",
    )
    .expect_err("cycle must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.module-cycle"), "{err:?}");

    // 3. 歧义模块路径拒绝
    let err = transpile_package_rust(
        &[
            (
                "tools".into(),
                "pub fn registry() int { return 1 }\n".into(),
            ),
            (
                "tools.registry".into(),
                "pub fn reg() int { return 2 }\n".into(),
            ),
            (
                "main".into(),
                "use tools.registry\nfn main() int { return 0 }\n".into(),
            ),
        ],
        "main",
    )
    .expect_err("ambiguous path must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.module-path-ambiguous"), "{err:?}");

    // 4. 畸形反引号 FStr 拒绝
    let err = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    let s = `unclosed ${x}\n    return 0\n}\n".into(),
        )],
        "main",
    )
    .expect_err("unterminated backtick FStr must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.fstr-syntax"), "{err:?}");

    // 5. 只读方法改写 self 字段拒绝（所有权/可变性负例）
    let err = transpile_package_rust(
        &[(
            "main".into(),
            r#"type Boxed {
    n int
    fn bad_mutate() void {
        self.n = 9
    }
}
fn main() int {
    let b = Boxed { n: 1 }
    b.bad_mutate()
    return b.n
}
"#
            .into(),
        )],
        "main",
    )
    .expect_err("readonly method mutating self must refuse");
    assert_eq!(err.0, "ace.rust/compile", "{err:?}");

    // 6. 重复模块 id 拒绝
    let err = transpile_package_rust(
        &[
            ("util".into(), "pub fn a() int { return 1 }\n".into()),
            ("util".into(), "pub fn b() int { return 2 }\n".into()),
            ("main".into(), "fn main() int { return 0 }\n".into()),
        ],
        "main",
    )
    .expect_err("duplicate module id must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("duplicate module id"), "{err:?}");
}

fn types_ctor_promotion_modules() -> Vec<(String, String)> {
    vec![
        (
            "types".into(),
            r#"pub enum InputContentBlock {
    Text str
    ToolUse(str, str, str)
    ToolResult(str, str, ?bool)
}

pub type InputMessage {
    role str
    content List<InputContentBlock>

    static fn user_text(text str) InputMessage {
        return InputMessage("user", [InputContentBlock.Text(text)])
    }

    static fn tool_result(tool_use_id str, result str) InputMessage {
        return InputMessage("user", [InputContentBlock.ToolResult(tool_use_id, result, None)])
    }
}

pub type OptNote {
    title str
    detail ?str
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use types: InputMessage, InputContentBlock, OptNote

fn make_note(t str, d str) OptNote {
    return OptNote { title: t, detail: Some(d) }
}

fn describe_block(b InputContentBlock) Str {
    is b {
        InputContentBlock.Text(s) -> return s
        InputContentBlock.ToolUse(id, name, input) -> return `${id}:${name}:${input}`
        InputContentBlock.ToolResult(id, res, _) -> return `${id}=${res}`
    }
}

fn main() int {
    var m1 = InputMessage.user_text("hello")
    var m2 = InputMessage.tool_result("tu_1", "ok")
    let note = make_note("n1", "detail")
    let first = describe_block(m1.content.remove(0))
    let second = describe_block(m2.content.remove(0))
    var d_out = "none"
    is note.detail {
        Some(v) -> d_out = v
        None -> {}
    }
    print(`${m1.role}|${first}|${second}|${note.title}:${d_out}`)
    return 0
}
"#
            .into(),
        ),
    ]
}

#[test]
fn p1188_borrowed_str_and_option_promote_in_ctors_and_reject_bad_types() {
    let fileset = transpile_package_rust(&types_ctor_promotion_modules(), "main")
        .expect("borrowed str and Option(str) in constructors must compile cleanly");
    let generated = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .expect("generated.rs");
    assert!(generated.text.contains("user_text"));
    assert!(generated.text.contains("tool_result"));

    // 负控 1：枚举载荷传入 int 代替 str 必须拒 source.type-mismatch
    let err = transpile_package_rust(
        &[
            ("types".into(), "pub enum Block { Text str }\n".into()),
            (
                "main".into(),
                "use types: Block\nfn main() int {\n    let b = Block.Text(42)\n    return 0\n}\n"
                    .into(),
            ),
        ],
        "main",
    )
    .expect_err("int payload for str enum variant must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.type-mismatch"), "{err:?}");

    // 负控 2：同模块位置构造传入 int 代替 str 字段必须拒 source.type-mismatch
    let err = transpile_package_rust(
        &[(
            "main".into(),
            "type Pair { role str }\nfn main() int {\n    let p = Pair(7)\n    return 0\n}\n"
                .into(),
        )],
        "main",
    )
    .expect_err("int arg for str positional field must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.type-mismatch"), "{err:?}");
}

#[test]
#[ignore = "explicit rustc cold-build check for PLAN-1188 Phase 3a"]
fn p1188_borrowed_str_and_option_ctors_cold_build_and_run() {
    let fileset = transpile_package_rust(&types_ctor_promotion_modules(), "main")
        .expect("transpile types_ctor_promotion_modules");
    let dir = std::env::temp_dir().join(format!(
        "p1188-ctor-promote-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let src_dir = dir.join("src");
    std::fs::create_dir_all(&src_dir).expect("mkdir src");
    for f in &fileset.files {
        std::fs::write(src_dir.join(&f.name), &f.text).expect("write");
    }
    let exe = dir.join(if cfg!(windows) { "app.exe" } else { "app" });
    let rustc = std::process::Command::new("rustc")
        .arg("--edition")
        .arg("2021")
        .arg(src_dir.join("main.rs"))
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("run rustc");
    assert!(
        rustc.status.success(),
        "rustc failed:\n{}",
        String::from_utf8_lossy(&rustc.stderr)
    );
    let run = std::process::Command::new(&exe).output().expect("run exe");
    assert!(run.status.success(), "exe failed");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("user|hello|tu_1=ok|n1:detail"),
        "unexpected stdout: {stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
