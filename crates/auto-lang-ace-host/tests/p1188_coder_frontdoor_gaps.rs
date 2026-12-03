//! PLAN-1188 T-06（Phase 3）：Auto Coder 原工程（`984/CODER`）在公开包级
//! A2R 入口暴露的纯 auto-lang 语法/投影/绑定/resolver 差额。每一项均取自
//! 原工程 38 模块实测首错的最小复现；正例断言生成物，负例断言具名拒绝。
//! 日常用例零 `rustc`；冷构建真跑在显式 `#[ignore]` 车道。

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

/// 泛型实参里的 tuple 与模块限定类型：`List<(str, uint)>`、`?(str, int)`、
/// `List<types.Row>`、`types.Row`（原工程 `relay/api.at` 的
/// `List<(str, str, str)` 路由表与 231 处 `mod.Type` 注解）。
#[test]
fn p1188_t06_tuple_and_qualified_types_in_annotations() {
    let generated = generated_of(&[
        (
            "types".into(),
            r#"pub type Row {
    name str
    score uint
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use types: Row

type Table {
    entries List<(str, str, str)>
    rows List<types.Row>
    picked ?(str, int)
}

fn pick(rows List<types.Row>) ?(str, int) {
    var found ?(str, int) = None
    for r in rows {
        found = Some((r.name.clone(), r.score as int))
    }
    return found
}

fn main() int {
    let rows = [Row { name: "a", score: 3u32 }]
    let t = Table {
        entries: [("GET", "/runs", "handle_list_runs")],
        rows: [Row { name: "b", score: 4u32 }],
        picked: None
    }
    is pick(rows) {
        Some(n s) -> print(`${t.entries.len()}|${t.rows.len()}|${n}|${s}`),
        None -> return 1
    }
    return 0
}
"#
            .into(),
        ),
    ]);
    assert!(
        generated.contains("_pick("),
        "qualified type module lowered: {generated}"
    );
}

/// 模块限定类型的表达式位：位置构造 `types.Row(..)`、静态方法
/// `types.Row.new(..)`、变体构造 `types.Ev.TextDelta(..)` 与无载荷变体
/// `types.Ev.Done`（原工程 `types.ToolChatEvent.*` 的 47 处 `is` 臂 + 表达式）。
#[test]
fn p1188_t06_qualified_type_expressions_and_patterns() {
    let generated = generated_of(&[
        (
            "types".into(),
            r#"pub type Row {
    name str
    score uint

    static fn of(name str) Row {
        return Row(name, 1u32)
    }
}
pub enum Ev {
    TextDelta str
    Done
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use types: Row, Ev

fn label(e Ev) str {
    is e {
        types.Ev.TextDelta(text) -> return text,
        types.Ev.Done -> return "done"
    }
    return "?"
}

fn main() int {
    let r = types.Row("a", 2u32)
    let s = types.Row.of("b")
    let d = types.Ev.TextDelta("hi")
    let k = types.Ev.Done
    print(`${label(d)}|${label(k)}|${r.name}|${s.score}`)
    return 0
}
"#
            .into(),
        ),
    ]);
    assert!(generated.contains("_label("), "{generated}");
}

/// enum 静态方法：`enum` 体内 `static fn from_str(s str) SpecStatus`，经
/// `SpecStatus.from_str(..)` 与模块限定 `forge.specs.SpecStatus.from_str(..)`
/// 调用；不存在的静态方法具名拒绝（原工程 `forge/specs.at:63`）。
#[test]
fn p1188_t06_enum_static_fn() {
    generated_of(&[
        (
            "forge.specs".into(),
            r#"pub enum SpecStatus {
    Empty
    Ready

    fn to_str() str {
        is self {
            SpecStatus.Empty -> return "empty",
            else -> return "ready"
        }
    }

    static fn from_str(s str) SpecStatus {
        is s {
            "empty" -> return SpecStatus.Empty,
            else -> return SpecStatus.Ready
        }
    }
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use forge.specs: SpecStatus

fn main() int {
    let a = SpecStatus.from_str("empty")
    let b = forge.specs.SpecStatus.from_str("x")
    print(`${a.to_str()}|${b.to_str()}`)
    return 0
}
"#
            .into(),
        ),
    ]);

    let err = transpile_package_rust(
        &[(
            "main".into(),
            r#"enum Color {
    Red

    static fn name() str {
        return "red"
    }
}
fn main() int {
    print(Color.missing())
    return 0
}
"#
            .into(),
        )],
        "main",
    )
    .expect_err("missing enum static method must refuse");
    assert_eq!(err.0, "ace.rust/compile");
    assert!(
        err.1.contains("no static method named `missing`"),
        "{err:?}"
    );
}

