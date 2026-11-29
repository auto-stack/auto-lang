//! PLAN-1097 T-02: publishing the module/receipt pair as ONE consistent unit.
//!
//! A build stages the module and its receipt in a private scratch directory
//! and swaps them into the product directory only at the end. The swap is a
//! sequence of file moves, and every move can fail — on Windows the realistic
//! one is replacing a module that another process still has mapped. Whatever
//! fails, the product directory must end in ONE of two states: the previous
//! pair, whole; or the new pair, whole. It must never hold a receipt beside a
//! module it does not describe.
//!
//! The moves sit behind [`PublishFs`] so that every failure branch can be
//! driven deterministically by an in-memory file system in the tests; the
//! real file system is [`RealFs`].

use std::path::{Path, PathBuf};

/// The file moves a publish performs.
pub trait PublishFs {
    fn exists(&self, path: &Path) -> bool;
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn remove_file(&self, path: &Path) -> std::io::Result<()>;
}

/// The real file system.
pub struct RealFs;

impl PublishFs for RealFs {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
}

/// A publish that did not complete. `message` names what failed and what the
/// product directory now holds; `keep` lists files OUTSIDE the product
/// directory that must not be deleted because recovery needs them (the
/// previous receipt, when it could not be put back).
pub struct PublishFailure {
    pub message: String,
    pub keep: Vec<PathBuf>,
}

/// Swap the staged pair into place.
///
/// Order: the previous receipt (if any) is moved to `previous`; the staged
/// receipt takes its place; then the staged module replaces the module.
/// Between the last two moves the directory holds the NEW receipt beside the
/// OLD module — which the loader refuses by fingerprint, never an old receipt
/// beside a new module.
pub fn publish_pair(
    fs: &dyn PublishFs,
    staged_receipt: &Path,
    staged_module: &Path,
    receipt: &Path,
    module: &Path,
    previous: &Path,
) -> Result<(), PublishFailure> {
    let failure = |message: String, keep: Vec<PathBuf>| Err(PublishFailure { message, keep });
    let had_previous = fs.exists(receipt);
    if had_previous {
        if let Err(e) = fs.rename(receipt, previous) {
            // Nothing moved: the product directory is as it was.
            return failure(
                format!(
                    "publish {}: move the previous receipt aside: {e}",
                    module.display()
                ),
                Vec::new(),
            );
        }
    }
    if let Err(e) = fs.rename(staged_receipt, receipt) {
        // The previous receipt is aside; put it back before reporting.
        let restored = !had_previous || fs.rename(previous, receipt).is_ok();
        let suffix = if restored {
            " (the previous pair is kept)"
        } else {
            " (the previous receipt is kept beside the scratch directory)"
        };
        return failure(
            format!(
                "publish {}: put the new receipt in place: {e}{suffix}",
                module.display()
            ),
            if restored {
                Vec::new()
            } else {
                vec![previous.to_path_buf()]
            },
        );
    }
    match fs.rename(staged_module, module) {
        Ok(()) => {
            let _ = fs.remove_file(previous);
            Ok(())
        }
        Err(e) => {
            let cause = format!("publish {}: {e}", module.display());
            // The new receipt is in place beside the previous module: take
            // it away again, then put the previous receipt back.
            match fs.remove_file(receipt) {
                Err(remove) => failure(
                    format!(
                        "{cause}; the new receipt {} could not be taken away ({remove}) and is left beside the previous module{}",
                        receipt.display(),
                        if had_previous {
                            format!("; the previous receipt is kept at {}", previous.display())
                        } else {
                            String::from("; rebuild before loading")
                        }
                    ),
                    if had_previous {
                        vec![previous.to_path_buf()]
                    } else {
                        Vec::new()
                    },
                ),
                Ok(()) if !had_previous => failure(
                    format!("{cause}; no pair is published"),
                    Vec::new(),
                ),
                Ok(()) => match fs.rename(previous, receipt) {
                    Ok(()) => failure(format!("{cause} (the previous pair is kept)"), Vec::new()),
                    Err(restore) => failure(
                        format!(
                            "{cause}; the previous receipt is kept at {} and could not be put back ({restore}); restore it before loading",
                            previous.display()
                        ),
                        vec![previous.to_path_buf()],
                    ),
                },
            }
        }
    }
}
