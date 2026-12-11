//! PLAN-116（U05 030 真语料）：**布尔类型的属性值**不得被当作文本插值。
//!
//! 030 `app.at` 有 `icon (name: "panel-left", size: 15, state: .store.show_playlist)`，
//! `viewport.at` 有 `video { … paused: .store.is_playing == false … }`。包面视图
//! 发射（`age_package::live_view`）此前只按**键表**（`open`/`disabled`/`active`/
//! `checked`）识别布尔属性，其余非字面量属性值一律 `__fstr(value)`；而 `__fstr`
//! 只收 `Str`/`int`/`float`，于是布尔值报
//! `source.fstr-arg: FStr interpolation admits … found bool`。
//!
//! 判据是**发射形状**，不只是"能编译"：布尔属性值必须与键表属性同一发射
//! （值为分支条件，两支各推一个 `"true"`/`"false"` 字面量），数值/文本属性值仍走
//! `text_display`/`fstr`。一个"把所有非字面量值都当条件"的错误实现能编译，但会把
//! `size: .store.icon_size` 发成 `true`/`false`——被数值对照钉住。
//!
//! 边界（负控）：文本位（循环内的 `label:`）里的布尔值不在本缺口内；类型不可由
//! 形状判定的值（函数调用结果、循环行成员）同理。
//!
//! **PLAN-131 更新（用户裁定 2026-11-27）**：AGE 面（组件/包/H0）的文本位现在接受
//! bool 并显示 `true`/`false`（menubar 的 `text f"show_urls = ${.show_urls}"`）。
//! 原先“文本位 bool 一律具名拒”的负控因此**退休**（原用例名
//! `p116_bool_in_a_text_position_keeps_its_named_refusal` 删除），规则改由
//! `plan131_age_faces_display_a_bool_in_a_text_position`（AGE 面显示）与
//! `plan131_bool_in_a_text_position_stays_refused_outside_age`（AGE 外仍拒）承接。
use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

/// 按产品多单元构建的同一场景编译（入口 live 根、1 实例）——视图发射通道
/// 只在该场景下运行，`instances: 0` 的纯解析编译看不到本缺口。
fn compile(
    units: &[PackageModuleInput],
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    compile_age_package_with_scenario(
        units,
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps(),
        &ComponentScenario {
            instances: 1,
            ops: Vec::new(),
        },
    )
}

fn diags(ds: &[ace_core::atom_text::Diagnostic]) -> String {
    ds.iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

const STORE_UNIT: &str = "store PlayerStore {\n\
    \x20   model {\n\
    \x20       var url str = \"\"\n\
    \x20       var is_playing bool = false\n\
    \x20       var is_muted bool = false\n\
    \x20       var show_playlist bool = false\n\
    \x20       var items []str = []\n\
    \x20       var volume float = 1.0\n\
    \x20       var icon_size int = 15\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .Toggle -> { .is_playing = .is_playing == false }\n\
    \x20   }\n\
}\n";

/// 030 `app.at`/`viewport.at` 的最小形：非键表属性上的布尔值（比较、取反、循环内
/// 的 store 字段读），外加文本/float/int 三个属性作对照。
const CONSUMER_UNIT: &str = "use player_store: PlayerStore\n\
widget App {\n\
    \x20   msg { Toggle }\n\
    \x20   model { var local int = 0 }\n\
    \x20   view {\n\
    \x20       col {\n\
    \x20           video {\n\
    \x20               src: .store.url\n\
    \x20               paused: .store.is_playing == false\n\
    \x20               muted: !.store.is_muted\n\
    \x20               volume: .store.volume\n\
    \x20           }\n\
    \x20           for i, item in .store.items {\n\
    \x20               icon (name: \"panel-left\", size: .store.icon_size, state: .store.show_playlist)\n\
    \x20           }\n\
    \x20       }\n\
    \x20   }\n\
    \x20   on {\n\
    \x20       .Toggle -> { store.Toggle() }\n\
    \x20   }\n\
}\n";

fn compiled_consumer() -> ace_core::source::age_package::AgePackageCompilation {
    let units = [unit("player_store", STORE_UNIT), unit("main", CONSUMER_UNIT)];
    compile(&units)
        .unwrap_or_else(|ds| panic!("bool-typed property values failed: {}", diags(&ds)))
}

/// 入口视图函数体的发射文本（从 `atom_text` 里按 `body b_…widget_view_0_0 {`
/// 切到下一个顶层声明）。只看这一段，store 重放/其它隐藏函数不混进来。
fn view_body(compiled: &ace_core::source::age_package::AgePackageCompilation) -> Vec<String> {
    let lines: Vec<&str> = compiled.atom_text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim_start().starts_with("body ") && line.trim_end().ends_with("widget_view_0_0 {"))
        .unwrap_or_else(|| panic!("the live root view body is missing from the emitted text"));
    let end = lines[start + 1..]
        .iter()
        .position(|line| {
            let head = line.trim_start();
            ["body ", "function ", "type ", "record ", "impl ", "const ", "static "]
                .iter()
                .any(|kw| head.starts_with(kw)) && !line.starts_with("                ")
        })
        .map_or(lines.len(), |offset| start + 1 + offset);
    lines[start..end].iter().map(|line| line.trim().to_string()).collect()
}

