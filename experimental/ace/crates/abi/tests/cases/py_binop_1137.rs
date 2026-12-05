//! PLAN-1137: reflected Python arithmetic on the AV lane, through the
//! ordinary language entry of the real Python session.
//!
//! Every case reads its author source from the shared corpus
//! (`python-reflected-arithmetic.case.ad`) — the same text the A2PY lane
//! (`ace-a2x-python` `py_binop_1137.rs`) and the independent reference run.
//! A Python object on either side of `+ - * /` crosses on the receiver-less
//! `p967.frame/3` wire, and the CPython numeric protocol — not the resolver,
//! not the bridge — selects the method.
//!
//! The dispatch cases import the deterministic module `pyops_1137`. The
//! embedded interpreter is host infrastructure that outlives every session
//! and may have been initialized by an earlier test, so a start-up
//! environment variable is not relied on: the fixture directory is put on
//! `sys.path` through the language itself (one `use.py sys: path` program on
//! the same session) before the first dispatch case runs.
//!
//! The F0-level cases speak the wire directly. They pin the compatibility
//! contract (V-05): the `/3` entry is part of the interface identity, the
//! retired left-object `/1` and `/2` frames keep their dunder behaviour for
//! older artifacts, and a malformed `/3` frame is a named rejection.
#![cfg(windows)]

use ace_av_core::av::ExecLimits;
use ace_av_core::contract::{ExecOutcome, LanguageErrorKind, Value};
use ace_av_core::foreign_exec::ForeignStubTable;
use ace_foreign_contract::manual::AdmittedForeign;

use super::py_prepared::{py_f0_session, py_session};
use ace_abi::py_session::{PyRun, PySession};

const CORPUS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad"
));
/// The deterministic dispatch module `pyops_1137.py`.
const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/ace-m2/python-1137"
);

/// Every case of the corpus, in file order.
const EVERY_CASE: [&str; 19] = [
    "520-torch-both-sides",
    "530-torch-runtime-left-values",
    "540-unrelated-forward",
    "550-reflect-after-refusal",
    "560-subclass-reflected",
    "570-subclass-reflected-refuses",
    "580-same-type-refuses",
    "590-both-refuse",
    "600-method-raises",
    "610-uncaught-type-error",
    "620-uncaught-method-raise",
    "630-nested-left-fails-first",
    "640-left-failure-skips-right",
    "650-evaluation-order-sub",
    "660-evaluation-order-div",
    "670-runtime-left-values",
    "680-shifted-positions",
    "690-method-raises-with-reflected",
    "700-text-left-operand",
];

fn fence<'a>(section: &'a str, language: &str) -> &'a str {
    let marker = format!("```{language}\n");
    let (_, body) = section.split_once(&marker).expect("opening fence");
    body.split_once("```").expect("closing fence").0
}

/// One case's author source and its whole probe section.
fn corpus_case(name: &str) -> (&'static str, &'static str) {
    let heading = format!("\n## Case: {name}\n");
    let (_, tail) = CORPUS.split_once(&heading).expect("named case");
    let case = tail.split("\n## Case: ").next().expect("case body");
    let source = fence(case, "auto");
    let (_, probe) = case.split_once("### Probe av\n").expect("the probe oracle");
    (
        source,
        probe.split_once("\n### ").map(|(p, _)| p).unwrap_or(probe),
    )
}

fn field<'a>(probe: &'a str, key: &str) -> Option<&'a str> {
    probe
        .lines()
        .find_map(|line| line.strip_prefix(key).map(|rest| rest.trim()))
        .map(|value| value.trim_matches('"'))
}

fn limits() -> ExecLimits {
    ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(60),
        ..Default::default()
    }
}

fn run_language(session: &mut PySession, source: &str) -> Result<PyRun, String> {
    session.run_language_with(source, &limits())
}

