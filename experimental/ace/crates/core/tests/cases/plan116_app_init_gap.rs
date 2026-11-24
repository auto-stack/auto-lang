//! PLAN-116（U05 020 真语料）：`app.at` 的 `.Init` 形——**跨行字符串**作为
//! 裸名赋值的末位操作数。
//!
//! 020 的根 handler 用多行字符串拼日志（`pins = pins + "…⏎"`，闭合引号单独
//! 一行）。该形使整项在 `widget` 处回退成 `expected fn, found widget`。
//!
//! 已定位（2026-11-24，删构造 + 最小件二分）：
//! * **与字符串内容无关**：`.field = "a⏎b"`（单行值、多行字符串）**通过**；
//!   `var pins str = ""` 通过；`store.Load()` 只触发逐单元预期的 `.store` 限制。
//! * **触发形**：**裸名赋值**（`pins = …`）的右值是**跨行字符串**（或含跨行
//!   字符串的拼接）。
//! * `unbracketed expression cannot continue across a newline` 守卫**不是**成因
//!   （临时插桩实测该分支未命中）——真因仍在行敏感的赋值/表达式面里，待下一轮
//!   继续定位（本轮把它钉住并留证据）。
//!
//! 面纪律：本用例钉**当前具名拒绝**，闭合后翻转为正例。
use ace_core::source::packages::{parse_package_source_age, PACKAGES_CAPABILITY};

fn caps() -> Vec<String> {
    vec![PACKAGES_CAPABILITY.to_string()]
}

fn parse(source: &str) -> Result<(), String> {
    parse_package_source_age(
        source,
        &caps(),
        ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
        &ace_core::source::age_component::ComponentScenario {
            instances: 0,
            ops: Vec::new(),
        },
        0,
    )
    .map(|_| ())
    .map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join(" | ")
    })
}

/// 020 `app.at` 的最小形：裸名赋值 + 跨行字符串。
const BARE_ASSIGN_MULTILINE: &str = "widget App {\n\
    \x20   msg { Init }\n\
    \x20   model { var n int = 0 }\n\
    \x20   view { text \"x\" { } }\n\
    \x20   on {\n\
    \x20       .Init -> {\n\
    \x20           var pins str = \"\"\n\
    \x20           pins = pins + \"log\tinfo\tresponse arrived\n\
    \"\n\
    \x20       }\n\
    \x20   }\n\
}\n";

/// 对照：同一个跨行字符串写在**字段**赋值里是通的（说明问题在裸名赋值面）。
const FIELD_ASSIGN_MULTILINE: &str = "widget App {\n\
    \x20   msg { Init }\n\
    \x20   model { var cmd str = \"\" }\n\
    \x20   view { text \"x\" { } }\n\
    \x20   on {\n\
    \x20       .Init -> {\n\
    \x20           .cmd = \"log\tinfo\tresponse arrived\n\
    \"\n\
    \x20       }\n\
    \x20   }\n\
}\n";

#[test]
fn p116_bare_assign_multiline_string_is_a_named_gap() {
    let refused = parse(BARE_ASSIGN_MULTILINE)
        .err()
        .unwrap_or_else(|| panic!("a bare-name assignment ending in a multi-line string is still a gap"));
    assert!(
        refused.contains("source.syntax"),
        "expected the pinned syntax refusal, got {refused}"
    );
}

#[test]
fn p116_field_assign_multiline_string_parses() {
    // 对照基线：同一字符串在字段赋值位通过——把缺口钉在"裸名赋值"这一侧。
    parse(FIELD_ASSIGN_MULTILINE)
        .unwrap_or_else(|e| panic!("field assignment with a multi-line string must parse: {e}"));
}
