//! PLAN-979 T-H0-I：`auto-source` 的 `age-h0` 领域面（AGE node/view/text）。
//!
//! 证据面（语法层，非产品运行）：真实共享语法源 + 槽位限定拼写事实源 →
//! 冻结 H0 输入解析为声明；普通 Auto 功能（函数/`let`/调用/文本）与 AGE
//! 结构在同一文件里共存；槽位之外的拼写不被领域化；拒绝保原 span。

use ace_syntax_grammar::compile_profile;

const SOURCE: &str = include_str!("../../../../grammars/auto-source.at");

const H0_LITERAL: &str = "node Hello {\n    view {\n        text \"Hello\" {}\n    }\n}\n";

const H0_FUNCTION: &str = r#"fn hello_text() str {
    return "你好"
}
node Hello {
    view {
        text hello_text() {}
    }
}
"#;

struct Grammar {
    program: ace_syntax_runtime::program::GrammarProgram,
    scanner: ace_syntax_runtime::lexer::CompiledScanner,
}

impl Grammar {
    fn load(profile: &str) -> Grammar {
        let program =
            compile_profile(SOURCE, profile).unwrap_or_else(|d| panic!("{profile}: {d:?}"));
        let scanner =
            ace_syntax_runtime::lexer::CompiledScanner::compile(&program).expect("scanner");
        Grammar { program, scanner }
    }

    fn parse(&self, text: &str) -> ace_syntax_runtime::parse::ParseOutput {
        use ace_syntax_runtime::parse::parse_snapshot_with_ctx;
        use ace_syntax_runtime::program::Budget;
        use ace_syntax_runtime::snapshot::{PageStore, Snapshot};
        let snap = Snapshot::from_text(&std::rc::Rc::new(PageStore::new()), text);
        let ctx = TextSource { snap: &snap };
        let out = parse_snapshot_with_ctx(
            &self.program,
            &self.scanner,
            &snap,
            &Budget::default(),
            Some(&ctx),
        )
        .expect("parse");
        out.tree.assert_lossless(&snap).expect("lossless CST");
        out
    }
}

struct TextSource<'s> {
    snap: &'s ace_syntax_runtime::snapshot::Snapshot,
}

impl<'s> ace_syntax_runtime::parse::CtxTokenText for TextSource<'s> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.snap
            .read_bytes(start, end)
            .map(|b| b == want.as_bytes())
            .unwrap_or(false)
    }
}

#[test]
fn aac_pipe_role_is_decided_by_the_raw_text_slot() {
    let grammar = Grammar::load("aac");
    let source = concat!(
        "fn mask(text int) int { return text | 1 }\n",
        "fn tail(text int) int {\n    text | 1\n}\n",
        "widget Demo { view {\r\n",
        "    text | unmatched \" and /* is raw\r\n",
        "    if (text | 1) > 0 || false { text | 图例 - Slide 2 }\n",
        "} }\n",
        "fn last() int { return 4 | 1 }\n",
    );
    let parsed = grammar.parse(source);
    assert!(!parsed.tree.has_errors(), "{:?}", parsed.tree.diags);
    assert!(parsed.lex_diags.is_empty(), "{:?}", parsed.lex_diags);
    assert_eq!(parsed.tree.decls.len(), 4);
    let pipes: Vec<_> = parsed
        .tokens
        .iter()
        .filter_map(|token| {
            let span = &source[token.start as usize..token.end as usize];
            span.starts_with('|')
                .then(|| (grammar.program.token_name(token.token), span))
        })
        .collect();
    assert_eq!(
        pipes,
        [
            ("vbar", "|"),
            ("vbar", "|"),
            ("age-line-text", "| unmatched \" and /* is raw"),
            ("vbar", "|"),
            ("oror", "||"),
            ("age-line-text", "| 图例 - Slide 2 "),
            ("vbar", "|"),
        ]
    );
}

