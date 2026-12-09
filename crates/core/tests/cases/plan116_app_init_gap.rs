//! PLAN-116（U05 020 真语料）：**跨行字符串作二元运算的右操作数**在受检 parser 上
//! 被拒——这是新旧两套 parser 共有的行敏感规则，本文件钉住它。
//!
//! 020 `app.at` 的 `.Init` 用多行字符串拼日志：
//!
//! ```text
//! pins = pins + "log\tinfo\t[music-scan] response arrived (parsed ok)
//! "
//! ```
//!
//! 这使整个 `widget` 项回退成 `expected fn, found widget`。
//!
//! 定位过程中的两次修正（2026-11-24）：
//! * **与"裸名赋值"无关**：`.field = .field + "…⏎"`、`var q = x + "…⏎"` 同样被拒。
//! * **成因是锚点检查**：`pratt` 在运算符之后给右操作数设"必须落在运算符所在行"的
//!   锚点；跨行 token（多行字符串）的行按 PLAN-927 取**结束行**，于是起于同一行的
//!   多行字符串被判成续行。旧的手写 parser（`parser.rs` 的 anchored primary）是同一
//!   条判定，运行时（`syntax_runtime::parse::consume` 的 `expr_anchor`）与之对齐——
//!   只是运行时这条检查不带诊断文本，所以只看得到外层的项回退。
//!
//! 首个 primary 不设锚点、括号内不设锚点，所以下面三形都能解析：
//! `x = "…⏎"`、`x = "…⏎" + y`、`x = (y + "…⏎")`。
//!
//! 020/030 是冻结输入；改写在**使用路径**完成（auto-ui 的包面 prep 给这类右操作数
//! 加一对括号，语义中性）。本文件钉住语言侧边界，使那处改写不会被误当成多余的
//! 迁就。
use ace_core::source::packages::{parse_package_source_age, PACKAGES_CAPABILITY};

fn parse(source: &str) -> Result<(), String> {
    parse_package_source_age(
        source,
        &[PACKAGES_CAPABILITY.to_string()],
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

fn widget(handler_body: &str) -> String {
    format!(
        "widget App {{\n\
        \x20   msg {{ Init }}\n\
        \x20   model {{ var cmd str = \"\" }}\n\
        \x20   view {{ text \"x\" {{ }} }}\n\
        \x20   on {{\n\
        \x20       .Init -> {{\n\
        \x20           var pins str = \"\"\n\
        {handler_body}\
        \x20       }}\n\
        \x20   }}\n\
        }}\n"
    )
}

/// 一个跨行字符串字面量：内容以换行结尾，闭合引号独占一行。
const MULTILINE: &str = "\"log\tinfo\tresponse arrived\n\"";

#[test]
fn p116_multiline_string_as_a_right_operand_is_refused_by_the_parser() {
    // 跨行字符串跟在二元运算符之后：不带括号的表达式被判成跨行续写，整项回退。
    for (name, statement) in [
        ("bare assign", format!("            pins = pins + {MULTILINE}\n")),
        ("bare assign, no self reference", format!("            pins = \"a\" + {MULTILINE}\n")),
        ("field assign", format!("            .cmd = .cmd + {MULTILINE}\n")),
        ("hook-local let", format!("            var q str = pins + {MULTILINE}\n")),
    ] {
        let refused = parse(&widget(&statement))
            .err()
            .unwrap_or_else(|| panic!("{name}: a multi-line right operand must stay refused"));
        assert!(
            refused.contains("source.syntax"),
            "{name}: expected the parser refusal, got {refused}"
        );
    }
}

#[test]
fn p116_multiline_string_elsewhere_parses() {
    // 首个 primary（赋值右值整体、左操作数）与括号内的多行字符串都不设锚点。
    for (name, statement) in [
        ("whole right-hand side", format!("            pins = {MULTILINE}\n")),
        ("left operand", format!("            pins = {MULTILINE} + pins\n")),
        ("parenthesized", format!("            pins = (pins + {MULTILINE})\n")),
        ("parenthesized operand", format!("            pins = pins + ({MULTILINE})\n")),
    ] {
        parse(&widget(&statement))
            .unwrap_or_else(|e| panic!("{name}: this multi-line shape must parse: {e}"));
    }
    // 对照：不跨行的拼接本来就是通的。
    parse(&widget("            pins = pins + \"same line\"\n"))
        .unwrap_or_else(|e| panic!("a single-line concatenation must parse: {e}"));
}
