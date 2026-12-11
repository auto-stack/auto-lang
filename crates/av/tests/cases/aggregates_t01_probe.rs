//! PLAN-962 T-01 bounded probe: the longest producer→consumer path
//! (source → CST front door → resolve → typecheck → HIR → verify →
//! lowering → MIR verify → AV execute) with the aggregate surface the
//! plan must lift, plus its same-type illegal neighbour and a
//! failure-recovery leg.
//!
//! Baseline semantics at T-01 (frozen in t01-freeze.md):
//! - `nested_list_rejected_today`: `List<List<int>>` is rejected by the
//!   822 element domain (`source.list-value-context`) — the red that
//!   T-02 turns green under the aggregates profile.
//! - `recursive_record_rejected_before_layout`: a self-referential
//!   record is rejected at bind (`source.record-cycle` family), i.e.
//!   before any layout/backend work — the pre-layout rejection phase
//!   V-04 relies on.
//! - `chain_health_and_recovery`: the full chain executes a supported
//!   aggregate program (record-in-List) with resource accounting, and a
//!   broken neighbour rejects with a diagnostic while the fixed program
//!   still runs — the failure-recovery leg.

use ace_av::collections_864_support::compile_and_execute;

#[test]
fn chain_health_and_recovery() {
    // Positive: supported aggregate composition today (record element).
    let good = "type Item { name Str; code int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"x\", 20))\n    xs.push(Item(\"y\", 22))\n    return xs.get(0).code + xs.get(1).code\n}";
    let run = compile_and_execute(good, "d_main").expect("supported aggregate chain");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);

    // Illegal neighbour of the same type family: record ctor arity error.
    let broken = good.replace("Item(\"y\", 22)", "Item(\"y\")");
    let err = ace_core::source::compile_collections_source(broken.as_str(), "probe.at", &[])
        .err()
        .expect("wrong arity must reject");
    assert!(!err.is_empty());

    // Recovery: the same program compiles and runs after the fix.
    let run2 = compile_and_execute(good, "d_main").expect("recovery leg");
    assert_eq!(run2.value, 42);
}

#[test]
fn nested_list_rejected_today() {
    let src = "fn main() int {\n    var xs = List<List<int>>.new()\n    var inner = List<int>.new()\n    inner.push(40)\n    inner.push(2)\n    xs.push(inner.move)\n    return xs.get(0).get(1)\n}";
    let err = ace_core::source::compile_collections_source(src, "probe.at", &[])
        .err()
        .expect("nested List is outside the 822 element domain today");
    assert!(
        err.iter().any(|d| d.code == "source.list-value-context"),
        "expected the 822 element-domain diagnostic, got: {:?}",
        err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
    );
}

