//! `ace.m2.p986.sdk-identity` — PLAN-986 T-02 (G-986-03/04/05): a packed
//! candidate SDK is reproducible for the same input, carries no machine
//! path, and names the host executor an AV pack runs on — which is checked
//! against the linked executor before any dispatch.

mod common;

use ace_m2_build::driver::M2Build;
use ace_m2_build::identity::TargetKind;
use ace_m2_build::{host_identity, SdkRecipe, SDK_RECIPE_SCHEMA};
use common::{b01_inputs, scratch};

fn pack(
    root: &std::path::Path,
    targets: &[TargetKind],
) -> (ace_m2_build::SdkRecipe, std::path::PathBuf) {
    let mut driver = M2Build::new(root);
    let sdk = root.join("sdk");
    let recipe = driver
        .build_sdk(&b01_inputs(), targets, &sdk, vec![], "run:t1")
        .expect("pack");
    (recipe, sdk)
}

/// Every file under `root`, relative POSIX path -> bytes.
fn tree(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    fn walk(dir: &std::path::Path, base: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                out.push((
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    std::fs::read(&path).unwrap(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// G-986-03: two packs of the same source from two build roots are
/// byte-identical — every file, the manifest included (timing never
/// enters a packed receipt).
#[test]
fn p986_same_input_packs_byte_identical() {
    let a = scratch("identity-a");
    let b = scratch("identity-b");
    let (first, sdk_a) = pack(&a, &[TargetKind::Av]);
    let (second, sdk_b) = pack(&b, &[TargetKind::Av]);
    assert_eq!(first, second, "the recipe documents are equal");
    assert_eq!(tree(&sdk_a), tree(&sdk_b), "every packed file is identical");
    std::fs::remove_dir_all(a).unwrap();
    std::fs::remove_dir_all(b).unwrap();
}

/// G-986-04: the manifest never carries where a tool was installed —
/// no drive-qualified path anywhere, and the linker is identified by the
/// content hash of its binary.
#[test]
fn p986_manifest_carries_no_machine_path() {
    let root = scratch("identity-paths");
    let (_, sdk) = pack(&root, &[TargetKind::Av, TargetKind::Native]);
    let manifest = std::fs::read_to_string(sdk.join("install-manifest.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    fn strings(node: &serde_json::Value, out: &mut Vec<String>) {
        match node {
            serde_json::Value::String(s) => out.push(s.clone()),
            serde_json::Value::Array(items) => items.iter().for_each(|i| strings(i, out)),
            serde_json::Value::Object(map) => map.values().for_each(|v| strings(v, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    strings(&value, &mut all);
    for text in &all {
        assert!(
            !(text.len() >= 3
                && text.as_bytes()[1] == b':'
                && matches!(text.as_bytes()[2], b'\\' | b'/'))
                && !text.contains("\\Users\\")
                && !text.contains("/home/"),
            "a machine path rode along in the manifest: {text}"
        );
    }
    let linker = value["build_inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "linker")
        .expect("the native lane records its linker")
        .as_object()
        .unwrap();
    assert_eq!(linker["role"], "native link");
    let identity = linker["identity"].as_str().unwrap();
    assert!(
        identity.starts_with("rust-lld@sha256:") && identity.len() == "rust-lld@sha256:".len() + 64,
        "the linker is a content identity, got {identity}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

/// G-986-05: the pack names the host executor; a pack asking for a
/// DIFFERENT executor is refused by run AND verify before any dispatch,
/// and runs again once the requirement is the linked executor's.
#[test]
fn p986_host_executor_is_declared_and_checked_before_dispatch() {
    let root = scratch("identity-host");
    let (recipe, sdk) = pack(&root, &[TargetKind::Av]);
    assert_eq!(recipe.host.as_ref(), Some(&host_identity()));
    assert_eq!(recipe.host.as_ref().unwrap().executor, "ace-av-core");
    assert!(recipe
        .host
        .as_ref()
        .unwrap()
        .executor_abi
        .starts_with("av.core-i32/1 abc/"));
    let checks = M2Build::verify_sdk(&sdk).unwrap();
    assert!(
        checks
            .iter()
            .any(|c| c.starts_with("host:ace-av-core av.core-i32/1")),
        "verify reports the host executor: {checks:?}"
    );

    let manifest_path = sdk.join("install-manifest.json");
    let original = std::fs::read(&manifest_path).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&original).unwrap();
    value["host"]["executor_abi"] = "av.core-i32/1 abc/9999".into();
    std::fs::write(&manifest_path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    for target in [TargetKind::Av, TargetKind::Native] {
        let err = M2Build::new(&root.join("run"))
            .run_sdk(&sdk, target, "run:t1")
            .expect_err("a pack for another host executor must be refused");
        assert_eq!(err.code, "m2build.run.host-mismatch", "{err}");
    }
    let err = M2Build::verify_sdk(&sdk).expect_err("verify refuses the same pack");
    assert_eq!(err.code, "m2build.run.host-mismatch", "{err}");

    std::fs::write(&manifest_path, &original).unwrap();
    let run = M2Build::new(&root.join("ok"))
        .run_sdk(&sdk, TargetKind::Av, "run:t1")
        .expect("the pack for THIS executor runs");
    assert_eq!(run.exit_code, Some(14));
    std::fs::remove_dir_all(root).unwrap();
}

/// A pack written before the host field existed (no `host` key) still
/// loads and runs — the field is additive.
#[test]
fn p986_pack_without_host_field_still_loads() {
    let root = scratch("identity-legacy");
    let (_, sdk) = pack(&root, &[TargetKind::Av]);
    let manifest_path = sdk.join("install-manifest.json");
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("host");
    std::fs::write(&manifest_path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    let (recipe, _) = SdkRecipe::load_verify(&sdk).expect("an older pack loads");
    assert_eq!(recipe.schema, SDK_RECIPE_SCHEMA);
    assert_eq!(recipe.host, None);
    let run = M2Build::new(&root.join("run"))
        .run_sdk(&sdk, TargetKind::Av, "run:t1")
        .expect("an older pack runs");
    assert_eq!(run.exit_code, Some(14));
    std::fs::remove_dir_all(root).unwrap();
}

/// G-986-07 (ruled by design, 2026-12-06): the recipe document keeps the
/// name `install-manifest.json` ON PURPOSE. The language-side stdlib loader
/// (`crates/auto-lang-core/src/stdlib_assembly/loader.rs`,
/// `repo_stdlib_root`) selects an adjacent install when, with no explicit
/// SDK environment variable set, the executable's directory holds `sdk/`
/// or `install-manifest.json`; it then reads `<exe dir>/sdk/stdlib/auto`
/// (`PORTABLE_ROOT = "stdlib/auto"`) and names `selected SDK stdlib
/// missing` rather than falling back to a checkout. This is a layout
/// control only (the two workspaces cannot depend on each other): a pack
/// that declares its stdlib under `stdlib/auto/` is what such a selected
/// SDK must contain, and a pack without a stdlib has no `stdlib/` at all.
#[test]
fn p986_packed_stdlib_matches_the_loader_probe_layout() {
    let with = scratch("identity-stdlib-layout");
    let mut inputs = b01_inputs();
    inputs.stdlib.push((
        "stdlib/auto/sample.at".into(),
        "pub fn sample() int { return 7 }\n".into(),
    ));
    let mut driver = M2Build::new(&with);
    let sdk = with.join("sdk");
    let recipe = driver
        .build_sdk(&inputs, &[TargetKind::Av], &sdk, vec![], "run:t1")
        .expect("pack with stdlib");
    assert!(sdk.join("install-manifest.json").is_file());
    assert!(sdk.join("stdlib/auto/sample.at").is_file());
    assert_eq!(
        recipe
            .provenance
            .iter()
            .flat_map(|p| p.stdlib.iter())
            .map(|s| s.path.as_str())
            .collect::<Vec<_>>(),
        ["stdlib/auto/sample.at"],
        "the stdlib file is declared at the loader's portable path"
    );
    // Relocated: the whole layout moves, the loader contract with it.
    let moved = with.join("elsewhere").join("sdk");
    std::fs::create_dir_all(&moved).unwrap();
    let entries: Vec<_> = std::fs::read_dir(&sdk).unwrap().flatten().collect();
    for entry in entries {
        std::fs::rename(entry.path(), moved.join(entry.file_name())).unwrap();
    }
    let (loaded, files) = SdkRecipe::load_verify(&moved).expect("the relocated pack verifies");
    assert_eq!(loaded, recipe);
    assert!(files.iter().any(|(p, _)| p == "stdlib/auto/sample.at"));
    let run = M2Build::new(&with.join("run"))
        .run_sdk(&moved, TargetKind::Av, "run:t1")
        .expect("runs from the relocated layout");
    assert_eq!(run.exit_code, Some(14));
    std::fs::remove_dir_all(with).unwrap();

    // A pack WITHOUT a stdlib has no `stdlib/` directory at all: it is not
    // a selected SDK and nothing pretends otherwise.
    let without = scratch("identity-no-stdlib");
    let (_, bare) = pack(&without, &[TargetKind::Av]);
    assert!(!bare.join("stdlib").exists());
    std::fs::remove_dir_all(without).unwrap();
}
