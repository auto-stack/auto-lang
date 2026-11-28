//! PLAN-1154（T-03，027/029 标量克隆）：AGE 包面**布尔控件属性的直读**——
//! 029 `asset_browser.at` 的 `disabled: .locked`（`locked` 是 bool model
//! 字段）真语料形。登记首错（asset_browser:103:31 /
//! collection_view:37:74）：`verify.type-mismatch: owned clone requires the
//! same owned source and result type`——标量（Copy）字段读被包进
//! `OwnedClone`，而 owned 分类对标量无物，校验具名拒；写成
//! `disabled: .locked == true` 即过（Eq 比较按标量读），源里的
//! collection_view 正是这种规避拼写。
//!
//! 本回归锁定修复后的合同：bool/int 属性直读 = 普通标量读（零克隆），
//! 负控保持：owned 集合 clone 的类型不一仍拒。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

fn input(source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(
    source: &str,
) -> Result<
    ace_core::source::age_package::AgePackageCompilation,
    Vec<ace_core::atom_text::Diagnostic>,
> {
    compile_age_package(
        &[input(source)],
        "app::main",
        LegacyWidgetAlias::Accept,
        &[PACKAGES_CAPABILITY.to_string()],
    )
}

/// 029 真语料形：`disabled: .locked` 直读 bool 字段。
#[test]
fn p1154_bool_attribute_reads_the_scalar_field_directly() {
    let source = "widget App {\n    msg { Lock }\n    model { var locked bool = false }\n    on { .Lock -> { .locked = true } }\n    view {\n        col {\n            button (text: \"a\", disabled: .locked) {}\n        }\n    }\n}\n";
    compile(source).expect("a bool control attribute reads the scalar field without an owned clone");
}

/// 同面 sibling：int 字段直读同样必须是标量读（027 的 `.revision` 族）。
#[test]
fn p1154_int_attribute_reads_the_scalar_field_directly() {
    let source = "widget App {\n    msg { Go }\n    model { var revision int = 0 }\n    on { .Go -> { .revision = 1 } }\n    view {\n        text \"t\" {\n            tabindex: .revision\n        }\n    }\n}\n";
    compile(source).expect("an int attribute read stays a scalar read");
}

/// 029 真语料形（head 形参）：`locked` 是 widget 头参数，`disabled: .locked`
/// 直读。登记首错 asset_browser:103:31 的 owned clone 来自形参槽的误包。
#[test]
fn p1154_bool_head_param_attribute_reads_the_scalar_directly() {
    let source = "widget AssetBrowser (locked: bool = false) {\n    msg { Lock }\n    on { .Lock -> { } }\n    view {\n        col {\n            button (text: \"a\", disabled: .locked) {}\n        }\n    }\n}\n";
    compile(source).expect("a bool head-param attribute read stays a scalar read");
}

/// 同根因 sibling：handler 体内 `var x = .locked`（形参读进局部）也不许包
/// OwnedClone（resolve 只读槽克隆位只对 owned 集合/文本克隆）。
#[test]
fn p1154_bool_head_param_local_copy_is_a_plain_read() {
    let source = "widget AssetBrowser (locked: bool = false) {\n    msg { Lock }\n    on {\n        .Lock -> {\n            var was_locked bool = .locked\n            if was_locked {\n            }\n        }\n    }\n    view {\n        text \"t\" {}\n    }\n}\n";
    compile(source).expect("copying a bool head param into a local is a plain scalar read");
}