/// A session whose interpreter can import `pyops_1137`: the fixture directory
/// is appended to `sys.path` by a program of the language itself.
fn dispatch_session() -> PySession {
    let dir = FIXTURES.replace('\\', "/");
    let primer = format!(
        "use.py sys: path\nfn main() int {{\n    var p = path\n    var appended = p.append(\"{dir}\")\n    return 0\n}}\n"
    );
    let mut session = py_session();
    let run =
        run_language(&mut session, &primer).expect("the primer appends the fixture directory");
    assert!(run.success_i32().is_some(), "{:?}", run.outcome);
    session
}

/// A corpus cannot grow a case that this file does not run.
#[test]
fn p1137_corpus_lists_every_case_in_file_order() {
    let headings: Vec<&str> = CORPUS
        .lines()
        .filter_map(|line| line.strip_prefix("## Case: "))
        .collect();
    assert_eq!(
        headings, EVERY_CASE,
        "every case is enumerated here, in file order"
    );
    assert_eq!(CORPUS.matches("### Probe av\n").count(), EVERY_CASE.len());
    assert_eq!(
        CORPUS.matches("### Probe a2py\n").count(),
        EVERY_CASE.len(),
        "every case runs under the corpus A2PY runner (PLAN-1169)"
    );
    // PLAN-1148: the corpus AV runner imports the fixture module through the
    // case's declared import fixture — every dispatch probe is enabled (no
    // check-level `#ignore`) and declares exactly the shared module; a torch
    // probe imports nothing of its own and declares nothing.
    let declared = "import-module: \"ace-m2/python-1137/pyops_1137.py\"";
    // PLAN-1148 / PLAN-1169: every `av` and `a2py` probe of this corpus is
    // enabled (no `#ignore`); `ac-direct` keeps `#ignore` (`AC-SCOPE-PYTHON`,
    // PLAN-1171).
    let non_ac_ignores = CORPUS
        .split("\n### Probe ")
        .skip(1)
        .filter(|sec| !sec.starts_with("ac-direct\n"))
        .any(|sec| {
            let body = sec.split("\n## Case: ").next().unwrap_or(sec);
            body.contains("\n#ignore\n")
        });
    assert!(
        !non_ac_ignores,
        "no av/a2py probe of this corpus is skipped any more"
    );
    for name in EVERY_CASE {
        let (source, probe) = corpus_case(name);
        assert!(
            !probe.contains("#ignore\n"),
            "{name}: the corpus runner must run it"
        );
        let dispatch = source.contains("use.py pyops_1137:");
        assert_eq!(
            dispatch,
            !name.contains("torch-"),
            "{name}: only a dispatch case imports the fixture"
        );
        let heading = format!("\n## Case: {name}\n");
        let (_, tail) = CORPUS.split_once(&heading).expect("named case");
        let body = tail.split("\n## Case: ").next().expect("case body");
        // The `### Auto` header is everything of the case before its fence.
        let auto = body.split_once("\n```auto").expect("auto fence").0;
        assert_eq!(
            auto.contains(declared),
            dispatch,
            "{name}: {} the shared import fixture",
            if dispatch {
                "declares"
            } else {
                "does not declare"
            }
        );
    }
}

/// V-01 (torch): the left-object and right-object spelling of each operator,
/// and a runtime `int`/`f32`/`f64` left operand.
#[test]
fn p1137_av_torch_cases_match_the_oracle() {
    let mut session = py_session();
    for name in ["520-torch-both-sides", "530-torch-runtime-left-values"] {
        let (source, probe) = corpus_case(name);
        let run = run_language(&mut session, source).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(run.success_i32().is_some(), "{name}: {:?}", run.outcome);
        assert_eq!(
            run.stdout_text().lines().collect::<Vec<&str>>(),
            fence(probe, "text").lines().collect::<Vec<&str>>(),
            "{name}"
        );
    }
}

