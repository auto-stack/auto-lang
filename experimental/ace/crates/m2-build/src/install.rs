//! PLAN-986 (T-02, G-986-02): the managed installation transaction for a
//! candidate SDK root.
//!
//! `build_sdk` writes a pack in place (the recipe document last); a failed
//! or interrupted write over an EXISTING root could leave it half-replaced.
//! [`install`] closes that seam the way the Man installer does:
//!
//! ```text
//! staged pack (sibling)  --load_verify-->  old root -> .<name>.ace-prev
//!   -> staged -> root    --load_verify-->  done
//!                         \-- any failure: root -> .<name>.ace-failed-*,
//!                             .<name>.ace-prev -> root (the old install
//!                             stays usable; the new pack is refused)
//! ```
//!
//! * a non-empty root without this crate's recipe schema is never claimed
//!   (`m2build.install.unmanaged-root`);
//! * a root that vanished while a previous generation exists (interrupted
//!   between the two renames) is recovered from the previous generation
//!   before any new work;
//! * [`rollback`] is an EXPLICIT operation that swaps the preserved
//!   previous generation back in (it is never a fallback after a run error).
//! All writes stay under the caller's chosen root and its siblings.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::recipe::{SdkPayload, SdkRecipe, INSTALL_MANIFEST};
use crate::M2Reject;

/// Injected interruption points (the permanent negative controls); each
/// one takes the ordinary failure path of the transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallFailPoint {
    /// After the staged pack is written and verified, before anything moves.
    AfterStage,
    /// After the old root moved to the previous-generation slot, before the
    /// staged pack takes its place (the two-rename window).
    AfterBackupMove,
    /// After the swap, before the installed root is re-verified.
    AfterSwap,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallReceipt {
    /// The absolute installation root.
    pub install_root: String,
    /// The previous generation kept for rollback, when an install was replaced.
    pub previous_root: Option<String>,
    pub project: String,
    pub targets: Vec<String>,
    pub artifacts: usize,
    /// `install` for a new/updated root, `rollback` after a rollback.
    pub action: String,
}

pub(crate) fn unique_tag() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    )
}

fn named(root: &Path, tag: &str) -> PathBuf {
    root.with_file_name(format!(
        ".{}.ace-{tag}",
        root.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    ))
}

/// The canonical path without the Windows verbatim prefix (a receipt is
/// read by people and scripts).
fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix("\\\\?\\").unwrap_or(&text).to_string()
}

fn previous(root: &Path) -> PathBuf {
    named(root, "prev")
}

fn io(code: &'static str, what: &str, path: &Path, e: std::io::Error) -> M2Reject {
    M2Reject::new(code, format!("{what} {}: {e}", path.display()))
}

/// A root is managed here only when it carries THIS crate's recipe schema.
fn managed(root: &Path) -> Result<bool, M2Reject> {
    let doc = std::fs::read(root.join(INSTALL_MANIFEST)).map_err(|_| {
        M2Reject::new(
            "m2build.install.unmanaged-root",
            format!(
                "refusing non-empty unmanaged install root: {}",
                root.display()
            ),
        )
    })?;
    let value: serde_json::Value = serde_json::from_slice(&doc).map_err(|_| {
        M2Reject::new(
            "m2build.install.unmanaged-root",
            format!("{} is not this crate's recipe document", root.display()),
        )
    })?;
    if value["schema"] != crate::SDK_RECIPE_SCHEMA {
        return Err(M2Reject::new(
            "m2build.install.unmanaged-root",
            format!(
                "install root {} carries manifest schema `{}`, not `{}`",
                root.display(),
                value["schema"],
                crate::SDK_RECIPE_SCHEMA
            ),
        ));
    }
    Ok(true)
}