/// 字符串字面量 `is` 模式 `"empty" -> ...`（原工程 `forge/specs.at:64`）；
/// 非文本被匹配与重复字面量臂具名拒绝。
#[test]
fn p1188_t06_string_literal_is_patterns() {
    generated_of(&[(
        "main".into(),
        r#"fn kind(s str) int {
    is s {
        "empty" -> return 0,
        "ready" -> return 1,
        else -> return 2
    }
}
fn main() int {
    print(`${kind("empty")}|${kind("ready")}|${kind("zzz")}`)
    return 0
}
"#
        .into(),
    )]);

    let non_text = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    is 1 {\n        \"x\" -> return 0,\n        else -> return 1\n    }\n}\n".into(),
        )],
        "main",
    )
    .expect_err("string pattern on an int scrutinee must refuse");
    assert!(non_text.1.contains("cannot match"), "{non_text:?}");

    let dup = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    is \"a\" {\n        \"a\" -> return 0,\n        \"a\" -> return 1,\n        else -> return 2\n    }\n}\n".into(),
        )],
        "main",
    )
    .expect_err("duplicate string pattern must refuse");
    assert!(dup.1.contains("duplicate `is` pattern"), "{dup:?}");
}

/// 单行 `is` 臂右值允许字段链 / 索引链 / 复合赋值（原工程
/// `forge/wiki.at:165-177` 的 `Some(page) -> { ...; Some(t) -> page.title = t }`）。
#[test]
fn p1188_t06_is_arm_rhs_place_assignments() {
    generated_of(&[(
        "main".into(),
        r#"type Page {
    title str
    hits List<int>
}

fn apply(opt ?Page, t ?str, t2 ?str) int {
    is opt {
        Some(page) -> {
            is t {
                Some(title) -> page.title = title,
                None -> page.title = "untitled"
            }
            is t2 {
                Some(_) -> page.hits[0] += 1,
                None -> page.hits[0] = 0
            }
            page.hits[0] += 10
            return page.hits[0]
        },
        None -> return -1
    }
}

fn main() int {
    let a = apply(Some(Page("old", [0])), Some("new"), Some("x"))
    let b = apply(Some(Page("old", [5])), None, None)
    print(`${a}|${b}`)
    return 0
}
"#
        .into(),
    )]);

    let immut = transpile_package_rust(
        &[(
            "main".into(),
            "type Page {\n    title str\n}\nfn bad(p Page) int {\n    p.title = \"x\"\n    return 0\n}\nfn main() int {\n    return bad(Page(\"a\"))\n}\n".into(),
        )],
        "main",
    )
    .expect_err("immutable fn param write must still refuse");
    assert!(immut.1.contains("verify.immutable-write"), "{immut:?}");
}

/// tuple 返回位按声明逐元素定型：`(uint, float)` 返回 `(saved, ratio)` 中
/// `uint` 字面量初值不塌成 `int`；中缀数值转换 `x as float`（原工程
/// `relay/budget.at:100-110`）。
#[test]
fn p1188_t06_tuple_return_element_types_and_infix_cast() {
    generated_of(&[(
        "main".into(),
        r#"fn savings(total uint, spent uint) (uint, float) {
    var saved uint = 0
    if total > spent {
        saved = total - spent
    }
    var ratio float = 0.0
    if total > 0u32 {
        ratio = (saved as float) / (total as float)
    }
    return (saved, ratio)
}

fn main() int {
    let (saved, ratio) = savings(9u32, 4u32)
    print(`${saved}|${ratio}`)
    return 0
}
"#
        .into(),
    )]);
}

