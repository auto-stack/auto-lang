//! PLAN-1346: the dynamic-array spelling `[]T` through the ordinary-language
//! A2R TRUE chain (source → checked HIR → semantic view → lowering → fileset
//! → real rustc → real run), next to its `List`-only twin.
//!
//! The lowered Rust of a bracket program and of its `List` twin is identical
//! once the header hashes and `origin` byte spans are removed: A2R sees one
//! program, so every A2R answer — value, and the two pre-existing A2R gaps
//! recorded in the plan (D-1346-03 borrowed row passed to a list parameter;
//! D-1346-04 use of a moved record carrying a list) — belongs to the shared
//! `List` lowering, not to the spelling.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::compile_language_source;

const LANG_CAP: &str = "ac.source.language.av/v1";

fn rustc() -> String {
    std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string())
}

fn tools_available() -> bool {
    Command::new(rustc())
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// The lowered fileset of one ordinary-language program.
fn emit(name: &str, src: &str) -> BTreeMap<String, String> {
    let caps = [LANG_CAP.to_string()];
    let compiled = compile_language_source(src, "main.at", &caps).unwrap_or_else(|ds| {
        panic!(
            "frontend diagnostics for {name}: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join("; ")
        )
    });
    let view = SemanticView::from_checked(&compiled.checked)
        .unwrap_or_else(|r| panic!("view admission for {name}: {r}"));
    let program = lower_language_program(&view, "main")
        .unwrap_or_else(|r| panic!("lowering for {name}: {r}"));
    let cfg = canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs =
        assemble_language_file_set(&view, &program, &compiled.input_hash, "1346", &cfg, "main");
    fs.files
        .iter()
        .map(|(path, content)| (path.clone(), content.clone()))
        .collect()
}

/// Generated code without the header hashes and the source byte spans.
fn normalized(files: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (path, content) in files {
        if path.ends_with(".json") {
            continue;
        }
        out.push_str(path);
        out.push('\n');
        for line in content.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("// origin:")
                || trimmed.starts_with("// source profile:")
                || trimmed.starts_with("// source sha256")
            {
                continue;
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
    out
}

/// Compile and run a fileset; `Err(stderr)` when rustc refuses the code.
fn build_and_run(name: &str, files: &BTreeMap<String, String>) -> Result<(String, String), String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/a2x-out/lang-1346")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (path, content) in files {
        std::fs::write(dir.join(path), content).unwrap();
    }
    let exe = dir.join("a2x_lang_case.exe");
    let mut compiler = Command::new(rustc());
    compiler
        .args(["--edition", "2021"])
        .arg("-o")
        .arg(&exe)
        .arg("main.rs")
        .current_dir(&dir);
    let compile_out = auto_tool_execution::run_command_capture(
        compiler,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .expect("spawn rustc");
    let stderr =
        String::from_utf8_lossy(compile_out.stderr.as_ref().expect("compiler stderr")).to_string();
    if compile_out.kind != auto_tool_execution::ExitKind::Success {
        return Err(stderr);
    }
    let mut command = Command::new(&exe);
    command.current_dir(&dir);
    let run = auto_tool_execution::run_command_capture(
        command,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .expect("run exe");
    assert_eq!(
        run.kind,
        auto_tool_execution::ExitKind::Success,
        "wrapper exit non-zero for {name}"
    );
    Ok((
        String::from_utf8_lossy(run.stdout.as_ref().expect("stdout")).to_string(),
        String::from_utf8_lossy(run.stderr.as_ref().expect("stderr")).to_string(),
    ))
}

/// The bracket program and its `List` twin lower to the same Rust and
/// answer the same value through rustc.
fn twins(name: &str, expected_stdout: &str, bracket: &str, lists: &str) {
    if !tools_available() {
        eprintln!("infra-blocked: rustc unavailable — skipped");
        return;
    }
    let a = emit(&format!("{name}-bracket"), bracket);
    let b = emit(&format!("{name}-list"), lists);
    assert_eq!(
        normalized(&a),
        normalized(&b),
        "{name}: one lowered program"
    );
    let ra = build_and_run(&format!("{name}-bracket"), &a)
        .unwrap_or_else(|e| panic!("{name} bracket: {e}"));
    let rb =
        build_and_run(&format!("{name}-list"), &b).unwrap_or_else(|e| panic!("{name} list: {e}"));
    assert_eq!(ra, rb, "{name}: same run");
    assert_eq!(ra.0, expected_stdout, "{name}");
}

#[test]
fn plan1346_a2r_rows_of_unequal_lengths() {
    twins(
        "rows",
        "value:327\n",
        "fn main() int {\n var rows [][]int = []\n rows.push([1, 2].move)\n rows.push([7].move)\n var empty []int = []\n rows.push(empty.move)\n return rows.len() * 100 + rows[0].len() * 10 + rows[1][0] + rows[2].len()\n}\n",
        "fn main() int {\n var rows List<List<int>> = []\n rows.push([1, 2].move)\n rows.push([7].move)\n var empty List<int> = []\n rows.push(empty.move)\n return rows.len() * 100 + rows[0].len() * 10 + rows[1][0] + rows[2].len()\n}\n",
    );
}

#[test]
fn plan1346_a2r_four_spellings_mixed() {
    twins(
        "mixed",
        "value:33\n",
        "fn make() List<List<int>> { var r []List<int> = []; r.push([4].move); return r }\nfn main() int {\n var a List<[]int> = make()\n a[0].push(5)\n var row []int = [6]\n a.push(row.move)\n return a[0].len() * 10 + a[0][1] + a[1][0] + a.len()\n}\n",
        "fn make() List<List<int>> { var r List<List<int>> = []; r.push([4].move); return r }\nfn main() int {\n var a List<List<int>> = make()\n a[0].push(5)\n var row List<int> = [6]\n a.push(row.move)\n return a[0].len() * 10 + a[0][1] + a[1][0] + a.len()\n}\n",
    );
}

#[test]
fn plan1346_a2r_copy_of_a_nested_list_is_deep() {
    twins(
        "copy",
        "value:42\n",
        "fn main() int { var xs [][]int = []; var source []int = [42]; xs.push(source.move); var ys = xs.to_array(); var item = ys.remove(0); item.set(0, 0); return xs[0][0] }",
        "fn main() int { var xs List<List<int>> = []; var source List<int> = [42]; xs.push(source.move); var ys = xs.to_array(); var item = ys.remove(0); item.set(0, 0); return xs[0][0] }",
    );
}

#[test]
fn plan1346_a2r_legal_move_of_a_record_with_a_list_field() {
    twins(
        "move-ok",
        "value:2\n",
        "type Res { tags []int }\nfn sink(move r Res) int { return r.tags.len() }\nfn main() int {\n var r Res = Res { tags: [1, 2] }\n let n = sink(r.move)\n return n\n}\n",
        "type Res { tags List<int> }\nfn sink(move r Res) int { return r.tags.len() }\nfn main() int {\n var r Res = Res { tags: [1, 2] }\n let n = sink(r.move)\n return n\n}\n",
    );
}

/// Lowering helper that expects controlled rejection (never panicking on `emit`).
fn lower_err(name: &str, src: &str) -> ace_a2x_core::A2xReject {
    let caps = [LANG_CAP.to_string()];
    let compiled = compile_language_source(src, "main.at", &caps).unwrap_or_else(|ds| {
        panic!(
            "frontend diagnostics for {name}: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join("; ")
        )
    });
    let view = SemanticView::from_checked(&compiled.checked)
        .unwrap_or_else(|r| panic!("view admission for {name}: {r}"));
    match lower_language_program(&view, "main") {
        Ok(_) => panic!("{name}: expected lowering rejection, got Ok"),
        Err(reject) => reject,
    }
}

/// PLAN-1360 T-03 (closes D-1346-04): reading a moved resource record carrying
/// a list previously lowered to a clone and printed `value:4` instead of matching
/// AV/AC's `mir.use-after-move`. Both `[]int` and `List<int>` twins now fail
/// lowering with `a2x.unsupported-expr` mentioning `use-after-move`.
#[test]
fn plan1346_a2r_moved_record_with_list_field_twin_agrees() {
    let head = "type Res { tags FIELD }\nfn sink(move r Res) int { return r.tags.len() }\nfn main() int {\n var r Res = Res { tags: [1, 2] }\n let n = sink(r.move)\n return n + r.tags.len()\n}\n";
    let ra = lower_err("moved-bracket", &head.replace("FIELD", "[]int"));
    let rb = lower_err("moved-list", &head.replace("FIELD", "List<int>"));
    assert_eq!(ra.code, "a2x.unsupported-expr", "bracket reject: {ra:?}");
    assert_eq!(rb.code, "a2x.unsupported-expr", "list reject: {rb:?}");
    assert!(
        ra.detail.contains("use-after-move"),
        "expected use-after-move in bracket reject: {ra:?}"
    );
    assert!(
        rb.detail.contains("use-after-move"),
        "expected use-after-move in list reject: {rb:?}"
    );
}

#[test]
fn plan1360_v03_move_recovery_branches_and_scalar_records() {
    assert!(
        tools_available(),
        "rustc must be available to run A2R tests"
    );
    // Re-initialization after explicit move revives the resource root cleanly.
    twins(
        "reinit-after-move",
        "value:23\n",
        "type Res { tags []int }\nfn sink(move r Res) int { return r.tags.len() }\nfn main() int {\n var r Res = Res { tags: [1, 2] }\n let a = sink(r.move)\n r = Res { tags: [3, 4, 5] }\n return a * 10 + r.tags.len()\n}\n",
        "type Res { tags List<int> }\nfn sink(move r Res) int { return r.tags.len() }\nfn main() int {\n var r Res = Res { tags: [1, 2] }\n let a = sink(r.move)\n r = Res { tags: [3, 4, 5] }\n return a * 10 + r.tags.len()\n}\n",
    );

    // Both-branch recovery after move compiles, runs, and reads only the fresh value.
    twins(
        "both-branch-recovery",
        "value:31\n",
        "type Res { tags []int }\nfn sink(move r Res) int { return r.tags.len() }\nfn pick(flag bool) int {\n var r Res = Res { tags: [1, 2] }\n let _ = sink(r.move)\n if flag { r = Res { tags: [9, 8, 7] } } else { r = Res { tags: [4] } }\n return r.tags.len()\n}\nfn main() int { return pick(true) * 10 + pick(false) }\n",
        "type Res { tags List<int> }\nfn sink(move r Res) int { return r.tags.len() }\nfn pick(flag bool) int {\n var r Res = Res { tags: [1, 2] }\n let _ = sink(r.move)\n if flag { r = Res { tags: [9, 8, 7] } } else { r = Res { tags: [4] } }\n return r.tags.len()\n}\nfn main() int { return pick(true) * 10 + pick(false) }\n",
    );

    // Early-return on moving branch preserves outer liveness when the fallthrough keeps `r`.
    twins(
        "early-return-branch",
        "value:2\n",
        "type Res { tags []int }\nfn sink(move r Res) int { return r.tags.len() }\nfn check(stop bool) int {\n var r Res = Res { tags: [1, 2] }\n if stop { let _ = sink(r.move); return 0 }\n return r.tags.len()\n}\nfn main() int { return check(true) + check(false) }\n",
        "type Res { tags List<int> }\nfn sink(move r Res) int { return r.tags.len() }\nfn check(stop bool) int {\n var r Res = Res { tags: [1, 2] }\n if stop { let _ = sink(r.move); return 0 }\n return r.tags.len()\n}\nfn main() int { return check(true) + check(false) }\n",
    );

    // Single-branch recovery after move still leaves `r` unrecovered along else.
    let partial_reinit = lower_err(
        "partial-reinit",
        "type Res { tags []int }\nfn sink(move r Res) int { return r.tags.len() }\nfn bad(flag bool) int {\n var r Res = Res { tags: [1, 2] }\n let _ = sink(r.move)\n if flag { r = Res { tags: [3] } }\n return r.tags.len()\n}\nfn main() int { return bad(true) }\n",
    );
    assert_eq!(partial_reinit.code, "a2x.unsupported-expr");
    assert!(
        partial_reinit.detail.contains("use-after-move"),
        "expected use-after-move on partial reinit: {partial_reinit:?}"
    );

    // Single-branch move without early return makes `r` unrecovered at the join.
    let single_branch_move = lower_err(
        "single-branch-move",
        "type Res { tags []int }\nfn sink(move r Res) int { return r.tags.len() }\nfn bad(flag bool) int {\n var r Res = Res { tags: [1, 2] }\n if flag { let _ = sink(r.move) }\n return r.tags.len()\n}\nfn main() int { return bad(false) }\n",
    );
    assert_eq!(single_branch_move.code, "a2x.unsupported-expr");
    assert!(
        single_branch_move.detail.contains("use-after-move"),
        "expected use-after-move on single branch move: {single_branch_move:?}"
    );

    // Pure scalar record remains copyable across multiple view calls, while explicit `.move`
    // is rejected at `lower_language_program` (`entry_language`) with `a2x.ownership-required`.
    let scalar_ok = emit(
        "scalar-view-ok",
        "type Pt { x int; y int }\nfn a(p Pt) int { return p.x }\nfn b(p Pt) int { return p.y }\nfn main() int { let p = Pt { x: 4, y: 2 }; return a(p) * 10 + b(p) }\n",
    );
    let rscalar = build_and_run("scalar-view-ok", &scalar_ok)
        .unwrap_or_else(|e| panic!("scalar-view-ok must compile: {e}"));
    assert_eq!(rscalar.0, "value:42\n");

    let err = lower_err(
        "scalar-move-rejected",
        "type Pt { x int; y int }\nfn sink(move p Pt) int { return p.x }\nfn main() int { let p = Pt { x: 4, y: 2 }; return sink(p.move) }\n",
    );
    assert_eq!(err.code, "a2x.ownership-required", "{err:?}");
}

/// PLAN-1360 T-02 (closes D-1346-03): passing a borrowed row of a nested list
/// to a `List<int>` / `[]int` parameter previously lowered to `&mut &A2xList<i32>`
/// and failed rustc with E0308. Both spellings now lower to the same Rust
/// alias handle, compile with rustc, and output `value:24`.
#[test]
fn plan1346_a2r_borrowed_row_to_list_parameter_twin_agrees() {
    assert!(
        tools_available(),
        "rustc must be available to run A2R tests"
    );
    let head = "fn total(xs ELEM) int { return xs.len() * 10 + xs[0] }\nfn main() int {\n var a [][]int = []\n a.push([4, 5].move)\n return total(a[0])\n}\n";
    let a = emit("borrow-bracket", &head.replace("ELEM", "[]int"));
    let b = emit("borrow-list", &head.replace("ELEM", "List<int>"));
    assert_eq!(normalized(&a), normalized(&b));
    let ra = build_and_run("borrow-bracket", &a)
        .unwrap_or_else(|e| panic!("borrow-bracket must compile: {e}"));
    let rb = build_and_run("borrow-list", &b)
        .unwrap_or_else(|e| panic!("borrow-list must compile: {e}"));
    assert_eq!(ra, rb, "the twins must produce identical output");
    assert_eq!(ra.0, "value:24\n");
}

#[test]
fn plan1360_v01_borrowed_row_single_eval_post_live_two_rows_and_oob() {
    assert!(
        tools_available(),
        "rustc must be available to run A2R tests"
    );
    // Single-evaluation index + owner still readable after call + two rows in one call.
    twins(
        "borrow-v01",
        "value:1247\n",
        "fn total(xs []int) int { return xs.len() * 10 + xs[0] }\nfn pair_sum(xs []int, ys []int) int { return xs[1] + ys[0] }\nfn next_idx(log []int) int { log.push(1); return 0 }\nfn main() int {\n var a [][]int = []\n a.push([4, 5].move)\n a.push([7, 8].move)\n var log []int = []\n let t = total(a[next_idx(log)])\n let p = pair_sum(a[0], a[1])\n return log.len() * 1000 + t * 10 + a[0][1] + a.len() + (p - 12)\n}\n",
        "fn total(xs List<int>) int { return xs.len() * 10 + xs[0] }\nfn pair_sum(xs List<int>, ys List<int>) int { return xs[1] + ys[0] }\nfn next_idx(log List<int>) int { log.push(1); return 0 }\nfn main() int {\n var a List<List<int>> = []\n a.push([4, 5].move)\n a.push([7, 8].move)\n var log List<int> = []\n let t = total(a[next_idx(log)])\n let p = pair_sum(a[0], a[1])\n return log.len() * 1000 + t * 10 + a[0][1] + a.len() + (p - 12)\n}\n",
    );

    // Out-of-bounds row index still traps at runtime (`trap:ListIndex`).
    let oob = emit(
        "borrow-oob",
        "fn total(xs []int) int { return xs.len() }\nfn main() int {\n var a [][]int = []\n a.push([4, 5].move)\n return total(a[9])\n}\n",
    );
    let roob = build_and_run("borrow-oob", &oob)
        .unwrap_or_else(|e| panic!("borrow-oob must compile: {e}"));
    assert_eq!(
        roob.0, "trap:ListIndex\n",
        "out-of-bounds row index must trap at runtime"
    );
}