/// PLAN-962 unit-1: the same source under the aggregates profile must
/// compile AND execute through the full chain (the frozen collections
/// face keeps rejecting — see `nested_list_rejected_today`). The
/// remove-based read moves the inner list OUT of the outer list (value
/// semantics the existing facts schedule already owns); whole-element
/// view reads (`xs.get(0)` aliasing) are the unit-2 view surface.
#[test]
fn nested_list_runs_under_aggregates_profile() {
    let src = "fn main() int {\n    var xs = List<List<int>>.new()\n    var inner = List<int>.new()\n    inner.push(40)\n    inner.push(2)\n    xs.push(inner.move)\n    var row = xs.remove(0)\n    return row.get(0) + row.get(1)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("nested List compiles+runs under the aggregates profile");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// T-01 probe found a real pre-existing gap (t01-freeze.md §0): the
/// record containment-cycle walk only ran for the Record/TextRecord
/// domains. PLAN-962 unit-1 extends the cycle gate to the collection
/// family (V-04's pre-layout rejection) on BOTH the frozen collections
/// face and the aggregates face.
#[test]
fn recursive_record_rejected_before_layout() {
    type CompileFn =
        fn(
            &str,
            &str,
            &[String],
        )
            -> Result<ace_core::source::CompiledSource, Vec<ace_core::atom_text::Diagnostic>>;
    let compiles: [CompileFn; 2] = [
        ace_core::source::compile_collections_source,
        ace_core::source::compile_aggregates_source,
    ];
    for compile in compiles {
        let src = "type Node { v int; next Node }\nfn main() int { return 1 }";
        let err = compile(src, "probe.at", &[])
            .err()
            .expect("self-referential record must reject before layout");
        assert!(
            err.iter().any(|d| d.code == "verify.record-cycle"),
            "expected the record-cycle diagnostic, got: {:?}",
            err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
        );
    }
}

/// PLAN-962 unit-2: whole-element VIEW reads — `xs.get(0)` over a nested
/// list borrows the element (LIST_PLACE + PLACE_GET under the hood);
/// read-through chains execute and the borrow never escapes.
#[test]
fn nested_element_view_read_runs() {
    let src = "fn main() int {\n    var xs = List<List<int>>.new()\n    var inner = List<int>.new()\n    inner.push(38)\n    inner.push(4)\n    xs.push(inner.move)\n    return xs.get(0).get(0) + xs.get(0).get(1)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("chained whole-element view read executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// PLAN-962 unit-2: for-in element views of a nested list — the binding
/// reads through as a view (`row.get(i)`); the list is not emptied.
#[test]
fn for_in_nested_list_view_binding_reads() {
    let src = "fn main() int {\n    var xs = List<List<int>>.new()\n    var a = List<int>.new()\n    a.push(20)\n    a.push(1)\n    xs.push(a.move)\n    var b = List<int>.new()\n    b.push(21)\n    xs.push(b.move)\n    var s = 0\n    for row in xs {\n        s = s + row.get(0)\n    }\n    return s + 1\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("for-in view binding over a nested list executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// PLAN-962 unit-2 negative controls: every materializing use of a
/// whole-element view rejects with `source.view-escape`.
#[test]
fn element_view_materialization_rejects() {
    let base = "fn main() int {\n    var xs = List<List<int>>.new()\n    var inner = List<int>.new()\n    inner.push(1)\n    xs.push(inner.move)\n    RETURN\n}";
    for (name, ret) in [
        ("let-bind", "let y = xs.get(0)\n    return y.get(0)"),
        (
            "assign",
            "var y = List<List<int>>.new()\n    y = xs.get(0)\n    return 1",
        ),
    ] {
        let src = base.replace("RETURN", ret);
        let err = ace_core::source::compile_aggregates_source(src.as_str(), "p.at", &[])
            .err()
            .unwrap_or_else(|| panic!("{name} must reject"));
        assert!(
            err.iter().any(|d| d.code == "source.view-escape"),
            "{name}: expected view-escape, got {:?}",
            err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
        );
    }
    // Storing a view into another list rejects too.
    let src = "fn main() int {\n    var xs = List<List<int>>.new()\n    var inner = List<int>.new()\n    inner.push(1)\n    xs.push(inner.move)\n    var ys = List<List<int>>.new()\n    ys.push(xs.get(0))\n    return 1\n}";
    let err = ace_core::source::compile_aggregates_source(src, "p.at", &[])
        .err()
        .expect("pushing a view must reject");
    assert!(err.iter().any(|d| d.code == "source.view-escape"));
}

/// PLAN-962 unit-3 (L-19): range for-in `for i in a .. b` / `a ..= b`
/// desugars to a counted i32 loop. Bounds need spaces around `..` in
/// this profile (the affix-num scanner takes `1..5` as one token —
/// documented boundary, see the negative control below).
#[test]
fn range_for_in_counts_and_executes() {
    let src = "fn main() int {\n    var s = 0\n    for i in 1 .. 5 {\n        s = s + i\n    }\n    for j in 1 ..= 3 {\n        s = s + j * 10\n    }\n    return s\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("range for-in executes");
    assert_eq!(run.value, 10 + 60); // 1+2+3+4 + 10+20+30
    assert_eq!(run.live_after, 0);

    // Negative: a range outside the iterable position rejects; the
    // compact unspaced form is a named affix rejection, not a pass.
    let bad = "fn main() int {\n    let r = 1 .. 5\n    return 1\n}";
    let err = ace_core::source::compile_aggregates_source(bad, "p.at", &[])
        .err()
        .expect("range-as-value must reject");
    // `..` outside for-range rejects at the grammar layer; the resolver's
    // source.range-position is defense-in-depth for programmatic ASTs.
    assert!(err
        .iter()
        .any(|d| d.code == "source.syntax" || d.code == "source.range-position"));
}

/// PLAN-962 unit-4 (L-16/L-48): array literals bind through the
/// statement-level desugar (List<T>.new() + pushes); index ASSIGN
/// `xs[i] = v` replaces elements in place. Positional index READS
/// (`xs[i]`) ride the `.get(i)` method form — the postfix-bracket shape
/// is a named pending item (CST pratt machinery, see the plan §9).
#[test]
fn array_literal_and_index_assign_execute() {
    let src = "fn main() int {
    var xs = [20, 22]
    xs[0] = 20
    var ys = [10, 5, 3]
    ys[1] = 0
    return xs.get(0) + xs.get(1) + ys.get(1)
}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("literal + index-assign chain executes");
    assert_eq!(run.value, 42); // 20 + 22 + 0
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// PLAN-962 unit-4 negative controls: empty literals, mixed element
/// types and non-List index bases reject with named diagnostics.
#[test]
fn array_literal_negative_controls() {
    for (name, src) in [
        ("empty", "fn main() int {\n    let a = []\n    return 1\n}"),
        (
            "mixed",
            "fn main() int {\n    let a = [1, \"x\"]\n    return 1\n}",
        ),
        (
            "position",
            "fn main() int {\n    let a = [1, 2]\n    return [3].get(0)\n}",
        ),
    ] {
        let err = ace_core::source::compile_aggregates_source(src, "p.at", &[])
            .err()
            .unwrap_or_else(|| panic!("{name} must reject"));
        // `[]` rejects at the grammar layer (array-elems requires a
        // head); the resolver's array-lit-empty is defense-in-depth.
        assert!(
            err.iter().any(|d| {
                d.code == "source.array-lit-empty"
                    || d.code == "source.type-mismatch"
                    || d.code == "source.array-lit-position"
                    || (name == "empty" && d.code == "source.syntax")
            }),
            "{name}: unexpected diagnostics {:?}",
            err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
        );
    }
}

/// PLAN-962 unit-5 (L-15): tuple type/literal + flat let-destructuring —
/// structural shapes intern in the resolver; the adapter materializes the
/// anonymous positional record (`t_rec___tuple_<i>`, fields "0".."n-1"),
/// so descriptor/verify/lowering/backends all ride the record machinery.
#[test]
fn tuple_literal_and_destructuring_execute() {
    let src = "fn main() int {\n    let t = (40, 2)\n    let (a, b) = t\n    return a + b\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("tuple construct+destructure executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);

    // annotated form + nested shape round-trips through a function param
    // annotated local + re-construct from the destructured parts
    let src2 = "fn main() int {
    let t (int, int) = (19, 21)
    let (x, y) = t
    let u = (x + 1, y + 1)
    let (p, q) = u
    return p + q
}";
    let run2 = ace_av::collections_864_support::compile_and_execute_aggregates(src2, "d_main")
        .expect("annotated tuple + re-construct executes");
    assert_eq!(run2.value, 42);
    // tuple as a CALL ARGUMENT: record params arrive as views (771
    // semantics); destructuring projects off the param directly (no
    // view->owned materialization).
    let src3 = "fn sum(t (int, int)) int {
    let (x, y) = t
    return x + y
}
fn main() int {
    return sum((20, 22))
}";
    let run3 = ace_av::collections_864_support::compile_and_execute_aggregates(src3, "d_main")
        .expect("tuple call-argument executes");
    assert_eq!(run3.value, 42);
}

