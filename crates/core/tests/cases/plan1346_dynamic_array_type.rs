//! PLAN-1346: the dynamic-array type spelling `[]T` on the ordinary Auto
//! language face is the builtin
//! `List<T>` — one type identity, one interning, the existing element,
//! ownership and rejection rules. The projection builds a `List<elem>`
//! reference from the bracket node (CST keeps the source range), so these
//! tests pin: the HIR type table of a mixed-spelling program equals the
//! `List`-only spelling's; every type position takes the recursive form;
//! malformed forms reject with a positioned diagnostic; the pre-existing
//! contracts (indexing, Python colon, text
//! slice, operator methods, `List<T>.new()`, empty `[]` without context)
//! keep their first diagnostic.

use ace_core::source::compile_language_source;

type First = (String, String, String, usize, usize);

/// The first diagnostic as (stage, code, message, span start, span end).
fn first(src: &str) -> First {
    match compile_language_source(src, "p1346.at", &[]) {
        Ok(_) => panic!("expected a compile diagnostic, got success"),
        Err(ds) => {
            let d = &ds[0];
            (
                format!("{:?}", d.stage).to_lowercase(),
                d.code.clone(),
                d.message.clone(),
                d.span.start,
                d.span.end,
            )
        }
    }
}

fn rejects(src: &str, code: &str) -> First {
    let f = first(src);
    assert_eq!(f.1, code, "{f:?}");
    f
}

/// `(id_text, kind)` of every HIR type of the module, spans excluded.
fn table(src: &str) -> Vec<(String, String)> {
    let c = compile_language_source(src, "p1346.at", &[])
        .unwrap_or_else(|d| panic!("compile failed: {d:?}"));
    c.checked.bundle().modules[0]
        .types
        .iter()
        .map(|t| (t.id_text.clone(), format!("{:?}", t.kind)))
        .collect()
}

fn list_types(src: &str) -> Vec<String> {
    table(src)
        .into_iter()
        .filter(|(_, k)| k.starts_with("List"))
        .map(|(id, _)| id)
        .collect()
}

// ---- V-02: one type for every spelling ----------------------------------

/// The four two-dimensional spellings plus `[]mod.Record` share the type
/// table of the `List`-only program: one `t_list_i32` row, no second
/// instance for the bracket spelling.
#[test]
fn plan1346_v02_four_spellings_share_the_list_type_table() {
    let mixed = "type Rec { n int }\nfn main() int {\n var a [][]int = []\n var b []List<int> = []\n var c List<[]int> = []\n var d List<List<int>> = []\n var e List<List<int>> = []\n var r []Rec = []\n a.push([1, 2].move)\n b.push([7].move)\n return a.len() + b.len() + c.len() + d.len() + e.len() + r.len()\n}\n";
    let lists = "type Rec { n int }\nfn main() int {\n var a List<List<int>> = []\n var b List<List<int>> = []\n var c List<List<int>> = []\n var d List<List<int>> = []\n var e List<List<int>> = []\n var r List<Rec> = []\n a.push([1, 2].move)\n b.push([7].move)\n return a.len() + b.len() + c.len() + d.len() + e.len() + r.len()\n}\n";
    let m = table(mixed);
    assert_eq!(m, table(lists), "mixed spelling must equal List-only");
    assert_eq!(
        list_types(mixed),
        vec![
            "t_list_i32".to_string(),
            "t_list_list_i32".to_string(),
            "t_list_rec_Rec".to_string()
        ],
        "{m:?}"
    );
}

