//! PLAN-1125: the in-repo 1093 C provider (`parity1093_c`) reaches the
//! ordinary AV worker through the explicit prepare lane. The positive
//! control proves the call lands in the REAL C `strlen`; the identity and
//! authority countercontrols tamper a COPY of the prepared closure while
//! the DLL itself stays callable, so a named rejection is the gate that
//! stood between the source and the provider — never a failed call.

use ace_av::language_source_worker::serve;
use base64::Engine as _;
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

const CAPS: [&str; 5] = [
    "ac.source.language.av/v1",
    "foreign.scalar",
    "foreign.resource",
    "console.stdout",
    "console.stderr",
];

/// The prepare-av-providers bin writes the closures into its own exe
/// directory (the shared ACE_AV_PROVIDER_ROOT the harness forwards).
fn prepared_root() -> PathBuf {
    if let Ok(root) = std::env::var("ACE_AV_PROVIDER_ROOT") {
        return PathBuf::from(root);
    }
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo manifest dir");
    PathBuf::from(manifest).join("../../target/debug")
}

fn closure() -> PathBuf {
    let descriptor = prepared_root().join("parity1093_c.descriptor.json");
    assert!(
        descriptor.is_file(),
        "foreign.prepared: parity1093_c closure missing at {} (run the av-providers prepare lane)",
        descriptor.display()
    );
    prepared_root()
}

fn request(source: &str, caps: &[&str], root: &Path) -> Json {
    json!({
        "recipe": "ac-av/language-source-run-v1",
        "nonce": "0".repeat(64),
        "source_b64": base64::engine::general_purpose::STANDARD.encode(source),
        "steps": [{"op": "run"}],
        "source_path": "main.at",
        "entry": "d_main",
        "caps": caps,
        "foreign": {"kind": "c", "provider": "parity1093_c", "artifact_root": root},
    })
}

/// One worker run: the step as returned (a rejection is `outcome: diag`
/// with its `diag` carrying the named stage/code).
fn run(source: &str, caps: &[&str], root: &Path) -> Json {
    serve(&request(source, caps, root)).expect("ordinary worker response")["steps"][0].clone()
}

const CALL: &str = "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }";

/// The untampered closure answers 5 for `CALL` — the control every
/// rejection below is measured against.
fn control(root: &Path) {
    let step = run(CALL, &CAPS, root);
    positive(&step);
    assert_eq!(step["value"], 5, "{step}");
}

/// A scratch copy of the prepared closure. The copy is proven CALLABLE
/// first (it answers 5 before anything is touched), then `edit` mutates
/// the descriptor; the DLL is never touched.
fn tampered(edit: impl FnOnce(&mut Json)) -> (tempfile::TempDirGuard, PathBuf) {
    let root = closure();
    let guard = tempfile::TempDirGuard::new();
    let copy = guard.path().to_path_buf();
    std::fs::copy(root.join("parity1093_c.dll"), copy.join("parity1093_c.dll")).unwrap();
    std::fs::copy(
        root.join("parity1093_c.descriptor.json"),
        copy.join("parity1093_c.descriptor.json"),
    )
    .unwrap();
    control(&copy);
    let mut descriptor: Json =
        serde_json::from_slice(&std::fs::read(root.join("parity1093_c.descriptor.json")).unwrap())
            .unwrap();
    edit(&mut descriptor);
    std::fs::write(
        copy.join("parity1093_c.descriptor.json"),
        serde_json::to_vec(&descriptor).unwrap(),
    )
    .unwrap();
    (guard, copy)
}

mod tempfile {
    //! A drop-guarded scratch directory (the closure copies never touch
    //! the prepared root).
    pub struct TempDirGuard(std::path::PathBuf);

    impl TempDirGuard {
        pub fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let unique = format!(
                "ace-av-c1125-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(unique);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        pub fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn positive(step: &Json) {
    assert_eq!(step["outcome"], "success", "{step}");
    assert_eq!(step["console"]["stdout_b64"], "", "{step}");
    assert_eq!(step["console"]["stderr_b64"], "", "{step}");
}

/// A named rejection: the diag carries the code and no run value was
/// produced. "No call" rests on the paired control — the same DLL bytes
/// answer 5 until the descriptor or the grants change — not on the step
/// counters: `runtime_calls` counts AV call frames and reads 0 on a
/// successful C call too (PLAN-1125 review F-01).
fn rejected<'a>(step: &'a Json, code: &str) -> &'a Json {
    assert_eq!(step["outcome"], "diag", "{code}: {step}");
    let error = &step["diag"];
    assert_eq!(error["code"], code, "{error}");
    assert!(step["value"].is_null(), "{step}");
    error
}

