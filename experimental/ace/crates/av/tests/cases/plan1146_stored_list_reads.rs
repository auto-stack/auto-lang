//! PLAN-1146（015 真语料）：handler 里**按值存入**列表后继续读取来源。
//!
//! `packages/tag_input` 的 handler（VM 作者语义：列表是引用）：
//! 1. `.base_tags = .tags` 把 widget 的列表型**输入参数**存进模型字段，随后又遍历
//!    `.tags`——受检面上这次赋值把参数槽 move 走，后一次 `ListLen` 撞
//!    `mir.use-after-move: read of moved slot __age_p_hidden_input_tags (list source)`。
//! 2. `.last_tags = arr` 把**局部列表**存进模型字段，随后
//!    `json.stringify({ tags: arr })` 再读它——同样被 move。
//!
//! 第 1 条现在由解析器处理：从只读槽（状态快照、widget 输入参数）读出的列表在赋值
//! 位置拷贝，与 `let` 绑定、调用实参同规则。第 2 条**不改解析器**——「局部列表存入
//! 模型字段是一次转移」是受检面的既有规则（PLAN-107：重叠的两次转移必须报
//! use-after-move）；VM 作者源由宿主 prep 改写成先拷贝再存（AutoUI
//! `copy_reused_list_stores`），本文件只用例固定这条 AGE 层面的边界。
//!
//! 判别入口是运行时宿主做的那一步：从根控件初始化函数降低可达闭包，再对 MIR 跑
//! `verify_mir`（`WidgetProgram::prepare` 只在根控件带特定能力时才把子控件 handler
//! 列入校验，单靠它到不了这里）。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_widget_runtime;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const PARENT: &str = r#"
widget App {
    use { package: official from "../official" }
    msg { Count }
    model { var rows List<str> = [] }
    view { Sample (tags: .rows, on_count: .Count) {} }
}
"#;

const CHILD: &str = r#"
widget Sample (tags: List<str> = []) {
    msg { Count }
    model {
        var mirror List<str> = []
        var kept List<str> = []
        var total int = 0
    }
    on {
        .Count -> {
            .mirror = .tags
            var arr List<str> = []
            for label in .tags {
                .total = .total + 1
                arr.push(label)
            }
            .total = .total + arr.len() + .tags.len()
        }
    }
    view { text f"count:${.total}" {} }
}
"#;

/// 视图把列表型输入参数遍历两次后再读一次长度（`tag_input` 的
/// `for t in .tags key: t { … }`）：片段函数的输入参数槽在 `let` 绑定位置拷贝。
const VIEW_CHILD: &str = r#"
widget Sample (tags: List<str> = []) {
    msg { Count }
    model { var total int = 0 }
    on { .Count -> { .total = .total + 1 } }
    view {
        for label in .tags key: label { text f"first:${label}" {} }
        slot { text "middle" {} }
        for label in .tags key: label { text f"second:${label}" {} }
        text f"count:${.total}:${.tags.len()}" {}
    }
}
"#;

type Compilation = ace_core::source::age_package::AgePackageCompilation;

fn compile(child: &str) -> Compilation {
    let units: Vec<PackageModuleInput> = [("app", "app", PARENT), ("official", "sample", child)]
        .iter()
        .map(|(package, id, source)| PackageModuleInput {
            package: (*package).into(),
            version: "1.0.0".into(),
            id: (*id).into(),
            source: (*source).into(),
            provider: None,
        })
        .collect();
    compile_age_package_widget_runtime(&units, "app::app", LegacyWidgetAlias::Accept, &[PACKAGES_CAPABILITY.to_string()])
        .expect("compile the root and its list-input child")
}

/// 与运行时宿主 `WidgetProgram::prepare` 相同的入口：从根控件的初始化函数降低
/// 可达闭包（子控件的 handler 与视图片段都在其中），再对 MIR 跑 `verify_mir`。
/// 宿主随后会按入口表裁剪可达闭包；这里不裁剪，子控件 handler 一定被校验到。
fn verify_reachable_mir(compiled: &Compilation) -> Result<String, String> {
    let (index, root) = compiled
        .description
        .components
        .iter()
        .enumerate()
        .find(|(_, node)| node.module == "app::app")
        .ok_or("root widget not found")?;
    let runtime = compiled
        .widget_runtime
        .iter()
        .find(|item| item.node == index)
        .ok_or("root has no checked widget runtime")?;
    let initialize = runtime.initialize.as_deref().ok_or("root has no model")?;
    let symbol = compiled
        .symbol_of_in(&root.module, initialize)
        .map(|symbol| format!("d_{symbol}"))
        .ok_or("initializer symbol not found")?;
    let mir = ace_lowering::lower_checked_age_package(&compiled.checked, &symbol, 0x981)
        .map_err(|error| format!("lower: {error:?}"))?;
    let handlers = mir
        .funcs
        .iter()
        .filter(|f| f.name.contains("official") && f.name.contains("hidden_runtime_handler"))
        .map(|f| f.name.clone())
        .collect::<Vec<_>>();
    if handlers.len() != 1 {
        return Err(format!("expected the child handler in the reachable closure, found {handlers:?}"));
    }
    ace_av_core::mir_verify::verify_mir(&mir)
        .map(|_| "verified".to_string())
        .map_err(|error| format!("{error:?}"))
}

/// 子控件的 handler 把列表型输入参数存进模型字段，之后再遍历它、再读它的长度；
/// handler 的 MIR 通过校验。
#[test]
fn p1146_a_handler_may_keep_reading_an_input_list_it_stored_into_a_model_field() {
    let compiled = compile(CHILD);
    verify_reachable_mir(&compiled)
        .expect("storing an input list into a model field must not consume its source");
}

/// 对照一：同一结构去掉「存入」后本就能通过——判别力来自存入后的读取。
#[test]
fn p1146_the_same_child_without_the_store_passes_mir_verification() {
    let child = CHILD.replace("            .mirror = .tags
", "");
    let compiled = compile(&child);
    verify_reachable_mir(&compiled).expect("no store, no move");
}

/// 对照二（既有规则不变）：**局部**列表存进模型字段是一次转移，之后再读它仍然报
/// use-after-move（PLAN-107 的重叠转移规则）。VM 作者源里的这种写法由宿主 prep
/// 改写成先拷贝再存，不在这里放宽。
#[test]
fn p1146_a_local_list_stored_into_a_model_field_is_still_transferred() {
    let child = CHILD.replace(
        "            .total = .total + arr.len() + .tags.len()",
        "            .kept = arr
            .total = .total + arr.len() + .tags.len()",
    );
    assert!(child.contains(".kept = arr"), "fixture did not change");
    let compiled = compile(&child);
    let error = verify_reachable_mir(&compiled)
        .expect_err("a local list stored into a model field is transferred");
    assert!(error.contains("mir.use-after-move"), "{error}");
}

/// 子控件的视图片段把列表型输入参数遍历两次、再读一次长度；MIR 通过校验。
#[test]
fn p1146_a_view_may_iterate_its_list_input_more_than_once() {
    let compiled = compile(VIEW_CHILD);
    verify_reachable_mir(&compiled)
        .expect("the input parameter slot stays readable across the loops");
}
