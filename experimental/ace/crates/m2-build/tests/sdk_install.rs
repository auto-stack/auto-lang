//! `ace.m2.p986.sdk-install` — PLAN-986 T-02 (G-986-02, V-PREP-INSTALL):
//! the managed install transaction for a candidate SDK root. A bad update
//! or an interrupted one leaves the previous install usable; the repaired
//! pack's FIRST reinstall runs correctly; the previous generation is only
//! ever brought back by an explicit rollback.

mod common;

use std::path::{Path, PathBuf};

use ace_m2_build::driver::{M2Build, ProjectInputs, RunObservation};
use ace_m2_build::identity::TargetKind;
use ace_m2_build::install::{rollback, InstallFailPoint};
use common::{b01_edited_inputs, b01_inputs, scratch};

const GRANT: &str = "run:t1";

/// `<scratch>/parent/install` is the install root (its siblings are the
/// transaction's staging/previous slots); `<scratch>/build` is the build root.
fn layout(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("parent")).unwrap();
    (dir.join("build"), dir.join("parent").join("install"))
}

fn tear(root: &Path) {
    std::fs::remove_dir_all(root.parent().unwrap().parent().unwrap()).unwrap();
}

fn install(
    driver: &mut M2Build,
    root: &Path,
    inputs: &ProjectInputs,
    fail_point: Option<InstallFailPoint>,
) -> Result<ace_m2_build::install::InstallReceipt, ace_m2_build::M2Reject> {
    driver.install_sdk(inputs, &[TargetKind::Av], root, vec![], GRANT, fail_point)
}

fn exit(run: &Result<RunObservation, ace_m2_build::M2Reject>) -> i32 {
    run.as_ref()
        .expect("run must succeed")
        .exit_code
        .expect("value")
}

/// Run `root` through a consumer driver that knows nothing about the build.
fn installed_exit(root: &Path, name: &str) -> i32 {
    exit(&M2Build::new(&scratch(name)).run_sdk(root, TargetKind::Av, GRANT))
}

fn previous(root: &Path) -> PathBuf {
    root.with_file_name(format!(
        ".{}.ace-prev",
        root.file_name().unwrap().to_string_lossy()
    ))
}

