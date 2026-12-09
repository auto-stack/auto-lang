const __F0_EVENT_HOST_MAGIC: u64 = 0x4143_4545_5654_0001;
const __F0_EVENT_HOST_VERSION: u32 = 1;

#[repr(C)]
struct __F0EventHostCtx {
    magic: u64,
    version: u32,
    _reserved: u32,
    host_id: u64,
    complete: unsafe extern "C" fn(host_id: u64, port: u64, kind: u8, value: i32) -> i32,
    complete_view: unsafe extern "C" fn(
        host_id: u64,
        port: u64,
        ptr: *const u8,
        len: u64,
        owner: u64,
        generation: u64,
        release: unsafe extern "C" fn(owner: u64),
    ) -> i32,
    sub_open: unsafe extern "C" fn(host_id: u64, capacity: u32, overflow_policy: u8) -> u64,
    sub_push_i32: unsafe extern "C" fn(host_id: u64, sub_id: u64, value: i32) -> i32,
    sub_push_view: unsafe extern "C" fn(
        host_id: u64,
        sub_id: u64,
        ptr: *const u8,
        len: u64,
        owner: u64,
        generation: u64,
        release: unsafe extern "C" fn(owner: u64),
    ) -> i32,
    sub_recv_bind: unsafe extern "C" fn(host_id: u64, sub_id: u64, port: u64) -> i32,
    sub_close: unsafe extern "C" fn(host_id: u64, sub_id: u64) -> i32,
}

unsafe fn __f0_event_host_ctx(ctx: i64) -> Option<&'static __F0EventHostCtx> {
    if ctx == 0 {
        return None;
    }
    let addr = ctx as usize;
    if addr < 4096 || addr % std::mem::align_of::<__F0EventHostCtx>() != 0 {
        return None;
    }
    let table = &*(addr as *const __F0EventHostCtx);
    if table.magic == __F0_EVENT_HOST_MAGIC && table.version == __F0_EVENT_HOST_VERSION {
        Some(table)
    } else {
        None
    }
}

pub fn ace_port_complete(ctx: i64, port: u64, kind: u8, value: i32) -> i32 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        return -1;
    };
    unsafe { (table.complete)(table.host_id, port, kind, value) }
}

pub fn ace_port_complete_i32(ctx: i64, port: u64, value: i32) -> i32 {
    ace_port_complete(ctx, port, 0, value)
}

pub fn ace_port_complete_status(ctx: i64, port: u64, status: i32) -> i32 {
    ace_port_complete(ctx, port, 1, status)
}

pub fn ace_port_complete_unit(ctx: i64, port: u64) -> i32 {
    ace_port_complete(ctx, port, 2, 0)
}

pub fn ace_port_complete_view(
    ctx: i64,
    port: u64,
    ptr: *const u8,
    len: u64,
    owner: u64,
    generation: u64,
    release: unsafe extern "C" fn(owner: u64),
) -> i32 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        unsafe { release(owner) };
        return -1;
    };
    unsafe { (table.complete_view)(table.host_id, port, ptr, len, owner, generation, release) }
}

pub fn ace_sub_open(ctx: i64, capacity: u32, overflow_policy: u8) -> u64 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        return 0;
    };
    unsafe { (table.sub_open)(table.host_id, capacity, overflow_policy) }
}

pub fn ace_sub_push_i32(ctx: i64, sub_id: u64, value: i32) -> i32 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        return -1;
    };
    unsafe { (table.sub_push_i32)(table.host_id, sub_id, value) }
}

pub fn ace_sub_push_view(
    ctx: i64,
    sub_id: u64,
    ptr: *const u8,
    len: u64,
    owner: u64,
    generation: u64,
    release: unsafe extern "C" fn(owner: u64),
) -> i32 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        unsafe { release(owner) };
        return -1;
    };
    unsafe { (table.sub_push_view)(table.host_id, sub_id, ptr, len, owner, generation, release) }
}

pub fn ace_sub_recv_bind(ctx: i64, sub_id: u64, port: u64) -> i32 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        return -1;
    };
    unsafe { (table.sub_recv_bind)(table.host_id, sub_id, port) }
}

pub fn ace_sub_close(ctx: i64, sub_id: u64) -> i32 {
    let Some(table) = (unsafe { __f0_event_host_ctx(ctx) }) else {
        return -1;
    };
    unsafe { (table.sub_close)(table.host_id, sub_id) }
}
