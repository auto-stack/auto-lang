//! PLAN-1348 (Phase D): fixed-length `[N]T` on A2Py — the generated Python
//! is run by the declared interpreter. Same sources as the AV and A2R tests.

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_a2x_python::PythonTargetProvider;
use std::path::{Path, PathBuf};
use std::process::Command;

fn compile(source: &str) -> ace_core::verify::CheckedModule {
    ace_core::source::compile_language_source(source, "main.as", &[])
        .unwrap_or_else(|d| panic!("compile: {d:?}"))
        .checked
}

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(name: &str) -> Self {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("p1348-a2py-{name}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn emit(dir: &Path, source: &str) -> Result<(), ace_a2x_core::A2xReject> {
    let checked = compile(source);
    let view = SemanticView::from_checked(&checked).expect("view");
    let provider = PythonTargetProvider;
    provider.validate_view(&view)?;
    let runtime = provider.runtime_source(&view, Family::Collections)?;
    let fns: Vec<&ace_a2x_core::FnFacts> = view
        .functions()
        .iter()
        .filter(|f| !ace_a2x_python::provider::is_py_lane_helper(f.name))
        .collect();
    let texts = provider.produce_fragments(&view, &fns, Family::Collections)?;
    let defs: Vec<FragmentText> = fns
        .iter()
        .zip(texts.iter())
        .map(|(f, t)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp: "",
            text: t.as_str(),
        })
        .collect();
    let fileset = provider.assemble_fileset(FilesetRequest {
        entry: "main",
        input_hash: "p1348",
        family: Family::Collections,
        fragments: &defs,
        view: Some(&view),
        runtime: &runtime,
        prelude_seed: None,
        origins: None,
        source_sha256: None,
    })?;
    for (name, content) in &fileset.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    Ok(())
}

fn run_source(name: &str, source: &str) -> String {
    let dir = ScratchDir::new(name);
    emit(dir.path(), source).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let python = std::env::var_os("A2PY_PYTHON").unwrap_or_else(|| "python".into());
    let output = Command::new(python)
        .args(["-I", "-B", "a2x_main.py"])
        .current_dir(dir.path())
        .output()
        .expect("run the generated program");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "{name}: python failed ({}):\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );
    stdout
}

const FIXED: &str = r#"
fn take3(x [3]int) int {
    return x[0] * 100 + x[1] * 10 + x[2]
}

fn main() int {
    var a [3]int = [1, 2, 3]
    a[1] = 9
    var z [0]int = []
    var g [2][3]int = [[1, 2, 3], [4, 5, 6]]
    let before = g[1][2]
    g[1] = [7, 8, 9]
    g[1][2] = 0
    print(a[0] + a[1] + a[2] + a.len())
    print(z.len())
    print(take3(a))
    print(before * 100 + g[1][0] * 10 + g[0][2])
    print(g[1][2])
    0
}
"#;

const MIXED_AND_SLICE: &str = r#"
fn main() int {
    var rows [][3]int = []
    var r1 [3]int = [1, 2, 3]
    var r2 [3]int = [4, 5, 6]
    rows.push(r1.move())
    rows.push(r2.move())

    var buckets [3][]int = [[10], [20, 30], []]
    buckets[2].push(40)

    var a [4]int = [10, 20, 30, 40]
    let s = a.slice(1, 3)

    print(rows.len())
    print(rows[1][2])
    print(buckets[0][0] + buckets[1][1] + buckets[2][0])
    print(s.len())
    print(s[0] + s[1])
    0
}
"#;

#[test]
fn a2py_fixed_arrays_run() {
    assert_eq!(run_source("fixed", FIXED), "16\n0\n193\n673\n0\nvalue:0\n");
}

#[test]
fn a2py_mixed_dimensions_and_array_slice_run() {
    assert_eq!(run_source("mixed", MIXED_AND_SLICE), "2\n6\n80\n2\n50\nvalue:0\n");
}

#[test]
fn a2py_scratch_dir_is_unique_and_cleans_up() {
    let d1 = ScratchDir::new("same");
    let d2 = ScratchDir::new("same");
    assert_ne!(d1.path(), d2.path());
    let p1 = d1.path().to_path_buf();
    let p2 = d2.path().to_path_buf();
    assert!(p1.exists() && p2.exists());
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _held = d1;
        panic!("simulated failure");
    }));
    assert!(res.is_err());
    assert!(
        !p1.exists(),
        "panicking owner must clean up only its own dir"
    );
    assert!(
        p2.exists(),
        "peer concurrent dir with same tag must stay intact"
    );
    drop(d2);
    assert!(!p2.exists());
}
