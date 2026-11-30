//! PLAN-1154（T-03，029 首错前移修复）：AGE 包面**模块 `fn` 体**的
//! `try { … } catch { … }`——029 `app.at` 的 `fn photo_gallery_validate_json`
//! 真语料形（json.parse 失败恢复族）。`try-stmt` 此前只对
//! aggregates/auto/scheduler/auto-packages 开臂；AGE 包面只有 handler
//! 体（`age-on-try`）受理 try，模块 fn 体的合法 VM 写法在包面 CST 被
//! `expected statement, found `try`` 拒，宿主 `load_source` 随后静默落到
//! 组件面，被更早的 `use` 行拒（029 `--source` 首错 @Span{1380,1383}）。
//!
//! resolve 侧 PLAN-117 已接好 text/collections 面的 Try（age-package 属
//! text 面），本刀只开 CST 臂 + 负控（finally / catch 绑定形仍具名拒，
//! fail-closed，与 handler 面同一合同）。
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

fn codes(result: &Result<ace_core::source::age_package::AgePackageCompilation, Vec<ace_core::atom_text::Diagnostic>>) -> Vec<String> {
    match result {
        Ok(_) => Vec::new(),
        Err(ds) => ds.iter().map(|d| d.code.clone()).collect(),
    }
}

/// 029 真语料形：`fn` 体内 `try { json.parse(value) … } catch { … }`。
#[test]
fn p1154_package_module_fn_accepts_try_catch() {
    let source = "fn validate_json(value str) bool {\n    var parsed bool = false\n    try {\n        parsed = true\n    } catch {\n        parsed = false\n    }\n    return parsed\n}\nwidget App {\n    msg { Check }\n    model { var ok bool = false }\n    on { .Check -> { .ok = validate_json(\"x\") } }\n    view { text \"t\" { } }\n}\n";
    compile(source).expect("a package module fn try/catch compiles on the AGE face");
}

/// 负控：`finally` 在 AGE 面仍具名拒（fail-closed，与 handler 面同合同）。
#[test]
fn p1154_package_module_fn_finally_is_named_refused() {
    let source = "fn f() int {\n    try {\n        return 1\n    } catch {\n        return 2\n    } finally {\n    }\n}\nwidget App {\n    msg { Go }\n    model { var n int = 0 }\n    on { .Go -> { .n = f() } }\n    view { text \"t\" { } }\n}\n";
    let result = compile(source);
    assert!(
        codes(&result).iter().any(|c| c == "source.unsupported"),
        "finally stays a named refusal on the AGE face: {result:?}"
    );
}

/// 负控：`catch e {` 错误绑定形仍具名拒。
#[test]
fn p1154_package_module_fn_catch_binding_is_named_refused() {
    let source = "fn f() int {\n    try {\n        return 1\n    } catch e {\n        return 2\n    }\n}\nwidget App {\n    msg { Go }\n    model { var n int = 0 }\n    on { .Go -> { .n = f() } }\n    view { text \"t\" { } }\n}\n";
    let result = compile(source);
    assert!(
        codes(&result).iter().any(|c| c == "source.unsupported"),
        "a catch binding stays a named refusal on the AGE face: {result:?}"
    );
}