#[test]
fn aac_edit_preserves_pipe_roles_and_grafts_ordinary_declarations() {
    use ace_syntax_runtime::edit::{incremental_reparse, FallbackReason};
    use ace_syntax_runtime::program::Budget;
    use ace_syntax_runtime::snapshot::{Edit, EditRequest, PageStore, Snapshot};

    let grammar = Grammar::load("aac");
    let ordinary = concat!(
        "fn mask(text int) int { return text | 1 }\n",
        "widget Demo { view { text \"old\" {} } }\n",
        "fn footer() int { return 4 | 1 }\n",
        "fn other() int { return 7 }\n",
    );
    for (before, replace, insert, fallback) in [
        (ordinary.to_owned(), "| 1", "| 3", None),
        (
            ordinary.to_owned(),
            "\"old\" {}",
            "| caption",
            Some(FallbackReason::ContextualLineText),
        ),
        (
            ordinary.to_owned(),
            "\"old\" {}",
            "| unmatched \"",
            Some(FallbackReason::NoConvergence),
        ),
        (
            ordinary.replace("\"old\" {}", "| unmatched \""),
            "| unmatched \"",
            "\"old\" {}",
            Some(FallbackReason::ContextualLineText),
        ),
    ] {
        let old = grammar.parse(&before);
        let snap = Snapshot::from_text(&std::rc::Rc::new(PageStore::new()), &before);
        let at = before.find(replace).unwrap();
        let edits = vec![Edit {
            start: at as u64,
            end: (at + replace.len()) as u64,
            insert: insert.as_bytes().to_vec(),
        }];
        let new = snap
            .edit(&EditRequest {
                base_revision: snap.revision(),
                edits: edits.clone(),
            })
            .unwrap();
        let actual = incremental_reparse(
            &grammar.program,
            &grammar.scanner,
            &old,
            &snap,
            &new,
            &edits,
            &Budget::default(),
        )
        .unwrap();
        let expected = grammar.parse(&before.replacen(replace, insert, 1));
        assert_eq!(actual.tree.canonical(), expected.tree.canonical());
        assert_eq!(actual.tokens, expected.tokens);
        assert!(!actual.tree.has_errors());
        assert_eq!(actual.fallback, fallback);
        if actual.fallback.is_none() {
            assert!(actual.reused_decls > 0);
        }
    }
}

#[test]
fn age_package_computed_conditional_accepts_block_branches() {
    let grammar = Grammar::load("age-package");
    let source = r#"widget App {
    msg { Init }
    model { var error str = "" }
    computed {
        failed => if .error != "" { true } else { false }
    }
    view { text "gallery" {} }
}
"#;
    let valid = grammar.parse(source);
    assert!(valid.tree.diags.is_empty(), "{:?}", valid.tree.diags);
    assert!(!valid.tree.has_errors());
    assert_eq!(valid.tree.decls.len(), 1);

    let invalid = grammar.parse(&source.replace("else { false }", "else { false"));
    assert!(
        invalid.tree.has_errors(),
        "reject an unclosed computed branch"
    );
}

#[test]
fn p979_age_h0_literal_source_parses_as_one_declaration() {
    let g = Grammar::load("age-h0");
    let out = g.parse(H0_LITERAL);
    assert!(out.tree.diags.is_empty(), "{:?}", out.tree.diags);
    assert!(!out.tree.has_errors(), "clean H0 literal source");
    assert_eq!(out.tree.decls.len(), 1, "one AGE node declaration");
}

#[test]
fn p979_age_h0_function_expression_shares_the_ordinary_surface() {
    let g = Grammar::load("age-h0");
    let out = g.parse(H0_FUNCTION);
    assert!(out.tree.diags.is_empty(), "{:?}", out.tree.diags);
    // 两个声明：普通 fn + AGE node（同一 grammar 程序，同一 parse 路径）。
    assert_eq!(out.tree.decls.len(), 2, "fn + node declarations");
}

