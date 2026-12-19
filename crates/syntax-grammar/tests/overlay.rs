use ace_syntax_grammar::{
    compile, compile_overlay, compile_profile_overlay, inspect_overlay_header, CompileDiag,
};
use ace_syntax_runtime::cst::reconstruct;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText};
use ace_syntax_runtime::program::{Budget, GrammarProgram};
use ace_syntax_runtime::program_codec::{decode_program, encode_canonical, LoadBudget};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

struct TextSource<'s> {
    snap: &'s Snapshot,
}

impl<'s> CtxTokenText for TextSource<'s> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.snap
            .read_bytes(start, end)
            .map(|b| b == want.as_bytes())
            .unwrap_or(false)
    }
}

fn parse_and_assert_lossless(prog: &GrammarProgram, src: &str) {
    let cs = CompiledScanner::compile(prog).expect("scanner");
    let snap = Snapshot::from_text(&std::rc::Rc::new(PageStore::new()), src);
    let ctx = TextSource { snap: &snap };
    let out = parse_snapshot_with_ctx(prog, &cs, &snap, &Budget::default(), Some(&ctx))
        .expect("parse");
    assert!(
        !out.tree.has_errors() && out.tree.diags.is_empty(),
        "parse errors for `{src}`: {:?}",
        out.tree.diags
    );
    let rebuilt = reconstruct(&out.tree, &snap).expect("reconstruct");
    assert_eq!(std::str::from_utf8(&rebuilt).expect("utf8"), src);
}

const BASE: &str = r#"
grammar(name: "mini-base", revision: 1, newline: false, stmt-end: ["semi"], sync: ["semi"]) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        line-comment(trivia: true) { line-comment: "//" }
        kw-let { literal: "let" }
        lbrace { literal: "{" }
        rbrace { literal: "}" }
        eq { literal: "=" }
        semi { literal: ";" }
        plus { literal: "+" }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
        int { charset: "0-9" }
    }
    rules {
        program { list { ref(of: "decl") } }
        top-item(slot: true) {}
        decl(recover: true) {
            alt { ref(of: "let-stmt") }
            alt { ref(of: "top-item") }
            alt { ref(of: "expr-stmt") }
        }
        let-stmt {
            tok(of: "kw-let", field: "kw")
            tok(of: "ident", field: "name", cut: true)
            lit(of: "=")
            ref(of: "expr", field: "value")
            lit(of: ";")
        }
        expr-stmt {
            ref(of: "expr", field: "expr")
            lit(of: ";")
        }
        expr {
            pratt(of: "bin")
        }
        atom {
            alt { tok(of: "ident") }
            alt { tok(of: "int") }
        }
    }
    pratt(bin) {
        primary: "atom"
        op(binding: 10, assoc: "left") { of: "+" }
    }
}
"#;

const OV_UI: &str = r#"
grammar(name: "mini-ui", revision: 1, extends: "mini-base") {
    contextual(version: 1) {
        name(kw_node, spelling: "node", token: "ident", role: "node")
        name(kw_view, spelling: "view", token: "ident", role: "view")
    }
    rules {
        view-block {
            name(of: "kw_view", field: "kw")
            lit(of: "{")
            list { ref(of: "let-stmt") }
            lit(of: "}")
        }
    }
    extend(slot: "top-item") {
        node-decl {
            name(of: "kw_node", field: "kw")
            tok(of: "ident", field: "name", cut: true)
            lit(of: "{")
            list { ref(of: "view-block") }
            lit(of: "}")
        }
    }
}
"#;

const OV_UI_REV2: &str = r#"
grammar(name: "mini-ui", revision: 2, extends: "mini-base") {
    contextual(version: 1) {
        name(kw_node, spelling: "node", token: "ident", role: "node")
        name(kw_view, spelling: "view", token: "ident", role: "view")
    }
    rules {
        view-block {
            name(of: "kw_view", field: "kw")
            lit(of: "{")
            list { ref(of: "let-stmt") }
            lit(of: "}")
        }
    }
    extend(slot: "top-item") {
        node-decl {
            name(of: "kw_node", field: "kw")
            tok(of: "ident", field: "name", cut: true)
            lit(of: "{")
            list { ref(of: "view-block") }
            lit(of: "}")
        }
    }
}
"#;

