#![allow(dead_code)]

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// RAII temporary work directory inside an isolated guard root so sibling
/// `work.*-store` paths are cleaned up together when dropped.
pub(crate) struct ScratchDir {
    guard_dir: PathBuf,
    work_dir: PathBuf,
}

impl ScratchDir {
    pub(crate) fn new(tag: &str) -> Self {
        let base = std::env::var_os("AUTO_TEST_SCRATCH_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("ace-test-scratch"));
        let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let guard_dir = base.join(format!("{tag}-{}-{stamp}-{seq}", std::process::id()));
        let work_dir = guard_dir.join("work");
        std::fs::create_dir_all(&work_dir).unwrap();
        Self {
            guard_dir,
            work_dir,
        }
    }
}

impl Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.work_dir
    }
}

impl AsRef<Path> for ScratchDir {
    fn as_ref(&self) -> &Path {
        &self.work_dir
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.guard_dir);
    }
}

pub(crate) struct ScratchStore {
    // `store` must drop before `_guard` so SQLite handles close before cleanup.
    pub(crate) store: ace_artifacts::store::ManagedStore,
    _guard: ScratchDir,
}

impl ScratchStore {
    pub(crate) fn open(tag: &str) -> Self {
        let guard = ScratchDir::new(tag);
        let store = ace_artifacts::store::ManagedStore::open(&guard).unwrap();
        Self {
            store,
            _guard: guard,
        }
    }
}

impl Deref for ScratchStore {
    type Target = ace_artifacts::store::ManagedStore;

    fn deref(&self) -> &Self::Target {
        &self.store
    }
}
