//! A bounded native allocation domain. Every allocator header, alignment gap,
//! free fragment, text ledger and buffer occupies the same committed pages.
//! Reserve is virtual address space; commit/peak are actual private page bytes.
#[cfg(not(target_arch = "x86_64"))]
use core::ptr::write_volatile;
use core::ptr::{null_mut, write};
#[cfg(windows)]
pub(crate) fn page_size() -> usize {
    4096
}
#[cfg(target_os = "linux")]
pub(crate) use ac_text_runtime::linux_os::page_size;
pub const LIMIT: usize = 32 << 20;
#[cfg(windows)]
extern "system" {
    fn VirtualAlloc(address: *mut u8, bytes: usize, kind: u32, protect: u32) -> *mut u8;
    fn VirtualFree(address: *mut u8, bytes: usize, kind: u32) -> i32;
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
unsafe fn os_reserve(bytes: usize) -> *mut u8 {
    let r = crate::linux_os::mmap(0, bytes, 0, 0x22);
    if (-4095..=-1).contains(&r) {
        null_mut()
    } else {
        r as *mut u8
    }
}

#[cfg(windows)]
unsafe fn os_reserve(bytes: usize) -> *mut u8 {
    VirtualAlloc(null_mut(), bytes, 0x2000, 4)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
unsafe fn os_commit(addr: *mut u8, bytes: usize) -> *mut u8 {
    if crate::linux_os::mprotect(addr as usize, bytes, 3) == 0 {
        addr
    } else {
        null_mut()
    }
}

#[cfg(windows)]
unsafe fn os_commit(addr: *mut u8, bytes: usize) -> *mut u8 {
    VirtualAlloc(addr, bytes, 0x1000, 4)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
unsafe fn os_decommit(addr: *mut u8, bytes: usize) -> bool {
    let a = crate::linux_os::madvise(addr as usize, bytes, 4);
    let p = crate::linux_os::mprotect(addr as usize, bytes, 0);
    a == 0 && p == 0
}

#[cfg(windows)]
unsafe fn os_decommit(addr: *mut u8, bytes: usize) -> bool {
    VirtualFree(addr, bytes, 0x4000) != 0
}
const NUM_BINS: usize = 36;
#[repr(C)]
struct Block {
    size: usize,
    prev_and_avail: usize,
    next_free: *mut Block,
    prev_free: *mut Block,
}
impl Block {
    #[inline]
    fn previous(&self) -> usize {
        self.prev_and_avail & !15
    }
    #[inline]
    fn is_available(&self) -> bool {
        (self.prev_and_avail & 1) != 0
    }
    #[inline]
    fn set_previous(&mut self, previous: usize) {
        self.prev_and_avail = (previous & !15) | (self.prev_and_avail & 1);
    }
    #[inline]
    fn set_available(&mut self, available: bool) {
        self.prev_and_avail = (self.prev_and_avail & !15) | usize::from(available);
    }
}
pub const HEADER: usize = core::mem::size_of::<Block>();
pub(super) struct Arena {
    base: *mut u8,
    used: usize,
    committed: usize,
    peak: usize,
    free_bins: [*mut Block; NUM_BINS],
    free_mask: u64,
    last_size: usize,
    live: usize,
    invalid: u64,
    limit: usize,
    reserve_limit: usize,
    external: usize,
    domain_peak: usize,
}
pub(super) static mut ARENA: Arena = EMPTY_ARENA;
pub(super) const EMPTY_ARENA: Arena = Arena {
    base: null_mut(),
    used: 0,
    committed: 0,
    peak: 0,
    free_bins: [null_mut(); NUM_BINS],
    free_mask: 0,
    last_size: 0,
    live: 0,
    invalid: 0,
    limit: LIMIT,
    reserve_limit: LIMIT,
    external: 0,
    domain_peak: 0,
};
#[inline(always)]
fn arena() -> &'static mut Arena {
    unsafe { &mut *core::ptr::addr_of_mut!(ARENA) }
}

#[cfg(all(feature = "static-host", windows))]
pub(super) unsafe fn release_domain(bitmap: &mut *mut u64) -> bool {
    // Node membership is a second VirtualAlloc reservation, not an arena block.
    if !bitmap.is_null() && VirtualFree((*bitmap).cast(), 0, 0x8000) == 0 {
        return false;
    }
    *bitmap = null_mut();
    let base = arena().base;
    base.is_null() || VirtualFree(base, 0, 0x8000) != 0
}
#[inline(always)]
pub fn base_addr() -> usize {
    arena().base as usize
}
#[inline(always)]
pub fn used_bytes() -> usize {
    arena().used
}
#[inline(always)]
pub fn reserve_limit() -> usize {
    arena().reserve_limit
}
#[inline(always)]
pub fn is_hosted_untightened() -> bool {
    let a = arena();
    a.reserve_limit > LIMIT && a.limit == a.reserve_limit
}
pub fn enable_hosted_limit(bytes: usize) -> bool {
    if !arena().base.is_null() || bytes < LIMIT || bytes > (2048 << 20) {
        return false;
    }
    let aligned = bytes & !(page_size() - 1);
    arena().reserve_limit = aligned;
    arena().limit = aligned;
    true
}
#[inline(always)]
fn bin_of(size: usize) -> usize {
    let units = (size >> 4).max(3);
    if units <= 16 {
        units - 3
    } else {
        let pow = (usize::BITS - 1 - units.leading_zeros()) as usize;
        14 + (pow - 4).min(NUM_BINS - 15)
    }
}
#[inline(always)]
unsafe fn insert_free(block: *mut Block) {
    let bin = bin_of((*block).size);
    let head = arena().free_bins[bin];
    (*block).set_available(true);
    (*block).prev_free = null_mut();
    (*block).next_free = head;
    if !head.is_null() {
        (*head).prev_free = block;
    }
    arena().free_bins[bin] = block;
    arena().free_mask |= 1u64 << bin;
}
#[inline(always)]
unsafe fn remove_free(block: *mut Block) {
    let bin = bin_of((*block).size);
    let prev = (*block).prev_free;
    let next = (*block).next_free;
    if !prev.is_null() {
        (*prev).next_free = next;
    } else {
        arena().free_bins[bin] = next;
        if next.is_null() {
            arena().free_mask &= !(1u64 << bin);
        }
    }
    if !next.is_null() {
        (*next).prev_free = prev;
    }
    (*block).prev_free = null_mut();
    (*block).next_free = null_mut();
    (*block).set_available(false);
}
#[inline]
unsafe fn find_free(size: usize) -> *mut Block {
    let b = bin_of(size);
    let avail = arena().free_mask & (!0u64 << b);
    if avail == 0 {
        return null_mut();
    }
    if b >= 14 && (avail & (1u64 << b)) != 0 {
        let mut cand = arena().free_bins[b];
        let mut steps = 0usize;
        while !cand.is_null() && steps < 16 {
            if (*cand).size >= size {
                return cand;
            }
            cand = (*cand).next_free;
            steps += 1;
        }
    }
    let next_avail = if b >= 14 {
        avail & !((1u64 << (b + 1)).wrapping_sub(1))
    } else {
        avail
    };
    if next_avail == 0 {
        return null_mut();
    }
    let nb = next_avail.trailing_zeros() as usize;
    arena().free_bins[nb]
}
pub unsafe fn allocate_uninit(bytes: usize) -> *mut u8 {
    let limit = arena().limit.min(arena().reserve_limit - arena().external);
    let Some(size) = bytes
        .max(1)
        .checked_add(HEADER)
        .and_then(|n| n.checked_add(15))
        .map(|n| n & !15)
    else {
        return null_mut();
    };
    if size > limit {
        return null_mut();
    }
    if arena().base.is_null() {
        let base = os_reserve(arena().reserve_limit);
        if base.is_null() {
            return null_mut();
        }
        arena().base = base;
    }
    let mut block = find_free(size);
    if !block.is_null() {
        remove_free(block);
        let rest = (*block).size - size;
        if rest >= HEADER + 16 {
            let tail = block.cast::<u8>().add(size).cast::<Block>();
            write(
                tail,
                Block {
                    size: rest,
                    prev_and_avail: size | 1,
                    next_free: null_mut(),
                    prev_free: null_mut(),
                },
            );
            insert_free(tail);
            (*block).size = size;
            let end = tail.cast::<u8>().add(rest);
            if end < arena().base.add(arena().used) {
                (*end.cast::<Block>()).set_previous(rest);
            } else {
                arena().last_size = rest;
            }
        }
        (*block).set_available(false);
        (*block).next_free = null_mut();
        (*block).prev_free = null_mut();
    } else {
        let Some(end) = arena().used.checked_add(size).filter(|n| *n <= limit) else {
            return null_mut();
        };
        let commit = (end + page_size() - 1) & !(page_size() - 1);
        if commit > limit {
            return null_mut();
        }
        if commit > arena().committed {
            let fresh = os_commit(
                arena().base.add(arena().committed),
                commit - arena().committed,
            );
            if fresh.is_null() {
                return null_mut();
            }
            arena().committed = commit;
            arena().peak = arena().peak.max(commit);
            arena().domain_peak = arena().domain_peak.max(commit + arena().external);
        }
        block = arena().base.add(arena().used).cast();
        write(
            block,
            Block {
                size,
                prev_and_avail: arena().last_size,
                next_free: null_mut(),
                prev_free: null_mut(),
            },
        );
        arena().used = end;
        arena().last_size = size;
    }
    arena().live += (*block).size;
    block.cast::<u8>().add(HEADER)
}
pub unsafe fn allocate(bytes: usize) -> *mut u8 {
    let data = allocate_uninit(bytes);
    if data.is_null() {
        return null_mut();
    }
    let words = (bytes.max(1) + 7) >> 3;
    let qwords = data.cast::<u64>();
    #[cfg(target_arch = "x86_64")]
    {
        if words != 0 {
            let d = qwords;
            let count = words;
            core::arch::asm!(
                "rep stosq",
                inout("rdi") d => _,
                inout("rcx") count => _,
                in("rax") 0u64,
                options(nostack, preserves_flags),
            );
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        for i in 0..words {
            write_volatile(qwords.add(i), 0);
        }
    }
    data
}
pub unsafe fn release(data: *mut u8) -> bool {
    if data.is_null() {
        return true;
    }
    if arena().base.is_null()
        || (data as usize) & 15 != 0
        || data < arena().base.add(HEADER)
        || data >= arena().base.add(arena().used)
    {
        arena().invalid += 1;
        return false;
    }
    let mut block = data.sub(HEADER).cast::<Block>();
    let size = (*block).size;
    if (*block).is_available()
        || size < HEADER + 16
        || size & 15 != 0
        || block.cast::<u8>().add(size) > arena().base.add(arena().used)
    {
        arena().invalid += 1;
        return false;
    }
    arena().live -= size;
    let previous = (*block).previous();
    if previous != 0 {
        let prev = block.cast::<u8>().sub(previous).cast::<Block>();
        if (*prev).is_available() {
            remove_free(prev);
            (*prev).size += size;
            block = prev;
        }
    }
    let end = block.cast::<u8>().add((*block).size);
    if end < arena().base.add(arena().used) {
        let next = end.cast::<Block>();
        if (*next).is_available() {
            remove_free(next);
            (*block).size += (*next).size;
        }
    }
    let end = block.cast::<u8>().add((*block).size);
    if end == arena().base.add(arena().used) {
        let used = block as usize - arena().base as usize;
        arena().last_size = (*block).previous();
        arena().used = used;
        let commit = (used + page_size() - 1) & !(page_size() - 1);
        if commit < arena().committed {
            if !os_decommit(arena().base.add(commit), arena().committed - commit) {
                arena().invalid += 1;
            } else {
                arena().committed = commit;
            }
        }
    } else {
        (*end.cast::<Block>()).set_previous((*block).size);
        insert_free(block);
    }
    true
}
pub fn committed() -> usize {
    arena().committed
}
pub fn peak() -> usize {
    arena().peak
}
pub fn live() -> usize {
    arena().live
}
pub fn invalid() -> u64 {
    arena().invalid
}
/// Registered real frame/stack-cell storage shares the production managed
/// ceiling with actual arena pages. Probe arena-only limits remain independent.
#[inline(always)]
pub fn hold_external(bytes: usize) -> bool {
    let Some(next) = arena().external.checked_add(bytes).filter(|n| {
        n.checked_add(arena().committed)
            .is_some_and(|total| total <= arena().reserve_limit)
    }) else {
        return false;
    };
    arena().external = next;
    arena().domain_peak = arena().domain_peak.max(next + arena().committed);
    true
}
#[inline(always)]
pub fn release_external(bytes: usize) {
    if bytes > arena().external {
        arena().invalid += 1;
    } else {
        arena().external -= bytes;
    }
}
pub fn registered() -> usize {
    arena().external
}
pub fn domain_peak() -> usize {
    arena().domain_peak
}
/// Probe seam only tightens the fixed production ceiling; an active domain
/// cannot set a ceiling below pages that are already committed.
pub fn tighten_limit(bytes: usize) -> bool {
    let bytes = (bytes.min(arena().reserve_limit)) & !(page_size() - 1);
    if bytes < arena().committed || bytes > arena().limit {
        return false;
    }
    arena().limit = bytes;
    true
}