fn siblings(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// Leg 1: a fresh install is a complete, runnable root and keeps nothing.
#[test]
fn p986_fresh_install_runs() {
    let (build, root) = layout("fresh");
    let mut driver = M2Build::new(&build);
    let receipt = install(&mut driver, &root, &b01_inputs(), None).expect("install");
    assert_eq!(receipt.action, "install");
    assert_eq!((receipt.project.as_str(), receipt.artifacts), ("b01", 1));
    assert_eq!(
        receipt.previous_root, None,
        "a fresh install replaces nothing"
    );
    assert_eq!(installed_exit(&root, "fresh-run"), 14);
    tear(&root);
}

/// Leg 2: an upgrade keeps the old install as the previous generation; an
/// explicit rollback brings that OLD version back (it answers 14, not the
/// new 17), and the rolled-back new version then takes the previous slot.
#[test]
fn p986_upgrade_keeps_previous_and_rollback_restores_old_version() {
    let (build, root) = layout("upgrade");
    let mut driver = M2Build::new(&build);
    install(&mut driver, &root, &b01_inputs(), None).unwrap();
    assert!(!previous(&root).exists());

    let receipt = install(&mut driver, &root, &b01_edited_inputs(), None).expect("upgrade");
    assert_eq!(
        receipt.previous_root.as_deref().map(Path::new),
        Some(previous(&root).as_path()),
        "the receipt names the preserved previous generation"
    );
    assert_eq!(installed_exit(&root, "up-new"), 17, "the upgraded root");
    assert_eq!(
        installed_exit(&previous(&root), "up-old"),
        14,
        "the previous generation is a complete old install"
    );

    let receipt = rollback(&root).expect("rollback");
    assert_eq!(receipt.action, "rollback");
    assert_eq!(
        installed_exit(&root, "rb-old"),
        14,
        "the old version is back"
    );
    assert_eq!(installed_exit(&previous(&root), "rb-new"), 17);

    // Rolling back again swaps the pair once more — never a fallback.
    rollback(&root).unwrap();
    assert_eq!(installed_exit(&root, "rb-again"), 17);
    tear(&root);
}

/// Leg 3: a BAD pack (a declared artifact absent from the payload; an
/// undeclared payload file) is refused before the old install is touched;
/// the repaired pack's first reinstall runs the new value.
#[test]
fn p986_bad_pack_keeps_old_install_and_repaired_reinstall_runs() {
    use ace_m2_build::recipe::{SdkPayload, SdkRecipe};
    let (build, root) = layout("bad-pack");
    let mut driver = M2Build::new(&build);
    install(&mut driver, &root, &b01_inputs(), None).unwrap();
    let before = std::fs::read(root.join("install-manifest.json")).unwrap();

    // The old root's own recipe with a payload that does not carry it.
    let recipe: SdkRecipe = serde_json::from_slice(&before).expect("the installed recipe document");
    let missing = SdkPayload { files: vec![] };
    let err = ace_m2_build::install::install(&root, &recipe, &missing, None)
        .expect_err("a pack without its declared artifact must be refused");
    assert_eq!(err.code, "m2build.recipe.missing", "{err}");

    let undeclared = SdkPayload {
        files: vec![("targets/av/smuggled.dll".into(), b"evil".to_vec())],
    };
    let err = ace_m2_build::install::install(&root, &recipe, &undeclared, None)
        .expect_err("an undeclared payload file must be refused");
    assert_eq!(err.code, "m2build.recipe.undeclared-file", "{err}");

    assert_eq!(
        std::fs::read(root.join("install-manifest.json")).unwrap(),
        before,
        "the refused packs changed nothing in the old install"
    );
    assert!(
        !previous(&root).exists(),
        "no failed pack became a generation"
    );
    assert_eq!(
        siblings(&root),
        ["install".to_string()],
        "no staging left behind"
    );
    assert_eq!(installed_exit(&root, "bad-old"), 14);

    install(&mut driver, &root, &b01_edited_inputs(), None).expect("repaired reinstall");
    assert_eq!(
        installed_exit(&root, "bad-new"),
        17,
        "the first run after repair"
    );
    tear(&root);
}

/// Leg 4: every interruption point restores the OLD install; the repaired
/// pack's first reinstall after the interruption runs correctly.
#[test]
fn p986_interrupted_update_restores_old_install() {
    for point in [
        InstallFailPoint::AfterStage,
        InstallFailPoint::AfterBackupMove,
        InstallFailPoint::AfterSwap,
    ] {
        let (build, root) = layout(&format!("interrupted-{point:?}"));
        let mut driver = M2Build::new(&build);
        install(&mut driver, &root, &b01_inputs(), None).unwrap();

        let err = install(&mut driver, &root, &b01_edited_inputs(), Some(point))
            .expect_err("an interrupted update must not report success");
        assert_eq!(err.code, "m2build.install.interrupted", "{point:?}: {err}");
        assert!(root.is_dir(), "{point:?}: an installed root exists");
        assert_eq!(
            installed_exit(&root, "int-old"),
            14,
            "{point:?}: the old install is the usable root"
        );
        assert!(
            !siblings(&root).iter().any(|n| n.contains("staging")),
            "{point:?}: no staging directory left behind: {:?}",
            siblings(&root)
        );

        install(&mut driver, &root, &b01_edited_inputs(), None).expect("reinstall");
        assert_eq!(
            installed_exit(&root, "int-new"),
            17,
            "{point:?}: first run after repair"
        );
        tear(&root);
    }
}

/// Leg 5: a non-empty root this crate does not manage is never claimed —
/// not an arbitrary directory, not another installer's manifest.
#[test]
fn p986_unmanaged_root_is_never_claimed() {
    for (name, manifest) in [
        ("unmanaged-plain", None),
        (
            "unmanaged-foreign",
            Some("{\"schema\":\"man-install/1\",\"profile\":\"ace-candidate\"}"),
        ),
    ] {
        let (build, root) = layout(name);
        let mut driver = M2Build::new(&build);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("user.txt"), b"user data").unwrap();
        if let Some(doc) = manifest {
            std::fs::write(root.join("install-manifest.json"), doc).unwrap();
        }
        let err = install(&mut driver, &root, &b01_inputs(), None)
            .expect_err("an unmanaged root must be refused");
        assert_eq!(err.code, "m2build.install.unmanaged-root", "{err}");
        assert_eq!(std::fs::read(root.join("user.txt")).unwrap(), b"user data");
        assert!(!previous(&root).exists());
        assert_eq!(
            siblings(&root),
            ["install".to_string()],
            "nothing was written beside it"
        );
        tear(&root);
    }
}