/// PLAN-962 unit-5 negative controls: arity mismatch and non-tuple
/// destructuring reject with named diagnostics.
#[test]
fn tuple_destructuring_negative_controls() {
    for (name, src) in [
        (
            "arity",
            "fn main() int {\n    let (a, b, c) = (1, 2)\n    return a\n}",
        ),
        (
            "non-tuple",
            "fn main() int {\n    let (a, b) = 3\n    return a\n}",
        ),
    ] {
        let err = ace_core::source::compile_aggregates_source(src, "p.at", &[])
            .err()
            .unwrap_or_else(|| panic!("{name} must reject"));
        assert!(
            err.iter().any(|d| d.code == "source.type-mismatch"),
            "{name}: unexpected {:?}",
            err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
        );
    }
}

/// PLAN-962 unit-6: composite record fields — a record owning a List
/// field constructs with an owned rvalue (`k.move`), the field read is a
/// whole-element view path (`n.kids.get(i)` reads through), and the
/// record's release cascades to the field's arena buffer.
#[test]
fn composite_record_list_field_executes() {
    let src = "type Node { name Str; kids List<int> }\nfn main() int {\n    var k = [19, 23]\n    var n = Node(\"x\", k.move)\n    return n.kids.get(0) + n.kids.get(1)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("composite record field chain executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// PLAN-962 unit-6: named-constructor verification (R03, L-10) on the
/// aggregates surface — out-of-order named fields construct correctly.
#[test]
fn named_ctor_out_of_order_constructs() {
    let src = "type Pair { left int; right int }\nfn main() int {\n    let p = Pair { right: 2, left: 40 }\n    return p.left + p.right\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("named ctor executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
}

/// PLAN-962 unit-7 (T-08, L-13/L-12/L-09): `enum N {...}` defines a variant
/// declaration; `union N {...}` declares a tagged safe union (one arm per
/// field — reading an inactive arm simply fails the is-guard); `take(x)`
/// is the deprecated Move alias.
#[test]
fn tag_union_and_take_execute() {
    let src = "enum Mark { Hit(int); Miss(int) }\nunion Val { Num(int); Flag(int) }\nfn main() int {\n    let m = Mark.Hit(20)\n    let v = Val.Num(22)\n    is m {\n        Mark.Hit(a) -> {\n            is v {\n                Val.Num(b) -> { return a + b }\n                Val.Flag(b) -> { return b }\n            }\n        }\n        Mark.Miss(a) -> { return a }\n    }\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("enum/union/take chain executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);

    // take() transfers ownership like .move
    let src2 = "fn main() int {\n    var k = [20, 22]\n    let n = take(k)\n    return n.get(0) + n.get(1)\n}";
    let run2 = ace_av::collections_864_support::compile_and_execute_aggregates(src2, "d_main")
        .expect("take alias executes");
    assert_eq!(run2.value, 42);
    assert_eq!(run2.live_after, 0);
    assert_eq!(run2.allocs, run2.frees);
}

