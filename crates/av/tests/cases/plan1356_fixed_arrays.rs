//! PLAN-1356 (Phase B): End-to-end fixed-length array `[N]T` frontend, HIR,
//! lowering, and AV execution tests (V-01, V-02).

use ace_av_core::abc::{decode_abc, encode_abc};
use ace_av_core::abc_verify::verify_abc;
use ace_av_core::av::{execute_with_arena, CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::owned_text::StrArena;
use ace_core::source::compile_language_source;
use ace_lowering::lower_checked_auto_language;

fn run_av(src: &str) -> (ExecOutcome, StrArena) {
    let checked = compile_language_source(src, "p1356.at", &[])
        .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"))
        .checked;
    let mir = lower_checked_auto_language(&checked, "d_main", 0x1356)
        .unwrap_or_else(|e| panic!("lowering failed: {e:?}"));
    ace_av_core::mir_verify::verify_mir(&mir).unwrap_or_else(|e| panic!("mir_verify failed: {e:?}"));
    let enc = encode_abc(&mir).expect("encode_abc");
    let dec = decode_abc(&enc.to_flat()).expect("decode_abc");
    let loaded = verify_abc(dec, &mir.owner).expect("verify_abc");
    let arena = StrArena::new();
    let (out, _trace) = execute_with_arena(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        arena.clone(),
    );
    (out, arena)
}

fn first_err_code(src: &str) -> String {
    let ds = compile_language_source(src, "p1356.at", &[])
        .expect_err("expected compile error, but source compiled cleanly");
    ds[0].code.clone()
}

#[test]
fn v01_basic_fixed_array_read_write_len() {
    let (out, arena) = run_av(
        r#"
fn main() int {
    var a [3]int = [1, 2, 3]
    a[1] = 9
    a[0] + a[1] + a[2] + a.len()
}
"#,
    );
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(16), .. }),
        "expected 1 + 9 + 3 + 3 = 16, got {out:?}"
    );
    assert_eq!(arena.live(), 0);
}

#[test]
fn v01_zero_length_array_len_and_oob() {
    let (out, arena) = run_av(
        r#"
fn main() int {
    var a [0]int = []
    a.len()
}
"#,
    );
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(0), .. }),
        "expected 0, got {out:?}"
    );
    assert_eq!(arena.live(), 0);

    let (oob, arena2) = run_av(
        r#"
fn main() int {
    var a [0]int = []
    a[0]
}
"#,
    );
    assert!(
        !matches!(oob, ExecOutcome::Success { .. }),
        "reading a[0] on [0]int must trap, got {oob:?}"
    );
    assert_eq!(arena2.live(), 0);
}

#[test]
fn v01_nested_2d_array_read_and_row_replace() {
    let (out, arena) = run_av(
        r#"
fn main() int {
    var g [2][3]int = [[1, 2, 3], [4, 5, 6]]
    let before = g[1][2]
    g[1] = [7, 8, 9]
    before * 100 + g[1][0] * 10 + g[0][2]
}
"#,
    );
    assert!(
        matches!(out, ExecOutcome::Success { value: Value::I32(673), .. }),
        "expected 6*100 + 7*10 + 3 = 673, got {out:?}"
    );
    assert_eq!(arena.live(), 0);
}

#[test]
fn v02_reject_literal_length_mismatch() {
    assert_eq!(
        first_err_code("fn main() int { var a [3]int = [1, 2]; 0 }"),
        "source.array-length"
    );
    assert_eq!(
        first_err_code("fn main() int { var a [3]int = [1, 2, 3, 4]; 0 }"),
        "source.array-length"
    );
    assert_eq!(
        first_err_code("fn main() int { var a [3]int = []; 0 }"),
        "source.array-length"
    );
}

#[test]
fn v02_reject_size_changing_methods_and_slice() {
    for call in [
        "a.push(4)",
        "a.pop()",
        "a.insert(0, 4)",
        "a.remove(0)",
        "a.clear()",
    ] {
        let src = format!("fn main() int {{ var a [3]int = [1, 2, 3]; {call}; 0 }}");
        assert_eq!(
            first_err_code(&src),
            "source.array-size",
            "expected source.array-size for {call}"
        );
    }
}

#[test]
fn v02_reject_incompatible_assignments_and_calls() {
    // [2]int -> [3]int param
    assert!(
        compile_language_source(
            "fn take3(x [3]int) int { x.len() }\nfn main() int { var a [2]int = [1, 2]; take3(a) }",
            "p1356.at",
            &[],
        )
        .is_err(),
        "[2]int passed to [3]int must be rejected"
    );
    // [3]int -> []int param
    assert!(
        compile_language_source(
            "fn take_list(x []int) int { x.len() }\nfn main() int { var a [3]int = [1, 2, 3]; take_list(a) }",
            "p1356.at",
            &[],
        )
        .is_err(),
        "[3]int passed to []int must be rejected"
    );
    // []int -> [3]int param
    assert!(
        compile_language_source(
            "fn take3(x [3]int) int { x.len() }\nfn main() int { var a []int = [1, 2, 3]; take3(a) }",
            "p1356.at",
            &[],
        )
        .is_err(),
        "[]int passed to [3]int must be rejected"
    );
}