/// 构造与调用的空数组实参取参数/字段位元素类型（原工程
/// `forge/project.at:18`、`relay/flow.at:51`、`relay/handoff.at:44,77`）；
/// 无期望类型的空数组仍具名拒绝。
#[test]
fn p1188_t06_empty_array_in_ctor_and_call_arguments() {
    generated_of(&[(
        "main".into(),
        r#"type Project {
    name str
    files List<str>
}

fn total(counts List<int>) int {
    var t = 0
    for c in counts {
        t = t + c
    }
    return t
}

fn main() int {
    let p = Project("demo", [])
    let named = Project { name: "demo", files: [] }
    print(`${p.files.len()}|${named.files.len()}|${total([])}`)
    return 0
}
"#
        .into(),
    )]);

    let err = transpile_package_rust(
        &[(
            "main".into(),
            "fn main() int {\n    let x = []\n    return 0\n}\n".into(),
        )],
        "main",
    )
    .expect_err("untyped empty array keeps its named refusal");
    assert!(err.1.contains("source.array-lit-empty"), "{err:?}");
}

fn t06_modules() -> Vec<(String, String)> {
    vec![
        (
            "types".into(),
            r#"pub enum Ev {
    TextDelta str
    Done
}
pub type Row {
    name str
    score uint

    static fn of(name str) Row {
        return Row(name, 4u32)
    }
}
pub enum SpecStatus {
    Empty
    Ready

    fn to_str() str {
        is self {
            SpecStatus.Empty -> return "empty",
            else -> return "ready"
        }
    }

    static fn from_str(s str) SpecStatus {
        is s {
            "empty" -> return SpecStatus.Empty,
            else -> return SpecStatus.Ready
        }
    }
}
"#
            .into(),
        ),
        (
            "forge.specs".into(),
            r#"pub type Page {
    title str
    hits List<int>
}

pub fn apply(opt ?Page, t ?(str, int)) int {
    is opt {
        Some(page) -> {
            is t {
                Some(title score) -> {
                    page.title = title
                    page.hits[0] += score
                },
                None -> page.title = "untitled"
            }
            return page.hits[0]
        },
        None -> return -1
    }
}

pub fn savings(total uint, spent uint) (uint, float) {
    var saved uint = 0
    if total > spent {
        saved = total - spent
    }
    var ratio float = 0.0
    if total > 0u32 {
        ratio = (saved as float) / (total as float)
    }
    return (saved, ratio)
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use types: Ev, Row, SpecStatus
use forge.specs: Page, apply, savings

type Table {
    entries List<(str, str, str)>
    rows List<types.Row>
    picked ?(str, int)
}

fn label(e types.Ev) str {
    is e {
        types.Ev.TextDelta(text) -> return text,
        types.Ev.Done -> return "done"
    }
    return "?"
}

fn kind(s str) int {
    is s {
        "empty" -> return 0,
        "ready" -> return 1,
        else -> return 2
    }
}

fn main() int {
    let t = Table {
        entries: [("GET", "/runs", "handle_list_runs")],
        rows: [types.Row("a", 1u32)],
        picked: Some(("a", 1))
    }
    let r = types.Row("b", 2u32)
    let s = types.Row.of("c")
    is t.picked {
        Some(n sc) -> {
            let a = SpecStatus.from_str("empty")
            let b = types.SpecStatus.from_str("x")
            let page = forge.specs.Page("old", [0])
            let hit = apply(Some(page), Some(("new", 3)))
            let (saved, ratio) = savings(9u32, 4u32)
            print(`${t.entries.len()}|${t.rows.len()}|${n}${sc}|${r.name}${r.score}|${s.name}${s.score}`)
            print(`${label(types.Ev.TextDelta("hi"))}|${label(types.Ev.Done)}|${kind("empty")}${kind("ready")}${kind("zzz")}`)
            print(`${a.to_str()}|${b.to_str()}|${hit}|${saved}|${ratio}`)
        },
        None -> return 1
    }
    return 0
}
"#
            .into(),
        ),
    ]
}

