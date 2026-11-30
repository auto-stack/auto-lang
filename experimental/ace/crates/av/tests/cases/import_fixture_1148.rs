//! PLAN-1148: a case's declared import fixture reaches the prepared py
//! interpreter through the ordinary AV worker request, and only that case.
//!
//! Every request here runs in THIS process, on the one embedded interpreter,
//! so "no import state leaks between checks" is checked in the strictest
//! setting the worker has: a later request must not be able to import the
//! fixture unless it declares it too.

use ace_av::language_source_worker::serve;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static PY_LOCK: Mutex<()> = Mutex::new(());

fn provider_root() -> String {
    // The prepare-av-providers bin writes the closures into its own exe
    // directory (the shared ACE_AV_PROVIDER_ROOT the harness forwards).
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo manifest dir");
    let root = PathBuf::from(manifest).join("../../target/debug");
    root.canonicalize()
        .unwrap_or(root)
        .to_string_lossy()
        .replace('/', "\\")
}

fn request(source: &str, import_module: Option<(&str, &Path)>) -> Value {
    use base64::Engine as _;
    let mut request = json!({
        "recipe": "ac-av/language-source-run-v1",
        "nonce": "0".repeat(64),
        "source_b64": base64::engine::general_purpose::STANDARD.encode(source),
        "steps": [{"op": "run"}],
        "source_path": "main.at",
        "entry": "d_main",
        "caps": ["ac.source.language.av/v1", "foreign.scalar", "foreign.resource",
                 "console.stdout", "console.stderr"],
        "foreign": {"kind": "rust", "provider": "py", "artifact_root": provider_root()},
    });
    if let Some((path, dir)) = import_module {
        let dir = dir.to_string_lossy().replace('/', "\\");
        request["import_module"] = json!({"path": path, "dir": dir});
    }
    request
}

/// Every request holds the one serial py session for its whole test, so the
/// multi-request scenarios below cannot interleave under a bare `cargo test`.
fn with_interp<T>(body: impl FnOnce() -> T) -> T {
    let _guard = PY_LOCK.lock().expect("py lock");
    body()
}

fn run(source: &str, import_module: Option<(&str, &Path)>) -> Result<Value, String> {
    let response = serve(&request(source, import_module))?;
    Ok(response["steps"][0].clone())
}

fn stdout(step: &Value) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(step["console"]["stdout_b64"].as_str().unwrap_or(""))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// A module named `name` whose `MARK` attribute is `mark`.
fn module_dir(name: &str, mark: i32) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("plan1148-{}-{}-{}", name, mark, std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    std::fs::write(dir.join(format!("{name}.py")), format!("MARK = {mark}\n"))
        .expect("fixture module");
    dir
}

/// `use.py <module>: MARK` then return it — the import happens at load.
fn reads_mark(module: &str) -> String {
    format!("use.py {module}: MARK\nfn main() int {{ return MARK.to(int) }}\n")
}

fn is_missing_module_error(step: &Value) -> bool {
    step["outcome"] == "diag"
        && step["diag"]["code"] == "lang.error"
        && step["language_error"]["kind"] == "python.1"
}

const MODULE: &str = "pyops_1148_fixture";
const DECLARED: &str = "ace-m2/x/pyops_1148_fixture.py";

