//! PLAN-1097 T-02: publishing the module/receipt pair as one consistent unit.
//!
//! A publish is a sequence of file moves and any of them can fail — on
//! Windows the realistic one is replacing a module another process still has
//! mapped. Whatever fails, the product directory must end with the previous
//! pair whole or the new pair whole, never a receipt beside a module it does
//! not describe; when recovery itself fails, the error must say exactly what
//! is left and where.
//!
//! The real file system offers no way to fail between two renames on cue, so
//! every failure branch is driven on an in-memory file system whose failures
//! are chosen by SOURCE path (a rename) or by target kind (a removal). No
//! module is built here: this target needs no prepared runtime.

#![cfg(windows)]

use ace_native::acmod_publish::{publish_pair, PublishFailure, PublishFs, RealFs};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Files = BTreeMap<PathBuf, &'static str>;

const ABSENT: &str = "<absent>";

/// In-memory storage. All failures live in the [`FailWhen`] wrapper, never
/// here.
struct MemFs(RefCell<Files>);

impl MemFs {
    fn new(entries: &[(PathBuf, &'static str)]) -> Self {
        Self(RefCell::new(entries.iter().cloned().collect()))
    }

    fn get(&self, path: &Path) -> &'static str {
        self.0.borrow().get(path).copied().unwrap_or(ABSENT)
    }
}

impl PublishFs for MemFs {
    fn exists(&self, path: &Path) -> bool {
        self.0.borrow().contains_key(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        let content = self.0.borrow().get(from).copied().ok_or_else(injected)?;
        let mut files = self.0.borrow_mut();
        files.remove(from);
        files.insert(to.to_path_buf(), content);
        Ok(())
    }

    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        self.0.borrow_mut().remove(path);
        Ok(())
    }
}

fn injected() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected")
}

/// Fails the chosen operations of the file system it wraps.
struct FailWhen<'a> {
    inner: &'a MemFs,
    /// The renames whose SOURCE is one of these paths fail.
    rename_from: Vec<PathBuf>,
    /// The rename whose DESTINATION is this path fails.
    rename_to: Option<PathBuf>,
    /// Every removal fails.
    remove: bool,
}

impl PublishFs for FailWhen<'_> {
    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        if self.rename_from.iter().any(|path| path == from) || self.rename_to.as_deref() == Some(to)
        {
            return Err(injected());
        }
        self.inner.rename(from, to)
    }

    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        if self.remove {
            return Err(injected());
        }
        self.inner.remove_file(path)
    }
}

/// The five paths a publish touches, for one product in one directory.
struct Product {
    staged_receipt: PathBuf,
    staged_module: PathBuf,
    receipt: PathBuf,
    module: PathBuf,
    previous: PathBuf,
}

impl Product {
    fn new() -> Self {
        Self {
            staged_receipt: PathBuf::from("scratch/app.acmod.json"),
            staged_module: PathBuf::from("scratch/app.acmod.dll"),
            receipt: PathBuf::from("out/app.acmod.json"),
            module: PathBuf::from("out/app.acmod.dll"),
            previous: PathBuf::from("scratch/app.acmod.json.previous"),
        }
    }

    /// A staged new pair, plus the previous pair in `out` when asked.
    fn fs(&self, with_previous: bool) -> MemFs {
        let mut entries = vec![
            (self.staged_receipt.clone(), "new-receipt"),
            (self.staged_module.clone(), "new-module"),
        ];
        if with_previous {
            entries.push((self.receipt.clone(), "old-receipt"));
            entries.push((self.module.clone(), "old-module"));
        }
        MemFs::new(&entries)
    }

    fn publish(&self, fs: &dyn PublishFs) -> Result<(), PublishFailure> {
        publish_pair(
            fs,
            &self.staged_receipt,
            &self.staged_module,
            &self.receipt,
            &self.module,
            &self.previous,
        )
    }
}

/// What the three product-side files hold after a publish attempt.
#[derive(Debug, PartialEq, Eq)]
struct Leftover {
    receipt: &'static str,
    module: &'static str,
    previous: &'static str,
}