/// 显式 `rustc` 冷构建车道（不进日常）：上述全部差额在同一工程中生成、
/// 在干净目录冷构建并真跑，输出按独立预期逐字核对。
#[test]
#[ignore = "explicit rustc cold-build check for PLAN-1188 T-06"]
fn p1188_t06_coder_frontdoor_gaps_cold_build_and_run() {
    let fileset = transpile_package_rust(&t06_modules(), "main").expect("transpile t06_modules");
    let dir = std::env::temp_dir().join(format!(
        "p1188-t06-{}-{}",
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
    let out = dir.join("t06.exe");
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
    let stdout = String::from_utf8_lossy(&run.stdout)
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(run.status.success(), "exe failed: {stdout}");
    assert_eq!(
        stdout,
        "1|1|a1|b2|c4\nhi|done|012\nempty|ready|3|5|0.5555556\nvalue:0"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// PLAN-1188 T-06 Step 2: 尾随逗号、括号泛型 `Result(T, E)`、无类型 lambda 形参、
/// 三元 `?:`、`uint` 二元字面量重标、`tuple.get_N()`、`spawn` 方法名、
/// `pub` 字段、无初始值 `var x T` 与 `Option.unwrap_or(default)`。
#[test]
fn p1188_t06_step2_syntax_and_unwrap_or() {
    let sources: Vec<(String, String)> = vec![
        (
            "gate".into(),
            r#"pub type Gate {
    pub step_id str
    pub count uint

    static fn spawn(
        step_id str,
        count uint,
    ) Gate {
        return Gate(step_id, count)
    }
}

pub enum ToolError {
    NotFound(str)
}

pub fn check(flag bool, opt ?str, n ?uint, xs ?List<str>,) Result(str, ToolError) {
    var pending Gate
    if flag {
        pending = Gate.spawn(
            "s1",
            10u32,
        )
    }
    let label = opt.unwrap_or("none")
    let num = n.unwrap_or(0)
    let items = xs.unwrap_or([])
    let pct = (pending.count * 70) / 100
    let pair = ("ok", pct)
    let tag_val = flag ? pair.get_0() : label
    let f = (x) => x + 1
    let bumped = f(num as int)
    if items.len() > 0 {
        return Ok(f"${tag_val}:${bumped}:${pair.get_1()}")
    }
    return Ok(f"${tag_val}:${bumped}")
}
"#
            .into(),
        ),
        (
            "main".into(),
            r#"use gate: Gate, check

fn main() int {
    is check(true, None, Some(4u32), None,) {
        Ok(s) -> print(s)
        Err(_) -> return 1
    }
    return 0
}
"#
            .into(),
        ),
    ];
    let fileset = transpile_package_rust(&sources, "main").expect("step2 transpile");
    let gen_rs = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .map(|f| f.text.as_str())
        .unwrap_or("");
    assert!(gen_rs.contains("Gate"), "generated.rs:\n{gen_rs}");
    assert!(gen_rs.contains("Gate_spawn"), "generated.rs:\n{gen_rs}");
    assert!(
        gen_rs.contains("fn_p3_appm4_gate_check"),
        "generated.rs:\n{gen_rs}"
    );
    assert!(
        gen_rs.contains("fn___closure_p3_appm4_gate_check_0"),
        "generated.rs:\n{gen_rs}"
    );
}

#[test]
fn p1188_t06_step3_str_owned_eq_str() {
    let sources: Vec<(String, String)> = vec![(
        "main".into(),
        r#"fn matches_key(m Map<str, str>, k str, sid str) bool {
    is m.get(k) {
        Some(prev_sid) -> {
            if prev_sid != sid {
                return true
            }
            return prev_sid == sid
        }
        None -> return false
    }
}

fn main() int {
    var m Map<str, str> = Map.new()
    m.set("p", "s1")
    if matches_key(m, "p", "s2") {
        return 0
    }
    return 1
}
"#
        .into(),
    )];
    let fileset = transpile_package_rust(&sources, "main").expect("str_owned eq str transpile");
    let gen_rs = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .map(|f| f.text.as_str())
        .unwrap_or("");
    assert!(gen_rs.contains("matches_key"), "generated.rs:\n{gen_rs}");
}

#[test]
fn p1188_t06_step3_owned_text_return_promotion() {
    let sources: Vec<(String, String)> = vec![(
        "main".into(),
        r#"fn esc(s str) str {
    var out = s.replace("\\", "\\\\")
    out = out.replace("\"", "\\\"")
    return out
}

fn slice_trim(s str, ok bool) str {
    if ok {
        return s.substr(1, 2).trim()
    }
    return ""
}

fn mixed_res(r Result<str, str>, flag bool) str {
    if flag {
        is r {
            Ok(v) -> return v,
            Err(e) -> return f"err:${e}"
        }
    }
    return "fallback"
}

fn main() int {
    print(esc("a\"b"))
    print(slice_trim(" ab ", true))
    print(mixed_res(Ok("ok"), true))
    return 0
}
"#
        .into(),
    )];
    let fileset = transpile_package_rust(&sources, "main").expect("owned text return transpile");
    let gen_rs = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .map(|f| f.text.as_str())
        .unwrap_or("");
    assert!(gen_rs.contains("esc"), "generated.rs:\n{gen_rs}");
    assert!(gen_rs.contains("mixed_res"), "generated.rs:\n{gen_rs}");
}

#[test]
fn p1188_t06_step3_variant_list_elem_clone() {
    let sources: Vec<(String, String)> = vec![(
        "main".into(),
        r#"enum Ev {
    Text(str)
    Done

    fn to_str() str {
        is self {
            Ev.Text(s) -> return s,
            Ev.Done -> return "done"
        }
    }
}

fn render_all(xs List<Ev>) str {
    var out List<str> = []
    var i int = 0
    for i < xs.len() {
        is xs.get(i).clone() {
            Ev.Text(s) -> out.push(s),
            Ev.Done -> out.push(xs.get(i).clone().to_str())
        }
        i = i + 1
    }
    return out.join(",")
}

fn main() int {
    let xs List<Ev> = [Ev.Text("hi"), Ev.Done]
    print(render_all(xs))
    return 0
}
"#
        .into(),
    )];
    let fileset = transpile_package_rust(&sources, "main").expect("variant elem clone transpile");
    let gen_rs = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .map(|f| f.text.as_str())
        .unwrap_or("");
    assert!(gen_rs.contains("render_all"), "generated.rs:\n{gen_rs}");
}

