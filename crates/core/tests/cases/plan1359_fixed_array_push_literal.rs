//! PLAN-1359 (T-03a, V-02): `[][N]T.push([e0, ...].move)` types bracket
//! literal elements against the destination `[N]T` element type while
//! preserving explicit `.move`, no auto-move, no implicit List->Array
//! conversion, and untouched dynamic `[][]T` rows.

use ace_core::source::compile_language_source;

fn compile_err(src: &str) -> Option<String> {
    compile_language_source(src, "p1359_push.at", &[])
        .err()
        .and_then(|ds| ds.first().map(|d| d.code.clone()))
}

#[test]
fn fixed_array_push_literal_move_is_accepted() {
    let src = r#"fn main() int {
    var rows [][3]int = []
    rows.push([1, 2, 3].move)
    var r [3]int = [4, 5, 6]
    rows.push(r.move)
    return rows.len() * 100 + rows[0][2] * 10 + rows[1][1]
}
"#;
    assert_eq!(compile_err(src), None);
}

#[test]
fn fixed_array_push_nested_literal_move_checks_inner_lengths() {
    let ok_src = r#"fn main() int {
    var g [][2][2]int = []
    g.push([[1, 2], [3, 4]].move)
    return g[0][1][0]
}
"#;
    assert_eq!(compile_err(ok_src), None);

    let bad_inner = r#"fn main() int {
    var g [][2][2]int = []
    g.push([[1, 2], [3]].move)
    return g[0][1][0]
}
"#;
    assert_eq!(
        compile_err(bad_inner).as_deref(),
        Some("source.array-length")
    );
}

#[test]
fn fixed_array_push_literal_rejects_missing_move_wrong_length_and_dynamic_list() {
    let no_move_lit = r#"fn main() int {
    var rows [][3]int = []
    rows.push([1, 2, 3])
    return rows.len()
}
"#;
    assert_eq!(
        compile_err(no_move_lit).as_deref(),
        Some("source.move-required")
    );

    let no_move_local = r#"fn main() int {
    var rows [][3]int = []
    var r [3]int = [1, 2, 3]
    rows.push(r)
    return rows.len()
}
"#;
    assert_eq!(
        compile_err(no_move_local).as_deref(),
        Some("source.move-required")
    );

    let short_lit = r#"fn main() int {
    var rows [][3]int = []
    rows.push([1, 2].move)
    return rows.len()
}
"#;
    assert_eq!(
        compile_err(short_lit).as_deref(),
        Some("source.array-length")
    );

    let long_lit = r#"fn main() int {
    var rows [][3]int = []
    rows.push([1, 2, 3, 4].move)
    return rows.len()
}
"#;
    assert_eq!(
        compile_err(long_lit).as_deref(),
        Some("source.array-length")
    );

    let dyn_list = r#"fn main() int {
    var rows [][3]int = []
    var d []int = [1, 2, 3]
    rows.push(d.move)
    return rows.len()
}
"#;
    assert_eq!(
        compile_err(dyn_list).as_deref(),
        Some("source.array-convert")
    );
}

#[test]
fn dynamic_nested_rows_keep_unequal_lengths_and_mutability() {
    let src = r#"fn main() int {
    var rows [][]int = []
    rows.push([1, 2].move)
    var empty []int = []
    rows.push(empty.move)
    rows[1].push(9)
    rows[0].push(7)
    return rows.len() * 100 + rows[0].len() * 10 + rows[1].len()
}
"#;
    assert_eq!(compile_err(src), None);
}