#[test]
fn p979_age_h0_ordinary_spellings_stay_ordinary_identifiers() {
    let g = Grammar::load("age-h0");
    // `node`/`text`/`widget` 不是保留字：普通绑定与函数名照常。
    for src in [
        "fn node() int {\n    return 1\n}\n",
        "fn on(model int) int {\n    let text = model + 1\n    let widget = text + 1\n    return widget\n}\n",
    ] {
        let out = g.parse(src);
        assert!(
            !out.tree.has_errors(),
            "ordinary spelling must stay ordinary in age-h0: {src}\n{:?}",
            out.tree.diags
        );
    }
}

#[test]
fn p979_age_h0_wrong_component_spelling_is_rejected_at_the_slot() {
    let g = Grammar::load("age-h0");
    let src = "node Hello {\n    panel {\n        text \"Hello\" {}\n    }\n}\n";
    let out = g.parse(src);
    assert!(out.tree.has_errors(), "undeclared component must not parse");
    let at = src.find("panel").unwrap();
    assert!(
        out.tree.diags.iter().any(|d| {
            d.message.contains("expected `view`")
                && d.start == at as u64
                && d.end == (at + 5) as u64
        }),
        "slot rejection keeps the word's span: {:?}",
        out.tree.diags
    );
}

#[test]
fn p979_age_h0_unknown_attribute_in_component_body_is_rejected() {
    let g = Grammar::load("age-h0");
    let src = "node Hello {\n    view {\n        text \"Hello\" { size: 12 }\n    }\n}\n";
    let out = g.parse(src);
    assert!(
        out.tree.has_errors(),
        "attributes are outside the H0 slice and must not be silently dropped"
    );
}

#[test]
fn p979_age_h0_widget_head_is_the_same_role_alias() {
    // 语法层：`widget` 与 `node` 是同一 role 的两个声明拼写（兼容策略在
    // 领域前门按配置决定接纳/受控拒绝，这里只核 Schema 数据与解析）。
    let g = Grammar::load("age-h0");
    let role_of = |name: &str| {
        g.program
            .ctx_names
            .iter()
            .find(|n| n.name == name)
            .map(|n| n.role.clone())
            .expect(name)
    };
    assert_eq!(role_of("age-node-head"), role_of("age-widget-head"));
    let out = g.parse("widget App {\n    view {\n        text \"Hello\" {}\n    }\n}\n");
    assert!(!out.tree.has_errors(), "{:?}", out.tree.diags);
}

#[test]
fn p979_age_h0_plain_text_record_face_is_unchanged() {
    // 领域面不污染 plain text-record：同一源在 plain 面里不是 AGE 声明。
    let plain = Grammar::load("text-record");
    let out = plain.parse(H0_LITERAL);
    assert!(
        out.tree.has_errors(),
        "plain text-record must not accept AGE nodes"
    );
    assert!(plain.program.ctx_names.is_empty());
    // 且 plain 面不含领域规则。
    assert!(!plain
        .program
        .rules
        .iter()
        .any(|r| r.name == "age-node-item"));
}

/// PLAN-111（023 真语料）：`tag` 是软关键字 token，作者在 view 循环的**值位**
/// 拿它当绑定名（`for tag in .tags`），并用同一名字作标签按钮的标签
///（`button tag { onclick: .SetTag(tag) }`）。两个 AGE 面同开。
#[test]
fn p111_a_view_loop_value_may_be_spelled_with_the_soft_keyword_tag() {
    const SOURCE: &str = "widget Home {
    view {
        for tag in .tags {
            button tag {
                onclick: .SetTag(tag)
            }
        }
    }
}
";
    for profile in ["age-component", "age-package"] {
        let g = Grammar::load(profile);
        let out = g.parse(SOURCE);
        assert!(out.tree.diags.is_empty(), "{profile}: {:?}", out.tree.diags);
        assert!(
            !out.tree.has_errors(),
            "{profile}: `for tag in` must bind a view loop value"
        );
    }
}