#[test]
fn p1188_t06_step4_codegen_clones_borrows_and_u32_index() {
    let sources: Vec<(String, String)> = vec![(
        "main".into(),
        r#"type Item {
    name Str,
    tags List<Str>,
}

type Boxed {
    item Item,
    items List<Str>,
    opt ?Item,
}

fn read_item_name(it Item) Str {
    return it.name
}

fn box_from_view(it Item, outer str, cond bool) Boxed {
    var chosen Str = "default"
    if cond {
        chosen = outer
    }
    var tags_copy = it.tags
    if cond {
        tags_copy = it.tags
    }
    let _nm = read_item_name(it)
    return Boxed(it, tags_copy, Some(it.clone()))
}

fn pick_u32(xs List<Str>, idx u32) str {
    return xs.get(idx).clone()
}

fn main() int {
    let it = Item("ok", ["a", "b"])
    let b = box_from_view(it, "hello", true)
    print(`${b.item.name}|${pick_u32(b.items, 1u32)}`)
    return 0
}
"#
        .into(),
    )];
    let fileset = transpile_package_rust(&sources, "main").expect("step4 transpile");
    let gen_rs = fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .map(|f| f.text.as_str())
        .unwrap_or("");
    assert!(gen_rs.contains("box_from_view"), "generated.rs:\n{gen_rs}");
    assert!(gen_rs.contains("a2x_c_u32_i32"), "generated.rs:\n{gen_rs}");
}