fn absolute(root: &Path) -> Result<PathBuf, M2Reject> {
    if root.exists() {
        return root
            .canonicalize()
            .map_err(|e| io("m2build.install.io", "open install root", root, e));
    }
    let name = root
        .file_name()
        .ok_or_else(|| M2Reject::new("m2build.install.io", "install root has no name"))?;
    let parent = root.parent().unwrap_or(Path::new("."));
    let parent = parent
        .canonicalize()
        .map_err(|e| io("m2build.install.io", "open install parent", parent, e))?;
    Ok(parent.join(name))
}

fn remove_dir(path: &Path) -> Result<(), M2Reject> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io("m2build.install.io", "remove", path, e)),
    }
}

/// An interrupted swap left the root missing while a previous generation
/// exists: put the previous generation back before anything else.
fn recover(root: &Path) -> Result<(), M2Reject> {
    let prev = previous(root);
    if !root.exists() && prev.exists() {
        std::fs::rename(&prev, root).map_err(|e| {
            io(
                "m2build.install.io",
                "recover previous generation into",
                root,
                e,
            )
        })?;
    }
    Ok(())
}

/// Install `recipe` + `payload` at `root` as one transaction.
pub fn install(
    root: &Path,
    recipe: &SdkRecipe,
    payload: &SdkPayload,
    fail_point: Option<InstallFailPoint>,
) -> Result<InstallReceipt, M2Reject> {
    let root = absolute(root)?;
    if root.exists() {
        let mut entries = std::fs::read_dir(&root).map_err(|e| {
            M2Reject::new(
                "m2build.install.unmanaged-root",
                format!(
                    "refusing non-empty unmanaged install root: {} ({e})",
                    root.display()
                ),
            )
        })?;
        if entries
            .next()
            .transpose()
            .map_err(|e| {
                M2Reject::new(
                    "m2build.install.unmanaged-root",
                    format!("read install root {}: {e}", root.display()),
                )
            })?
            .is_some()
        {
            managed(&root)?;
        }
    }
    recover(&root)?;
    let staged = named(&root, &format!("staging-{}", unique_tag()));
    let result = swap_in(&root, &staged, recipe, payload, fail_point);
    if result.is_err() {
        // The staged pack never becomes part of an install on failure.
        let _ = remove_dir(&staged);
    }
    result
}

fn swap_in(
    root: &Path,
    staged: &Path,
    recipe: &SdkRecipe,
    payload: &SdkPayload,
    fail_point: Option<InstallFailPoint>,
) -> Result<InstallReceipt, M2Reject> {
    let prev = previous(root);
    let replaced = root.exists();
    let outcome = stage_and_swap(root, staged, &prev, recipe, payload, fail_point);
    // One restore path for every failure: the old install (moved to the
    // previous-generation slot, or still in place) is the usable root again.
    if outcome.is_err() && replaced && !root.exists() && prev.exists() {
        std::fs::rename(&prev, root).map_err(|e| {
            io(
                "m2build.install.io",
                "restore previous install into",
                root,
                e,
            )
        })?;
    }
    outcome.map(|installed| InstallReceipt {
        install_root: shown(&root),
        previous_root: replaced.then(|| shown(&prev)),
        project: installed.project,
        targets: installed.targets,
        artifacts: installed.artifacts.len(),
        action: "install".into(),
    })
}

fn stage_and_swap(
    root: &Path,
    staged: &Path,
    prev: &Path,
    recipe: &SdkRecipe,
    payload: &SdkPayload,
    fail_point: Option<InstallFailPoint>,
) -> Result<SdkRecipe, M2Reject> {
    recipe
        .write_to_dir(staged, payload)
        .map_err(|r| M2Reject::new(r.code, r.detail))?;
    SdkRecipe::load_verify(staged)?;
    if fail_point == Some(InstallFailPoint::AfterStage) {
        return Err(injected(InstallFailPoint::AfterStage));
    }
    if root.exists() {
        // Only one previous generation is kept: the root being replaced now
        // takes that slot, so any older generation is dropped first.
        remove_dir(prev)?;
        std::fs::rename(root, prev)
            .map_err(|e| io("m2build.install.io", "preserve previous install", root, e))?;
    }
    if fail_point == Some(InstallFailPoint::AfterBackupMove) {
        return Err(injected(InstallFailPoint::AfterBackupMove));
    }
    std::fs::rename(staged, root)
        .map_err(|e| io("m2build.install.io", "swap staged install into", root, e))?;
    let installed = match SdkRecipe::load_verify(root) {
        Ok((recipe, _)) => recipe,
        Err(reject) => {
            // A pack that fails its installed verification is set aside for
            // diagnosis; it never stays installed.
            discard(root)?;
            return Err(reject);
        }
    };
    if fail_point == Some(InstallFailPoint::AfterSwap) {
        discard(root)?;
        return Err(injected(InstallFailPoint::AfterSwap));
    }
    Ok(installed)
}

