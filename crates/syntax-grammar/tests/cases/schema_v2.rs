//! Schema v2 / Scanner v3 / Parser v4 conformance tests (PLAN-1310 / PLAN-006).

use ace_syntax_grammar::compile;
use ace_syntax_runtime::cst::reconstruct;
use ace_syntax_runtime::edit::incremental_reparse;
use ace_syntax_runtime::lexer::{lex_all, CompiledScanner};
use ace_syntax_runtime::parse::parse_snapshot;
use ace_syntax_runtime::program::{Budget, Matcher};
use ace_syntax_runtime::snapshot::{Edit, EditRequest, PageStore, Snapshot};
use std::rc::Rc;

#[test]
fn v2_literal_ignore_case_and_ident_boundary() {
    let src = r#"
grammar(name: "sqlmini", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        kw-select { literal: "SELECT", ignore-case: true }
        kw-from { literal: "FROM", ignore-case: true }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
    }
    rules {
        program { many { ref(of: "query") } }
        query {
            tok(of: "kw-select")
            tok(of: "ident")
            tok(of: "kw-from")
            tok(of: "ident")
        }
    }
}
"#;
    let p = compile(src).expect("compile");
    assert!(p.uses_v2_extensions());
    assert_eq!(p.schema_version, 2);
    assert!(matches!(
        p.scanner.rules[1].matcher,
        Matcher::LiteralIgnoreCase(ref s) if s == "SELECT"
    ));
    let cs = CompiledScanner::compile(&p).unwrap();
    let store = Rc::new(PageStore::new());
    let text = "sElEcT select_all fRoM users";
    let snap = Snapshot::from_text(&store, text);
    let out = parse_snapshot(&p, &cs, &snap, &Budget::default()).unwrap();
    assert!(out.tree.diags.is_empty(), "diags: {:?}", out.tree.diags);
    out.tree.assert_lossless(&snap).unwrap();
    assert_eq!(reconstruct(&out.tree, &snap).unwrap(), text.as_bytes());
}

#[test]
fn v2_delimited_string_multiline_escape_and_eof_error() {
    let src = r#"
grammar(name: "strmini", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        ml-str { delim: "\"\"\"", escape: true }
        dollar-str { delim: "$$", escape: false }
        eq { literal: "=" }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
    }
    rules {
        program { many { ref(of: "assign") } }
        assign {
            tok(of: "ident")
            tok(of: "eq")
            ref(of: "rhs")
        }
        rhs {
            alt { tok(of: "ml-str") }
            alt { tok(of: "dollar-str") }
        }
    }
}
"#;
    let p = compile(src).expect("compile");
    assert!(p.uses_v2_extensions());
    let cs = CompiledScanner::compile(&p).unwrap();
    let store = Rc::new(PageStore::new());
    let ok_text = "a = \"\"\"hello \\\"\"\" world\nnext line\"\"\"\nb = $$body\nline2$$";
    let snap_ok = Snapshot::from_text(&store, ok_text);
    let out_ok = parse_snapshot(&p, &cs, &snap_ok, &Budget::default()).unwrap();
    assert!(out_ok.tree.diags.is_empty(), "diags: {:?}", out_ok.tree.diags);
    out_ok.tree.assert_lossless(&snap_ok).unwrap();

    // Unterminated delimited string produces lex error to EOF and stays lossless.
    let bad_text = "a = $$unterminated";
    let snap_bad = Snapshot::from_text(&store, bad_text);
    let lex_bad = lex_all(&p, &cs, &snap_bad).unwrap();
    assert!(!lex_bad.diags.is_empty(), "unterminated delim string must error");
    assert_eq!(lex_bad.tokens.last().unwrap().end, bad_text.len() as u64);
    let out_bad = parse_snapshot(&p, &cs, &snap_bad, &Budget::default()).unwrap();
    out_bad.tree.assert_lossless(&snap_bad).unwrap();
}