#[test]
fn plan1125_c_provider_calls_the_real_c_strlen() {
    for (source, value) in [
        ("fn main() int { return c_strlen(\"hello\") }", 5),
        ("fn main() int { return c_strlen(\"\") }", 0),
        // byte length would be 11 — only the C strlen stops at the NUL
        ("fn main() int { return c_strlen(\"hello\\0world\") }", 5),
        // UTF-8 bytes, not code points (6): é is 2 bytes, 😀 is 4
        ("fn main() int { return c_strlen(\"héllo😀\") }", 10),
    ] {
        let step = run(&format!("use.c parity1093_c\n{source}"), &CAPS, &closure());
        positive(&step);
        assert_eq!(step["value"], value, "{source}: {step}");
    }
}

#[test]
fn plan1125_c_header_spelling_reaches_the_source_rejection() {
    control(&closure());
    let step = run("use.c <string.h>\nfn main() int { return c_strlen(\"hello\") }", &CAPS, &closure());
    let error = rejected(&step, "source.use-rs.provider");
    assert!(error["message"].as_str().unwrap().contains("string.h"), "{error}");
}

#[test]
fn plan1125_c_closure_is_bound_to_the_in_repo_sources() {
    let descriptor: Json = serde_json::from_slice(
        &std::fs::read(closure().join("parity1093_c.descriptor.json")).unwrap(),
    )
    .unwrap();
    let project = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../foreign-contract/c/parity1093_c");
    let recorded = descriptor["source_sha256"].as_object().expect("source_sha256 recorded");
    let mut header = Vec::new();
    for file in ["parity1093_c.h", "parity1093_c.c", "parity1093_c_impl.c"] {
        let bytes = std::fs::read(project.join(file)).unwrap();
        if file.ends_with(".h") {
            header = bytes.clone();
        }
        assert_eq!(
            recorded.get(file).and_then(Json::as_str),
            Some(ace_core::runtime_contract::sha256_hex(&bytes).as_str()),
            "{file}: the closure was not prepared from the in-repo source"
        );
    }
    // the admitted header digest is the in-repo header's own
    assert_eq!(
        descriptor["provider_digest"],
        json!(ace_foreign_contract::blake3_hex(&header))
    );
}

#[test]
fn plan1125_c_wrong_artifact_identity_is_rejected() {
    let (_guard, root) = tampered(|descriptor| {
        let mut declared = descriptor["artifact_sha256"].as_str().unwrap().to_owned();
        declared.replace_range(0..1, if declared.starts_with('0') { "1" } else { "0" });
        descriptor["artifact_sha256"] = json!(declared);
    });
    rejected(&run(CALL, &CAPS, &root), "foreign.artifact");
}

#[test]
fn plan1125_c_foreign_header_source_is_rejected() {
    // the DLL and digest stay as prepared; only the vouched header differs
    let (_guard, root) = tampered(|descriptor| {
        let header = base64::engine::general_purpose::STANDARD
            .decode(descriptor["source_b64"].as_str().unwrap())
            .unwrap();
        let mut other = header;
        other.extend_from_slice(b"\n// not the admitted header\n");
        descriptor["source_b64"] = json!(base64::engine::general_purpose::STANDARD.encode(&other));
    });
    rejected(&run(CALL, &CAPS, &root), "foreign.identity");
}