/// A FILE at the install path is not an installation: it is never moved
/// aside or replaced.
#[test]
fn p986_file_at_the_install_path_is_never_claimed() {
    let (build, root) = layout("file-root");
    let mut driver = M2Build::new(&build);
    std::fs::write(&root, b"user file").unwrap();
    let err = install(&mut driver, &root, &b01_inputs(), None).expect_err("a file is not a root");
    assert_eq!(err.code, "m2build.install.unmanaged-root", "{err}");
    assert_eq!(std::fs::read(&root).unwrap(), b"user file");
    assert_eq!(siblings(&root), ["install".to_string()]);
    tear(&root);
}

/// Leg 6: an install interrupted between the two renames (root gone, the
/// previous generation in its slot) is recovered from that generation
/// before the next install proceeds.
#[test]
fn p986_interrupted_swap_is_recovered_before_the_next_install() {
    let (build, root) = layout("recover");
    let mut driver = M2Build::new(&build);
    install(&mut driver, &root, &b01_inputs(), None).unwrap();
    // The crash window: the old root already moved, the new one not yet in.
    std::fs::rename(&root, previous(&root)).unwrap();
    assert!(!root.exists());

    // A FAILING install in the crash window is what needs the recovery:
    // the old version is put back first, so the refused pack cannot leave
    // the installation missing.
    let err = install(
        &mut driver,
        &root,
        &b01_edited_inputs(),
        Some(InstallFailPoint::AfterStage),
    )
    .expect_err("an interrupted update in the crash window");
    assert_eq!(err.code, "m2build.install.interrupted", "{err}");
    assert!(
        root.is_dir(),
        "the old install was recovered before the attempt"
    );
    assert_eq!(installed_exit(&root, "rec-old"), 14);

    install(&mut driver, &root, &b01_edited_inputs(), None).expect("install after recovery");
    assert_eq!(installed_exit(&root, "rec-new"), 17);
    assert_eq!(
        installed_exit(&previous(&root), "rec-old2"),
        14,
        "the recovered old version"
    );
}

/// Leg 7: rollback without a previous generation, or with one that no
/// longer verifies, is a named rejection that changes nothing.
#[test]
fn p986_rollback_refuses_missing_or_invalid_previous_generation() {
    let (build, root) = layout("rollback-refuse");
    let mut driver = M2Build::new(&build);
    install(&mut driver, &root, &b01_inputs(), None).unwrap();
    let err = rollback(&root).expect_err("no previous generation yet");
    assert_eq!(err.code, "m2build.rollback.no-previous", "{err}");

    install(&mut driver, &root, &b01_edited_inputs(), None).unwrap();
    std::fs::write(previous(&root).join("sources/b01/main.at"), b"tampered").unwrap();
    let err = rollback(&root).expect_err("a corrupt previous generation must be refused");
    assert_eq!(err.code, "m2build.rollback.previous-invalid", "{err}");
    assert_eq!(
        installed_exit(&root, "rr-current"),
        17,
        "the current install is untouched"
    );
    assert!(
        previous(&root).is_dir(),
        "the invalid generation is kept for diagnosis"
    );
    tear(&root);
}
