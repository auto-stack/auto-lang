use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ace_av_core::program_snapshot::StoreState;
use ace_core::source::age_component::ImportedStore;

use super::{ExecLimits, WidgetSession};

const RETIRED: &str = "ace.desktop.shared-store: Store mount is released";
const CONFLICT: &str = "ace.desktop.shared-store: Store changed during the checked transition";

type StoreKey = (String, String, String);

/// One routed application owns these Store entries for its entire mount.
#[derive(Default)]
pub struct WidgetStoreOwner {
    stores: Mutex<Stores>,
}

#[derive(Default)]
struct Stores {
    closed: bool,
    entries: BTreeMap<StoreKey, Arc<Mutex<Entry>>>,
}

#[derive(Default)]
struct Entry {
    closed: bool,
    version: u64,
    value: Option<Arc<StoreState>>,
}

/// Revokes one widget's access independently of other pages or the shell.
pub struct WidgetStoreLease {
    entry: Arc<Mutex<Entry>>,
    closed: AtomicBool,
}

impl WidgetStoreOwner {
    pub(super) fn borrow(
        &self,
        instance: &str,
        store: &ImportedStore,
    ) -> Result<Arc<WidgetStoreLease>, String> {
        let mut stores = self.stores.lock().expect("widget Store owner lock");
        if stores.closed {
            return Err(RETIRED.into());
        }
        let key = (
            instance.to_owned(),
            store.module.clone(),
            store.name.clone(),
        );
        let entry = stores.entries.entry(key).or_default().clone();
        Ok(Arc::new(WidgetStoreLease {
            entry,
            closed: AtomicBool::new(false),
        }))
    }

    pub fn close(&self) {
        let mut stores = self.stores.lock().expect("widget Store owner lock");
        stores.closed = true;
        for entry in std::mem::take(&mut stores.entries).into_values() {
            let mut entry = entry.lock().expect("widget Store entry lock");
            entry.closed = true;
            entry.value = None;
        }
    }
}

impl Drop for WidgetStoreOwner {
    fn drop(&mut self) {
        self.close();
    }
}

impl WidgetStoreLease {
    pub fn close(&self) {
        // Take the commit lock so revocation and a worker commit have a defined order.
        let _entry = self.entry.lock().expect("widget Store entry lock");
        self.closed.store(true, Ordering::Relaxed);
    }

    fn check(&self, entry: &Entry) -> Result<(), String> {
        if entry.closed || self.closed.load(Ordering::Relaxed) {
            Err(RETIRED.into())
        } else {
            Ok(())
        }
    }

    fn current(&self) -> Result<(u64, Option<Arc<StoreState>>), String> {
        let entry = self.entry.lock().expect("widget Store entry lock");
        self.check(&entry)?;
        Ok((entry.version, entry.value.clone()))
    }

    fn commit(&self, version: u64, value: StoreState) -> Result<u64, String> {
        let mut entry = self.entry.lock().expect("widget Store entry lock");
        self.check(&entry)?;
        if entry.version != version {
            return Err(CONFLICT.into());
        }
        if entry.value.as_deref() != Some(&value) {
            entry.version += 1;
            entry.value = Some(Arc::new(value));
        }
        Ok(entry.version)
    }
}

impl WidgetSession {
    /// The lease of the first bound Store, for a widget that binds one.
    pub fn store_lease(&self) -> Option<Arc<WidgetStoreLease>> {
        self.store.first().map(|(_, lease)| lease.clone())
    }

    /// The leases of every Store this widget binds, in `use` order.
    pub fn store_leases(&self) -> Vec<Arc<WidgetStoreLease>> {
        self.store.iter().map(|(_, lease)| lease.clone()).collect()
    }

    pub fn routed_store_changed(&self) -> Result<bool, String> {
        for (index, (_, lease)) in self.store.iter().enumerate() {
            if self.store_version.borrow().as_ref().and_then(|v| v.get(index))
                != Some(&lease.current()?.0)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn routed_transaction<T>(
        &self,
        limits: &ExecLimits,
        operation: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        self.transaction(|| {
            if self.store.is_empty() {
                return operation();
            }
            let mut current = Vec::with_capacity(self.store.len());
            for (layout, lease) in &self.store {
                let (version, value) = lease.current()?;
                if let Some(value) = &value {
                    // Materialize fresh owned fields before the transition. A failed
                    // transition cannot mutate a list retained by the previous frame.
                    self.snapshot
                        .install_store(&self.program.mir, layout, value)?;
                }
                current.push(version);
            }
            let result = operation()?;
            let mut versions = Vec::with_capacity(self.store.len());
            for ((layout, lease), version) in self.store.iter().zip(current) {
                let next = self.snapshot.capture_store(layout, limits.max_slot_bytes)?;
                versions.push(lease.commit(version, next)?);
            }
            *self.store_version.borrow_mut() = Some(versions);
            Ok(result)
        })
    }
}