/// Local, field, parameter, return, generic type argument, a declared type
/// parameter, the qualified element and the stored-text rule all accept
/// the bracket form and keep the `List` table.
#[test]
fn plan1346_v02_every_type_position_takes_the_bracket_form() {
    let mixed = "pub type Rec { n int }\nfn take(xs []int) []int { return xs }\nfn rows(n int) [][]int {\n var r [][]int = []\n var i = 0\n for i < n {\n var row []int = []\n row.push(i)\n r.push(row.move)\n i = i + 1\n }\n return r\n}\nfn main() int {\n var b Box<int> = Box { items: [4, 5] }\n var m = rows(3)\n var t []?int = []\n t.push(Some(1))\n var s []str = []\n s.push(\"a\")\n var q []Rec = []\n return take(b.items).len() + m.len() + t.len() + s.len() + q.len()\n}\ntype Box<T> { items []T }\n";
    let lists = mixed
        .replace("[]int", "List<int>")
        .replace("[][]int", "List<List<int>>")
        .replace("[]?int", "List<?int>")
        .replace("[]str", "List<str>")
        .replace("[]Rec", "List<Rec>")
        .replace("[]T", "List<T>");
    let m = table(mixed);
    assert_eq!(m, table(&lists), "mixed spelling must equal List-only");
    assert!(m.iter().any(|(id, _)| id == "t_list_list_i32"), "{m:?}");
}

/// A user record spelled `List` does not capture the bracket type.
#[test]
fn plan1346_v02_user_symbol_list_does_not_capture_the_bracket_type() {
    let shadow = "type List { n int }\nfn main() int {\n var xs []int = []\n xs.push(1)\n xs.push(2)\n var l = List { n: 3 }\n return xs.len() * 10 + l.n\n}\n";
    assert!(list_types(shadow).contains(&"t_list_i32".to_string()));
}

/// An empty typed outer list takes rows of different lengths.
#[test]
fn plan1346_v02_empty_outer_takes_unequal_rows() {
    let src = "fn main() int {\n var rows [][]int = []\n rows.push([1, 2].move)\n rows.push([7].move)\n var empty []int = []\n rows.push(empty.move)\n return rows.len() * 100 + rows[0].len() * 10 + rows[1].len() + rows[2].len()\n}\n";
    assert!(compile_language_source(src, "p1346.at", &[]).is_ok());
}

// ---- V-03: malformed and mismatched forms reject with a position -------

#[test]
fn plan1346_v03_missing_element_type_is_a_positioned_syntax_error() {
    let f = rejects(
        "fn main() int { var xs [] = []\n return xs.len() }\n",
        "source.syntax",
    );
    assert_eq!(f.0, "text");
    assert!(f.2.contains("expected a type"), "{f:?}");
    assert_eq!(
        (f.3, f.4),
        (26, 27),
        "the diagnostic sits on the `=` after `[]`"
    );
}

#[test]
fn plan1346_v03_unclosed_bracket_rejects_at_the_declaration() {
    let f = first("fn main() int { var xs [ int = []\n return xs.len() }\n");
    assert_ne!(f.1, "", "a code");
    assert!(f.3 <= 16 && f.4 >= 22, "{f:?}");
    // The element must sit on the line of its brackets: the split form is
    // never read as one bracket type (it parses as other statements).
    let split = concat!(
        "fn main() int { var y []\n",
        "int = []\n",
        " return y.len() }\n"
    );
    assert!(
        compile_language_source(split, "p1346.at", &[]).is_err(),
        "the split form rejects"
    );
}

#[test]
fn plan1346_v03_unknown_element_rejects_on_the_word() {
    let f = rejects(
        "fn main() int { var xs []nope = []\n return xs.len() }\n",
        "source.undefined",
    );
    assert_eq!((f.3, f.4), (25, 29), "{f:?}");
    let f = rejects(
        "fn main() int { var xs [][]nope = []\n return xs.len() }\n",
        "source.undefined",
    );
    assert_eq!((f.3, f.4), (27, 31), "{f:?}");
}

#[test]
fn plan1346_v03_wrong_element_rejects_like_list() {
    let f = rejects(
        "fn main() int { var xs []int = []\n xs.push(\"a\")\n return xs.len() }\n",
        "source.type-mismatch",
    );
    assert_eq!((f.3, f.4), (43, 46), "{f:?}");
    let f = rejects(
        "type R { xs []int }\nfn main() int { var r = R { xs: [true] }\n return r.xs.len() }\n",
        "source.type-mismatch",
    );
    assert_eq!((f.3, f.4), (48, 58), "{f:?}");
}

