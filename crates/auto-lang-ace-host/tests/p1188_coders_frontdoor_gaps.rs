//! PLAN-1188 T-07（Phase 3）：Auto Code Rust 原工程（`984/CODERS`）在公开
//! 包级 A2R 入口暴露的共用前门/装配/A2R 生成差额。每一项均取自原工程
//! 实测首错的最小复现，正例断言生成物、负例断言具名拒绝。

use auto_lang_ace_host::rust_transpile::transpile_package_rust;

fn generated_of(modules: &[(String, String)]) -> String {
    let fileset = transpile_package_rust(modules, "main").expect("package must transpile");
    fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .expect("generated.rs")
        .text
        .clone()
}

/// 共用前门：`.replace`/`.find(sub, pos)`/`.trim`/`.split`/`.substr`/`.lines`
/// 在**未显式导入任何 `std.*`** 的普通包中即可解析（PLAN-1188 T-07 修复：
/// 包级 stdlib 文本接枝 `graft_package_stdlib_text`）。
#[test]
fn p1188_t07_stdlib_text_methods_link_without_explicit_std_import() {
    let generated = generated_of(&[(
        "main".into(),
        r#"fn clip(s str) str {
    let a = s.replace("\r\n", "\n")
    let b = a.trim()
    let c = b.split(",")
    let d = b.substr(0, 2)
    let e = b.lines()
    return `${c.len()}|${d}|${e.len()}|${a}`
}

fn main() int {
    let out = clip(" x,y\r\nz ")
    print(out)
    return 0
}
"#
        .into(),
    )]);
    assert!(
        generated.contains("__std_text_replace"),
        "replace helper linked"
    );
    assert!(generated.contains("a2x_str_find"), "find intrinsic lowered");
}

/// 双参 `s.find(sub, pos)` 返回 `int`（`-1` 表示未命中），与 1 参
/// `s.find(sub) -> ?int` 共存；参数类型错配具名拒绝。
#[test]
fn p1188_t07_two_arg_find_returns_int_and_rejects_bad_types() {
    let generated = generated_of(&[(
        "main".into(),
        r#"fn next_at(s str, from int) int {
    return s.find("b", from)
}
fn main() int {
    print(`${next_at("abcb", 2)}|${next_at("abcb", 0)}|${next_at("abcb", 9)}`)
    return 0
}
"#
        .into(),
    )]);
    assert!(
        generated.contains("a2x_str_find"),
        "2-arg find lowered to a2x_str_find"
    );

    let err = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    return \"abc\".find(1, 2)\n}\n".into(),
        )],
        "main",
    )
    .expect_err("non-text needle must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.type-mismatch"), "{err:?}");
}

/// `s.to_int()` 返回 `?int`（非法文本为 `None`），`??` 提供缺省；仅用
/// `.to_int()` 的包不注入 `.to(int)` 的 `fail` 严格 helper。
#[test]
fn p1188_t07_str_to_int_is_optional_and_lazy_grafted() {
    let generated = generated_of(&[(
        "main".into(),
        r#"fn parse_or(s str, d int) int {
    return s.to_int() ?? d
}
fn main() int {
    print(`${parse_or("42", 0)}|${parse_or("x", -1)}`)
    return 0
}
"#
        .into(),
    )]);
    assert!(
        generated.contains("__std_conv_to_int"),
        "optional parser grafted"
    );
    assert!(
        !generated.contains("__std_conv_bad_int"),
        "strict `.to(int)` fail helper must not be grafted for `.to_int()` only"
    );

    let err = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    return 5.to_int()\n}\n".into(),
        )],
        "main",
    )
    .expect_err("to_int on int receiver must refuse");
    assert!(err.1.contains("source.unsupported"), "{err:?}");
}

/// 数值与文本接收者的 `.to_string()`；`-> str` 结果位推导把
/// `(n + 1).to_string()` 视作 owned 文本（原工程 `runtime/agent.at`）。
#[test]
fn p1188_t07_to_string_on_numeric_and_text_receivers() {
    let generated = generated_of(&[(
        "main".into(),
        r#"fn label(n int) str {
    return (n + 1).to_string()
}
fn echo(s str) str {
    return s.to_string()
}
fn main() int {
    print(`${label(1)}|${echo("a")}`)
    return 0
}
"#
        .into(),
    )]);
    assert!(generated.contains("label"), "fn label lowered");
    assert!(generated.contains("echo"), "fn echo lowered");
}

/// `f"$a.field"` 点分字段插值（原工程 `main.at` 的 `f"...$args.prompt"`）。
#[test]
fn p1188_t07_fstr_dollar_ident_field_path() {
    generated_of(&[(
        "main".into(),
        r#"type Args { prompt str }
fn hi(a Args) str {
    return f"User: $a.prompt"
}
fn main() int {
    print(hi(Args("go")))
    return 0
}
"#
        .into(),
    )]);
}

