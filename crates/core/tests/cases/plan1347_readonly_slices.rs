//! PLAN-1347: the read-only array slice `Slice<T>` on the ordinary Auto
//! language face — the compile-time half. A slice is made by
//! `xs.slice(lo, hi)` and lives only as a local binding or a
//! `Slice<T>` function parameter; it is never a stored, returned or
//! nested value. The resolver keeps it as an alias of its owner (root,
//! start, length) and lowers `s[i]`, `s.len()` and a slice argument to
//! guarded reads of the owner, so no type, MIR node or verifier rule is
//! added for it. These tests pin: the accepted forms introduce no `Slice`
//! type; every read through the slice rejects with a positioned,
//! named diagnostic; the owner stays unchanged while a named slice is
//! live; a `Slice<T>` parameter is the only type position.

use ace_core::source::compile_language_source;

type First = (String, String, String, usize, usize);

/// The first diagnostic as (stage, code, message, span start, span end).
fn first(src: &str) -> First {
    match compile_language_source(src, "p1347.at", &[]) {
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

fn accepts(src: &str) {
    if let Err(ds) = compile_language_source(src, "p1347.at", &[]) {
        panic!("expected success, got {ds:?}");
    }
}

/// `id_text` of every HIR type of the first module.
fn type_ids(src: &str) -> Vec<String> {
    let c = compile_language_source(src, "p1347.at", &[])
        .unwrap_or_else(|d| panic!("compile failed: {d:?}"));
    c.checked.bundle().modules[0]
        .types
        .iter()
        .map(|t| t.id_text.clone())
        .collect()
}

/// A named list owner with a slice of its first two elements.
const OWNER: &str = "fn main() int {\n var xs []int = [1, 2, 3]\n var s = xs.slice(0, 2)\n";

// ---- V-01: accepted forms, no new type ----------------------------------

/// `len` and indexing read the owner; the slice adds no type.
#[test]
fn plan1347_v01_len_and_index_add_no_slice_type() {
    let src = format!("{OWNER} return s.len() * 10 + s[0] + s[1]\n}}\n");
    let ids = type_ids(&src);
    assert!(ids.contains(&"t_list_i32".to_string()), "{ids:?}");
    assert!(
        !ids.iter().any(|id| id.contains("Slice")),
        "a slice adds no type: {ids:?}"
    );
    accepts(&src);
}

/// An empty slice, a slice of a byte list and an index expression.
#[test]
fn plan1347_v01_empty_slice_byte_elements_and_expression_index() {
    accepts(
        "fn main() int {\n var xs []int = [1, 2, 3]\n var s = xs.slice(1, 1)\n return s.len()\n}\n",
    );
    accepts("fn main() int {\n var b []byte = [1, 2, 3, 4]\n var s = b.slice(1, 3)\n return b[s.len()].to(int)\n}\n");
    let uncast = rejects(
        "fn main() int {\n var b []byte = [1, 2, 3, 4]\n var s = b.slice(1, 3)\n return b[s.len()]\n}\n",
        "source.type-mismatch",
    );
    assert!(
        uncast.2.contains("expected i32, found u8"),
        "expected genuine byte element type, got {uncast:?}"
    );
    accepts("fn main() int {\n var xs []int = [1, 2, 3]\n var s = xs.slice(0, 2)\n return s[s.len() - 1]\n}\n");
}

/// An inline slice used at once does not outlive its statement.
#[test]
fn plan1347_v01_inline_slice_does_not_freeze_the_owner() {
    accepts(
        "fn main() int {\n var xs []int = [1, 2, 3]\n print(xs.slice(0, 2).len())\n xs.push(4)\n return xs.len()\n}\n",
    );
}

/// A slice ends with its block: the owner changes again afterwards, and
/// an inner block may shadow the slice's name with an ordinary value.
#[test]
fn plan1347_v01_slice_ends_with_its_block() {
    accepts(
        "fn main() int {\n var xs []int = [1]\n if true {\n var s = xs.slice(0, 1)\n print(s.len())\n }\n xs.push(2)\n return xs.len()\n}\n",
    );
    accepts(
        "fn main() int {\n var xs []int = [1]\n if true {\n var s = xs.slice(0, 1)\n if true {\n var s = 9\n print(s)\n }\n print(s[0])\n }\n xs.push(2)\n return xs.len()\n}\n",
    );
}

/// Bounds evaluate once, in order, also under a short-circuit operand.
#[test]
fn plan1347_v01_bounds_under_a_short_circuit() {
    accepts(
        "fn main() int {\n var xs []int = [1]\n var n = 0\n var ok = n == 0 || xs.slice(n, n + 1).len() == 9\n if ok {\n return 1\n }\n return 0\n}\n",
    );
}

/// A `Slice<T>` parameter takes a fresh slice or a slice binding.
#[test]
fn plan1347_v01_slice_parameter_takes_both_slice_forms() {
    accepts(
        "fn sum2(s Slice<int>) int {\n return s[0] + s[1]\n}\nfn main() int {\n var xs []int = [4, 5, 6]\n var s = xs.slice(0, 2)\n return sum2(xs.slice(0, 2)) * 10 + sum2(s)\n}\n",
    );
}

// ---- V-02: a slice is read-only ------------------------------------------

#[test]
fn plan1347_v02_slice_method_other_than_len_rejects() {
    let f = rejects(
        &format!("{OWNER} s.push(9)\n return 0\n}}\n"),
        "source.slice-escape",
    );
    assert_eq!(f.0, "bind");
    assert!(f.2.contains("read-only"), "{f:?}");
    rejects(
        &format!("{OWNER} var t = s.slice(0, 1)\n return 0\n}}\n"),
        "source.slice-escape",
    );
}

#[test]
fn plan1347_v02_slice_element_assignment_rejects() {
    let f = rejects(
        &format!("{OWNER} s[0] = 9\n return 0\n}}\n"),
        "source.slice-escape",
    );
    assert!(f.2.contains("read-only"), "{f:?}");
    // The diagnostic sits on the assignment through the slice.
    assert!(f.3 > OWNER.len() && f.4 > f.3, "{f:?}");
}

#[test]
fn plan1347_v02_slice_index_out_of_range_traps_at_run_time() {
    // The index bound is a run-time trap on the owner's index channel, so
    // an in-range and an out-of-range constant index both lower.
    accepts(&format!("{OWNER} return s[1]\n}}\n"));
    accepts(&format!("{OWNER} return s[7]\n}}\n"));
}

// ---- V-03: a slice is not a value ----------------------------------------

#[test]
fn plan1347_v03_slice_binding_is_not_copied() {
    let f = rejects(
        &format!("{OWNER} var t = s\n return t.len()\n}}\n"),
        "source.slice-escape",
    );
    assert!(f.2.contains("not copied"), "{f:?}");
}

#[test]
fn plan1360_v04_slice_escape_suppresses_secondary_and_keeps_unrelated_errors() {
    let only_escape = format!("{OWNER} var t = s\n return t.len()\n}}\n");
    let ds =
        compile_language_source(&only_escape, "p1347.at", &[]).expect_err("slice copy must reject");
    assert_eq!(ds.len(), 1, "expected only 1 primary diagnostic: {ds:?}");
    assert_eq!(ds[0].code, "source.slice-escape");
    assert!(ds[0].message.contains("not copied"), "{ds:?}");
    assert_eq!(
        &only_escape[ds[0].span.start..ds[0].span.end],
        "s",
        "primary span must still anchor on escaped slice `s`"
    );

    let with_unrelated =
        format!("{OWNER} var t = s\n let bad = missing_name\n return t.len() + bad\n}}\n");
    let ds2 = compile_language_source(&with_unrelated, "p1347.at", &[])
        .expect_err("expected both slice-escape and unrelated source.undefined");
    let codes: Vec<&str> = ds2.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(
        codes,
        vec!["source.slice-escape", "source.undefined"],
        "must suppress cascading t.len() error while keeping unrelated error: {ds2:?}"
    );
    assert!(
        ds2[1].message.contains("missing_name"),
        "unrelated diagnostic must name missing_name: {ds2:?}"
    );

    // Valid neighbor still compiles cleanly.
    accepts(&format!("{OWNER} return s.len()\n}}\n"));
}

#[test]
fn plan1347_v03_slice_is_not_captured_by_a_closure() {
    let f = rejects(
        &format!("{OWNER} var f = fn () int {{ return s[0] }}\n return f()\n}}\n"),
        "source.slice-escape",
    );
    assert!(f.2.contains("closure"), "{f:?}");
}

#[test]
fn plan1347_v03_slice_is_not_a_for_scrutinee() {
    rejects(
        &format!("{OWNER} for x in s {{\n print(x)\n }}\n return 0\n}}\n"),
        "source.slice-escape",
    );
}

#[test]
fn plan1347_v03_slice_is_not_a_return_type() {
    let f = rejects(
        "fn head(xs []int) Slice<int> {\n return 0\n}\n",
        "source.slice-position",
    );
    assert!(f.2.contains("not stored, returned or nested"), "{f:?}");
}

#[test]
fn plan1347_v03_slice_is_not_a_field_or_element_type() {
    rejects(
        "type R { s Slice<int> }\nfn main() int {\n return 0\n}\n",
        "source.slice-position",
    );
    rejects(
        "fn main() int {\n var rows []Slice<int> = []\n return 0\n}\n",
        "source.slice-position",
    );
}

#[test]
fn plan1347_v03_slice_binding_takes_no_type_annotation() {
    let f = rejects(
        "fn main() int {\n var xs []int = [1]\n var s Slice<int> = xs.slice(0, 1)\n return s.len()\n}\n",
        "source.slice-position",
    );
    assert!(f.2.contains("no type annotation"), "{f:?}");
}

// ---- V-04: the owner stays unchanged while a slice is live --------------

#[test]
fn plan1347_v04_owner_rejects_push_pop_and_element_replacement() {
    for stmt in [
        "xs.push(4)",
        "xs.pop()",
        "xs[0] = 4",
        "xs.insert(0, 4)",
        "xs.remove(0)",
        "xs.clear()",
    ] {
        let f = rejects(
            &format!("{OWNER} {stmt}\n return s.len()\n}}\n"),
            "source.slice-owner-frozen",
        );
        assert_eq!(f.0, "bind", "{stmt}: {f:?}");
        assert!(
            f.2.contains("`xs` is the owner of slice `s`"),
            "{stmt}: {f:?}"
        );
        // The diagnostic joins the mutation with the slice's creation.
        assert!(f.3 < OWNER.len() && f.4 > OWNER.len(), "{stmt}: {f:?}");
    }
}

#[test]
fn plan1347_v04_owner_rejects_whole_list_replacement_and_passing_on() {
    rejects(
        &format!("{OWNER} var ys []int = [7]\n xs = ys\n return s.len()\n}}\n"),
        "source.slice-owner-frozen",
    );
    let f = rejects(
        &format!("{OWNER} var ys []int = [7]\n xs = ys\n return s.len()\n}}\n"),
        "source.slice-owner-frozen",
    );
    assert!(f.2.contains("`xs` is the owner of slice `s`"), "{f:?}");
    // The slice sees one owner: passing the owner to a function that may
    // change it is rejected for the same reason.
    rejects(
        &format!("{OWNER} return take(xs) + s.len()\n}}\nfn take(xs []int) int {{\n return xs.len()\n}}\n"),
        "source.slice-owner-frozen",
    );
}

/// Only a named slice freezes its owner; two slices of one owner coexist.
#[test]
fn plan1347_v04_two_slices_and_the_end_of_the_freeze() {
    accepts(
        "fn main() int {\n var xs []int = [1, 2, 3]\n var a = xs.slice(0, 1)\n var b = xs.slice(1, 3)\n return a.len() * 10 + b[0]\n}\n",
    );
    accepts(
        "fn main() int {\n var xs []int = [1, 2, 3]\n if true {\n var a = xs.slice(0, 1)\n if true {\n var b = xs.slice(1, 3)\n print(b[0])\n }\n print(a[0])\n }\n xs.push(4)\n return xs.len()\n}\n",
    );
}

// ---- V-05: the parameter is the only type position -----------------------

#[test]
fn plan1347_v05_slice_parameter_takes_int_or_byte_elements_only() {
    for ty in ["Slice<bool>", "Slice<str>", "Slice<[]int>", "Slice<Rec>"] {
        let f = rejects(
            &format!("type Rec {{ n int }}\nfn f(s {ty}) int {{\n return 0\n}}\n"),
            "source.slice-element",
        );
        assert!(f.2.contains("`int` or `byte` elements"), "{ty}: {f:?}");
    }
}

#[test]
fn plan1347_v05_owner_list_is_not_a_slice_argument() {
    let f = rejects(
        "fn f(s Slice<int>) int {\n return s.len()\n}\nfn main() int {\n var xs []int = [1]\n return f(xs)\n}\n",
        "source.slice-argument",
    );
    assert!(f.2.contains("pass `xs.slice(lo, hi)`"), "{f:?}");
    rejects(
        "fn f(s Slice<int>) int {\n return s.len()\n}\nfn main() int {\n return f([1, 2])\n}\n",
        "source.slice-argument",
    );
}

#[test]
fn plan1347_v05_slice_is_not_a_list_argument() {
    let f = rejects(
        "fn f(xs []int) int {\n return xs.len()\n}\nfn main() int {\n var xs []int = [1]\n return f(xs.slice(0, 1))\n}\n",
        "source.slice-escape",
    );
    assert!(f.2.contains("`Slice<T>` parameter"), "{f:?}");
}

/// The callee reads a `Slice<T>` parameter only through the slice forms.
#[test]
fn plan1347_v05_callee_reads_only_through_the_slice() {
    accepts("fn f(s Slice<int>) int {\n return s[0]\n}\n");
    rejects(
        "fn f(s Slice<int>) int {\n s.push(1)\n return 0\n}\n",
        "source.slice-escape",
    );
    rejects(
        "fn f(s Slice<int>) int {\n s[0] = 1\n return 0\n}\n",
        "source.slice-escape",
    );
    accepts(
        "fn f(s Slice<int>, n int) int {\n return s.len() * 10 + n\n}\nfn g(xs []int) int {\n return f(xs.slice(0, 1), 1)\n}\nfn main() int {\n var xs []int = [1]\n return g(xs)\n}\n",
    );
}

/// A slice argument's element type must agree with the parameter's, under
/// the ordinary call rule: `Slice<byte>` is the `List<byte>` domain.
#[test]
fn plan1347_v05_slice_argument_element_must_agree() {
    for (param, owner, want_msg) in [
        ("Slice<byte>", "[]int", "expected list<u8>, found list<i32>"),
        ("Slice<int>", "List<byte>", "expected list<i32>, found list<u8>"),
    ] {
        let src = format!(
            "fn f(s {param}) int {{\n return s.len()\n}}\nfn main() int {{\n var xs {owner} = []\n return f(xs.slice(0, 0))\n}}\n"
        );
        let f = rejects(&src, "source.type-mismatch");
        assert_eq!(f.0, "verify", "{param} <- {owner}: {f:?}");
        assert!(f.2.contains(want_msg), "{param} <- {owner}: {f:?}");
    }
}

/// PLAN-1366 (T-03 / V-03): annotated `[]byte` / `List<byte>` array literals
/// honor their element type while unannotated array literals remain `List<int>`,
/// and invalid or out-of-range elements fail at the element span.
#[test]
fn plan1366_v03_annotated_byte_lists_and_traceable_mismatches() {
    for ann in ["[]byte", "List<byte>"] {
        accepts(&format!(
            "fn take(bs {ann}) int {{\n return bs[0].to(int) + bs[1].to(int)\n}}\nfn main() int {{\n var bs {ann} = [1, 255]\n return take(bs)\n}}\n"
        ));
    }

    // Unannotated array literals keep `List<int>` inference and reject `Slice<byte>` / `List<byte>`
    // with element types in the mismatch message.
    for param in ["List<byte>", "Slice<byte>"] {
        let arg = if param.starts_with("Slice") { "xs.slice(0, 2)" } else { "xs" };
        let src = format!(
            "fn take(bs {param}) int {{\n return bs.len()\n}}\nfn main() int {{\n var xs = [1, 2]\n return take({arg})\n}}\n"
        );
        let f = rejects(&src, "source.type-mismatch");
        assert_eq!(f.0, "verify", "{param}: {f:?}");
        assert!(
            f.2.contains("expected list<u8>, found list<i32>"),
            "{param}: {f:?}"
        );
    }

    // Out-of-range or wrong-typed element in an annotated byte list fails at the source element span.
    for (bad_lit, needle, found_fragment) in [
        ("[\"bad\", 1]", "\"bad\"", "expected list element `u8`, found `str`"),
        ("[1, 300]", "300", "expected list element `u8`, found `i32`"),
    ] {
        let src = format!("fn main() int {{\n var bs []byte = {bad_lit}\n return bs.len()\n}}\n");
        let f = rejects(&src, "source.type-mismatch");
        assert!(f.2.contains(found_fragment), "{bad_lit}: {f:?}");
        let start = src.find(needle).unwrap();
        assert_eq!(f.3, start, "{bad_lit}: span should point at `{needle}`");
    }
}