/// Cross-spelling calls are typed on the element: `[]bool` is not `[]int`
/// and `[][]bool` is not `[][]int`, whichever spelling the callee wrote.
#[test]
fn plan1346_v03_cross_spelling_inner_mismatch_rejects() {
    for (callee, caller) in [
        (
            "fn f(x []int) int { return x.len() }",
            "var y List<bool> = []",
        ),
        (
            "fn f(x List<int>) int { return x.len() }",
            "var y []bool = []",
        ),
        (
            "fn f(x [][]int) int { return x.len() }",
            "var y List<List<bool>> = []",
        ),
        (
            "fn f(x List<List<int>>) int { return x.len() }",
            "var y [][]bool = []",
        ),
        (
            "fn f(x List<[]int>) int { return x.len() }",
            "var y []List<bool> = []",
        ),
    ] {
        let src = format!("{callee}\nfn main() int {{ {caller}\n return f(y) }}\n");
        let f = rejects(&src, "source.type-mismatch");
        assert_eq!(f.0, "verify", "{src}: {f:?}");
    }
}

/// The length-prefixed form is a separate type, the fixed-length array
/// (PLAN-1355..1348, Design 82). This case used to pin `[N]T` as rejected
/// with `source.unsupported`; per the Design 82 ruling it now pins the
/// array contract instead: declaring, indexing and `.len()` compile, and a
/// length-changing call is refused by name.
#[test]
fn plan1346_v03_length_prefix_is_a_fixed_length_array() {
    for src in [
        "fn main() int { var xs [3]int = [1, 2, 3]
 return xs[0] }
",
        "fn main() int { var xs [0]int = []
 return xs.len() }
",
    ] {
        compile_language_source(src, "p1346.at", &[])
            .unwrap_or_else(|d| panic!("{src}: {d:?}"));
    }
    let f = rejects(
        "fn main() int { var xs [3]int = [1, 2, 3]
 xs.push(4)
 return xs.len() }
",
        "source.array-size",
    );
    assert_eq!(f.0, "bind", "{f:?}");
    // A dynamic list is still a different type: no implicit conversion.
    rejects(
        "fn main() int { var xs []int = [1, 2, 3]
 return take(xs) }
fn take(x [3]int) int { return x[0] }
",
        "source.type-mismatch",
    );
}

/// The pre-existing controls keep their first diagnostic.
#[test]
fn plan1346_v03_legacy_controls_keep_their_diagnostics() {
    // Indexing and untyped literals are unchanged.
    assert!(
        compile_language_source(
            "fn main() int { let xs = [1, 2]\n return xs[1] }\n",
            "p1346.at",
            &[]
        )
        .is_ok()
    );
    // Python colon keeps its named receiver rejection.
    let f = rejects(
        "fn main() int { let xs = [1, 2]\n let ys = xs[0:1]\n return ys.len() }\n",
        "source.py-slice-receiver",
    );
    assert_eq!((f.3, f.4), (42, 44), "{f:?}");
    // Text slice stays.
    assert!(
        compile_language_source(
            "fn main() int { let s = \"hello\"\n return s.slice(1, 3).len() }\n",
            "p1346.at",
            &[]
        )
        .is_ok()
    );
    // No implicit `[]T` -> `[]int` arithmetic: `+` on lists has no method surface.
    rejects(
        "fn main() int { var a []int = [1]\n var b []int = [2]\n return (a + b).len() }\n",
        "source.unsupported",
    );
    let f = rejects(
        "fn main() int { var a []int = [1]\n var b []int = [1]\n if a == b { return 1 }\n return 0 }\n",
        "verify.type-mismatch",
    );
    assert_eq!((f.3, f.4), (57, 63), "{f:?}");
    // `[]T.new()` is not opened; `List<T>.new()` stays.
    let f = rejects(
        "fn main() int { var a = []int.new()\n return a.len() }\n",
        "source.syntax",
    );
    assert_eq!((f.3, f.4), (26, 29), "{f:?}");
    assert!(
        compile_language_source(
            "fn main() int { var a = List<int>.new()\n a.push(1)\n return a.len() }\n",
            "p1346.at",
            &[]
        )
        .is_ok()
    );
    // An empty literal without an expected type keeps its named rejection.
    let f = rejects(
        "fn main() int { let a = []\n return a.len() }\n",
        "source.array-lit-empty",
    );
    assert_eq!((f.3, f.4), (24, 26), "{f:?}");
    // The element list rule is unchanged: a whole owned element is not a value.
    rejects(
        "fn f(s str) int { return s.len() }\nfn main() int { var y []str = []\n y.push(\"a\")\n return f(y[0]) }\n",
        "verify.view-escape",
    );
    // byte and u8 stay the same element type.
    assert!(compile_language_source("fn f(b []byte) int { return b.len() }\nfn main() int { var y []u8 = []\n return f(y) }\n", "p1346.at", &[]).is_ok());
}

