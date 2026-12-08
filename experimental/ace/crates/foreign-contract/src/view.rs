//! PLAN-1007 T-C03: provider-owned, generation-bound, refcounted read-only
//! large buffer views (`ForeignView` / `ByteView`).
//!
//! A `ForeignView` lets a provider (e.g. ROS2 `rmw::Image` / `PointCloud2`)
//! hand a read-only byte window over native backing memory into Auto without
//! copying payload bytes across FFI (`MAX_RUN_BYTES = 1 MiB`) and without
//! tying its lifetime to a single synchronous call frame:
//!
//! * the host tracks a live owner refcount and enforces the **residency
//!   budget** (`ViewResidencyBudget`: max live bytes and max live views);
//! * every sub-slice (`slice`) and cross-task transfer (`share`) increments
//!   the owner refcount at zero copy;
//! * the provider's `ViewReleaseFn(owner)` runs **at most and exactly once**
//!   across every lifecycle path (`LastHolderClosed`, `PublishRefused`,
//!   `Cancelled`, `DroppedFrame`, `SessionTeardown`, `BudgetRejected`,
//!   `GenerationMismatch`, `InvalidDescriptor`);
//! * materialization (`to_bytes` / `materialize`) is explicit and counted once.

/// The foreign-view contract identity.
pub const VIEW_FORMAT: &str = "autoabi.contract.foreign-view/1";

/// Default residency budget: 64 MiB across up to 256 live view handles
/// (comfortably holds multiple 4 MiB general-baseline Image/PointCloud2
/// samples without copying into `MAX_RUN_BYTES`).
pub const DEFAULT_MAX_VIEW_RESIDENT_BYTES: u64 = 64 * 1024 * 1024;
pub const DEFAULT_MAX_LIVE_VIEWS: usize = 256;

/// C-ABI descriptor of a provider-owned read-only byte buffer.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignView {
    pub ptr: *const u8,
    pub len: u64,
    pub owner: u64,
    pub generation: u64,
}

/// Provider callback invoked by the host **exactly once** when the owner's
/// backing buffer may be freed (refcount reaches 0 or registration/publish
/// rejects the descriptor).
pub type ViewReleaseFn = unsafe extern "C" fn(owner: u64);

/// Host residency limits for live `ForeignView` handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewResidencyBudget {
    pub max_bytes: u64,
    pub max_live_views: usize,
}

impl Default for ViewResidencyBudget {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_VIEW_RESIDENT_BYTES,
            max_live_views: DEFAULT_MAX_LIVE_VIEWS,
        }
    }
}

/// Named reason why an owner's backing buffer was released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewReleaseReason {
    LastHolderClosed,
    PublishRefused,
    Cancelled,
    DroppedFrame,
    DroppedOverflow,
    SessionTeardown,
    BudgetRejected,
    GenerationMismatch,
    InvalidDescriptor,
}

/// Observable causal trace events for `ForeignView` lifecycle auditing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewEvent {
    Registered {
        view_id: u64,
        owner: u64,
        len: u64,
        generation: u64,
    },
    Sliced {
        parent_id: u64,
        child_id: u64,
        owner: u64,
        offset: u64,
        len: u64,
    },
    Shared {
        parent_id: u64,
        child_id: u64,
        owner: u64,
        refcount: usize,
    },
    Materialized {
        view_id: u64,
        bytes: u64,
    },
    Closed {
        view_id: u64,
        remaining_refs: usize,
    },
    OwnerReleased {
        owner: u64,
        reason: ViewReleaseReason,
    },
    Rejected {
        code: &'static str,
        detail: String,
    },
}

/// Validate single-byte indexing bounds before touching backing memory.
pub fn check_index_bounds(view_len: u64, index: u64) -> Result<(), &'static str> {
    if index < view_len {
        Ok(())
    } else {
        Err("view.out-of-bounds")
    }
}

/// Validate sub-slice `(offset, len)` bounds without integer overflow.
pub fn check_slice_bounds(view_len: u64, offset: u64, len: u64) -> Result<u64, &'static str> {
    let end = offset.checked_add(len).ok_or("view.out-of-bounds")?;
    if end <= view_len {
        Ok(end)
    } else {
        Err("view.out-of-bounds")
    }
}

/// Validate host residency limits for adding one live view of `add_bytes`.
pub fn check_residency_budget(
    live_bytes: u64,
    live_views: usize,
    add_bytes: u64,
    budget: ViewResidencyBudget,
) -> Result<(), &'static str> {
    if live_views >= budget.max_live_views {
        return Err("view.budget-count");
    }
    let next_bytes = live_bytes
        .checked_add(add_bytes)
        .ok_or("view.budget-bytes")?;
    if next_bytes > budget.max_bytes {
        return Err("view.budget-bytes");
    }
    Ok(())
}

/// Validate handle liveness and session generation before any read/slice/copy.
pub fn check_view_access(
    alive: bool,
    view_generation: u64,
    current_generation: u64,
) -> Result<(), &'static str> {
    if view_generation != current_generation {
        return Err("view.stale-generation");
    }
    if !alive {
        return Err("view.closed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_overflow_checks_reject_out_of_range() {
        assert_eq!(check_index_bounds(4, 0), Ok(()));
        assert_eq!(check_index_bounds(4, 3), Ok(()));
        assert_eq!(check_index_bounds(4, 4), Err("view.out-of-bounds"));

        assert_eq!(check_slice_bounds(10, 2, 8), Ok(10));
        assert_eq!(check_slice_bounds(10, 10, 0), Ok(10));
        assert_eq!(check_slice_bounds(10, 5, 6), Err("view.out-of-bounds"));
        assert_eq!(
            check_slice_bounds(10, u64::MAX, 1),
            Err("view.out-of-bounds")
        );
    }

    #[test]
    fn residency_budget_and_generation_rules() {
        let budget = ViewResidencyBudget {
            max_bytes: 1024,
            max_live_views: 2,
        };
        assert_eq!(check_residency_budget(512, 1, 512, budget), Ok(()));
        assert_eq!(
            check_residency_budget(512, 2, 1, budget),
            Err("view.budget-count")
        );
        assert_eq!(
            check_residency_budget(1000, 1, 25, budget),
            Err("view.budget-bytes")
        );
        assert_eq!(
            check_residency_budget(1, 0, u64::MAX, budget),
            Err("view.budget-bytes")
        );

        assert_eq!(check_view_access(true, 3, 3), Ok(()));
        assert_eq!(check_view_access(false, 3, 3), Err("view.closed"));
        assert_eq!(check_view_access(true, 2, 3), Err("view.stale-generation"));
    }
}