#[test]
fn v2_indent_stack_lossless_and_incremental_parity() {
    let src = r###"
grammar(name: "indmini", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r" }
        comment(trivia: true) { line-comment: "#" }
        nl { literal: "\n" }
        indent { synthetic: "indent" }
        dedent { synthetic: "dedent" }
        kw-def { literal: "def" }
        kw-return { literal: "return" }
        colon { literal: ":" }
        lparen { literal: "(" }
        rparen { literal: ")" }
        eq { literal: "=" }
        number { charset: "0-9", cont: "0-9" }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
    }
    indent {
        newline: "nl"
        indent: "indent"
        dedent: "dedent"
        ws: "ws"
        comment: "comment"
        tab-width: 4
    }
    rules {
        program { many { ref(of: "stmt") } }
        stmt {
            alt { ref(of: "def-stmt") }
            alt { ref(of: "return-stmt") }
            alt { ref(of: "assign-stmt") }
        }
        def-stmt {
            tok(of: "kw-def")
            tok(of: "ident", field: "name")
            tok(of: "lparen")
            tok(of: "rparen")
            tok(of: "colon")
            ref(of: "block")
        }
        block {
            tok(of: "nl")
            tok(of: "indent")
            ref(of: "stmt")
            many { ref(of: "stmt") }
            tok(of: "dedent")
        }
        return-stmt {
            tok(of: "kw-return")
            tok(of: "number")
            tok(of: "nl")
        }
        assign-stmt {
            tok(of: "ident")
            tok(of: "eq")
            tok(of: "number")
            tok(of: "nl")
        }
    }
}
"###;
    let p = compile(src).expect("compile");
    assert!(p.uses_v2_extensions());
    let cs = CompiledScanner::compile(&p).unwrap();
    let store = Rc::new(PageStore::new());
    let v1 = "# header\n\ndef foo():\n    # inside\n\n    x = 1\n    return 2\ny = 3";
    let s1 = Snapshot::from_text(&store, v1);
    let out1 = parse_snapshot(&p, &cs, &s1, &Budget::default()).unwrap();
    assert!(out1.tree.diags.is_empty(), "diags: {:?}", out1.tree.diags);
    out1.tree.assert_lossless(&s1).unwrap();
    assert_eq!(reconstruct(&out1.tree, &s1).unwrap(), v1.as_bytes());

    let pos = v1.find("x = 1").unwrap() as u64;
    let s2 = s1
        .edit(&EditRequest {
            base_revision: s1.revision(),
            edits: vec![Edit {
                start: pos,
                end: pos + 5,
                insert: b"x = 99".to_vec(),
            }],
        })
        .unwrap();
    let inc = incremental_reparse(
        &p,
        &cs,
        &out1,
        &s1,
        &s2,
        &[Edit {
            start: pos,
            end: pos + 5,
            insert: b"x = 99".to_vec(),
        }],
        &Budget::default(),
    )
    .unwrap();
    let fresh = parse_snapshot(&p, &cs, &s2, &Budget::default()).unwrap();
    inc.tree.assert_lossless(&s2).unwrap();
    assert_eq!(inc.tree.canonical(), fresh.tree.canonical());
}

#[test]
fn v2_container_reuse_and_finish_trailing_trivia() {
    let src = r#"
grammar(name: "jsonmini", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        lbrace { literal: "{" }
        rbrace { literal: "}" }
        colon { literal: ":" }
        comma { literal: "," }
        ident { charset: "a-zA-Z_", cont: "a-zA-Z0-9_" }
        number { charset: "0-9", cont: "0-9" }
    }
    rules {
        program { ref(of: "obj") }
        obj {
            tok(of: "lbrace")
            opt { ref(of: "members") }
            tok(of: "rbrace")
        }
        members {
            ref(of: "pair")
            many { ref(of: "comma-pair") }
        }
        comma-pair(reuse: true) {
            tok(of: "comma")
            ref(of: "pair")
        }
        pair(reuse: true) {
            tok(of: "ident", field: "key")
            tok(of: "colon")
            tok(of: "number", field: "value")
        }
    }
}
"#;
    let p = compile(src).expect("compile");
    assert!(p.uses_v2_extensions());
    let cs = CompiledScanner::compile(&p).unwrap();
    let store = Rc::new(PageStore::new());

    // Build container with 50 entries plus trailing whitespace trivia at EOF.
    let mut text = String::from("{");
    for i in 0..50 {
        if i > 0 {
            text.push_str(", ");
        }
        text.push_str(&format!("k{i}: {i}"));
    }
    text.push_str("}   \n  ");

    let s1 = Snapshot::from_text(&store, &text);
    let out1 = parse_snapshot(&p, &cs, &s1, &Budget::default()).unwrap();
    assert!(
        out1.tree.diags.is_empty(),
        "trailing trivia must not produce spurious diagnostic: {:?}",
        out1.tree.diags
    );
    out1.tree.assert_lossless(&s1).unwrap();
    assert!(!out1.tree.reuse_units.is_empty());

    let edit_pos = text.find("k25: 25").unwrap() as u64 + 5;
    let edit = Edit {
        start: edit_pos,
        end: edit_pos + 2,
        insert: b"999".to_vec(),
    };
    let s2 = s1
        .edit(&EditRequest {
            base_revision: s1.revision(),
            edits: vec![edit.clone()],
        })
        .unwrap();
    let inc = incremental_reparse(&p, &cs, &out1, &s1, &s2, &[edit], &Budget::default()).unwrap();
    let fresh = parse_snapshot(&p, &cs, &s2, &Budget::default()).unwrap();
    assert!(inc.fallback.is_none());
    assert!(inc.reused_decls > 0, "expected container @reuse hits");
    inc.tree.assert_lossless(&s2).unwrap();
    assert_eq!(inc.tree.canonical(), fresh.tree.canonical());
}