/// V-02/V-04 (dispatch): the recorded method events and the directed results
/// of every successful dispatch case equal the probe oracle.
#[test]
fn p1137_av_dispatch_cases_match_the_oracle() {
    let mut session = dispatch_session();
    for name in [
        "540-unrelated-forward",
        "550-reflect-after-refusal",
        "560-subclass-reflected",
        "570-subclass-reflected-refuses",
        "580-same-type-refuses",
        "590-both-refuse",
        "600-method-raises",
        "640-left-failure-skips-right",
        "650-evaluation-order-sub",
        "660-evaluation-order-div",
        "670-runtime-left-values",
        "700-text-left-operand",
    ] {
        let (source, probe) = corpus_case(name);
        assert!(
            source.contains("use.py pyops_1137:"),
            "{name} imports the fixture"
        );
        let run = run_language(&mut session, source).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(run.success_i32().is_some(), "{name}: {:?}", run.outcome);
        assert_eq!(
            run.stdout_text().lines().collect::<Vec<&str>>(),
            fence(probe, "text").lines().collect::<Vec<&str>>(),
            "{name}"
        );
    }
}

/// A caught Python error is handled exactly once: the handler runs, the
/// program continues and returns 0.
#[test]
fn p1137_av_caught_errors_are_handled_once() {
    let mut session = dispatch_session();
    for (name, class) in [
        ("580-same-type-refuses", 3),
        ("590-both-refuse", 3),
        ("600-method-raises", 5),
        ("640-left-failure-skips-right", 3),
        ("690-method-raises-with-reflected", 5),
    ] {
        let (source, probe) = corpus_case(name);
        let run = run_language(&mut session, source).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(run.trace.handled_language_errors, 1, "{name}: handled once");
        assert_eq!(
            run.trace.last_language_error.map(|o| o.kind),
            Some(LanguageErrorKind::Python(class)),
            "{name}: the original Python class"
        );
        assert_eq!(
            run.stdout_text().lines().collect::<Vec<&str>>(),
            fence(probe, "text").lines().collect::<Vec<&str>>(),
            "{name}"
        );
    }
}

/// V-03: an uncaught error is a language-error terminal state that names the
/// real Python class and the half-open UTF-8 range of the expression that
/// actually failed — the inner one when a nested left operand fails first.
#[test]
fn p1137_av_uncaught_errors_name_class_and_span() {
    let mut session = dispatch_session();
    for (name, class, python_class, fails) in [
        ("610-uncaught-type-error", 3u8, "TypeError", "a - b"),
        ("620-uncaught-method-raise", 5, "ValueError", "a - b"),
        (
            "630-nested-left-fails-first",
            3,
            "TypeError",
            "Same(5) - Same(7)",
        ),
        ("680-shifted-positions", 3, "TypeError", "a - b"),
    ] {
        let (source, probe) = corpus_case(name);
        let run = run_language(&mut session, source).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(run.success_i32().is_none(), "{name} must not succeed");
        assert_eq!(run.stdout_text(), "", "{name}: no output is published");
        let message = match &run.outcome {
            ExecOutcome::Error { message, .. } => message.clone(),
            other => panic!("{name}: expected the language-error terminal state, got {other:?}"),
        };
        assert_eq!(
            field(probe, "message-contains:"),
            Some(format!("PyException {python_class}").as_str()),
            "{name}: the oracle names the Python class"
        );
        assert!(
            message.contains(&format!("PyException {python_class}")),
            "{name}: {message}"
        );
        let origin = run
            .trace
            .last_language_error
            .unwrap_or_else(|| panic!("{name}: the origin is recorded"));
        assert_eq!(origin.kind, LanguageErrorKind::Python(class), "{name}");
        let span = origin.span.expect("the failing expression has a span");
        let text = &source[span.start as usize..span.end as usize];
        assert_eq!(
            text, fails,
            "{name}: the reported range names the failing expression"
        );
        let (start, end) = field(probe, "error-span:")
            .expect("error-span")
            .split_once("..")
            .unwrap();
        assert_eq!(
            (span.start as u32, span.end as u32),
            (start.parse().expect("u32"), end.parse().expect("u32")),
            "{name}: the probe's oracle span"
        );
        // the same session keeps serving the next program
    }
}