// ---- PLAN-1348: the same sources the AC, A2R and A2Py tests run ------------

fn run_av_value(src: &str) -> i32 {
    let (out, arena) = run_av(src);
    let value = match out {
        ExecOutcome::Success { value, .. } => match value {
            Value::I32(v) => v,
            other => panic!("expected an i32, got {other:?}"),
        },
        other => panic!("expected success, got {other:?}"),
    };
    assert_eq!(arena.live(), 0);
    value
}

#[test]
fn v01_same_sources_as_the_other_backends() {
    assert_eq!(run_av_value("fn main() int { var a [3]int = [1, 2, 3]\n a[1] = 9\n var z [0]int = []\n return a[0] + a[1] + a[2] + a.len() + z.len() }"), 16);
    assert_eq!(run_av_value("fn take3(x [3]int) int { return x[0] * 100 + x[1] * 10 + x[2] }\nfn main() int { var a [3]int = [1, 2, 3]\n a[1] = 9\n return take3(a) }"), 193);
    assert_eq!(run_av_value("fn main() int { var g [2][3]int = [[1, 2, 3], [4, 5, 6]]\n let before = g[1][2]\n g[1] = [7, 8, 9]\n g[1][2] = 0\n return before * 100 + g[1][0] * 10 + g[0][2] }"), 673);
    assert_eq!(run_av_value("fn main() int { var rows [][3]int = []\n var r1 [3]int = [1, 2, 3]\n var r2 [3]int = [4, 5, 6]\n rows.push(r1.move())\n rows.push(r2.move())\n var buckets [3][]int = [[10], [20, 30], []]\n buckets[2].push(40)\n return rows.len() * 1000 + rows[1][2] * 100 + buckets[0][0] + buckets[1][1] + buckets[2][0] }"), 2680);
    assert_eq!(run_av_value("fn main() int { var a [4]int = [10, 20, 30, 40]\n let s = a.slice(1, 3)\n return s.len() * 100 + s[0] + s[1] }"), 250);
}

fn probe(name: &str, src: &str) -> Option<String> {
    match compile_language_source(src, "p1356.at", &[]) {
        Err(ds) => {
            let code = ds[0].code.clone();
            Some(code)
        }
        Ok(_) => {
            None
        }
    }
}

#[test]
fn v02_v03_mixed_dimension_and_length_rejections() {
    assert_eq!(probe("short-row-literal", "fn main() int { var g [2][3]int = [[1, 2, 3], [4, 5]]\n return g[0][0] }").as_deref(), Some("source.array-length"));
    assert_eq!(probe("short-row-assign", "fn main() int { var g [2][3]int = [[1, 2, 3], [4, 5, 6]]\n g[1] = [7, 8]\n return 0 }").as_deref(), Some("source.array-length"));
    assert_eq!(probe("fixed-row-cannot-grow", "fn main() int { var r [3]int = [1, 2, 3]\n r.push(4)\n return 0 }").as_deref(), Some("source.array-size"));
    assert_eq!(probe("row-of-other-length-into-list", "fn main() int { var rows [][3]int = []\n var r [2]int = [1, 2]\n rows.push(r.move())\n return 0 }").as_deref(), Some("source.type-mismatch"));
    assert_eq!(probe("grid-shape-mismatch", "fn main() int { var g [2][3]int = [[1, 2, 3], [4, 5, 6]]\n var m [3][2]int = g\n return 0 }").as_deref(), Some("source.type-mismatch"));
    assert_eq!(probe("nested-write-through-shape", "fn main() int { var g [2][3]int = [[1, 2, 3], [4, 5, 6]]\n g[2][0] = 9\n return 0 }").as_deref(), None);
    assert_eq!(probe("slice-is-read-only", "fn main() int { var a [4]int = [10, 20, 30, 40]\n let s = a.slice(1, 3)\n s[0] = 1\n return 0 }").as_deref(), Some("source.slice-escape"));
    assert_eq!(probe("array-length-over-limit", "fn main() int { var a [70000]int = []\n return 0 }").as_deref(), Some("source.array-length"));
    assert_eq!(probe("negative-length", "fn main() int { var a [-1]int = []\n return 0 }").as_deref(), Some("source.array-length"));
    assert_eq!(probe("whole-assign-other-length", "fn main() int { var a [3]int = [1, 2, 3]\n var b [2]int = [1, 2]\n a = b\n return 0 }").as_deref(), Some("source.type-mismatch"));
}