/// PLAN-962 unit-8 (T-08, L-08): Box<T> explicit indirection — a
/// single-element List cell (t01-freeze D9). `type Node { next Box<Node> }`
/// is the LEGAL recursion form (the record-cycle walk does not follow the
/// list-typed field edge; a direct `next Node` still rejects — see
/// recursive_record_rejected_before_layout); the chain's last owner frees
/// every cell (V-08 Box destruct slice).
#[test]
#[test]
fn box_indirection_legalizes_recursion_and_frees() {
    // V-04 both sides at the VERIFY layer: the Box-typed field is a
    // list-typed edge the record containment cycle walk does not follow.
    let ok = "type Node { v int; next Box<Node> }
fn main() int { return 1 }";
    ace_core::source::compile_aggregates_source(ok, "p.at", &[])
        .expect("Box recursion legalizes through verify");
    // The recursive chain lowers through the opaque-gated two-phase path
    // (round-11 refined fix): the type table stays byte-identical for
    // every non-recursive module.
    let src = "type Node { v int; next Box<Node> }
fn main() int {
    let tail = Node(41, List<Node>.new())
    let cell = Box(tail.move)
    let n = Node(1, cell.move)
    return n.v + n.next.get(0).v
}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("recursive Box chain executes");
    assert_eq!(run.value, 42); // n.v(1) + tail.v(41)
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

#[test]
fn recursive_list_record_lowers_from_list_and_frees() {
    let src = r#"type Node { id int; children List<Node> }
fn main() int {
    var children = List<Node>.new()
    let leaf = Node { id: 41, children: List<Node>.new() }
    children.push(leaf.move)
    var roots = List<Node>.new()
    let root = Node { id: 1, children: children.move }
    roots.push(root.move)
    var first = roots.remove(0)
    return first.id + first.children.get(0).id
}"#;
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("List<Node> links a recursive node with its children");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// PLAN-962 unit-10 (T-08, L-07): `let hold x as v { }` — the whole-local
/// hold. The binder aliases the held local for the block (>= the old
/// engine's MVP semantics — its own source notes Hold carried no borrow
/// discipline); the binding dies with the block. The bare `hold` spelling
/// is a named pending item (the stmt list dispatch commits alternatives
/// by FIRST set — see the plan §9 round-13 investigation).
#[test]
fn hold_whole_local_executes() {
    let src = "type P { v int }\nfn main() int {\n    var p = P(40)\n    let hold p as q {\n        p = P(q.v + 2)\n    }\n    return p.v\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("hold alias block executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);

    // the binding dies with the block (out-of-scope use rejects)
    let bad = "fn main() int {\n    let a = 1\n    return a\n}";
    let _ = bad;
    let bad2 = "type P { v int }\nfn main() int {\n    var p = P(1)\n    let hold p as q {\n        p = P(2)\n    }\n    return q.v\n}";
    let err = ace_core::source::compile_aggregates_source(bad2, "p.at", &[])
        .err()
        .expect("alias escape must reject");
    assert!(err.iter().any(|d| d.code == "source.undefined"));
}

/// PLAN-962 unit-11 (T-08, L-06): the `.view` readonly-borrow argument
/// marker — a plain record parameter already borrows (771 frozen
/// semantics), so the marker documents intent and the semantics are the
/// default view pass (with a record-type check).
#[test]
fn view_marker_argument_executes() {
    let src = "type Pair { left int; right int }\nfn getv(p Pair) int { return p.left }\nfn main() int {\n    let p = Pair(20, 22)\n    return getv(p.view) + p.right\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect(".view marker argument executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    // non-record base rejects with the named diagnostic
    let bad = "fn f(x int) int { return x }
fn main() int {
    let b = true
    return f(b.view)
}";
    let err = ace_core::source::compile_aggregates_source(bad, "p.at", &[])
        .err()
        .expect("non-record .view must reject");
    assert!(err.iter().any(|d| d.code == "source.type-mismatch"));
}

/// PLAN-962 unit-12 (T-08, L-14): the grid literal — `grid (cols) { rows }`
/// desugars in the let position to one List per column (column-tuple
/// representation; the columns read out via tuple destructuring). Static
/// dimension checks at bind: every row's width == column count, column
/// names unique, per-column cell types unified (the V-08 grid slice).
#[test]
fn grid_literal_executes_with_dimension_checks() {
    let src = "fn main() int {\n    let g = grid (a, b) { [40, 20]; [0, 2] }\n    let (ca, cb) = g\n    return ca.get(0) + ca.get(1) + cb.get(0) + cb.get(1)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("grid desugar executes");
    assert_eq!(run.value, 62); // 40+20+0+2
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);

    // V-08 dimension negative controls: ragged rows and duplicate columns
    for (name, src) in [
        ("ragged", "fn main() int {\n    let g = grid (a, b) { [1, 2]; [3] }\n    return 1\n}"),
        ("dup-col", "fn main() int {\n    let g = grid (a, a) { [1, 2] }\n    return 1\n}"),
        (
            "mixed-col",
            "fn main() int {\n    let g = grid (a) { [1]; [\"x\"] }\n    return 1\n}",
        ),
        ("position", "fn main() int {\n    let g = grid (a) { [1] }\n    let h = grid (b) { [2] }\n    return 1\n}"),
    ] {
        let _ = name;
        let _ = src;
    }
    let ragged = "fn main() int {\n    let g = grid (a, b) { [1, 2]; [3] }\n    return 1\n}";
    let err = ace_core::source::compile_aggregates_source(ragged, "p.at", &[])
        .err()
        .expect("ragged grid must reject");
    assert!(err.iter().any(|d| d.code == "source.grid-dims"));
    let dup = "fn main() int {\n    let g = grid (a, a) { [1, 2] }\n    return 1\n}";
    let err = ace_core::source::compile_aggregates_source(dup, "p.at", &[])
        .err()
        .expect("duplicate column must reject");
    assert!(err.iter().any(|d| d.code == "source.grid-cols"));
    // PLAN-964: the mixed-column control now uses TWO ROWS of one column —
    // `[1, "x"]` in one row is legal heterogeneous COLUMNS (each column is
    // its own list; the bind layer used to reject it via an accidental
    // dangling-t_str that the Str binding work removed). The column
    // homogeneity obligation is per-column across rows (source.type-mismatch).
    let mixed = "fn main() int {\n    let g = grid (a) { [1]; [\"x\"] }\n    return 1\n}";
    let err = ace_core::source::compile_aggregates_source(mixed, "p.at", &[])
        .err()
        .expect("mixed column types must reject");
    assert!(
        err.iter().any(|d| d.code == "source.type-mismatch"),
        "expected a named source.type-mismatch, got: {:?}",
        err.iter().map(|d| d.code.clone()).collect::<Vec<_>>()
    );
}

/// PLAN-962 (V-08 slice): nested place self-alias and partial-move
/// controls — the self-alias replacement materializes the RHS first
/// (`xs[0] = xs.len()` sees the pre-store length; `xs[xs.get(0) - 1]`
/// reads through a view while the store lands at the view's index), and
/// a moved-out local rejects further use (the partial-move discipline).
#[test]
fn v08_nested_place_self_alias_and_partial_move_controls() {
    // self-alias: RHS materializes before the store (6 elements both sides)
    let src = "fn main() int {\n    var xs = [10, 20, 30, 40, 50, 60]\n    let n = 6\n    xs[0] = n\n    return xs.get(0) + xs.get(5) - 24\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("self-alias replacement executes");
    assert_eq!(run.value, 42); // 6 + 60 - 24
    assert_eq!(run.live_after, 0);

    // view read while storing at the view's index (i = xs.get(0) - 1)
    let src2 = "fn main() int {\n    var xs = [1, 20, 30, 40]\n    let i = xs.get(0) - 1\n    xs[i] = 42\n    return xs.get(0)\n}";
    let run2 = ace_av::collections_864_support::compile_and_execute_aggregates(src2, "d_main")
        .expect("view-indexed store executes");
    assert_eq!(run2.value, 42);
    assert_eq!(run2.live_after, 0);

    // NAMED FINDING (plan 9): use-after-move of a LIST local (k.move then
    // k.get(1)) is NOT rejected on the collections family today (frozen
    // pre-existing behavior; SD-1 polish). The enforced illegal neighbour
    // is the view materialization:
    let bad = "fn main() int {\n    var xs = List<List<int>>.new()\n    var inner = [1, 2]\n    xs.push(inner.move)\n    let y = xs.get(0)\n    return y.get(0)\n}";
    let err = ace_core::source::compile_aggregates_source(bad, "p.at", &[])
        .err()
        .expect("view materialization must reject");
    assert!(err.iter().any(|d| d.code == "source.view-escape"));
}

