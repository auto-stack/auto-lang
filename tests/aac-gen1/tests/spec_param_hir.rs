//! PLAN-1446: Checked HIR support for spec-typed parameters and closed-world
//! witness-enum dispatch (`aac/hir/core_records.at` + `aac/hir/core_hir.at`).
//!
//! Runs the explicitly prepared Gen1 compiler (`AAC1053_GEN1_DIR/aac1053-compile.exe`)
//! with `AAC1047_NO_DESUGAR=1 AAC1047_HIR=mir AAC1047_TYPED=1` so that
//! `desugar_spec_dispatch` and `expand_instances` are completely bypassed —
//! proving zero source-text rewriting/re-parsing and exact author spans.
//! Published ABC bytes are decoded, verified against `ace_av_core`, and
//! executed on AV.
#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

use ace_aac_gen1_conformance as gen1;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::mir::OwnerScope;
use std::fs;
use std::process::Command;

struct CompileResult {
    report: String,
    abc: Vec<u8>,
}

fn compile_no_desugar(tag: &str, source: &str) -> CompileResult {
    let exe = gen1::prepared_compile().expect("prepared aac1053-compile.exe");
    let root = gen1::scratch(&format!("p1446-{tag}"));
    let proj = root.join("proj");
    fs::create_dir_all(&proj).expect("create proj dir");
    fs::write(proj.join("main.at"), source).expect("write main.at");
    let report_path = root.join("report.txt");
    let abc_path = root.join("out.abc");
    let status = Command::new(exe)
        .env("AAC1047_PROJECT", &proj)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_INVENTORY", "main")
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1047_NO_DESUGAR", "1")
        .env("AAC1047_OUTPUT", &report_path)
        .env("AAC1047_STEPS", "8000000")
        .env("AAC1055_ABC", &abc_path)
        .status()
        .expect("run aac1053-compile.exe");
    assert!(status.success(), "driver exited {status:?}");
    let report = fs::read_to_string(&report_path).unwrap_or_default();
    let abc = fs::read(&abc_path).unwrap_or_default();
    let _ = fs::remove_dir_all(&root);
    CompileResult { report, abc }
}

fn run_abc_i32(bytes: &[u8]) -> i32 {
    let decoded = ace_av_core::decode_abc(bytes).expect("decode AVAD ABC");
    let schema = match decoded.module.profile.as_str() {
        ace_av_core::contract::AV_DATA_PROFILE => ace_av_core::contract::MIR_DATA_SCHEMA,
        ace_av_core::contract::AV_OWNED_PROFILE => ace_av_core::contract::MIR_OWNED_SCHEMA,
        ace_av_core::contract::AV_COLLECTIONS_PROFILE => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        ace_av_core::contract::AV_CLOSURES_PROFILE => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        other => panic!("unexpected ABC profile: {other}"),
    };
    let loaded = ace_av_core::verify_abc(
        decoded,
        &OwnerScope {
            schema: schema.into(),
            module: "app.main".into(),
        },
    )
    .expect("verify_abc");
    let (outcome, _trace) = ace_av_core::execute(&loaded, &Default::default(), &Default::default());
    match outcome {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        other => panic!("expected I32 success, got {other:?}"),
    }
}

fn span_of(source: &str, needle: &str) -> (usize, usize) {
    let start = source.find(needle).expect("needle in source");
    (start, start + needle.len())
}

#[test]
fn v01_spec_param_method_call_and_mutation_sensitivity() {
    let base_src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n
    }
}
fn read(x Tag) int {
    return x.tag()
}
fn main() int {
    return read(Good(n: 7))
}
";
    let res = compile_no_desugar("v01-base", base_src);
    assert!(
        res.report.starts_with("MIR aac.base-mir/1 "),
        "expected MIR report, got:\n{}",
        res.report
    );
    assert!(!res.abc.is_empty(), "expected non-empty ABC");
    assert_eq!(run_abc_i32(&res.abc), 7);

    let mutated_src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n + 10
    }
}
fn read(x Tag) int {
    return x.tag()
}
fn main() int {
    return read(Good(n: 7))
}
";
    let res_mut = compile_no_desugar("v01-mut", mutated_src);
    assert!(
        res_mut.report.starts_with("MIR aac.base-mir/1 "),
        "expected MIR report, got:\n{}",
        res_mut.report
    );
    assert!(!res_mut.abc.is_empty(), "expected non-empty ABC");
    assert_eq!(run_abc_i32(&res_mut.abc), 17);
}

#[test]
fn v02_spec_param_without_method_call_publishes_and_runs() {
    let src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n
    }
}
fn read(x Tag) int {
    return 1
}
fn main() int {
    return read(Good(n: 7))
}
";
    let res = compile_no_desugar("v02", src);
    assert!(
        res.report.starts_with("MIR aac.base-mir/1 "),
        "expected MIR report, got:\n{}",
        res.report
    );
    assert!(!res.abc.is_empty(), "expected non-empty ABC");
    assert_eq!(run_abc_i32(&res.abc), 1);
}