/// Remove a pack that failed after the swap from the installed position:
/// set aside for diagnosis when it can be moved, deleted when it cannot.
fn discard(root: &Path) -> Result<(), M2Reject> {
    if !root.exists() {
        return Ok(());
    }
    let aside = named(root, &format!("failed-{}", unique_tag()));
    match std::fs::rename(root, &aside) {
        Ok(()) => Ok(()),
        Err(move_error) => remove_dir(root).map_err(|remove_error| {
            M2Reject::new(
                "m2build.install.io",
                format!(
                    "the failed install could be neither set aside ({}: {move_error}) nor                      removed ({}: {remove_error})",
                    aside.display(),
                    root.display()
                ),
            )
        }),
    }
}

fn injected(point: InstallFailPoint) -> M2Reject {
    M2Reject::new(
        "m2build.install.interrupted",
        format!("injected interruption at {point:?}"),
    )
}

/// Explicitly swap the preserved previous generation back in. The current
/// root becomes the previous generation. A missing or invalid previous
/// generation is a named rejection and changes nothing.
pub fn rollback(root: &Path) -> Result<InstallReceipt, M2Reject> {
    let root = absolute(root)?;
    if !root.exists() {
        return Err(M2Reject::new(
            "m2build.rollback.no-root",
            format!("no installation at {}", root.display()),
        ));
    }
    managed(&root)?;
    let prev = previous(&root);
    if !prev.exists() {
        return Err(M2Reject::new(
            "m2build.rollback.no-previous",
            format!("no previous generation kept beside {}", root.display()),
        ));
    }
    let (recipe, _) = SdkRecipe::load_verify(&prev).map_err(|r| {
        M2Reject::new(
            "m2build.rollback.previous-invalid",
            format!("the previous generation is not usable: {}", r.detail),
        )
    })?;
    let aside = named(&root, &format!("rollback-{}", unique_tag()));
    std::fs::rename(&root, &aside)
        .map_err(|e| io("m2build.rollback.io", "set current install aside", &root, e))?;
    let swap = (|| -> Result<(), M2Reject> {
        std::fs::rename(&prev, &root).map_err(|e| {
            io(
                "m2build.rollback.io",
                "restore previous generation into",
                &root,
                e,
            )
        })?;
        if let Err(reject) = SdkRecipe::load_verify(&root) {
            return Err(reject);
        }
        Ok(())
    })();
    if let Err(reject) = swap {
        // Put the installation back exactly as it was.
        if root.exists() {
            remove_dir(&root)?;
        }
        std::fs::rename(&aside, &root)
            .map_err(|e| io("m2build.rollback.io", "reinstate current install", &root, e))?;
        return Err(reject);
    }
    std::fs::rename(&aside, &prev).map_err(|e| {
        io(
            "m2build.rollback.io",
            "keep rolled-back install as previous",
            &prev,
            e,
        )
    })?;
    Ok(InstallReceipt {
        install_root: shown(&root),
        previous_root: Some(shown(&prev)),
        project: recipe.project,
        targets: recipe.targets,
        artifacts: recipe.artifacts.len(),
        action: "rollback".into(),
    })
}