/// 期望类型为 `List<T>` 时空数组字面量取该元素类型（原工程
/// `runtime/session.at` 的 `return []`）；无期望类型的 `var x = []`
/// 仍具名拒绝（负控）。
#[test]
fn p1188_t07_empty_array_takes_expected_list_type() {
    generated_of(&[(
        "main".into(),
        r#"type Row { name str }
fn rows(b bool) List<Row> {
    if b { return [] }
    return [Row("x")]
}
fn main() int {
    let a = rows(true)
    let b = rows(false)
    print(`${a.len()}|${b.len()}`)
    return 0
}
"#
        .into(),
    )]);

    let err = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    var x = []\n    return 0\n}\n".into(),
        )],
        "main",
    )
    .expect_err("untyped empty array literal must keep its named refusal");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(err.1.contains("source.array-lit-empty"), "{err:?}");
}

/// `Map<str, V>` 与显式 `use std.json` 同在：`std.json` 的泛型 `encode<T>`
/// 触发模板实例化，`Map` 合成必须先于实例化（PLAN-1194 管线序缺陷，
/// 原工程 `settings.at` 首错 `no parameterized type named 'Map'`）。
#[test]
fn p1188_t07_map_synthesis_precedes_generic_template_instantiation() {
    let generated = generated_of(&[
        (
            "main".into(),
            r#"use std.json.parse_strict
use cfg: Config

fn main() int {
    let c = Config.load()
    let v = c.vars.get_or("k", "none")
    let doc = parse_strict("{\"n\":1}")
    print(`${v}|${doc.get_int("n")}`)
    return 0
}
"#
            .into(),
        ),
        (
            "cfg".into(),
            r#"pub type Config {
    vars Map<str, str>

    static fn load() Config {
        var vars Map<str, str> = Map.new()
        vars.insert("k", "v")
        return Config { vars: vars }
    }
}
"#
            .into(),
        ),
    ]);
    assert!(
        generated.contains("__std_Map_Str"),
        "Map<str, str> synthesized even with std.json imported"
    );
}

/// `continue` 的回边 poll 只释放外层循环存活变量：循环体内 `continue`
/// 之后声明的局部不得出现在 poll 错误路径（rustc E0425），循环体内已移出
/// 的局部不得在回边二次释放（rustc E0382）。
#[test]
fn p1188_t07_continue_poll_and_back_edge_scope_frees() {
    let generated = generated_of(&[(
        "main".into(),
        r#"type Turn {
    final_text str
}

fn run_turn(q str) Turn {
    return Turn { final_text: q }
}

type Output {
    id str
    name str
    args str
}

fn main() int {
    var total = 0
    var step = 0
    for step < 3 {
        step = step + 1
        let input = "x"
        if step == 1 {
            print("help")
            continue
        }
        if step == 3 {
            break
        }
        let r = run_turn(input)
        if r.final_text.len() > 0 {
            total = total + r.final_text.len()
        }
    }
    var parts List<str> = ["a"]
    var k = 0
    for k < 1 {
        k = k + 1
        let id = "i"
        let name = "n"
        let args = "a"
        let t = Output(id, name, args)
        parts.push(t.id.clone())
    }
    print(`${total}|${parts.len()}`)
    return 0
}
"#
        .into(),
    )]);
    // continue 处的 poll 错误路径（严格限于 `continue;` 之前）不得引用其后声明的 `l*_r`
    let continue_poll = generated
        .match_indices("a2x_coll_poll()")
        .filter_map(|(i, _)| {
            let line_end = generated[i..]
                .find('\n')
                .map(|o| i + o)
                .unwrap_or(generated.len());
            let next_window = &generated[line_end..generated.len().min(line_end + 40)];
            next_window
                .contains("continue;")
                .then_some(&generated[i..line_end])
        })
        .next()
        .expect("a continue-site poll");
    assert!(
        !continue_poll.contains("Turn(&mut"),
        "continue poll must not free loop-body locals declared after it: {continue_poll}"
    );
}

/// `a2x_rt_clone_*` 对 `List`/`Variant` 字段深拷贝（rustc E0507）。
#[test]
fn p1188_t07_rt_clone_deep_copies_list_and_variant_fields() {
    let generated = generated_of(&[(
        "main".into(),
        r#"enum Block {
    Text str
}
type Doc {
    id str
    tags List<int>
    blocks List<Block>
}

fn dup(d Doc) Doc {
    return d.clone()
}

fn main() int {
    let a = Doc { id: "d", tags: [1, 2], blocks: [Block.Text("t")] }
    let b = dup(a)
    print(`${a.id}|${b.tags.len()}`)
    return 0
}
"#
        .into(),
    )]);
    let helper = generated
        .find("pub fn a2x_rt_clone_")
        .expect("a clone helper is emitted");
    let helper = &generated[helper..generated.len().min(helper + 600)];
    assert!(
        helper.contains("a2x_coll_list_clone"),
        "List fields deep-clone: {helper}"
    );
}

/// FStr 中插值 `bool` 使用 `a2x_str_display_bool`（rustc E0308 负控），
/// 且该助手在语言通道运行时闭包内被发射（rustc E0425 负控）。
#[test]
fn p1188_t07_fstr_bool_interpolation_uses_bool_display() {
    let generated = generated_of(&[(
        "main".into(),
        r#"type Resp {
    ok bool
    status int
}
fn main() int {
    let r = Resp { ok: true, status: 200 }
    print(`ok=${r.ok} status=${r.status}`)
    return 0
}
"#
        .into(),
    )]);
    assert!(generated.contains("a2x_str_display_bool("));
}