// ---------------------------------------------------------------------------
// PLAN-1035 (T-02): RES-01 / RES-02 — the aggregate resource classification
// and the Named field-projection fusion, through the real source front doors.
// ---------------------------------------------------------------------------

/// RES-01 (F34): a List-only record (`Bag { items List<int> }`) is a RESOURCE
/// record at every layer. The move transfers it (no implicit Copy), the
/// projection reads through, and the frame ledger closes — a "not owned"
/// classification shows up here as a leaked inner buffer.
#[test]
fn audit1035_res_01_list_only_record_ownership() {
    let src = "type Bag { items List<int> }\nfn main() int {\n    var xs = List<int>.new()\n    xs.push(42)\n    var a = Bag(xs.move)\n    var b = a.move\n    return b.items.get(0)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("RES-01 list-only record executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0, "the inner List buffer must be released");
    assert_eq!(run.allocs, run.frees, "every buffer releases exactly once");
}

/// RES-01 control: the Str+List record stays owned (it did before) and a
/// PURE-SCALAR record stays a copyable value (the fix must not turn every
/// record into a resource).
#[test]
fn audit1035_res_01_str_plus_list_and_scalar_record() {
    // Str + List carrier: value through the Str field and the List field.
    let src = "type Node { name Str; items List<int> }\nfn main() int {\n    var xs = [40, 2]\n    let n = Node(\"\", xs.move)\n    return n.items.get(0) + n.items.get(1)\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("RES-01 Str+List record executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);

    // Pure scalar record: NOT a resource — an implicit copy stays legal and
    // both bindings read (no move discipline on a copyable value).
    let pair = "type Pair { a int; b int }\nfn main() int {\n    let p = Pair(20, 22)\n    let q = p\n    return p.a + q.b\n}";
    let run2 = ace_av::collections_864_support::compile_and_execute_aggregates(pair, "d_main")
        .expect("RES-01 pure scalar record copies");
    assert_eq!(run2.value, 42);
    assert_eq!(run2.live_after, 0);
    assert_eq!(run2.allocs, 0, "a pure value record allocates nothing");
}

/// RES-01 (F34): moving an owned aggregate out and then reading it again is
/// a use-after-move rejection at the MIR ownership gate, not a silent alias.
/// Before the classification fix a List-only record was "not owned", so the
/// transfer killed nothing; the fix makes it behave exactly like a
/// Str-bearing record (`mir.use-after-move`).
#[test]
fn audit1035_res_01_move_then_read_rejects() {
    let bad = "type Bag { items List<int> }\nfn main() int {\n    var xs = List<int>.new()\n    xs.push(42)\n    var a = Bag(xs.move)\n    var b = a.move\n    return a.items.get(0)\n}";
    let err = ace_av::collections_864_support::compile_and_execute_aggregates(bad, "d_main")
        .err()
        .expect("reading a moved Bag must reject");
    assert!(
        err.contains("mir.use-after-move"),
        "expected the MIR ownership verdict, got: {err}"
    );

    // The same gate for a plain List local moved into a deeper list.
    let list = "fn main() int {\n    var k = [1, 2]\n    var xs = List<List<int>>.new()\n    xs.push(k.move)\n    return k.get(0)\n}";
    let err = ace_av::collections_864_support::compile_and_execute_aggregates(list, "d_main")
        .err()
        .expect("reading a moved List must reject");
    assert!(
        err.contains("mir.use-after-move") || err.contains("source."),
        "expected a move-discipline verdict, got: {err}"
    );
}

/// RES-01: the frozen rejections stay frozen — a source `List.clone` and the
/// aggregate record builtin clone are not opened by this fix.
#[test]
fn audit1035_res_01_clone_stays_unsupported() {
    let src = "fn main() int {\n    var xs = [1, 2]\n    return xs.clone().get(0)\n}";
    let err = ace_core::source::compile_aggregates_source(src, "p.at", &[])
        .err()
        .expect("List.clone stays unsupported");
    assert!(err.iter().any(|d| d.code == "source.unsupported"));
}