#[test]
fn plan1125_c_foreign_manifest_provider_is_rejected() {
    let (_guard, root) = tampered(|descriptor| {
        let mut manifest: Json = serde_json::from_slice(
            &base64::engine::general_purpose::STANDARD
                .decode(descriptor["manifest_b64"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        manifest["provider"] = json!("parity1093_other");
        descriptor["manifest_b64"] = json!(
            base64::engine::general_purpose::STANDARD.encode(serde_json::to_vec(&manifest).unwrap())
        );
    });
    rejected(&run(CALL, &CAPS, &root), "foreign.identity");
}

#[test]
fn plan1125_c_missing_closure_is_a_preparation_failure() {
    control(&closure());
    let guard = tempfile::TempDirGuard::new();
    let step = run(CALL, &CAPS, guard.path());
    rejected(&step, "foreign.prepared");
}

#[test]
fn plan1125_c_revoked_capability_rejects_before_the_call() {
    control(&closure());
    for revoked in ["foreign.scalar", "foreign.resource"] {
        let caps: Vec<&str> = CAPS.iter().copied().filter(|cap| *cap != revoked).collect();
        let step = run(CALL, &caps, &closure());
        rejected(&step, "source.foreign-capability");
    }
}

#[cfg(windows)]
mod prepared_dll {
    use super::*;
    use ace_av::foreign_source::{load_provider, load_provider_for_native, ForeignSpec};
    use ace_av_core::foreign_exec::ForeignDispatch;
    use std::fs;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    const DLL: &str = "parity1093_c.dll";

    fn fixture(root: &Path) -> ForeignSpec {
        let prepared = closure();
        for file in [DLL, "parity1093_c.lib", "parity1093_c.descriptor.json"] {
            fs::copy(prepared.join(file), root.join(file)).unwrap();
        }
        ForeignSpec {
            kind: "c".into(),
            provider: "parity1093_c".into(),
            artifact_root: root.to_str().unwrap().to_owned(),
        }
    }

    // Use the absolute copy path. Querying a borrowed handle adds no loader reference.
    fn mapped(path: &Path) -> bool {
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        !unsafe { GetModuleHandleW(wide.as_ptr()) }.is_null()
    }

    #[test]
    fn last_table_releases_c_dll_for_replacement() {
        let guard = tempfile::TempDirGuard::new();
        let root = guard.path();
        let spec = fixture(root);
        let dll = root.join(DLL);
        assert!(!mapped(&dll));
        let first = load_provider(&spec).unwrap();
        let (admitted, mut second) = load_provider(&spec).unwrap();
        drop(first);
        assert!(mapped(&dll));
        let decl = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "c_strlen")
            .unwrap();
        assert!(matches!(
            second.dispatch_view(decl, b"a\0b").unwrap(),
            ForeignDispatch::PureI32(1)
        ));
        second.bump_generation();
        assert!(second.dispatch_view(decl, b"a\0b").is_err());
        assert_eq!(second.callee_count(), 1);
        drop(second);
        assert!(!mapped(&dll));
        fs::copy(closure().join(DLL), &dll).unwrap();
        control(root);
        assert!(!mapped(&dll));
    }

    #[test]
    fn missing_c_dll_is_distinct_from_bad_digest_and_retry_succeeds() {
        let guard = tempfile::TempDirGuard::new();
        let root = guard.path();
        let spec = fixture(root);
        let dll = root.join(DLL);
        assert_eq!(load_provider_for_native(&spec).unwrap().runtime_dll, dll);
        assert!(!mapped(&dll));
        fs::remove_file(&dll).unwrap();
        // A missing file only counts as a preparation failure inside the closure.
        let descriptor = root.join("parity1093_c.descriptor.json");
        let original = fs::read(&descriptor).unwrap();
        let mut outside: Json = serde_json::from_slice(&original).unwrap();
        outside["dll"] = json!("../other.dll");
        fs::write(&descriptor, serde_json::to_vec(&outside).unwrap()).unwrap();
        for error in [
            load_provider(&spec).unwrap_err(),
            load_provider_for_native(&spec).unwrap_err(),
        ] {
            assert_eq!(error["code"], "foreign.artifact", "{error}");
            assert!(error["message"].as_str().unwrap().contains("other.dll"));
        }
        fs::write(&descriptor, original).unwrap();
        for code in ["foreign.prepared", "foreign.artifact"] {
            if code == "foreign.artifact" {
                fs::write(&dll, b"invalid DLL content").unwrap();
            }
            let direct = load_provider(&spec).unwrap_err();
            let native = load_provider_for_native(&spec).unwrap_err();
            let step = run(CALL, &CAPS, root);
            let worker = rejected(&step, code);
            for error in [&direct, &native, worker] {
                assert_eq!(error["stage"], "admit", "{error}");
                assert_eq!(error["code"], code, "{error}");
            }
            assert!(!mapped(&dll));
        }
        fs::copy(closure().join(DLL), &dll).unwrap();
        assert_eq!(load_provider_for_native(&spec).unwrap().runtime_dll, dll);
        control(root);
    }
}
