//! PLAN-1007 T-C02: neutral event-host callback table & bounded
//! subscription queue contract shared by `ace-foreign-contract`, `auto-bindgen`,
//! `ace-av-core`, and `ace-a2x-rust`.
//!
//! External provider threads (e.g. a ROS2 rclrs executor thread inside a loaded
//! cdylib) receive `(ctx: i64, port: u64, ...)` when an event job or subscriber
//! starts. Instead of re-entering Auto across threads (sync callback slots remain
//! thread-local and rejected off-thread), the provider thread signals completion
//! or pushes a bounded subscription item through [`AceEventHostCtx`]:
//!
//! * `ctx` is an opaque pointer to a process-pinned `#[repr(C)]` [`AceEventHostCtx`]
//!   validated by [`EVENT_HOST_MAGIC`] + [`EVENT_HOST_VERSION`];
//! * one-shot jobs call `complete` / `complete_view` at most once per port;
//! * ongoing subscriptions call `sub_open` / `sub_push_i32` / `sub_push_view` /
//!   `sub_recv_bind` / `sub_close`, with explicit overflow policy ([`SubOverflowPolicy`])
//!   and release-exactly-once semantics on eviction or close.

use crate::ViewReleaseFn;

pub const EVENT_HOST_ABI_FORMAT: &str = "autoabi.contract.event-host/1";
pub const SUB_QUEUE_FORMAT: &str = "autoabi.contract.event-sub-queue/1";

pub const EVENT_HOST_MAGIC: u64 = 0x4143_4545_5654_0001;
pub const EVENT_HOST_VERSION: u32 = 1;

pub const EVENT_KIND_I32: u8 = 0;
pub const EVENT_KIND_STATUS: u8 = 1;
pub const EVENT_KIND_UNIT: u8 = 2;
pub const EVENT_KIND_VIEW: u8 = 3;

pub const DISPOSITION_PUBLISH: i32 = 0;
pub const DISPOSITION_DROP_LATE: i32 = 1;
pub const DISPOSITION_UNKNOWN_PORT: i32 = 2;
pub const DISPOSITION_INVALID_CTX: i32 = -1;
pub const DISPOSITION_VIEW_REJECTED: i32 = -2;

pub const SUB_PUSH_ENQUEUED: i32 = 0;
pub const SUB_PUSH_EVICTED_OLDEST: i32 = 1;
pub const SUB_PUSH_DROPPED_NEWEST: i32 = 2;
pub const SUB_PUSH_CLOSED: i32 = 3;
pub const SUB_PUSH_UNKNOWN: i32 = 4;
pub const SUB_PUSH_DROPPED_CANCELLED: i32 = 5;
pub const SUB_PUSH_INVALID_CTX: i32 = -1;
pub const SUB_PUSH_VIEW_REJECTED: i32 = -2;

/// Backpressure overflow policy for a bounded external-event subscription queue.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubOverflowPolicy {
    DropOldest = 0,
    DropNewest = 1,
}

impl SubOverflowPolicy {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::DropOldest),
            1 => Some(Self::DropNewest),
            _ => None,
        }
    }
}

/// Host function table passed opaquely as `ctx: i64` to `form=complete_event`
/// provider functions.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AceEventHostCtx {
    pub magic: u64,
    pub version: u32,
    pub _reserved: u32,
    pub host_id: u64,
    pub complete: unsafe extern "C" fn(host_id: u64, port: u64, kind: u8, value: i32) -> i32,
    pub complete_view: unsafe extern "C" fn(
        host_id: u64,
        port: u64,
        ptr: *const u8,
        len: u64,
        owner: u64,
        generation: u64,
        release: ViewReleaseFn,
    ) -> i32,
    pub sub_open: unsafe extern "C" fn(host_id: u64, capacity: u32, overflow_policy: u8) -> u64,
    pub sub_push_i32: unsafe extern "C" fn(host_id: u64, sub_id: u64, value: i32) -> i32,
    pub sub_push_view: unsafe extern "C" fn(
        host_id: u64,
        sub_id: u64,
        ptr: *const u8,
        len: u64,
        owner: u64,
        generation: u64,
        release: ViewReleaseFn,
    ) -> i32,
    pub sub_recv_bind: unsafe extern "C" fn(host_id: u64, sub_id: u64, port: u64) -> i32,
    pub sub_close: unsafe extern "C" fn(host_id: u64, sub_id: u64) -> i32,
}