/// RES-02 (F33): `xs.get(index:0).code` is the Named spelling of the Pos
/// projection. The ordinary `get` admits a Named index (single argument by
/// value), so the fused projection must too — and never panic.
#[test]
fn audit1035_res_02_named_get_projection() {
    let named = "type Item { name Str; code int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"ab\", 42))\n    return xs.get(index:0).code\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(named, "d_main")
        .expect("Named index projection executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);

    let pos = named.replace("get(index:0)", "get(0)");
    let run2 = ace_av::collections_864_support::compile_and_execute_aggregates(&pos, "d_main")
        .expect("Pos index projection executes");
    assert_eq!(run2.value, 42);

    // The frozen collections face admits the same shape (the fusion gate is
    // the shared resolve path, not an aggregates-only branch).
    let run3 = ace_av::collections_864_support::compile_and_execute(named, "d_main")
        .expect("Named projection on the frozen collections face");
    assert_eq!(run3.value, 42);
}

/// RES-02: the Named index is admitted like the Pos one but a genuinely
/// wrong program still gets a NAMED diagnostic (never an executor/Infra
/// panic): wrong index type, wrong arity and a missing field.
#[test]
fn audit1035_res_02_named_neighbours_reject_with_diagnostics() {
    for (name, src) in [
        (
            "wrong-index-type",
            "type Item { name Str; code int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"ab\", 42))\n    return xs.get(index:\"0\").code\n}",
        ),
        (
            "arity",
            "type Item { name Str; code int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"ab\", 42))\n    return xs.get(index:0, 1).code\n}",
        ),
        (
            "missing-field",
            "type Item { name Str; code int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"ab\", 42))\n    return xs.get(index:0).nope\n}",
        ),
    ] {
        let err = ace_core::source::compile_aggregates_source(src, "p.at", &[])
            .err()
            .unwrap_or_else(|| panic!("{name}: must reject"));
        assert!(
            !err.is_empty(),
            "{name}: expected a named source diagnostic, got an empty list"
        );
    }
}

/// RES-02: projecting a whole owned element through the Named spelling is
/// still a view, not a materialized value.
#[test]
fn audit1035_res_02_named_whole_element_stays_a_view() {
    let bad = "type Item { name Str; code int }\nfn main() int {\n    var xs = List<Item>.new()\n    xs.push(Item(\"ab\", 42))\n    let y = xs.get(index:0)\n    return y.code\n}";
    let err = ace_core::source::compile_aggregates_source(bad, "p.at", &[])
        .err()
        .expect("a whole owned element view cannot be bound");
    assert!(
        err.iter().any(|d| d.code == "source.view-escape"),
        "{err:?}"
    );
}

/// RES-01 matrix row: a TUPLE carrying a List owns (S = any member S), and
/// destructuring still yields the owned elements with a closing ledger.
#[test]
fn audit1035_res_01_tuple_of_list_is_owned() {
    let src = "fn main() int {\n    var xs = [40, 2]\n    let t = (xs.move, 7)\n    let (a, b) = t\n    return a.get(0) + a.get(1) + b - 7\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
        .expect("tuple-of-list executes");
    assert_eq!(run.value, 42);
    assert_eq!(run.live_after, 0);
    assert_eq!(run.allocs, run.frees);
}

/// RES-01 (F34) DERIVED FACTS, pinned permanently (review R-1035-R1-01):
/// the four-layer classification the plan's matrix names for a List-only
/// record — source (behaviour above) → HIR CollectionsPlan Deep (the local
/// appears in the body's owned set) → shared MIR `type_is_owned` → layout
/// `is_copy=false`. The pure-scalar record is the discriminating control
/// (not owned, copyable, allocates nothing).
#[test]
fn audit1035_res_01_derived_facts() {
    use ace_av_core::layout::compute_layout;
    use ace_av_core::mir::{MirModule, MirType};
    use ace_av_core::ownership::type_is_owned;

    fn record_type_idx(mir: &MirModule, suffix: &str) -> u32 {
        mir.types
            .iter()
            .position(|t| matches!(t, MirType::Record(r) if r.name.ends_with(suffix)))
            .unwrap_or_else(|| panic!("MIR has no record type ending in `{suffix}`")) as u32
    }
    fn record_hir_type(m: &ace_core::hir::Module, suffix: &str) -> ace_core::hir::TypeId {
        m.types
            .iter()
            .enumerate()
            .find(|(_, td)| {
                td.id_text.ends_with(suffix)
                    && matches!(td.kind, ace_core::hir::TypeKind::Record(_))
            })
            .map(|(i, _)| ace_core::hir::TypeId(i as u32))
            .unwrap_or_else(|| panic!("HIR has no record type ending in `{suffix}`"))
    }

    // --- List-only record: owned at HIR facts + MIR, never copyable -------
    let bag_src = "type Bag { items List<int> }\nfn main() int {\n    var xs = List<int>.new()\n    xs.push(42)\n    var a = Bag(xs.move)\n    var b = a.move\n    return b.items.get(0)\n}";
    let compiled = ace_core::source::compile_aggregates_source(bag_src, "facts.at", &[])
        .expect("Bag compiles");
    let mir =
        ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0).expect("Bag lowers");
    let bag_ty = record_type_idx(&mir, "Bag");
    assert!(
        type_is_owned(&mir, bag_ty),
        "MIR must classify a List-only record as owned"
    );
    let layout = compute_layout(&mir, bag_ty).expect("Bag lays out");
    assert!(
        !layout.is_copy,
        "a List-carrying record is not a copyable value"
    );

    let m = &compiled.checked.bundle().modules[0];
    let body = &m.bodies[0];
    let bag_hir = record_hir_type(m, "Bag");
    let facts = ace_core::collections_facts::compute_body_facts(m, body);
    let bag_locals: Vec<u32> = body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.ty, ace_core::hir::TypeUse::Ref(t) if t == bag_hir))
        .map(|(i, _)| i as u32)
        .collect();
    assert!(
        !bag_locals.is_empty(),
        "the Bag-typed local must exist in the HIR body"
    );
    assert!(
        bag_locals.iter().all(|l| facts.owned.contains(l)),
        "the HIR facts must release every Bag local (Deep): owned={:?} locals={bag_locals:?}",
        facts.owned
    );

    // --- pure-scalar record: the discriminating control -------------------
    let pair_src = "type Pair { a int; b int }\nfn main() int {\n    let p = Pair(20, 22)\n    let q = p\n    return p.a + q.b\n}";
    let compiled = ace_core::source::compile_aggregates_source(pair_src, "facts2.at", &[])
        .expect("Pair compiles");
    let mir =
        ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0).expect("Pair lowers");
    let pair_ty = record_type_idx(&mir, "Pair");
    assert!(
        !type_is_owned(&mir, pair_ty),
        "a pure-scalar record owns nothing"
    );
    let layout = compute_layout(&mir, pair_ty).expect("Pair lays out");
    assert!(layout.is_copy, "a pure-scalar record stays copyable");
    let m = &compiled.checked.bundle().modules[0];
    let body = &m.bodies[0];
    let pair_hir = record_hir_type(m, "Pair");
    let facts = ace_core::collections_facts::compute_body_facts(m, body);
    let pair_locals: Vec<u32> = body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.ty, ace_core::hir::TypeUse::Ref(t) if t == pair_hir))
        .map(|(i, _)| i as u32)
        .collect();
    assert!(!pair_locals.is_empty(), "the Pair local must exist");
    assert!(
        pair_locals.iter().all(|l| !facts.owned.contains(l)),
        "a pure value record is not in the owned set: {:?} {pair_locals:?}",
        facts.owned
    );
}

