//! PLAN-116（U05 030 真语料）：顶层 helper 的 `str` **结果位**在受检包面上是借用。
//!
//! 030 `player_store.at` 顶部有
//!
//! ```text
//! fn fmt_clock(sec float) str {
//!     ...
//!     return mm_str + ":" + ss_str
//! }
//! ```
//!
//! R-14 把这个 helper 带到每个消费单元后，五个模块都在这条 `return` 上报
//! `source.type-mismatch: expected str, found Str`。VM/TS 语料按旧拼写规则写
//! （`str` 在返回位是 owned）；受检包面则把结果位的 `str` 当**借用结果**，并且
//! 这是内存安全规则而不是漏放行：资源规划（`text_resources`）对 owned 文本有真实
//! 的释放计划，借用结果若指向函数退出时释放的 owned 临时值即悬垂，所以
//! `verify.borrow-escape` 拒绝它。owned 结果的拼写是 `Str`。
//!
//! 020/030 是冻结输入，不能改源；拼写归一在**使用路径**完成（auto-ui 的包面 prep
//! `prepare_package_source` 把顶层 helper 的结果 `str` 等长改写成 `Str`）。本文件
//! 钉住语言侧的边界，使那处归一不会被误当成可以撤掉的放宽：
//! * `-> str` 返回 owned 拼接：具名拒（`source.type-mismatch`）；
//! * `-> Str` 返回 owned 拼接、字面量：通过；返回借用局部/参数：按值拷贝后通过；
//! * 非 AGE 面不受任何影响（普通 Auto 受检面同样精确）。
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

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn compile(units: &[PackageModuleInput]) -> Result<(), String> {
    compile_age_package(units, "app::main", LegacyWidgetAlias::Accept, &caps())
        .map(|_| ())
        .map_err(|ds| {
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join(" | ")
        })
}

/// 030 `fmt_clock` 的原形（结果位按作者拼写 `str`）。
fn fmt_clock(result: &str) -> String {
    format!(
        "fn fmt_clock(sec float) {result} {{\n\
        \x20   var mm float = math.floor(sec / 60.0)\n\
        \x20   var ss float = math.floor(sec - mm * 60.0)\n\
        \x20   var mm_str str = mm.to_string()\n\
        \x20   if mm < 10.0 {{\n\
        \x20       mm_str = \"0\" + mm_str\n\
        \x20   }}\n\
        \x20   var ss_str str = ss.to_string()\n\
        \x20   if ss < 10.0 {{\n\
        \x20       ss_str = \"0\" + ss_str\n\
        \x20   }}\n\
        \x20   return mm_str + \":\" + ss_str\n\
        }}\n"
    )
}

#[test]
fn p116_borrowed_str_result_refuses_owned_text_by_name() {
    // 边界：`-> str` 是借用结果，不得返回 owned 拼接（资源规划会释放它）。
    for (name, body) in [
        ("local", "    var s str = sec.to_string()\n    return s\n"),
        ("literal concat", "    return \"a\" + \"b\"\n"),
        ("local concat", "    var s str = \"a\"\n    return s + \":\" + s\n"),
    ] {
        let source = format!("fn shape(sec float) str {{\n{body}}}\n");
        let refused = compile(&[unit("main", &source)])
            .err()
            .unwrap_or_else(|| panic!("a borrowed `str` result returning {name} must stay refused"));
        assert!(
            refused.contains("source.type-mismatch") && refused.contains("expected str, found Str"),
            "`str` result returning {name}: expected the named refusal, got {refused}"
        );
    }
    // 完整的 fmt_clock 原形同样被拦——这正是使用路径要做拼写归一的原因。
    let refused = compile(&[unit("main", &fmt_clock("str"))])
        .err()
        .expect("the authored `str` spelling cannot return the concatenation");
    assert!(
        refused.contains("source.type-mismatch"),
        "expected the named refusal, got {refused}"
    );
}

#[test]
fn p116_owned_str_result_compiles_every_text_source() {
    // owned 拼写：owned 拼接与字面量直接成立；借用局部/参数按值拷贝后成立。
    compile(&[unit("main", &fmt_clock("Str"))]).unwrap_or_else(|e| panic!("`Str` result must compile: {e}"));
    for (name, source) in [
        ("literal", "fn shape(sec float) Str {\n    return \"a\"\n}\n".to_string()),
        ("borrowed local", "fn shape(sec float) Str {\n    var s str = \"a\"\n    return s\n}\n".to_string()),
        ("borrowed parameter", "fn shape(part str) Str {\n    return part\n}\n".to_string()),
        (
            "call of an owned helper",
            format!("fn shape(sec float) Str {{\n    return fmt_clock(sec) + \"!\"\n}}\n{}", fmt_clock("Str")),
        ),
    ] {
        compile(&[unit("main", &source)])
            .unwrap_or_else(|e| panic!("`Str` result returning {name} must compile: {e}"));
    }
}

#[test]
fn p116_owned_result_still_refuses_a_non_text_value() {
    let refused = compile(&[unit("main", "fn shape(sec float) Str {\n    return sec\n}\n")])
        .expect_err("a float result from a text function must stay refused");
    assert!(
        refused.contains("source.type-mismatch"),
        "expected the exact-type refusal, got {refused}"
    );
}