/// 反例：放行只到软关键字 `tag`——语句关键字仍然不能当循环值名。
#[test]
fn p111_a_hard_keyword_still_cannot_name_a_view_loop_value() {
    let g = Grammar::load("age-package");
    let source = "widget Home {\n    view {\n        for return in .tags {\n            text \"x\" {}\n        }\n    }\n}\n";
    let out = g.parse(source);
    assert!(
        out.tree.has_errors(),
        "a hard keyword must not bind a view loop value"
    );
}

/// PLAN-1097 T-03i（D-1097-23 GAP-A / GAP-B）：两处 `age-model-field` /
/// `object-key` 的真实语料形状，修前整个 `widget` 块回退成
/// `expected fn, found widget`（报错文案指向包项，真因在块内）。
///
/// 判别力：撤掉任一备选，对应用例即红——本组只钉形状，不钉产品运行。
#[test]
fn p1097_an_untyped_non_list_model_initializer_parses() {
    // 018 `pages/book_detail.at` 的 `var book = null`。
    let source = "widget Detail {\n    model {\n        var book = null\n    }\n    view {\n        col {\n            text \"probe\"\n        }\n    }\n}\n";
    for profile in ["age-component", "age-package"] {
        let g = Grammar::load(profile);
        let out = g.parse(source);
        assert!(out.tree.diags.is_empty(), "{profile}: {:?}", out.tree.diags);
        assert!(
            !out.tree.has_errors(),
            "{profile}: `var x = null` must parse"
        );
    }
}

/// GAP-A 覆盖整个无类型非列表初值族（`null`/数字/字符串/布尔/对象），不只是 `null`。
#[test]
fn p1097_every_untyped_non_list_model_initializer_parses() {
    for init in ["null", "0", "\"s\"", "true", "{a: 1}"] {
        let source = format!(
            "widget Detail {{\n    model {{\n        var x = {init}\n    }}\n    view {{\n        col {{\n            text \"probe\"\n        }}\n    }}\n}}\n"
        );
        let g = Grammar::load("age-package");
        let out = g.parse(&source);
        assert!(!out.tree.has_errors(), "`var x = {init}` must parse");
    }
}

/// GAP-B：对象字面量的键是硬关键字（041 `.ActConsole` 的 `{type: operation, …}`）。
#[test]
fn p1097_a_hard_keyword_object_key_parses() {
    for key in [
        "type", "fn", "let", "var", "if", "else", "while", "for", "return", "true", "false",
    ] {
        let source = format!(
            "widget App {{\n    on {{\n        .Go -> {{\n            let x = {{{key}: 1}}\n        }}\n    }}\n}}\n"
        );
        let g = Grammar::load("age-package");
        let out = g.parse(&source);
        assert!(
            out.tree.diags.is_empty(),
            "`{{{key}: 1}}` must parse: {:?}",
            out.tree.diags
        );
    }
    // 非首位也必须通过（041 的 `{a: 1, type: 2}` 形）。
    let g = Grammar::load("age-package");
    let out = g.parse("widget App {\n    on {\n        .Go -> {\n            let x = {a: 1, type: 2}\n        }\n    }\n}\n");
    assert!(out.tree.diags.is_empty(), "{:?}", out.tree.diags);
}

/// PLAN-1074 T-03：`to` is the range token (`for i to n`); in object-key
/// position it is DATA — flow-diagram's `{ from: …, to: … }` edge records.
/// Before the alternative the whole view-data list fell back with
/// `unexpected token in a [ … ] view-data list literal`.
#[test]
fn p1074_range_keyword_object_key_parses() {
    let source = "widget Flow {
    model {
        flowEdges = [
            { from: \"start\", to: \"check\", label: \"\" }
        ]
    }
    view {
        col {
            text \"probe\"
        }
    }
}
";
    for profile in ["age-component", "age-package"] {
        let g = Grammar::load(profile);
        let out = g.parse(source);
        assert!(out.tree.diags.is_empty(), "{profile}: {:?}", out.tree.diags);
        assert!(
            !out.tree.has_errors(),
            "{profile}: a `to` object key must parse"
        );
    }
}