impl Leftover {
    const NEW: Leftover = Leftover {
        receipt: "new-receipt",
        module: "new-module",
        previous: ABSENT,
    };
    const OLD: Leftover = Leftover {
        receipt: "old-receipt",
        module: "old-module",
        previous: ABSENT,
    };
    const NONE: Leftover = Leftover {
        receipt: ABSENT,
        module: ABSENT,
        previous: ABSENT,
    };

    fn of(product: &Product, fs: &MemFs) -> Self {
        Self {
            receipt: fs.get(&product.receipt),
            module: fs.get(&product.module),
            previous: fs.get(&product.previous),
        }
    }
}

/// Publish, require a failure whose message says `message`, and check
/// whether it keeps the previous receipt.
fn refused(
    product: &Product,
    fs: &dyn PublishFs,
    storage: &MemFs,
    message: &str,
    keeps_previous: bool,
) -> PublishFailure {
    let failure = product.publish(fs).expect_err("the publish must fail");
    assert!(
        failure.message.contains(message),
        "message `{}` does not say `{message}`",
        failure.message
    );
    assert_eq!(
        failure.keep.iter().any(|path| path == &product.previous),
        keeps_previous,
        "keep {:?} (keeps previous = {keeps_previous}); {:?}",
        failure.keep,
        Leftover::of(product, storage)
    );
    failure
}

