//! PLAN-1134（T-02）：AGE 两面的 `~T` / `.wait` 文档面。
//!
//! 交付面：① 普通 helper 可声明 `fn f() ~T`（`Future<T>` 同义），调用点以
//! `.wait` 取 payload；② handler 与普通模块函数都能等待（嵌套 helper 逐层
//! 传递）；③ 未等待的 `~T` 值当 `T` 用 = 源位置具名错型；④ 非 `~T` 值的
//! `.wait` 具名拒绝；⑤ 两种旧的 `await` 写法均在源码阶段拒绝。
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package;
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

const CONSUMER: &str =
    "use sys_store: SysStore\nwidget App {\n    view {\n        text \"x\" {\n        }\n    }\n}\n";

fn store(imports: &str, on: &str) -> String {
    format!(
        "use helpers: {imports}\nstore SysStore {{\n    model {{\n        var n int = 0\n    }}\n\n    msg {{ Init }}\n\n    on {{\n        .Init -> {{\n{on}        }}\n    }}\n}}\n"
    )
}

fn compile(helper: &str, imports: &str, on: &str) -> Result<(), Vec<String>> {
    let store_src = store(imports, on);
    let units = [
        unit("helpers", helper),
        unit("sys_store", &store_src),
        unit("main", CONSUMER),
    ];
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    compile_age_package(&units, "app::main", LegacyWidgetAlias::Accept, &caps)
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect()
        })
}

#[test]
fn p1134_age_await_compiles_in_handlers_and_module_fns() {
    // Handler awaits an imported helper.
    assert!(
        compile(
            "pub fn later() ~int { return 1 }\n",
            "later",
            "            let v = later().wait\n            .n = v\n",
        )
        .is_ok(),
        "a store handler must await a `~T` helper"
    );
    // Nested helper: outer `~T` awaits inner `~T`.
    assert!(
        compile(
            "pub fn inner() ~int { return 1 }\npub fn outer() ~int { let v = inner().wait\nreturn v }\n",
            "outer",
            "            let v = outer().wait\n            .n = v\n",
        )
        .is_ok(),
        "a `~T` helper must await another `~T` helper"
    );
    // Plain module fn awaits and returns the payload.
    assert!(
        compile(
            "pub fn inner() ~int { return 1 }\npub fn useIt() int { let v = inner().wait\nreturn v }\n",
            "useIt",
            "            let v = useIt()\n            .n = v\n",
        )
        .is_ok(),
        "a plain module fn must await a `~T` helper and return `T`"
    );
    // `Future<T>` is the same document type as `~T`.
    assert!(
        compile(
            "pub fn later() Future<int> { return 1 }\n",
            "later",
            "            let v = later().wait\n            .n = v\n",
        )
        .is_ok(),
        "`Future<T>` must be equivalent to `~T` on the AGE faces"
    );
}

#[test]
fn p1134_age_await_rejects_unawaited_future_as_value() {
    let errors = compile(
        "pub fn later() ~int { return 1 }\n",
        "later",
        "            let v int = later()\n            .n = v\n",
    )
    .expect_err("using an un-awaited `~T` value as `int` must be rejected");
    assert!(
        errors.iter().any(|e| e.starts_with("source.type-mismatch")),
        "expected a named type mismatch, got {errors:?}"
    );
}

#[test]
fn p1134_age_await_rejects_non_deferred_operand() {
    let errors = compile(
        "pub fn plain() int { return 1 }\n",
        "plain",
        "            let v = plain().wait\n            .n = v\n",
    )
    .expect_err("`.wait` on a plain value must be rejected");
    assert!(
        errors.iter().any(|e| e.starts_with("source.age.await")),
        "expected the named `source.age.await` rejection, got {errors:?}"
    );
}

#[test]
fn p1134_age_await_rejects_retired_spellings() {
    for wait in ["await later()", "later().await"] {
        let errors = compile(
            "pub fn later() ~int { return 1 }\n",
            "later",
            &format!("            let v = {wait}\n            .n = v\n"),
        )
        .expect_err("retired syntax must fail in the AGE package");
        assert!(
            errors.iter().any(|e| e.starts_with("source.syntax") && e.contains("future.wait")),
            "expected a migration diagnostic for {wait}, got {errors:?}"
        );
    }
}