// ---- V-07: the 325 copy-nested program in the bracket spelling ----------

#[test]
fn plan1346_v07_bracket_copy_nested_has_the_list_type_table() {
    let lists = "fn main() int { let xs = List<List<int>>.new(); let source = List<int>.new([42]); xs.push(source.move); var ys = xs.to_array(); var item = ys.remove(0); item.set(0, 0); return xs[0][0] }";
    let mixed = "fn main() int { var xs [][]int = []; let source []int = [42]; xs.push(source.move); var ys = xs.to_array(); var item = ys.remove(0); item.set(0, 0); return xs[0][0] }";
    let a = table(lists);
    let b = table(mixed);
    assert_eq!(a.len(), b.len());
    assert_eq!(list_types(mixed), list_types(lists));
}

// ---- V-05: the same ownership rules as List -----------------------------

/// Bind accepts the explicit move and the whole-local transfer for every
/// spelling pair; the first-move verdict is the MIR gate's, pinned per
/// backend by the corpus cases `av.parity.1346.move-*`
/// (`mir.ownership-required`, `a2x.ownership-required`).
#[test]
fn plan1346_v05_transfers_follow_the_list_rules() {
    assert!(
        compile_language_source(
            "fn main() int { var xs []int = [1]\n var ys List<int> = xs.move\n return ys.len() }\n",
            "p1346.at",
            &[]
        )
        .is_ok()
    );
    assert!(
        compile_language_source(
            "fn main() int { var xs List<int> = [1]\n var ys []int = xs.move\n return ys.len() }\n",
            "p1346.at",
            &[]
        )
        .is_ok()
    );
    for (xs, ys) in [
        ("[]int", "List<int>"),
        ("List<int>", "[]int"),
        ("[]int", "[]int"),
        ("List<int>", "List<int>"),
    ] {
        let init =
            format!("fn main() int {{ var xs {xs} = [1]\n var ys {ys} = xs\n return ys.len() }}\n");
        let assign = format!(
            "fn main() int {{ var xs {xs} = [1]\n var ys {ys} = []\n ys = xs\n return ys.len() }}\n"
        );
        assert!(
            compile_language_source(&init, "p1346.at", &[]).is_ok(),
            "{xs}->{ys} init"
        );
        assert!(
            compile_language_source(&assign, "p1346.at", &[]).is_ok(),
            "{xs}->{ys} assign"
        );
    }
    // Storing a borrowed whole list into a list of lists still needs `.move`.
    let br = "fn main() int { var row []int = [1]\n var rows [][]int = []\n rows.push(row)\n return rows.len() }\n";
    let li = "fn main() int { var row List<int> = [1]\n var rows List<List<int>> = []\n rows.push(row)\n return rows.len() }\n";
    for src in [br, li] {
        let f = rejects(src, "source.move-required");
        assert_eq!(&src[f.3..f.4], "push", "{f:?}");
    }
}