#[test]
fn p116_bool_typed_property_values_compile() {
    let compiled = compiled_consumer();
    assert_eq!(compiled.description.components.len(), 1);
}

#[test]
fn p116_bool_properties_emit_the_boolean_branch_shape() {
    let body = view_body(&compiled_consumer());
    // 每个布尔属性在两支里各推一次键名，并分别带 `"true"` / `"false"`。
    for key in ["paused", "muted", "state"] {
        let pushes = body
            .iter()
            .filter(|line| line.ends_with(&format!("text: \"\u{1f}P\u{1f}{key}\" }}")))
            .count();
        assert_eq!(pushes, 2, "`{key}` must be pushed once per branch:\n{}", body.join("\n"));
    }
    assert_eq!(body.iter().filter(|line| line.ends_with("text: \"true\" }")).count(), 3);
    assert_eq!(body.iter().filter(|line| line.ends_with("text: \"false\" }")).count(), 3);
    // 布尔操作数只作分支条件：其后一行不得是显示/插值。
    for pair in body.windows(2) {
        if pair[0].contains("{ type: t_bool;") {
            assert!(
                !pair[1].contains("text_display") && !pair[1].contains("fstr"),
                "a bool operand was routed through display: {} // {}",
                pair[0],
                pair[1]
            );
        }
    }
    // 文本 + float + int 三个属性各插值一次；布尔属性不再贡献任何 `fstr`。
    assert_eq!(body.iter().filter(|line| line.contains(" fstr {")).count(), 3, "{}", body.join("\n"));
}

#[test]
fn p116_numeric_and_text_property_values_are_still_displayed() {
    let body = view_body(&compiled_consumer());
    // 模型字段读：数值（i32/f32）与文本紧跟显示/克隆，布尔不跟。
    let mut displayed = [0usize; 3];
    for pair in body.windows(2) {
        if !pair[0].contains("field_get { type: t_") {
            continue;
        }
        let shown = pair[1].contains("text_display") || pair[1].contains("text_clone");
        if pair[0].contains("field_get { type: t_i32;") {
            assert!(shown, "int property value must stay displayed: {} // {}", pair[0], pair[1]);
            displayed[0] += 1;
        } else if pair[0].contains("field_get { type: t_f32;") {
            assert!(shown, "float property value must stay displayed: {} // {}", pair[0], pair[1]);
            displayed[1] += 1;
        } else if pair[0].contains("field_get { type: t_Str;") {
            assert!(shown, "text property value must stay cloned: {} // {}", pair[0], pair[1]);
            displayed[2] += 1;
        }
    }
    assert_eq!(displayed, [1, 1, 1], "{}", body.join("\n"));
}

/// PLAN-131（用户裁定，2026-11-27）：AGE 面（组件/包/H0）的文本位现在**接受** bool
/// 并把值显示成 `true`/`false`（menubar 的 `text f"show_urls = ${.show_urls}"`）。
/// 上面那条 `p116_bool_in_a_text_position_keeps_its_named_refusal` 的边界改由本条
/// 承接：AGE 之外的 text-record 面仍由共享 f-string 规则具名拒。
#[test]
fn plan131_age_faces_display_a_bool_in_a_text_position() {
    let bad = CONSUMER_UNIT.replace(
        "size: .store.icon_size, state: .store.show_playlist)",
        "size: 15, label: .store.show_playlist)",
    );
    let units = [unit("player_store", STORE_UNIT), unit("main", &bad)];
    let compiled = compile(&units).expect("a bool in an AGE text position is displayed now");
    let body = view_body(&compiled);
    assert!(
        body.iter().any(|line| line.contains("field_get { type: t_bool;") ),
        "the bool field is read in a text position: {}",
        body.join("
")
    );
}

/// 负控：同样的 bool 插值放在**非 AGE** 的 text-record 面上仍是具名拒绝。
#[test]
fn plan131_bool_in_a_text_position_stays_refused_outside_age() {
    let src = "fn show(flag bool) str {
    return f\"on = ${flag}\"
}
";
    let refused = ace_core::source::adapter::compile_text_record_source(src, "app.main", &[])
        .expect_err("the plain text-record face keeps the named refusal");
    assert!(
        refused.iter().any(|d| d.code == "source.fstr-arg" && d.message.contains("found `bool`")),
        "expected the named f-string refusal, got {}",
        diags(&refused)
    );
}