/// V-01 success: the declared module is importable and its value is read.
#[test]
fn plan1148_declared_fixture_is_imported() {
    let dir = module_dir(MODULE, 7);
    with_interp(|| {
        let step = run(&reads_mark(MODULE), Some((DECLARED, &dir))).expect("worker response");
        assert_eq!(step["outcome"], "success", "{step}");
        assert_eq!(step["value"], 7, "{step}");
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// V-01 negative: the very same source without a declaration cannot import —
/// the module is not ambient on the interpreter's own search path.
#[test]
fn plan1148_undeclared_fixture_is_not_importable() {
    let dir = module_dir(MODULE, 7);
    with_interp(|| {
        let step = run(&reads_mark(MODULE), None).expect("worker response");
        assert!(
            is_missing_module_error(&step),
            "no declaration, no import: {step}"
        );
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// V-01: the declared directory is the FIRST search-path entry of the run
/// (so nothing already on the path can stand in for the declared file), and
/// it is exactly one entry.
#[test]
fn plan1148_declared_directory_leads_the_search_path() {
    let dir = module_dir(MODULE, 7);
    with_interp(|| {
        let show = "use.py sys: path\nuse.py builtins: len\nfn main() int {\n    \
                    var p = path\n    var n = len(p)\n    print(n.to(str))\n    \
                    var first = p[0]\n    print(first.to(str))\n    return 0\n}\n";
        let plain = run(show, None).expect("worker response");
        assert_eq!(plain["outcome"], "success", "{plain}");
        let declared = run(show, Some((DECLARED, &dir))).expect("worker response");
        assert_eq!(declared["outcome"], "success", "{declared}");
        let plain_out = stdout(&plain);
        let declared_out = stdout(&declared);
        let plain_lines: Vec<&str> = plain_out.lines().collect();
        let declared_lines: Vec<&str> = declared_out.lines().collect();
        let inserted = dir.to_string_lossy().replace('\\', "/");
        assert_eq!(
            declared_lines[0].parse::<usize>().unwrap(),
            plain_lines[0].parse::<usize>().unwrap() + 1,
            "exactly one entry is added"
        );
        assert_eq!(declared_lines[1], inserted, "the declared directory leads");
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// V-02 isolation: after a declared run the next request in the SAME
/// interpreter is back to the undeclared state, and a declared run after
/// that works again (prime/release is repeatable, no accumulating entries).
#[test]
fn plan1148_fixture_scope_ends_with_the_run() {
    let dir = module_dir(MODULE, 7);
    with_interp(|| {
        let declared = || Some((DECLARED, dir.as_path()));
        for round in 0..2 {
            let step = run(&reads_mark(MODULE), declared()).expect("worker response");
            assert_eq!(step["value"], 7, "declared run {round}: {step}");
            let step = run(&reads_mark(MODULE), None).expect("worker response");
            assert!(
                is_missing_module_error(&step),
                "run {round} left the fixture importable: {step}"
            );
        }
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// V-01 runtime error: an original uncaught Python error inside a run that
/// has its fixture keeps its own class and source span.
#[test]
fn plan1148_declared_run_reports_its_own_error() {
    let dir = module_dir(MODULE, 7);
    with_interp(|| {
        let source = format!(
            "use.py builtins: int\nuse.py {MODULE}: MARK\nfn main() int {{\n    \
             var keep = MARK.to(int)\n    return int(\"abc\").to(int)\n}}\n"
        );
        let step = run(&source, Some((DECLARED, &dir))).expect("worker response");
        assert_eq!(step["outcome"], "diag", "{step}");
        assert_eq!(step["diag"]["code"], "lang.error", "{step}");
        assert_eq!(step["language_error"]["kind"], "python.5", "{step}");
        // `int("abc")` is the case's own call: the span is in the submitted
        // source, and the two side programs are not part of it.
        let span = &step["source_span"];
        assert_eq!(span["path"], "main.at", "{step}");
        let start = source.find("int(\"abc\")").unwrap();
        assert_eq!(span["start"].as_u64(), Some(start as u64), "{step}");
        // ... and the failed run released its fixture like any other.
        let step = run(&reads_mark(MODULE), None).expect("worker response");
        assert!(
            is_missing_module_error(&step),
            "a failed run left the fixture importable: {step}"
        );
    });
    std::fs::remove_dir_all(&dir).ok();
}

/// V-01 named preparation errors: a missing directory, a relative directory
/// and a declaration without a foreign provider are all rejected by name,
/// and the case program never runs.
#[test]
fn plan1148_missing_or_invalid_fixture_is_a_named_error() {
    let missing = std::env::temp_dir().join("plan1148-absent-1148");
    assert!(!missing.exists());
    with_interp(|| {
        let error = run(&reads_mark(MODULE), Some(("m.py", &missing))).unwrap_err();
        assert!(
            error.contains("search directory is missing"),
            "missing dir: {error}"
        );
        let error = run(
            &reads_mark(MODULE),
            Some(("m.py", Path::new("relative/dir"))),
        )
        .unwrap_err();
        assert!(
            error.contains("search directory must be absolute"),
            "relative dir: {error}"
        );
        let mut no_provider = request(&reads_mark(MODULE), None);
        no_provider
            .as_object_mut()
            .expect("object")
            .remove("foreign");
        no_provider["import_module"] = json!({"path": "m.py", "dir": provider_root()});
        let error = serve(&no_provider).unwrap_err();
        assert!(
            error.contains("requires a foreign provider binding"),
            "no provider: {error}"
        );
    });
}
