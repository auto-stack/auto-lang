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
    assert_eq!(
        first_err_code("fn main() int { var a [3]int = [1, 2, 3]; let s = a.slice(0, 1); 0 }"),
        "source.array-slice"
    );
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