/// The REAL publish on the REAL file system: the pair lands whole with and
/// without a previous pair, and the directory holds nothing else.
#[test]
fn acmod_publish_real_file_system_happy_path() {
    let scratch = std::env::temp_dir().join(format!("acmod-publish-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let product = Product::new();
    for (index, with_previous) in [false, true].into_iter().enumerate() {
        let root = scratch.join(index.to_string());
        let path = |relative: &PathBuf| root.join(relative);
        let (staged_receipt, staged_module, receipt, module, previous) = (
            path(&product.staged_receipt),
            path(&product.staged_module),
            path(&product.receipt),
            path(&product.module),
            path(&product.previous),
        );
        std::fs::create_dir_all(staged_receipt.parent().unwrap()).unwrap();
        std::fs::create_dir_all(receipt.parent().unwrap()).unwrap();
        std::fs::write(&staged_receipt, "new-receipt").unwrap();
        std::fs::write(&staged_module, "new-module").unwrap();
        if with_previous {
            std::fs::write(&receipt, "old-receipt").unwrap();
            std::fs::write(&module, "old-module").unwrap();
        }
        publish_pair(
            &RealFs,
            &staged_receipt,
            &staged_module,
            &receipt,
            &module,
            &previous,
        )
        .map_err(|failure| panic!("{}", failure.message))
        .unwrap();
        assert_eq!(std::fs::read_to_string(&receipt).unwrap(), "new-receipt");
        assert_eq!(std::fs::read_to_string(&module).unwrap(), "new-module");
        assert!(!previous.exists(), "the moved-aside receipt is gone");
        let mut left: Vec<String> = std::fs::read_dir(receipt.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            ["app.acmod.dll", "app.acmod.json"],
            "the pair, nothing else"
        );
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Every branch in which ONE operation fails and recovery succeeds: the
/// product directory is left with the previous pair whole (or with nothing,
/// when there was no previous pair) and nothing is kept.
#[test]
fn acmod_publish_single_failures_leave_one_whole_pair() {
    let product = Product::new();

    // Nothing fails.
    for with_previous in [false, true] {
        let storage = product.fs(with_previous);
        product
            .publish(&storage)
            .map_err(|failure| panic!("{}", failure.message))
            .unwrap();
        assert_eq!(Leftover::of(&product, &storage), Leftover::NEW);
    }

    // The previous receipt cannot be moved aside: nothing changed.
    for with_previous in [false, true] {
        let storage = product.fs(with_previous);
        let fs = FailWhen {
            inner: &storage,
            rename_from: Vec::new(),
            rename_to: Some(product.previous.clone()),
            remove: false,
        };
        if with_previous {
            refused(
                &product,
                &fs,
                &storage,
                "move the previous receipt aside",
                false,
            );
            assert_eq!(Leftover::of(&product, &storage), Leftover::OLD);
        } else {
            product
                .publish(&fs)
                .map_err(|f| panic!("{}", f.message))
                .unwrap();
            assert_eq!(Leftover::of(&product, &storage), Leftover::NEW);
        }
    }

    // The new receipt cannot be put in place (review R-1097-22 branch 1):
    // the previous receipt, already moved aside, is put back.
    for with_previous in [false, true] {
        let storage = product.fs(with_previous);
        let fs = FailWhen {
            inner: &storage,
            rename_from: vec![product.staged_receipt.clone()],
            rename_to: None,
            remove: false,
        };
        let message = if with_previous {
            "the previous pair is kept"
        } else {
            "put the new receipt in place"
        };
        refused(&product, &fs, &storage, message, false);
        assert_eq!(
            Leftover::of(&product, &storage),
            if with_previous {
                Leftover::OLD
            } else {
                Leftover::NONE
            }
        );
    }

    // The module cannot be replaced — the realistic case, a module another
    // process still has mapped: the new receipt is taken away and the
    // previous one put back.
    for with_previous in [false, true] {
        let storage = product.fs(with_previous);
        let fs = FailWhen {
            inner: &storage,
            rename_from: vec![product.staged_module.clone()],
            rename_to: None,
            remove: false,
        };
        let message = if with_previous {
            "(the previous pair is kept)"
        } else {
            "no pair is published"
        };
        refused(&product, &fs, &storage, message, false);
        assert_eq!(
            Leftover::of(&product, &storage),
            if with_previous {
                Leftover::OLD
            } else {
                Leftover::NONE
            }
        );
    }
}

/// The branches in which recovery itself fails. The directory may then be
/// unusable — but the error says so, names where the previous receipt is,
/// and the build must keep it.
#[test]
fn acmod_publish_failed_recovery_names_what_is_left_and_keeps_the_previous_receipt() {
    let product = Product::new();

    // The module cannot be replaced AND the new receipt cannot be taken
    // away: the new receipt is left beside the previous module (review
    // R-1097-22 branch 2). Without a previous pair nothing can be kept.
    for with_previous in [false, true] {
        let storage = product.fs(with_previous);
        let fs = FailWhen {
            inner: &storage,
            rename_from: vec![product.staged_module.clone()],
            remove: true,
            rename_to: None,
        };
        if with_previous {
            let failure = refused(
                &product,
                &fs,
                &storage,
                "left beside the previous module",
                true,
            );
            assert!(
                failure
                    .message
                    .contains(&product.previous.to_string_lossy().as_ref()),
                "{}",
                failure.message
            );
            assert_eq!(
                Leftover::of(&product, &storage),
                Leftover {
                    receipt: "new-receipt",
                    module: "old-module",
                    previous: "old-receipt",
                }
            );
        } else {
            refused(
                &product,
                &fs,
                &storage,
                "left beside the previous module",
                false,
            );
            assert_eq!(
                Leftover::of(&product, &storage),
                Leftover {
                    receipt: "new-receipt",
                    module: ABSENT,
                    previous: ABSENT,
                }
            );
        }
    }

    // The module cannot be replaced, the new receipt is taken away, and the
    // previous receipt cannot be put back: the module stands without a
    // receipt, and the receipt is kept and named.
    {
        let storage = product.fs(true);
        // Two moves must fail: the module's and the restore's.
        let two = FailWhen {
            inner: &storage,
            rename_from: vec![product.staged_module.clone(), product.previous.clone()],
            rename_to: None,
            remove: false,
        };
        let failure = product.publish(&two).expect_err("the restore fails");
        assert!(
            failure.message.contains("could not be put back"),
            "{}",
            failure.message
        );
        assert_eq!(failure.keep, vec![product.previous.clone()]);
        assert_eq!(
            Leftover::of(&product, &storage),
            Leftover {
                receipt: ABSENT,
                module: "old-module",
                previous: "old-receipt",
            }
        );
    }
}