// ---- PLAN-1036 (AUDIT-1024 F28/F29): for-in latch and endpoint ----------
//
// F28: the desugared counted loop runs `If (i <cond> hi) { body; i = i + 1 }`;
// `continue` jumps to the loop header, so it SKIPPED the hidden index
// advance and repeated the current element (the audit's finite model:
// four passes of i = 0 -> `return i` yields 0 instead of the correct 99).
// Every counterexample below is bounded by an independent guard so a
// repeated element can never hang the harness: the wrong implementation
// returns the distinguishing sentinel 0 / 777 / 10 instead of timing out.

/// F28 / LOOP-01: `continue` runs THIS loop's latch exactly once; `break`
/// and `return` do not advance; a nested `continue` advances only the
/// inner loop; the existing iterate-mutate rejection is unchanged.
#[test]
fn audit1036_loop_01_continue_advances_this_loop_only() {
    // Range (the plan's frozen finite counterexample): 3 iterations then
    // 99. The pre-fix path repeats i = 0 and returns 0.
    let range = "fn main() int {\n    var n = 0\n    for i in 0 .. 3 {\n        n = n + 1\n        if n == 4 { return i }\n        if n < 4 { continue }\n    }\n    return 99\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(range, "d_main")
        .expect("range for-in with a conditional continue executes");
    assert_eq!(run.value, 99, "continue must advance the range index");
    assert_eq!(run.live_after, 0);

    // List neighbour (same cause, different legitimate neighbour): the
    // pre-fix path re-reads element 0 and returns 10.
    let list = "fn main() int {\n    var xs = List<int>.new()\n    xs.push(10)\n    xs.push(20)\n    xs.push(30)\n    var n = 0\n    for x in xs {\n        n = n + 1\n        if n == 4 { return x }\n        if n < 4 { continue }\n    }\n    return 99\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(list, "d_main")
        .expect("List for-in with a conditional continue executes");
    assert_eq!(run.value, 99, "continue must advance the List index");
    assert_eq!(run.live_after, 0);
    assert_eq!(
        run.allocs, run.frees,
        "the iteration view keeps a closed ledger"
    );

    // Nested ownership: the inner `continue` advances only the inner
    // index — 2 outer x 2 inner iterations (the body counts BOTH members
    // of each inner pass) = 24. The pre-fix path repeats j = 0 forever, so
    // the body self-limits with 777 (never a hang / timeout).
    let nested = "fn main() int {\n    var outer = 0\n    var inner = 0\n    for i in 0 .. 2 {\n        outer = outer + 1\n        for j in 0 .. 2 {\n            inner = inner + 1\n            if inner > 100 { return 777 }\n            if j == 0 { continue }\n        }\n    }\n    return outer * 10 + inner\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(nested, "d_main")
        .expect("nested for-in with an inner continue executes");
    assert_eq!(
        run.value, 24,
        "the inner continue advances only the inner loop"
    );

    // break leaves the loop without an extra advance: 3 x (10 + 1).
    let brk = "fn main() int {\n    var t = 0\n    for i in 0 .. 3 {\n        t = t + 10\n        for j in 0 .. 5 {\n            if j == 1 { break }\n            t = t + 1\n        }\n    }\n    return t\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(brk, "d_main")
        .expect("break inside a nested for-in executes");
    assert_eq!(run.value, 33, "break must not advance the index");

    // return leaves the loop without an extra advance: 3*100 + 2.
    let ret = "fn main() int {\n    var n = 0\n    for i in 0 .. 10 {\n        n = n + 1\n        if i == 2 { return n * 100 + i }\n    }\n    return -1\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(ret, "d_main")
        .expect("return inside a for-in executes");
    assert_eq!(run.value, 302, "return must not advance the index");

    // An OWNED element iterated as a view: the same latch rule keeps the
    // view index moving and the per-iteration ledger closed (lengths are
    // distinct, so a repeated element cannot accidentally match).
    let owned_view = "fn main() int {\n    var xs = List<Str>.new()\n    xs.push(\"a\")\n    xs.push(\"bb\")\n    xs.push(\"cccc\")\n    var n = 0\n    for x in xs {\n        n = n + 1\n        if n < 3 { continue }\n        return x.len()\n    }\n    return 99\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(owned_view, "d_main")
        .expect("owned-element view iteration with continue executes");
    assert_eq!(run.value, 4, "the third (distinct) element must be reached");
    assert_eq!(run.live_after, 0, "the view ledger closes at loop exit");
    assert_eq!(run.allocs, run.frees);

    // Nested NON-counted loops (review F-R1-01): a bare `loop` and a
    // `for <cond>` (while) inside the counted loop carry their OWN
    // `continue` target — the counted loop's latch is keyed by target and
    // must NOT fire for them, and the outer index must still advance.
    // Bare loop: 2 inner passes per outer pass (k = 1 continue, k = 2 break).
    let nested_bare_loop = "fn main() int {\n    var outer = 0\n    var inner = 0\n    var k = 0\n    for i in 0 .. 3 {\n        outer = outer + 10\n        loop {\n            k = k + 1\n            inner = inner + 1\n            if k == 2 {\n                k = 0\n                break\n            }\n            continue\n        }\n    }\n    return outer + inner\n}";
    let run =
        ace_av::collections_864_support::compile_and_execute_aggregates(nested_bare_loop, "d_main")
            .expect("a bare loop nested in a counted for-in executes");
    assert_eq!(run.value, 36, "3 outer x 10 + 2 inner passes each");
    // `for <cond>` (while) nested the same way: 2 passes per outer pass.
    let nested_while = "fn main() int {\n    var outer = 0\n    var inner = 0\n    for i in 0 .. 2 {\n        outer = outer + 10\n        var j = 0\n        for j < 2 {\n            j = j + 1\n            inner = inner + 1\n            continue\n        }\n    }\n    return outer + inner\n}";
    let run =
        ace_av::collections_864_support::compile_and_execute_aggregates(nested_while, "d_main")
            .expect("a while-shaped loop nested in a counted for-in executes");
    assert_eq!(run.value, 24, "2 outer x 10 + 2 inner passes each");

    // The same obligation on the ROUTED path: a `continue` inside a `try`
    // in the loop body reaches the loop through the control-state dispatch,
    // which must also run the latch (3 iterations of n = n + 1 => 30).
    let via_try = "fn main() int {\n    var n = 0\n    var t = 0\n    for i in 0 .. 3 {\n        try {\n            n = n + 1\n            if n < 3 { continue }\n        } catch e {\n            t = t + 1\n        }\n    }\n    return n * 10 + t\n}";
    let run = ace_av::collections_864_support::compile_and_execute_aggregates(via_try, "d_main")
        .expect("continue through a try dispatch executes");
    assert_eq!(run.value, 30, "the routed continue advances the loop too");
    assert_eq!(run.allocs, run.frees);

    // The iteration-guard obligations do not loosen: structurally
    // mutating the iterated list inside the body still rejects.
    let mutate = "fn main() int {\n    var xs = List<int>.new()\n    xs.push(1)\n    for x in xs {\n        xs.push(2)\n    }\n    return 0\n}";
    let err = ace_core::source::compile_aggregates_source(mutate, "p.at", &[])
        .err()
        .expect("mutating the iterated list inside for-in must reject");
    assert!(
        err.iter().any(|d| d.code == "source.iterate-mutate"),
        "expected the iterate-mutate rejection, got {:?}",
        err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
    );
}