/// Validate an opaque `ctx: i64` as a pointer to a live [`AceEventHostCtx`].
///
/// Rejects `0`, misaligned addresses, and wrong magic/version tags.
///
/// # Safety
/// Non-zero, aligned pointers outside page zero must point to readable memory
/// at least `size_of::<AceEventHostCtx>()` bytes long.
pub unsafe fn validate_event_host_ctx(ctx: i64) -> Option<&'static AceEventHostCtx> {
    if ctx == 0 {
        return None;
    }
    let addr = ctx as usize;
    if addr < 4096 || addr % std::mem::align_of::<AceEventHostCtx>() != 0 {
        return None;
    }
    let table = &*(addr as *const AceEventHostCtx);
    if table.magic == EVENT_HOST_MAGIC && table.version == EVENT_HOST_VERSION {
        Some(table)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn dummy_complete(_host_id: u64, _port: u64, _kind: u8, _val: i32) -> i32 {
        DISPOSITION_PUBLISH
    }
    unsafe extern "C" fn dummy_complete_view(
        _host_id: u64,
        _port: u64,
        _ptr: *const u8,
        _len: u64,
        _owner: u64,
        _gen: u64,
        _rel: ViewReleaseFn,
    ) -> i32 {
        DISPOSITION_PUBLISH
    }
    unsafe extern "C" fn dummy_sub_open(_host_id: u64, _cap: u32, _pol: u8) -> u64 {
        1
    }
    unsafe extern "C" fn dummy_sub_push_i32(_host_id: u64, _sub: u64, _val: i32) -> i32 {
        SUB_PUSH_ENQUEUED
    }
    unsafe extern "C" fn dummy_sub_push_view(
        _host_id: u64,
        _sub: u64,
        _ptr: *const u8,
        _len: u64,
        _owner: u64,
        _gen: u64,
        _rel: ViewReleaseFn,
    ) -> i32 {
        SUB_PUSH_ENQUEUED
    }
    unsafe extern "C" fn dummy_sub_recv_bind(_host_id: u64, _sub: u64, _port: u64) -> i32 {
        0
    }
    unsafe extern "C" fn dummy_sub_close(_host_id: u64, _sub: u64) -> i32 {
        0
    }

    fn sample_ctx(magic: u64, version: u32) -> AceEventHostCtx {
        AceEventHostCtx {
            magic,
            version,
            _reserved: 0,
            host_id: 42,
            complete: dummy_complete,
            complete_view: dummy_complete_view,
            sub_open: dummy_sub_open,
            sub_push_i32: dummy_sub_push_i32,
            sub_push_view: dummy_sub_push_view,
            sub_recv_bind: dummy_sub_recv_bind,
            sub_close: dummy_sub_close,
        }
    }

    #[test]
    fn event_host_ctx_layout_and_validation() {
        assert_eq!(std::mem::size_of::<AceEventHostCtx>(), 80);
        assert_eq!(
            SubOverflowPolicy::from_u8(0),
            Some(SubOverflowPolicy::DropOldest)
        );
        assert_eq!(
            SubOverflowPolicy::from_u8(1),
            Some(SubOverflowPolicy::DropNewest)
        );
        assert_eq!(SubOverflowPolicy::from_u8(2), None);

        let valid = sample_ctx(EVENT_HOST_MAGIC, EVENT_HOST_VERSION);
        let valid_ptr = &valid as *const AceEventHostCtx as i64;
        unsafe {
            assert!(validate_event_host_ctx(0).is_none());
            assert!(validate_event_host_ctx(8).is_none());
            assert!(validate_event_host_ctx(valid_ptr + 1).is_none());
            let parsed = validate_event_host_ctx(valid_ptr).expect("valid ctx");
            assert_eq!(parsed.host_id, 42);

            let bad_magic = sample_ctx(0xDEAD_BEEF, EVENT_HOST_VERSION);
            assert!(validate_event_host_ctx(&bad_magic as *const _ as i64).is_none());

            let bad_ver = sample_ctx(EVENT_HOST_MAGIC, 99);
            assert!(validate_event_host_ctx(&bad_ver as *const _ as i64).is_none());
        }
    }
}