const OV_CONFIG: &str = r#"
grammar(name: "mini-config", revision: 1, extends: "mini-base") {
    contextual(version: 1) {
        name(kw_config, spelling: "config", token: "ident", role: "config")
    }
    rules {
        config-entry {
            tok(of: "ident", field: "key")
            lit(of: "=")
            ref(of: "expr", field: "value")
            lit(of: ";")
        }
    }
    extend(slot: "top-item") {
        config-decl {
            name(of: "kw_config", field: "kw")
            tok(of: "ident", field: "name", cut: true)
            lit(of: "{")
            list { ref(of: "config-entry") }
            lit(of: "}")
        }
    }
}
"#;

fn expect_err(res: Result<ace_syntax_runtime::program::GrammarProgram, Vec<CompileDiag>>) -> Vec<CompileDiag> {
    match res {
        Ok(p) => panic!("expected compile failure, got program `{}`", p.name),
        Err(d) => d,
    }
}

#[test]
fn standalone_base_with_unmounted_empty_slot_parses_losslessly() {
    let prog = compile(BASE).expect("base with empty slot should compile");
    assert_eq!(prog.name, "mini-base");
    assert!(!prog.rules.iter().any(|r| r.name == "top-item"));

    let src = "let node = 1; let view = node + 2;";
    parse_and_assert_lossless(&prog, src);
}

#[test]
fn overlays_compose_deterministically_and_roundtrip_grammar_id() {
    let hdr = inspect_overlay_header(OV_UI).expect("overlay header");
    assert_eq!(hdr.name, "mini-ui");
    assert_eq!(hdr.revision, 1);
    assert_eq!(hdr.extends, "mini-base");

    let base_prog = compile(BASE).expect("base");
    let ui_prog = compile_overlay(BASE, &[OV_UI]).expect("base+ui");
    let cfg_prog = compile_overlay(BASE, &[OV_CONFIG]).expect("base+config");
    let both_ab = compile_overlay(BASE, &[OV_UI, OV_CONFIG]).expect("base+ui+config");
    let both_ba = compile_overlay(BASE, &[OV_CONFIG, OV_UI]).expect("base+config+ui");
    let ui_rev2 = compile_overlay(BASE, &[OV_UI_REV2]).expect("base+ui(rev2)");

    assert_eq!(ui_prog.name, "mini-base+mini-ui");
    assert_eq!(both_ab.name, "mini-base+mini-ui+mini-config");
    assert_eq!(both_ba.name, "mini-base+mini-config+mini-ui");

    // Distinct GrammarIds for every combination, order, and revision bump.
    assert_ne!(base_prog.grammar_id(), ui_prog.grammar_id());
    assert_ne!(ui_prog.grammar_id(), cfg_prog.grammar_id());
    assert_ne!(both_ab.grammar_id(), both_ba.grammar_id());
    assert_ne!(ui_prog.grammar_id(), ui_rev2.grammar_id());

    // Zero wire-format change: canonical encode/decode roundtrip preserves GrammarId identically.
    let bytes = encode_canonical(&both_ab);
    let decoded = decode_program(&bytes, LoadBudget::FromWire).expect("decode roundtrip");
    assert_eq!(decoded.grammar_id(), both_ab.grammar_id());
    assert_eq!(decoded.name, both_ab.name);

    // Contextual keywords stay local: `let node = 1;` and `node + 1;` work alongside `node Counter { ... }`.
    let src = "let node = 1; let view = 2; node + view; node Counter { view { let x = node + 1; } } config App { port = 80; }";
    parse_and_assert_lossless(&both_ab, src);

    // Empty overlay slice matches plain compile byte-for-byte.
    let plain_via_api = compile_profile_overlay(BASE, None, &[]).expect("plain via overlay api");
    assert_eq!(plain_via_api.grammar_id(), base_prog.grammar_id());
    assert_eq!(plain_via_api.name, base_prog.name);
}

#[test]
fn rejects_mismatched_extends_and_unknown_or_non_slot_target() {
    let bad_extends = r#"
    grammar(name: "bad", revision: 1, extends: "other-base") {
        extend(slot: "top-item") { x { tok(of: "int") } }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[bad_extends]));
    assert!(
        diags.iter().any(|d| d.path == "bad/grammar" && d.message.contains("extends")),
        "unexpected diags: {diags:?}"
    );

    let unknown_slot = r#"
    grammar(name: "bad", revision: 1, extends: "mini-base") {
        extend(slot: "missing-slot") { x { tok(of: "int") } }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[unknown_slot]));
    assert!(
        diags.iter().any(|d| d.path == "bad/extend.missing-slot" && d.message.contains("unknown or non-slot")),
        "unexpected diags: {diags:?}"
    );

    let non_slot = r#"
    grammar(name: "bad", revision: 1, extends: "mini-base") {
        extend(slot: "decl") { x { tok(of: "int") } }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[non_slot]));
    assert!(
        diags.iter().any(|d| d.path == "bad/extend.decl" && d.message.contains("non-slot")),
        "unexpected diags: {diags:?}"
    );
}