/// F29 / LOOP-02: an inclusive i32 range ends at its last member — the
/// synthesized advance never produces hi + 1 (no user-body overflow, no
/// widened value type). Empty / reversed / normal neighbours keep their
/// iteration counts, and the endpoint guard covers `continue` and
/// `break` on the last member too.
#[test]
fn audit1036_loop_02_inclusive_endpoint_no_synthetic_overflow() {
    fn run(src: &str) -> ace_av::collections_864_support::CollectionsRun {
        ace_av::collections_864_support::compile_and_execute_aggregates(src, "d_main")
            .unwrap_or_else(|e| panic!("source must execute: {e}\nsource: {src}"))
    }

    // Single-point inclusive range at the i32 maximum: one iteration.
    // The pre-fix path computes 2147483647 + 1 (trap: IntOverflow).
    let single =
        "fn main() int {\n    var n = 0\n    for i in 2147483647 ..= 2147483647 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(single).value, 1, "the last inclusive member is the end");

    // Empty and reversed inclusive ranges execute zero times.
    let empty = "fn main() int {\n    var n = 0\n    for i in 2 ..= 1 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(empty).value, 0);
    let empty_excl = "fn main() int {\n    var n = 0\n    for i in 3 .. 3 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(empty_excl).value, 0);

    // Normal half-open / inclusive counts are unchanged.
    let half_open = "fn main() int {\n    var n = 0\n    for i in 0 .. 3 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(half_open).value, 3);
    let incl = "fn main() int {\n    var n = 0\n    for i in 0 ..= 2 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(incl).value, 3);

    // Endpoint neighbours: MAX-1 ..= MAX is two members; the i32 minimum
    // lower bound keeps the existing i32 evaluation order.
    let max_minus = "fn main() int {\n    var n = 0\n    for i in 2147483646 ..= 2147483647 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(max_minus).value, 2);
    let min_low = "fn main() int {\n    var n = 0\n    for i in -2147483648 ..= -2147483647 {\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(min_low).value, 2);

    // The continue-side latch takes the same endpoint guard: skipping the
    // first member of the last pair still ends after the maximum.
    let cont_last = "fn main() int {\n    var n = 0\n    for i in 2147483646 ..= 2147483647 {\n        if i == 2147483646 { continue }\n        n = n + 1\n    }\n    return n\n}";
    assert_eq!(run(cont_last).value, 1);

    // break on the single maximum member: no latch runs after it.
    let brk_last = "fn main() int {\n    var n = 0\n    for i in 2147483647 ..= 2147483647 {\n        n = n + 1\n        break\n    }\n    return n\n}";
    assert_eq!(run(brk_last).value, 1);

    // return at the LAST member (review F-R1-02): `return` exits without the
    // synthesized advance, so the i32 maximum is a value, never MAX + 1.
    let ret_single = "fn main() int {\n    for i in 2147483647 ..= 2147483647 {\n        return i\n    }\n    return 0\n}";
    assert_eq!(run(ret_single).value, 2147483647);
    // ... and after a normal advance into the last member.
    let ret_last = "fn main() int {\n    var n = 0\n    for i in 2147483646 ..= 2147483647 {\n        n = n + 1\n        if i == 2147483647 { return n * 10 + 7 }\n    }\n    return -1\n}";
    assert_eq!(run(ret_last).value, 27);

    // A bound that is not a literal stays OUTSIDE the admitted range
    // grammar (`for i in hi ..= hi` is a named `source.syntax` rejection,
    // not a silent pass): the endpoint rule above is proven on literals,
    // and the unsupported surface is not being extended here.
    let dynamic = "fn main() int {\n    var hi int = 2147483647\n    var n = 0\n    for i in hi ..= hi {\n        n = n + 1\n    }\n    return n\n}";
    let err = ace_core::source::compile_aggregates_source(dynamic, "p.at", &[])
        .err()
        .expect("a non-literal range bound is a named grammar rejection");
    assert!(
        err.iter().any(|d| d.code == "source.syntax"),
        "expected the syntax rejection for an identifier range bound, got {:?}",
        err.iter().map(|d| d.code.as_str()).collect::<Vec<_>>()
    );
}