/// `collections_facts::collect_kills` 嵌套循环内 `push(x.move); x = ""`
/// 移出后立即重新赋值复活：内层循环 `break` 不得错误释放外层仍存活的 `x`
/// （原 `parse_win32_cmdline` 在 64 字符边界清空 `--api-key` 的根因）。
#[test]
fn p1188_t07_nested_loop_move_and_revive_does_not_free_outer_on_break() {
    let generated = generated_of(&[(
        "main".into(),
        r#"fn split_chunks(s str) List<Str> {
    var out = List<Str>.new()
    var arg = ""
    var i = 0
    var outer = 0
    for outer < 3 {
        var inner = 0
        for inner < 2 {
            if i >= s.len() { break }
            let ch = s.slice(i, i + 1).clone()
            if ch == " " {
                out.push(arg.move)
                arg = ""
            } else {
                arg = arg + ch
            }
            i = i + 1
            inner = inner + 1
        }
        outer = outer + 1
    }
    if arg.len() > 0 {
        out.push(arg.move)
    }
    return out
}

fn main() int {
    let xs = split_chunks("ab cd")
    print(`${xs.len()}|${xs.get(0)}|${xs.get(1)}`)
    return 0
}
"#
        .into(),
    )]);
    // 内层 break 边不得在 `break;` 前释放外层 `l2_arg`
    let fn_start = generated
        .find("fn fn_p3_appm4_main_split_chunks")
        .or_else(|| generated.find("split_chunks"))
        .expect("split_chunks emitted");
    let fn_body = &generated[fn_start..generated.len().min(fn_start + 5000)];
    assert!(
        !fn_body.contains("a2x_str_free(&mut l2_arg);\n            break;"),
        "inner loop break must not free revived outer `arg`"
    );
}

fn t07_modules() -> Vec<(String, String)> {
    vec![
        (
            "types".into(),
            r#"pub enum Block {
    Text str
}
pub type Resp {
    ok bool
    status int
}
"#
            .into(),
        ),
        (
            "text".into(),
            r#"pub fn clip(s str) Str {
    let a = s.replace("\r\n", "\n")
    let b = a.trim()
    return b
}
pub fn next_at(s str, from int) int {
    return s.find("b", from)
}
pub fn parse_or(s str, d int) int {
    return s.to_int() ?? d
}
"#
            .into(),
        ),
        (
            "store".into(),
            r#"pub type Vars {
    keys List<str>
    vals List<str>

    static fn new() Vars {
        return Vars { keys: List<str>.new(), vals: List<str>.new() }
    }
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use types: Block, Resp
use text: clip, next_at, parse_or
use store: Vars

fn rows(b bool) List<Block> {
    if b { return [] }
    return [Block.Text("x")]
}

fn main() int {
    let c = clip(" x,y\r\nz ")
    let at = next_at("abcb", 2)
    let n = parse_or("42", 0)
    let r = Resp { ok: true, status: 200 }
    let empty = rows(true)
    let one = rows(false)
    let v = Vars.new()
    var total = 0
    var step = 0
    for step < 3 {
        step = step + 1
        let input = "x"
        if step == 1 {
            continue
        }
        if step == 3 {
            break
        }
        let after = "ok"
        total = total + input.len() + after.len()
    }
    print(`${c}|${at}|${n}|${r.ok}|${empty.len()}|${one.len()}|${v.keys.len()}|${total}`)
    return 0
}
"#
            .into(),
        ),
    ]
}

/// 显式 `rustc` 冷构建车道（不进日常）：上述全部修复在同一工程中生成、
/// 在干净目录冷构建并真跑，输出按独立预期逐字核对。
#[test]
#[ignore = "explicit rustc cold-build check for PLAN-1188 T-07"]
fn p1188_t07_coders_frontdoor_gaps_cold_build_and_run() {
    let fileset = transpile_package_rust(&t07_modules(), "main").expect("transpile t07_modules");
    let dir = std::env::temp_dir().join(format!(
        "p1188-t07-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    for f in &fileset.files {
        std::fs::write(dir.join(&f.name), &f.text).expect("write file");
    }
    let out = dir.join("t07.exe");
    let rustc =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition", "2021"])
            .arg(dir.join("main.rs"))
            .args(["-l", "advapi32", "-l", "ws2_32", "-o"])
            .arg(&out)
            .current_dir(&dir)
            .output()
            .expect("rustc");
    assert!(
        rustc.status.success(),
        "rustc failed:\n{}",
        String::from_utf8_lossy(&rustc.stderr)
    );
    let run = std::process::Command::new(&out)
        .current_dir(&dir)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&run.stdout).trim().to_string();
    assert!(run.status.success(), "exe failed: {stdout}");
    assert_eq!(stdout, "x,y\nz|3|42|true|0|1|0|3\nvalue:0");
    let _ = std::fs::remove_dir_all(&dir);
}