#[test]
#[ignore = "explicit rustc cold-build check for PLAN-1188 T-06 Step 4 codegen fixes"]
fn p1188_t06_step4_codegen_cold_build_and_run() {
    let sources: Vec<(String, String)> = vec![(
        "main".into(),
        r#"type Item {
    name Str,
    tags List<Str>,
}

type Boxed {
    item Item,
    items List<Str>,
    opt ?Item,
}

fn read_item_name(it Item) Str {
    return it.name
}

fn box_from_view(it Item, outer str, cond bool) Boxed {
    var chosen Str = "default"
    if cond {
        chosen = outer
    }
    var tags_copy = it.tags
    if cond {
        tags_copy = it.tags
    }
    let _nm = read_item_name(it)
    return Boxed(it, tags_copy, Some(it.clone()))
}

fn pick_u32(xs List<Str>, idx u32) str {
    return xs.get(idx).clone()
}

fn main() int {
    let it = Item("ok", ["a", "b"])
    let b = box_from_view(it, "hello", true)
    print(`${b.item.name}|${pick_u32(b.items, 1u32)}`)
    return 0
}
"#
        .into(),
    )];
    let fileset = transpile_package_rust(&sources, "main").expect("step4 transpile");
    let dir = std::env::temp_dir().join(format!(
        "p1188-t06-s4-{}-{}",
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
    let out = dir.join("t06_s4.exe");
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
    let stdout = String::from_utf8_lossy(&run.stdout)
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(run.status.success(), "exe failed: {stdout}");
    assert_eq!(stdout, "ok|b\nvalue:0");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Step 3 回归：无载荷枚举 `==`/`!=`、空列表/克隆/f-string 入队、`Str == str`、
/// `OwnedClone` 变体、`Call` 命名参数重排索引、`VariantCtor`/`RecordCtor` 临时物化、
/// `View` 列表参数直接返回以及 `a2x_runtime.rs` 自动 `#[link(name = "advapi32")]`。
#[test]
fn p1188_t06_step3_unit_enum_eq_and_a2r_lowering_fixes() {
    let fileset = transpile_package_rust(
        &[
            (
                "types".into(),
                r#"pub enum Status {
    Idle
    Running
    Done
}

pub enum Ev {
    Text Str
    Empty
}

pub type BoxRec {
    id Str,
    tags List<Str>,
    ev ?Ev,
}
"#
                .into(),
            ),
            (
                "main".into(),
                r#"use std.rand.secure_hex as std_rand_hex
use types: Status, Ev, BoxRec

fn status_changed(a Status, b Status) bool {
    return a != Status.Idle && a == b
}

fn passthrough_list(xs List<Str>, flag bool) List<Str> {
    if flag {
        return xs
    }
    return []
}

fn named_pair(first BoxRec, second Str) Str {
    return `${first.id}:${second}`
}

fn take_opt_list(xs ?List<Str>) int {
    is xs {
        Some(items) -> return items.len(),
        None -> return 0
    }
}

fn main() int {
    var m Map<str, List<Str>> = Map.new()
    m.set("k", [])
    let s1 = Status.Running
    let s2 = Status.Running
    let ok_enum = status_changed(s1, s2)
    let b = BoxRec("id1", ["a"], Some(Ev.Text("hi")))
    let opt_b ?BoxRec = Some(b.clone())
    var evs List<Ev> = [Ev.Text("x")]
    var evs2 List<Ev> = []
    evs2.push(evs.get(0).clone())
    var lines List<Str> = []
    lines.push(`v=${named_pair(second: "two", first: b)}`)
    let same = b.id == "id1"
    let _u = std_rand_hex(8)
    let n = take_opt_list(Some(["p"]))
    let pl = passthrough_list(["z"], true)
    if ok_enum && same && n == 1 && pl.len() == 1 && evs2.len() == 1 {
        is opt_b {
            Some(inner) -> print(`${inner.id}`),
            None -> return 1
        }
    }
    return 0
}
"#
                .into(),
            ),
        ],
        "main",
    )
    .expect("step 3 regression package must transpile");
    let generated = &fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .expect("generated.rs")
        .text;
    assert!(
        generated.contains("a2x_coll_clone_"),
        "expected variant/record clone helper in generated.rs"
    );
    let runtime = &fileset
        .files
        .iter()
        .find(|f| f.name == "a2x_runtime.rs")
        .expect("a2x_runtime.rs")
        .text;
    assert!(
        runtime.contains("#[link(name = \"advapi32\")]"),
        "expected #[link(name = \"advapi32\")] in a2x_runtime.rs"
    );
}

/// Step 5 回归：`fn foo(a str, b str) str { return a + "/" + b }`（如 `forge/wiki.at`
/// 的 `page_key` / `raw_dir`）由 `complete_owned_text_results` 提升为 owned `Str`。
#[test]
fn p1188_t06_step5_binary_add_str_result_promoted() {
    let fileset = transpile_package_rust(
        &[(
            "main".into(),
            r#"fn page_key(project str, slug str) str {
    return project + "/" + slug
}

fn mime_type(path str) str {
    if path.ends_with(".md") { return "text/markdown" }
    return "application/octet-stream"
}

fn main() int {
    let k = page_key("proj", "home")
    let m = mime_type("home.md")
    if k == "proj/home" && m == "text/markdown" {
        return 0
    }
    return 1
}
"#
            .into(),
        )],
        "main",
    )
    .expect("binary add str result must promote cleanly");
    let generated = &fileset
        .files
        .iter()
        .find(|f| f.name == "generated.rs")
        .expect("generated.rs")
        .text;
    assert!(
        generated.contains("page_key"),
        "expected page_key in generated.rs"
    );
}
