//! PLAN-1136: operator methods through the ordinary AV language-source
//! entry (`ac-av/language-source-run-v1`) — the entry the case runner uses.
//!
//! Each case reads the author source of the shared corpus. The binding runs
//! on AV, each operand and method once in source order, and the refusals end
//! in the named source diagnostic. A project edit of the visible slots in a
//! library module is re-bound against the same store: the warm result equals
//! the cold one.

use ace_av::language_source_worker::{serve, RECIPE};
use ace_core::source::AUTO_SOURCE_ADMISSION_CAP;
use base64::Engine;
use serde_json::{json, Value as Json};

const OPERATORS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/08_types/operator-methods.case.ad"
));

fn fence<'a>(section: &'a str, language: &str) -> &'a str {
    let marker = format!("```{language}\n");
    let (_, body) = section.split_once(&marker).expect("opening fence");
    body.split_once("```").expect("closing fence").0
}

/// One case's author source and its AV probe section.
fn case(name: &str) -> (&'static str, &'static str) {
    let heading = format!("\n## Case: {name}\n");
    let (_, tail) = OPERATORS.split_once(&heading).expect("named case");
    let case = tail.split("\n## Case: ").next().expect("case body");
    let source = fence(case, "auto");
    let (_, av) = case.split_once("### Probe av\n").expect("AV probe");
    (source, av)
}

fn field<'a>(probe: &'a str, key: &str) -> Option<&'a str> {
    probe
        .lines()
        .find_map(|line| line.strip_prefix(key).map(|rest| rest.trim()))
        .map(|value| value.trim_matches('"'))
}

/// One ordinary AV language-source run (the entry the case runner uses)
/// under the capabilities the case's AV probe grants.
fn step(name: &str) -> Json {
    let (source, av) = case(name);
    let caps: Vec<&str> = av
        .lines()
        .find_map(|line| line.strip_prefix("caps: "))
        .expect("the probe's capabilities")
        .trim_matches(|c| c == '[' || c == ']')
        .split(", ")
        .map(|cap| cap.trim_matches('"'))
        .collect();
    let request = json!({
        "recipe": RECIPE,
        "nonce": "0".repeat(64),
        "source_b64": base64::engine::general_purpose::STANDARD.encode(source),
        "steps": [{"op": "run"}],
        "source_path": "main.as",
        "entry": "d_main",
        "caps": caps,
    });
    serve(&request).expect("ordinary worker response")["steps"][0].clone()
}

/// The program's stdout: the worker reports it under `console` when the
/// program succeeds and at the top level when it is refused.
fn stdout(step: &Json) -> String {
    let encoded = step["console"]["stdout_b64"]
        .as_str()
        .or_else(|| step["stdout_b64"].as_str())
        .unwrap_or_default();
    String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("stdout bytes"),
    )
    .expect("utf-8")
    .replace("\r\n", "\n")
}

/// The corpus stage names (`parse` / `resolve` / `typecheck`) of the
/// worker's source diagnostic stages.
fn stage_of(diag: &Json) -> &str {
    match diag["stage"].as_str().unwrap_or_default() {
        "text" => "parse",
        "bind" => "resolve",
        "verify" => "typecheck",
        stage => stage,
    }
}

/// A run case: the program succeeds and prints its frozen stdout.
fn runs(name: &str) -> Json {
    let (_, av) = case(name);
    let step = step(name);
    assert_eq!(step["outcome"], json!("success"), "{name}: {step}");
    assert_eq!(
        stdout(&step).lines().collect::<Vec<&str>>(),
        fence(av, "text").lines().collect::<Vec<&str>>(),
        "{name}"
    );
    step
}

/// A refusal case: the program ends in the named source diagnostic, with no
/// output.
fn refused(name: &str) -> Json {
    let (_, av) = case(name);
    let step = step(name);
    let code = field(av, "code:").expect("a refusal names its code");
    let stage = field(av, "stage:").expect("a refusal names its stage");
    let message = field(av, "message-contains:").expect("a refusal names its text");
    assert_eq!(step["outcome"], json!("diag"), "{name}: {step}");
    assert_eq!(
        stdout(&step),
        "",
        "{name}: no output from a refused program"
    );
    assert_eq!(step["diag"]["code"], code, "{name}: {step}");
    assert_eq!(stage_of(&step["diag"]), stage, "{name}: {step}");
    assert!(
        step["diag"]["message"]
            .as_str()
            .is_some_and(|m| m.contains(message)),
        "{name}: {message:?}: {step}"
    );
    step
}

#[test]
fn p1136_av_tensor_forward() {
    let step = runs("360-tensor-forward");
    assert_eq!(step["value"], 0);
}