// ---- the wire, directly (V-05) -------------------------------------------

/// `<w2> <w1> <w0>` — a 64-bit pattern as the typed float payload.
fn words(bits: u64) -> String {
    format!(
        "{} {} {}",
        bits >> 43,
        (bits >> 22) & 0x1F_FFFF,
        bits & 0x3F_FFFF
    )
}

/// One wire value: `(tag, payload)`.
type Val<'a> = (&'a str, &'a str);

/// A `p967.frame/<version>` wire frame: every payload LF-terminated, a kwarg
/// name abutting its value header.
fn frame(
    version: u8,
    receiver: Val<'_>,
    positionals: &[Val<'_>],
    kwargs: &[(&str, Val<'_>)],
) -> String {
    let mut f = format!("p967.frame/{version}\n");
    let (tag, payload) = receiver;
    f.push_str(&format!("r {tag} {}\n{payload}\n", payload.len()));
    f.push_str(&format!("p {}\n", positionals.len()));
    for (tag, payload) in positionals {
        f.push_str(&format!("{tag} {}\n{payload}\n", payload.len()));
    }
    f.push_str(&format!("k {}\n", kwargs.len()));
    for (name, (tag, payload)) in kwargs {
        f.push_str(&format!(
            "{}\n{name}{tag} {}\n{payload}\n",
            name.len(),
            payload.len()
        ));
    }
    f
}

fn auto_lit(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// One op call with a hand-built frame, executed by the AV interpreter.
fn call_op(
    table: &mut ForeignStubTable,
    environment: &AdmittedForeign,
    op: &str,
    f: &str,
) -> ExecOutcome {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let source = format!(
        "use.rs py\nfn main() int {{ return {op}({}) }}",
        auto_lit(f)
    );
    let mut query = ace_source_query::SourceQuerySession::new("p1137", "m1137");
    query.set_foreign(Some(environment.clone()));
    let product = ace_source_query::compile_text_record_product(
        &source, "py1137", &caps, "p1137", "m1137", &mut query,
    )
    .unwrap_or_else(|e| panic!("compile: {e:?}"));
    let mir = ace_lowering::hir_adapter::lower_checked_owned(
        &product.compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .unwrap_or_else(|e| panic!("lower: {e:?}"));
    ace_av_core::mir_verify::verify_mir(&mir).unwrap_or_else(|e| panic!("mir: {e:?}"));
    let encoded = ace_av_core::abc::encode_abc(&mir).unwrap().to_flat();
    let decoded = ace_av_core::abc::decode_abc(&encoded).unwrap();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, table)
        .unwrap_or_else(|e| panic!("admit: {e:?}"));
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        table,
    )
    .unwrap_or_else(|e| panic!("execute: {e:?}"))
    .0
}

fn as_i32(out: ExecOutcome, what: &str) -> i32 {
    match out {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        other => panic!("{what}: expected Success(I32), got {other:?}"),
    }
}

fn is_status_failure(out: &ExecOutcome, what: &str) {
    assert!(
        matches!(
            out,
            ExecOutcome::Trap {
                kind: ace_av_core::contract::TrapKind::ForeignStatus,
                ..
            }
        ),
        "{what}: expected the op's status failure, got {out:?}"
    );
}

fn import(
    table: &mut ForeignStubTable,
    environment: &AdmittedForeign,
    module: &str,
    member: &str,
) -> i32 {
    as_i32(
        call_op(
            table,
            environment,
            "py_import",
            &frame(
                1,
                ("n", ""),
                &[],
                &[("mod", ("t", module)), ("member", ("t", member))],
            ),
        ),
        "import",
    )
}

fn error_class(table: &mut ForeignStubTable, environment: &AdmittedForeign) -> i32 {
    as_i32(
        call_op(
            table,
            environment,
            "py_error_class",
            &frame(1, ("n", ""), &[], &[]),
        ),
        "error class",
    )
}

/// `py_to_f64` + `py_f64_lo` on a result token: the exact f64 Python holds.
fn f64_of(table: &mut ForeignStubTable, environment: &AdmittedForeign, token: i32) -> u64 {
    let hi = as_i32(
        call_op(
            table,
            environment,
            "py_to_f64",
            &frame(1, ("o", &token.to_string()), &[], &[]),
        ),
        "py_to_f64",
    );
    let lo = as_i32(
        call_op(
            table,
            environment,
            "py_f64_lo",
            &frame(1, ("n", ""), &[], &[]),
        ),
        "py_f64_lo",
    );
    (u64::from(hi as u32) << 32) | u32::from(lo as u32) as u64
}

/// `py_stage_str` + `py_str_word`: the `repr` of a token, read back word-wise.
fn repr_of(table: &mut ForeignStubTable, environment: &AdmittedForeign, token: i32) -> String {
    let n = as_i32(
        call_op(
            table,
            environment,
            "py_stage_str",
            &frame(
                1,
                ("o", &token.to_string()),
                &[],
                &[("spec", ("t", "repr"))],
            ),
        ),
        "py_stage_str",
    );
    let mut text = String::new();
    for pos in 0..n {
        let word = as_i32(
            call_op(
                table,
                environment,
                "py_str_word",
                &frame(1, ("n", ""), &[("i", &pos.to_string())], &[]),
            ),
            "py_str_word",
        ) as u32;
        text.push(char::from_u32(word).expect("a codepoint"));
    }
    text
}

fn alive(table: &mut ForeignStubTable, environment: &AdmittedForeign) -> i32 {
    as_i32(
        call_op(
            table,
            environment,
            "py_alive",
            &frame(1, ("n", ""), &[], &[]),
        ),
        "py_alive",
    )
}

/// The two-slot `/3` entry and the retired left-object `/1` and `/2` entries
/// are DIFFERENT semantics behind one op: the same operands — the Python
/// `True` on the left, `1.0` on the right — are held as `NotImplemented` by
/// the dunder entry older artifacts emit, and computed as `2.0` by the
/// numeric protocol. The live provider keeps both.
#[test]
fn p1137_v05_the_retired_frames_keep_the_dunder_entry_and_v3_is_the_protocol() {
    let mut f0 = py_f0_session();
    let t = f0.session.table();
    let env = &f0.admitted;
    let yes_token = import(t, env, "builtins", "True");
    let yes_text = yes_token.to_string();
    let yes = ("o", yes_text.as_str());
    let one_text = words(1.0f64.to_bits());
    let one = ("d", one_text.as_str());
    let op = ("op", ("t", "add"));

    for version in [1u8, 2u8] {
        let rhs = if version == 1 { ("t", "F:1.0") } else { one };
        let r = as_i32(
            call_op(t, env, "py_binop", &frame(version, yes, &[rhs], &[op])),
            "the legacy left-object frame",
        );
        assert_eq!(
            repr_of(t, env, r),
            "NotImplemented",
            "a /{version} frame keeps the dunder entry"
        );
    }
    let r = as_i32(
        call_op(t, env, "py_binop", &frame(3, ("n", ""), &[yes, one], &[op])),
        "the two-slot protocol frame",
    );
    assert_eq!(
        f64_of(t, env, r),
        2.0f64.to_bits(),
        "True + 1.0 through the numeric protocol"
    );
}

/// A malformed `/3` frame is a named domain rejection — never a guess, never a
/// dunder call — and a dead left or right token is the named dead-token
/// class. None of them stores a value, and the session serves the next call.
#[test]
fn p1137_v05_malformed_protocol_frames_are_named_and_leave_no_value() {
    let mut f0 = py_f0_session();
    let t = f0.session.table();
    let env = &f0.admitted;
    let yes_token = import(t, env, "builtins", "True");
    let yes_text = yes_token.to_string();
    let yes = ("o", yes_text.as_str());
    let op = ("op", ("t", "add"));
    let before = alive(t, env);

    let malformed: [(&str, String, i32); 5] = [
        ("a receiver in a /3 frame", frame(3, yes, &[yes], &[op]), 20),
        ("one positional", frame(3, ("n", ""), &[yes], &[op]), 20),
        (
            "three positionals",
            frame(3, ("n", ""), &[yes, yes, yes], &[op]),
            20,
        ),
        (
            "an operator outside the admitted set",
            frame(3, ("n", ""), &[yes, yes], &[("op", ("t", "floordiv"))]),
            20,
        ),
        (
            "a dead right token",
            frame(3, ("n", ""), &[yes, ("o", "999999")], &[op]),
            9,
        ),
    ];
    for (what, f, class) in &malformed {
        let out = call_op(t, env, "py_binop", f);
        is_status_failure(&out, what);
        assert_eq!(error_class(t, env), *class, "{what}: the named error class");
        assert_eq!(alive(t, env), before, "{what}: nothing was stored");
    }
    // the session still serves a well-formed frame afterwards
    let r = as_i32(
        call_op(t, env, "py_binop", &frame(3, ("n", ""), &[yes, yes], &[op])),
        "a well-formed frame after the rejections",
    );
    assert_eq!(repr_of(t, env, r), "2");
    assert_eq!(alive(t, env), before + 1, "only the result was stored");
}

/// The `/3` entry is part of the interface identity. A consumer admitted
/// against a provider that still annotates `py_binop` with the retired
/// `/2` frame knocks on the live table and is refused BY NAME before any
/// dispatch — the new frames are never handed to an older provider, and an
/// older consumer never reaches the new entry.
#[test]
fn p1137_v05_the_protocol_frame_is_part_of_the_interface_identity() {
    use ace_abi::rust_provider::describe_rust_provider;
    let mut f0 = py_f0_session();
    let current = f0.admitted.source_declarations_ref().to_vec();
    let binop = current
        .iter()
        .find(|d| d.name == "py_binop")
        .expect("py_binop declaration");

    // the same provider source with the two-slot entry taken back out —
    // a provider that predates the capability
    let source = ace_abi::rust_provider::py_bridge_provider_source();
    let older = source.replace("frame=p967.frame/3", "frame=p967.frame/2");
    assert_ne!(older, source, "the live source declares the two-slot frame");
    let older = describe_rust_provider(
        &older,
        String::new(),
        Default::default(),
        Default::default(),
    )
    .expect("the older provider still describes");
    assert_ne!(
        older.manual.facts.content_version, f0.build.manual.facts.content_version,
        "the frame annotation is part of the interface identity"
    );
    assert_eq!(
        ace_foreign_contract::py_ops::PY_CONTRACT_CONTENT_VERSION,
        "p1107-py-ops-v3"
    );

    let table = f0.session.table();
    let mut foreign = binop.clone();
    foreign.content_version = older.manual.facts.content_version.clone();
    assert!(
        !table.admits_declaration(&foreign),
        "the older interface identity is not admitted"
    );
    let before = table.callee_count();
    let err = table
        .dispatch_view(
            &foreign,
            frame(
                3,
                ("n", ""),
                &[("i", "1"), ("i", "2")],
                &[("op", ("t", "add"))],
            )
            .as_bytes(),
        )
        .expect_err("dispatch must be refused");
    match err {
        ace_av_core::foreign_exec::ForeignExecError::Reject(r) => {
            assert_eq!(r.code, "foreign.signature", "{}", r.message);
        }
        other => panic!("expected the named signature rejection, got {other:?}"),
    }
    assert_eq!(table.callee_count(), before, "nothing reached the provider");
    assert!(
        table.admits_declaration(binop),
        "the live identity is admitted"
    );
}