#[test]
fn rejects_duplicate_token_literal_rule_and_contextual_conflicts() {
    let dup_tok = r#"
    grammar(name: "dup-tok", revision: 1, extends: "mini-base") {
        tokens { ident { charset: "a-z" } }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[dup_tok]));
    assert!(
        diags.iter().any(|d| d.path == "dup-tok/tokens.ident" && d.message.contains("duplicate token")),
        "unexpected diags: {diags:?}"
    );

    let dup_lit = r#"
    grammar(name: "dup-lit", revision: 1, extends: "mini-base") {
        tokens { my-eq { literal: "=" } }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[dup_lit]));
    assert!(
        diags.iter().any(|d| d.path == "dup-lit/tokens.my-eq" && d.message.contains("duplicate token literal")),
        "unexpected diags: {diags:?}"
    );

    let dup_rule = r#"
    grammar(name: "dup-rule", revision: 1, extends: "mini-base") {
        rules { let-stmt { tok(of: "int") } }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[dup_rule]));
    assert!(
        diags.iter().any(|d| d.path == "dup-rule/rules.let-stmt" && d.message.contains("duplicate rule")),
        "unexpected diags: {diags:?}"
    );

    let dup_ctx_id = r#"
    grammar(name: "dup-ctx", revision: 1, extends: "mini-base") {
        contextual(version: 1) {
            name(kw_node, spelling: "widget", token: "ident", role: "widget")
        }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[OV_UI, dup_ctx_id]));
    assert!(
        diags.iter().any(|d| d.path == "dup-ctx/contextual.kw_node" && d.message.contains("duplicate contextual name")),
        "unexpected diags: {diags:?}"
    );

    let role_conflict = r#"
    grammar(name: "role-bad", revision: 1, extends: "mini-base") {
        contextual(version: 1) {
            name(kw_node_alt, spelling: "node", token: "ident", role: "graph-node")
        }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[OV_UI, role_conflict]));
    assert!(
        diags.iter().any(|d| d.path == "role-bad/contextual.kw_node_alt" && d.message.contains("already declares role")),
        "unexpected diags: {diags:?}"
    );
}

#[test]
fn rejects_same_slot_collision_cross_layer_left_recursion_and_nullable_repeat() {
    let collide = r#"
    grammar(name: "ov-collide", revision: 1, extends: "mini-base") {
        contextual(version: 1) {
            name(kw_node_two, spelling: "node", token: "ident", role: "node")
        }
        extend(slot: "top-item") {
            alt-node-decl {
                name(of: "kw_node_two")
                tok(of: "ident")
                lit(of: ";")
            }
        }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[OV_UI, collide]));
    assert!(
        diags.iter().any(|d| d.path == "ov-collide/extend.top-item.alt-node-decl" && d.message.contains("same-slot conflict")),
        "unexpected diags: {diags:?}"
    );

    let lr = r#"
    grammar(name: "ov-lr", revision: 1, extends: "mini-base") {
        extend(slot: "top-item") {
            bad-lr {
                ref(of: "decl")
                lit(of: ";")
            }
        }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[lr]));
    assert!(
        diags.iter().any(|d| d.message.contains("left recursion detected") && d.message.contains("bad-lr")),
        "unexpected diags: {diags:?}"
    );

    let nullable_rep = r#"
    grammar(name: "ov-null", revision: 1, extends: "mini-base") {
        rules {
            maybe-int { opt { tok(of: "int") } }
        }
        extend(slot: "top-item") {
            bad-rep {
                many { ref(of: "maybe-int") }
                lit(of: ";")
            }
        }
    }
    "#;
    let diags = expect_err(compile_overlay(BASE, &[nullable_rep]));
    assert!(
        diags.iter().any(|d| d.path == "ov-null/rules.bad-rep" && d.message.contains("nullable")),
        "unexpected diags: {diags:?}"
    );
}