/// The integer `Tensor` — the source the A2PY lane runs as well.
#[test]
fn p1136_av_int_tensor_forward() {
    let step = runs("330-int-tensor-forward");
    assert_eq!(step["value"], 0);
}

#[test]
fn p1136_av_order_and_once() {
    runs("350-order-and-once");
}

#[test]
fn p1136_av_operand_without_a_slot() {
    refused("370-operand-without-a-slot");
}

#[test]
fn p1136_av_operator_not_declared() {
    refused("380-operator-not-declared");
}

#[test]
fn p1136_av_no_extension_on_a_builtin_left_operand() {
    refused("390-no-extension-on-a-builtin-left-operand");
}

#[test]
fn p1136_av_dot_call() {
    refused("400-dot-call-of-an-operator-method");
}

#[test]
fn p1136_av_declared_in_the_type_body() {
    refused("410-declared-in-the-type-body");
}

#[test]
fn p1136_av_declared_on_a_builtin() {
    refused("420-declared-on-a-builtin");
}

#[test]
fn p1136_av_two_definitions_of_one_slot() {
    refused("430-two-definitions-of-one-slot");
}

/// V-03: the slots visible to `main` live in a library module. Editing them
/// against the same store re-binds `x1 * x2 + x2` exactly as a cold compile
/// of the edited project: the `Tensor` slot binds, the `double` slot refuses
/// by name, and the restored project binds again.
#[test]
fn p1136_av_library_slot_edits_rebind_like_a_cold_compile() {
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let warm_store =
        Scratch(std::env::temp_dir().join(format!("p1136_av_store_{}", std::process::id())));
    let main = concat!(
        "use lib.Tensor\n",
        "fn main() int {\n",
        "    var x1 = Tensor { v: 2.0 }\n",
        "    var x2 = Tensor { v: 3.0 }\n",
        "    var r = x1 * x2 + x2\n",
        "    print(r.v)\n",
        "    return 0\n",
        "}\n",
    );
    let library = |operand: &str, body: &str| {
        format!(
            "pub type Tensor {{ v float }}\next Tensor {{\n    fn `+`(rhs {operand}) Tensor {{ {body} }}\n    fn `*`(rhs Tensor) Tensor {{ return Tensor {{ v: .v * rhs.v }} }}\n}}\n"
        )
    };
    /// Run the project against one store (a fresh store is a cold compile).
    let run = |library: &str, store: &std::path::Path| {
        let b64 = |text: &str| base64::engine::general_purpose::STANDARD.encode(text);
        let request = json!({
            "recipe": RECIPE,
            "nonce": "0".repeat(64),
            "source_b64": b64(main),
            "steps": [{"op": "run"}],
            "source_path": "main.at",
            "entry": "d_main",
            "caps": [AUTO_SOURCE_ADMISSION_CAP, "console.stdout", "console.stderr"],
            "project": {
                "entry_path": "main.at",
                "files": [{"path": "lib.at", "source_b64": b64(library)}],
            },
            "store_root": store,
        });
        serve(&request).expect("ordinary package AV response")["steps"][0].clone()
    };
    let cold = |library: &str| {
        let store = Scratch(std::env::temp_dir().join(format!(
            "p1136_av_cold_{}_{}",
            std::process::id(),
            library.len()
        )));
        run(library, &store.0)
    };
    let observed = |step: &Json| {
        (
            step["outcome"].clone(),
            step["value"].clone(),
            stdout(step).trim().to_string(),
        )
    };

    let tensor_slot = library("Tensor", "return Tensor { v: .v + rhs.v }");
    let int_slot = library("int", "return Tensor { v: .v }");
    // (2 * 3) + 3
    let bound = (json!("success"), json!(0), "9".to_string());
    assert_eq!(
        observed(&cold(&tensor_slot)),
        bound,
        "{:?}",
        cold(&tensor_slot)["diag"]
    );
    assert_eq!(observed(&run(&tensor_slot, &warm_store.0)), bound);
    // the visible candidate set changes: the warm store must refuse too
    for (label, step) in [
        ("cold", cold(&int_slot)),
        ("warm", run(&int_slot, &warm_store.0)),
    ] {
        assert_eq!(step["outcome"], json!("diag"), "{label}: {step}");
        assert_eq!(
            step["diag"]["code"], "source.operator-unbound",
            "{label}: {step}"
        );
        assert_eq!(stdout(&step), "", "{label}: no output");
    }
    // and back: the restored project binds again in the warm store
    assert_eq!(observed(&run(&tensor_slot, &warm_store.0)), bound);
}

/// The integer `Tensor` under the `.at` path the A2R native run uses.
#[test]
fn p1136_av_int_tensor_native() {
    let step = runs("340-int-tensor-native");
    assert_eq!(step["value"], 0);
}