#[test]
fn v03_spec_param_multi_impl_dispatch_passthrough_and_superspec() {
    let src = "\
spec Base {
    fn tag() int
}
spec Sub : Base {
    fn extra() int
}
type GoodA as Sub {
    n int
    fn tag() int {
        return self.n
    }
    fn extra() int {
        return self.n + 1
    }
}
type GoodB as Base {
    n int
    fn tag() int {
        return self.n * 2
    }
}
fn read(x Base) int {
    return x.tag()
}
fn forward(x Base) int {
    return read(x)
}
fn pick(flag bool, v int) Base {
    if (flag) {
        return GoodA(n: v)
    }
    return GoodB(n: v)
}
fn from_concrete(g GoodA) int {
    return read(g)
}
fn main() int {
    let a = read(pick(true, 7))
    let b = read(pick(false, 7))
    let f = forward(GoodB(n: 7))
    let c = from_concrete(GoodA(n: 5))
    let s Base = GoodA(n: 3)
    return a + b + f + c + read(s)
}
";
    // Independent oracle: 7 + 14 + 14 + 5 + 3 = 43.
    let res = compile_no_desugar("v03", src);
    assert!(
        res.report.starts_with("MIR aac.base-mir/1 "),
        "expected MIR report, got:\n{}",
        res.report
    );
    assert!(!res.abc.is_empty(), "expected non-empty ABC");
    assert_eq!(run_abc_i32(&res.abc), 43);
}

#[test]
fn v04_spec_param_negative_controls_bad_and_zero_witness() {
    let bad_src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n
    }
}
type Bad {
    n int
    fn tag() int {
        return self.n
    }
}
fn read(x Tag) int {
    return x.tag()
}
fn main() int {
    return read(Bad(n: 7))
}
";
    let bad_span = span_of(bad_src, "Bad(n: 7)");
    let res_bad = compile_no_desugar("v04-bad", bad_src);
    assert_eq!(
        res_bad.report.trim_end(),
        format!(
            "ERROR source.type-mismatch 0 {}..{} verify the argument type does not declare the spec",
            bad_span.0, bad_span.1
        ),
        "unexpected Bad diagnostic"
    );
    assert!(res_bad.abc.is_empty(), "Bad input must not publish ABC");

    let bad_ret_src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n
    }
}
type Bad {
    n int
    fn tag() int {
        return self.n
    }
}
fn make() Tag {
    return Bad(n: 7)
}
fn main() int {
    return 0
}
";
    let bad_ret_span = span_of(bad_ret_src, "Bad(n: 7)");
    let res_bad_ret = compile_no_desugar("v04-bad-ret", bad_ret_src);
    assert_eq!(
        res_bad_ret.report.trim_end(),
        format!(
            "ERROR source.type-mismatch 0 {}..{} verify the argument type does not declare the spec",
            bad_ret_span.0, bad_ret_span.1
        ),
        "unexpected Bad return diagnostic"
    );
    assert!(res_bad_ret.abc.is_empty(), "Bad return must not publish ABC");

    let bad_let_src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n
    }
}
type Bad {
    n int
    fn tag() int {
        return self.n
    }
}
fn main() int {
    let s Tag = Bad(n: 7)
    return 0
}
";
    let bad_let_span = span_of(bad_let_src, "Bad(n: 7)");
    let res_bad_let = compile_no_desugar("v04-bad-let", bad_let_src);
    assert_eq!(
        res_bad_let.report.trim_end(),
        format!(
            "ERROR source.type-mismatch 0 {}..{} verify the argument type does not declare the spec",
            bad_let_span.0, bad_let_span.1
        ),
        "unexpected Bad let diagnostic"
    );
    assert!(res_bad_let.abc.is_empty(), "Bad let must not publish ABC");

    let zero_src = "\
spec EmptyTag {
    fn tag() int
}
fn noop(x EmptyTag) int {
    return 1
}
fn main() int {
    return 0
}
";
    let res_zero = compile_no_desugar("v04-zero", zero_src);
    assert_eq!(
        res_zero.report.trim_end(),
        format!(
            "ERROR hir.unsupported 0 {}..{}",
            span_of(zero_src, "x EmptyTag").0,
            span_of(zero_src, "x EmptyTag").1
        ),
        "unexpected zero-witness diagnostic"
    );
    assert!(
        res_zero.abc.is_empty(),
        "zero-witness spec param must not publish ABC"
    );

    // Out-of-scope known gap: generic `#[with(T as Tag)] fn read<T>(x T)`
    // is NOT lowered by checked HIR witness-enum lowering; with
    // `AAC1047_NO_DESUGAR=1` it stops at `aac.pending-work/1` (annotation
    // handoff) and produces no ABC.
    let generic_src = "\
spec Tag {
    fn tag() int
}
type Good as Tag {
    n int
    fn tag() int {
        return self.n
    }
}
#[with(T as Tag)]
fn read<T>(x T) int {
    return x.tag()
}
fn main() int {
    return read(Good(n: 7))
}
";
    let res_generic = compile_no_desugar("v04-generic", generic_src);
    let generic_pending_span = span_of(generic_src, "<T>");
    let generic_fn_span = span_of(
        generic_src,
        "fn read<T>(x T) int {\n    return x.tag()\n}",
    );
    let generic_attr_span = span_of(generic_src, "with(T as Tag)");
    assert_eq!(
        res_generic.report.trim_end(),
        format!(
            "aac.pending-work/1\nPENDING 1 73 0 {}..{}\nANNOTATION with 0 {}..{} 0 {}..{}",
            generic_pending_span.0,
            generic_pending_span.1,
            generic_fn_span.0,
            generic_fn_span.1,
            generic_attr_span.0,
            generic_attr_span.1
        ),
        "unexpected generic #[with(T as Tag)] report"
    );
    assert!(
        res_generic.abc.is_empty(),
        "generic #[with(T as Tag)] must not publish ABC"
    );
}
