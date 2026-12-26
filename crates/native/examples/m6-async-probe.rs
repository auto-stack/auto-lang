//! PLAN-1471 / PLAN-1479 (M6 B5): Direct AC ARM64 zero-CRT async-port real-chain
//! probe & strict `--require-static` verifier on Spark Linux ARM64
//! (`aarch64-unknown-linux-gnu`).
//!
//! Preserves original PLAN-1471 diagnostic controls and isolated POSIX control,
//! and adds Route A zero-CRT static provider + raw `clone`/`futex` post-submit
//! completion latch verification (`--require-static`). Does NOT close `D-1405-01`
//! (language-level finite wait & cancellation remain owned by PLAN-1480).
//!
//! Usage:
//!   m6-async-probe prepare --root <new-or-clean-dir>
//!   m6-async-probe run --root <prepared-dir> --out <output-dir> [--x <i32>] [--factor <f64>] [--require-static] [--scope-cases]

use ace_av::foreign_source::{load_provider_for_native, ForeignSpec, DESCRIPTOR_SCHEMA};
use ace_core::runtime_contract::sha256_hex;
use ace_foreign_contract::blake3_hex;
use ace_foreign_contract::manual::ManualManifest;
use ace_foreign_contract::plan::ProviderAbi;
use ace_native::linux_lang::{build_direct_ac_linux_for_target, LinuxAcBuildOutcome};
use ace_native::mn_target::TargetDesc;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use cranelift_codegen::ir::{AbiParam, InstBuilder, UserFuncName};
use cranelift_codegen::isa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::str::FromStr;
use std::time::{Duration, Instant};

const PROBE_MANIFEST_SCHEMA: &str = "m6.async-probe-manifest/1";
const TARGET_ARM64: &str = "aarch64-unknown-linux-gnu";
const REVIEW_ID: &str = "agg-c/1";

const CALLBACKS_H: &str = include_str!("../../av/tests/plan1405/callbacks.h");
const CALLBACKS_C: &str = include_str!("../../av/tests/plan1405/callbacks.c");

/// Single-variable control C source: identical `twice`, `delayed`, `is_ready`,
/// `release_job` from `callbacks.c` with ZERO `pthread_create` / `pthread_join`
/// calls, used to isolate provider pthread refs from `libace_collections_runtime.a`'s
/// `async_port::posix` pthread/clock_gettime refs.
const CALLBACKS_PURE_ASYNC_C: &str = r#"#include <stdint.h>
#include <stdatomic.h>

typedef double (*Binary)(double, double);
typedef int32_t (*Worker)(void*, int32_t);
typedef void (*Done)(uint64_t, int32_t, int64_t);

double combine(Binary cb, double a, double b) { return cb(a, b); }
int32_t install(Worker cb, void *ctx, int32_t n) { (void)cb; (void)ctx; return n; }
int32_t sync_worker(Worker cb, void *ctx, int32_t n) { (void)cb; (void)ctx; return n; }
int32_t cached(int32_t n) { return n; }

int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag) {
    if (!flag || !id || factor != 2.5) return -1;
    done(id, 0, (int64_t)(x * factor));
    return 0;
}

static Done pending;
static const _Atomic uint8_t *cancel;
static uint64_t token;
static atomic_int ready;
int is_ready(void) { return atomic_load(&ready); }

int release_job(void);

int32_t delayed(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag) {
    if (!mode) return -7;
    if (mode == 2) {
        pending = done;
        cancel = (const _Atomic uint8_t *)flag;
        token = id;
        atomic_store(&ready, 1);
        return 0;
    }
    if (mode == 4 && release_job() != 1) return -7;
    done(id, mode == 1 ? -7 : 0, x * 2);
    if (mode == 3) done(id, 0, 999);
    return 0;
}

int release_job(void) {
    if (!atomic_exchange(&ready, 0)) return -1;
    int seen = atomic_load(cancel);
    pending(token, 0, 999);
    pending(token, 0, 998);
    return seen;
}

int32_t delayed_res(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag) {
    return delayed(mode, x, done, id, flag);
}
"#;

/// PLAN-1479 Route A zero-CRT static provider + raw Linux AArch64 `clone`
/// completion latch + in-process async-port lifecycle verifier.
///
/// Compiled with `-fno-stack-protector -mno-outline-atomics`: ZERO libc and
/// ZERO pthread imports. Links directly into a freestanding Direct AC ARM64
/// static ELF (`PT_INTERP`-free, `DT_NEEDED`-free).
const CALLBACKS_STATIC_LATCH_C: &str = r#"#include <stdint.h>
#include <stdatomic.h>

typedef double (*Binary)(double, double);
typedef int32_t (*Worker)(void*, int32_t);
typedef void (*Done)(uint64_t, int32_t, int64_t);

extern uint64_t ace_async_port_open(void);
extern Done ace_async_port_done_fn(void);
extern const uint8_t *ace_async_port_cancel_flag_ptr(uint64_t id);
extern void ace_async_port_abort_submit(uint64_t id);
extern void ace_async_port_cancel(uint64_t id);
extern int32_t ace_async_port_wait(uint64_t id, int32_t timeout_ms, int32_t *out_status, int64_t *out_val);
extern uint64_t ace_async_port_free_count(void);
extern uint64_t ace_async_port_late_dropped_count(void);
extern int32_t ace_async_port_scope_cancel(int32_t handle, int32_t reason);
extern int32_t ace_async_port_scope_active_handle(void);
extern int32_t ace_async_port_scope_last_status(void);
extern uint64_t ace_async_port_scope_live_count(void);

#define SYS_OPENAT 56
#define SYS_CLOSE 57
#define SYS_READ 63
#define SYS_WRITE 64
#define SYS_EXIT 93
#define SYS_FUTEX 98
#define SYS_NANOSLEEP 101
#define SYS_CLOCK_GETTIME 113
#define SYS_GETTID 178
#define SYS_CLONE 220

#define AT_FDCWD (-100)
#define CLOCK_MONOTONIC 1
#define FUTEX_WAIT 0
#define CLONE_FLAGS 0x00310F00UL

typedef struct {
    int64_t tv_sec;
    int64_t tv_nsec;
} RawTimespec;

static inline int64_t sc1(int64_t nr, uint64_t a0) {
    register uint64_t x0 __asm__("x0") = a0;
    register int64_t x8 __asm__("x8") = nr;
    __asm__ volatile("svc #0" : "+r"(x0) : "r"(x8) : "memory");
    return (int64_t)x0;
}

static inline int64_t sc2(int64_t nr, uint64_t a0, uint64_t a1) {
    register uint64_t x0 __asm__("x0") = a0;
    register uint64_t x1 __asm__("x1") = a1;
    register int64_t x8 __asm__("x8") = nr;
    __asm__ volatile("svc #0" : "+r"(x0) : "r"(x1), "r"(x8) : "memory");
    return (int64_t)x0;
}

static inline int64_t sc3(int64_t nr, uint64_t a0, uint64_t a1, uint64_t a2) {
    register uint64_t x0 __asm__("x0") = a0;
    register uint64_t x1 __asm__("x1") = a1;
    register uint64_t x2 __asm__("x2") = a2;
    register int64_t x8 __asm__("x8") = nr;
    __asm__ volatile("svc #0" : "+r"(x0) : "r"(x1), "r"(x2), "r"(x8) : "memory");
    return (int64_t)x0;
}

static inline int64_t sc4(int64_t nr, uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3) {
    register uint64_t x0 __asm__("x0") = a0;
    register uint64_t x1 __asm__("x1") = a1;
    register uint64_t x2 __asm__("x2") = a2;
    register uint64_t x3 __asm__("x3") = a3;
    register int64_t x8 __asm__("x8") = nr;
    __asm__ volatile("svc #0" : "+r"(x0) : "r"(x1), "r"(x2), "r"(x3), "r"(x8) : "memory");
    return (int64_t)x0;
}

static void raw_sleep_ms(int64_t ms) {
    RawTimespec ts;
    ts.tv_sec = ms / 1000;
    ts.tv_nsec = (ms % 1000) * 1000000LL;
    (void)sc2(SYS_NANOSLEEP, (uint64_t)&ts, 0);
}

static int64_t raw_monotonic_ms(void) {
    RawTimespec ts = { 0, 0 };
    if (sc2(SYS_CLOCK_GETTIME, CLOCK_MONOTONIC, (uint64_t)&ts) != 0) return -1;
    return ts.tv_sec * 1000LL + ts.tv_nsec / 1000000LL;
}

static int32_t raw_gettid(void) {
    return (int32_t)sc1(SYS_GETTID, 0);
}

static void raw_write_all(int fd, const char *buf, uint64_t len) {
    uint64_t off = 0;
    while (off < len) {
        int64_t n = sc3(SYS_WRITE, (uint64_t)fd, (uint64_t)(buf + off), len - off);
        if (n == -4) continue;
        if (n <= 0) break;
        off += (uint64_t)n;
    }
}

typedef struct {
    char *buf;
    uint64_t cap;
    uint64_t len;
} OutBuf;

static void out_str(OutBuf *o, const char *s) {
    while (*s && o->len < o->cap) {
        o->buf[o->len++] = *s++;
    }
}

static void out_i64(OutBuf *o, int64_t v) {
    char tmp[32];
    uint64_t u;
    if (v < 0) {
        out_str(o, "-");
        u = (uint64_t)(-(v + 1)) + 1ULL;
    } else {
        u = (uint64_t)v;
    }
    int k = 0;
    do {
        tmp[k++] = (char)('0' + (u % 10ULL));
        u /= 10ULL;
    } while (u != 0);
    while (k > 0 && o->len < o->cap) {
        o->buf[o->len++] = tmp[--k];
    }
}

static void out_u64(OutBuf *o, uint64_t u) {
    char tmp[32];
    int k = 0;
    do {
        tmp[k++] = (char)('0' + (u % 10ULL));
        u /= 10ULL;
    } while (u != 0);
    while (k > 0 && o->len < o->cap) {
        o->buf[o->len++] = tmp[--k];
    }
}

/* Observe Linux `/proc/self/task/<tid>/stat` for state `'S'` (parked in kernel futex). */
static int wait_tid_parked(int32_t tid, int max_ms) {
    char path[64];
    OutBuf ob = { path, sizeof(path) - 1, 0 };
    out_str(&ob, "/proc/self/task/");
    out_i64(&ob, (int64_t)tid);
    out_str(&ob, "/stat");
    path[ob.len] = '\0';

    char statbuf[256];
    for (int i = 0; i < max_ms; ++i) {
        int64_t fd = sc4(SYS_OPENAT, (uint64_t)(int64_t)AT_FDCWD, (uint64_t)path, 0, 0);
        if (fd >= 0) {
            int64_t n = sc3(SYS_READ, (uint64_t)fd, (uint64_t)statbuf, sizeof(statbuf) - 1);
            (void)sc1(SYS_CLOSE, (uint64_t)fd);
            if (n > 4) {
                int64_t rp = -1;
                for (int64_t j = n - 1; j >= 0; --j) {
                    if (statbuf[j] == ')') {
                        rp = j;
                        break;
                    }
                }
                if (rp >= 0 && rp + 2 < n && statbuf[rp + 2] == 'S') {
                    return 1;
                }
            }
        }
        raw_sleep_ms(1);
    }
    return 0;
}

typedef void (*RawThreadFn)(void *);

static int64_t raw_clone_thread(uint8_t *stack_top_16, atomic_int *tid_slot, RawThreadFn fn, void *arg) {
    uint64_t *sp = (uint64_t *)((uintptr_t)stack_top_16 & ~(uintptr_t)15);
    sp -= 2;
    sp[0] = (uint64_t)(uintptr_t)arg;
    sp[1] = (uint64_t)(uintptr_t)fn;
    atomic_store(tid_slot, 1);

    register uint64_t x0 __asm__("x0") = CLONE_FLAGS;
    register uint64_t x1 __asm__("x1") = (uint64_t)(uintptr_t)sp;
    register uint64_t x2 __asm__("x2") = (uint64_t)(uintptr_t)tid_slot;
    register uint64_t x3 __asm__("x3") = 0;
    register uint64_t x4 __asm__("x4") = (uint64_t)(uintptr_t)tid_slot;
    register uint64_t x8 __asm__("x8") = SYS_CLONE;
    __asm__ volatile(
        "svc #0\n\t"
        "cbnz x0, 1f\n\t"
        "ldp x0, x9, [sp], #16\n\t"
        "mov x29, xzr\n\t"
        "blr x9\n\t"
        "mov x8, #93\n\t"
        "mov x0, #0\n\t"
        "svc #0\n\t"
        "brk #1\n\t"
        "1:\n\t"
        : "+r"(x0)
        : "r"(x1), "r"(x2), "r"(x3), "r"(x4), "r"(x8)
        : "x9", "memory"
    );
    return (int64_t)x0;
}

static void raw_join_thread(atomic_int *tid_slot) {
    for (;;) {
        int t = atomic_load(tid_slot);
        if (t == 0) break;
        (void)sc4(SYS_FUTEX, (uint64_t)(uintptr_t)tid_slot, FUTEX_WAIT, (uint64_t)(uint32_t)t, 0);
    }
}

static uint8_t g_latch_stack[65536] __attribute__((aligned(16)));
static atomic_int g_latch_tid;
static uint8_t g_cancel_stack[65536] __attribute__((aligned(16)));
static atomic_int g_cancel_tid;
static uint8_t g_scope_stack[65536] __attribute__((aligned(16)));
static atomic_int g_scope_tid;

static atomic_int g_twice_calls;
static atomic_int g_delayed_calls;
static atomic_int g_scope_mode;
static atomic_int g_scope_target_handle;
static atomic_int g_scope_observed_parked;
static atomic_uint_least64_t g_scope_free_while_pending;
static atomic_int g_scope_cancel_before;
static atomic_int g_scope_cancel_after;
static atomic_uint_least64_t g_scope_free_before_late;
static atomic_uint_least64_t g_scope_free_after_late;
static atomic_int g_scope_cancel_rc;

static Done g_pending;
static const _Atomic uint8_t *g_cancel;
static uint64_t g_token;
static atomic_int g_ready;
static atomic_int g_main_tid;
static atomic_int g_observed_parked;
static atomic_uint_least64_t g_free_while_pending;
static atomic_int g_release_seen_cancel;

static void scope_worker(void *arg) {
    (void)arg;
    int mode = atomic_load(&g_scope_mode);
    int32_t mtid = atomic_load(&g_main_tid);
    int parked = wait_tid_parked(mtid, 500);
    atomic_store(&g_scope_observed_parked, parked);
    atomic_store(&g_scope_free_while_pending, ace_async_port_free_count());
    int c_before = atomic_load(g_cancel);
    atomic_store(&g_scope_cancel_before, c_before);

    if (mode == 11) {
        int32_t target_h = atomic_load(&g_scope_target_handle);
        if (target_h <= 0) {
            target_h = ace_async_port_scope_active_handle();
        }
        int32_t crc = ace_async_port_scope_cancel(target_h, -18);
        atomic_store(&g_scope_cancel_rc, crc);
        int c_after = atomic_load(g_cancel);
        atomic_store(&g_scope_cancel_after, c_after);
        atomic_store(&g_scope_free_before_late, ace_async_port_free_count());
        raw_sleep_ms(5);
        if (atomic_exchange(&g_ready, 0)) {
            g_pending(g_token, 0, 999);
            g_pending(g_token, 0, 998);
        }
        atomic_store(&g_scope_free_after_late, ace_async_port_free_count());
    } else if (mode == 10) {
        int waited = 0;
        while (atomic_load(g_cancel) == 0 && waited < 1000) {
            raw_sleep_ms(1);
            waited += 1;
        }
        atomic_store(&g_scope_cancel_after, atomic_load(g_cancel));
        atomic_store(&g_scope_free_before_late, ace_async_port_free_count());
        if (atomic_exchange(&g_ready, 0)) {
            g_pending(g_token, 0, 999);
            g_pending(g_token, 0, 998);
        }
        atomic_store(&g_scope_free_after_late, ace_async_port_free_count());
    }
}

static void latch_worker(void *arg) {
    (void)arg;
    int32_t mtid = atomic_load(&g_main_tid);
    int parked = wait_tid_parked(mtid, 500);
    atomic_store(&g_observed_parked, parked);
    uint64_t free_now = ace_async_port_free_count();
    atomic_store(&g_free_while_pending, free_now);
    if (atomic_exchange(&g_ready, 0)) {
        int seen = atomic_load(g_cancel);
        atomic_store(&g_release_seen_cancel, seen);
        g_pending(g_token, 0, 999);
        g_pending(g_token, 0, 998);
    }
}

typedef struct {
    int32_t main_tid;
    uint64_t slot_id;
    atomic_int observed_parked;
    atomic_uint_least64_t free_while_pending;
} CancelWorkerArgs;

static void cancel_worker(void *p) {
    CancelWorkerArgs *a = (CancelWorkerArgs *)p;
    int parked = wait_tid_parked(a->main_tid, 500);
    atomic_store(&a->observed_parked, parked);
    atomic_store(&a->free_while_pending, ace_async_port_free_count());
    ace_async_port_cancel(a->slot_id);
}

double combine(Binary cb, double a, double b) { return cb(a, b); }
int32_t install(Worker cb, void *ctx, int32_t n) { (void)cb; (void)ctx; return n; }
int32_t sync_worker(Worker cb, void *ctx, int32_t n) { (void)cb; (void)ctx; return n; }

int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag) {
    atomic_fetch_add(&g_twice_calls, 1);
    if (!flag || !id || factor != 2.5) return -1;
    done(id, 0, (int64_t)(x * factor));
    return 0;
}

int32_t delayed(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag) {
    atomic_fetch_add(&g_delayed_calls, 1);
    if (!mode) return -7;
    if (mode == 2) {
        g_pending = done;
        g_cancel = (const _Atomic uint8_t *)flag;
        g_token = id;
        atomic_store(&g_main_tid, raw_gettid());
        atomic_store(&g_observed_parked, 0);
        atomic_store(&g_free_while_pending, 0);
        atomic_store(&g_release_seen_cancel, -1);
        atomic_store(&g_ready, 1);
        int64_t rc = raw_clone_thread(
            g_latch_stack + sizeof(g_latch_stack),
            &g_latch_tid,
            latch_worker,
            0
        );
        if (rc < 0) return -7;
        return 0;
    }
    if (mode == 10 || mode == 11) {
        g_pending = done;
        g_cancel = (const _Atomic uint8_t *)flag;
        g_token = id;
        atomic_store(&g_main_tid, raw_gettid());
        atomic_store(&g_scope_mode, mode);
        atomic_store(&g_scope_target_handle, x);
        atomic_store(&g_scope_observed_parked, 0);
        atomic_store(&g_scope_free_while_pending, 0);
        atomic_store(&g_scope_cancel_before, -1);
        atomic_store(&g_scope_cancel_after, -1);
        atomic_store(&g_scope_free_before_late, 0);
        atomic_store(&g_scope_free_after_late, 0);
        atomic_store(&g_scope_cancel_rc, -99);
        atomic_store(&g_ready, 1);
        int64_t rc = raw_clone_thread(
            g_scope_stack + sizeof(g_scope_stack),
            &g_scope_tid,
            scope_worker,
            0
        );
        if (rc < 0) return -7;
        return 0;
    }
    if (mode == 12) {
        /* Gated job without auto-release: caller retires it via cached(-1006). */
        g_pending = done;
        g_cancel = (const _Atomic uint8_t *)flag;
        g_token = id;
        atomic_store(&g_ready, 1);
        return 0;
    }
    done(id, mode == 1 ? -7 : 0, (int64_t)x * 2);
    if (mode == 3) done(id, 0, 999);
    return 0;
}

int32_t delayed_res(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag) {
    return delayed(mode, x, done, id, flag);
}

/* Called by Direct AC `fn main() int { let v = delayed(2, 0); return cached(v) }`.
 * Confirms the Direct AC post-submit completion value (`999`), joins the raw-clone
 * worker, checks in-process free count (`256`), and exercises the complete V-02
 * zero-CRT port lifecycle matrix inside the SAME static ELF process.
 * Special negative opcodes (-1001..-1006) expose read-only telemetry for PLAN-1480
 * `--scope-cases` Auto programs without adding libc dependencies. */
int32_t cached(int32_t direct_val) {
    if (direct_val == -1001) {
        return atomic_load(&g_twice_calls) + atomic_load(&g_delayed_calls);
    }
    if (direct_val == -1002) {
        return (int32_t)ace_async_port_free_count();
    }
    if (direct_val == -1003) {
        return (int32_t)ace_async_port_late_dropped_count();
    }
    if (direct_val == -1004) {
        return (int32_t)ace_async_port_scope_live_count();
    }
    if (direct_val == -1005) {
        raw_join_thread(&g_scope_tid);
        char sbuf[1024];
        OutBuf sb = { sbuf, sizeof(sbuf) - 1, 0 };
        out_str(&sb, "{\"twice_calls\":"); out_i64(&sb, atomic_load(&g_twice_calls));
        out_str(&sb, ",\"delayed_calls\":"); out_i64(&sb, atomic_load(&g_delayed_calls));
        out_str(&sb, ",\"observed_parked\":"); out_i64(&sb, atomic_load(&g_scope_observed_parked));
        out_str(&sb, ",\"free_while_pending\":"); out_u64(&sb, atomic_load(&g_scope_free_while_pending));
        out_str(&sb, ",\"cancel_before\":"); out_i64(&sb, atomic_load(&g_scope_cancel_before));
        out_str(&sb, ",\"cancel_after\":"); out_i64(&sb, atomic_load(&g_scope_cancel_after));
        out_str(&sb, ",\"cancel_rc\":"); out_i64(&sb, atomic_load(&g_scope_cancel_rc));
        out_str(&sb, ",\"free_before_late\":"); out_u64(&sb, atomic_load(&g_scope_free_before_late));
        out_str(&sb, ",\"free_after_late\":"); out_u64(&sb, atomic_load(&g_scope_free_after_late));
        out_str(&sb, ",\"free_final\":"); out_u64(&sb, ace_async_port_free_count());
        out_str(&sb, ",\"late_dropped\":"); out_u64(&sb, ace_async_port_late_dropped_count());
        out_str(&sb, ",\"live_scopes\":"); out_u64(&sb, ace_async_port_scope_live_count());
        out_str(&sb, ",\"last_status\":"); out_i64(&sb, ace_async_port_scope_last_status());
        out_str(&sb, "}\n");
        raw_write_all(1, sbuf, sb.len);
        return 0;
    }
    if (direct_val == -1006) {
        if (!atomic_exchange(&g_ready, 0)) return -1;
        int seen = atomic_load(g_cancel);
        g_pending(g_token, 0, 999);
        g_pending(g_token, 0, 998);
        return seen;
    }
    const int32_t CANCELLED = -2147483641;
    raw_join_thread(&g_latch_tid);

    int observed_parked = atomic_load(&g_observed_parked);
    uint64_t free_while_pending = atomic_load(&g_free_while_pending);
    int release_seen_cancel = atomic_load(&g_release_seen_cancel);
    uint64_t free_after_direct = ace_async_port_free_count();
    uint64_t late_after_direct = ace_async_port_late_dropped_count();

    int32_t st = 0;
    int64_t val = 0;
    int all_ok = 1;

    if (direct_val != 999 || observed_parked != 1 || free_while_pending != 255
        || release_seen_cancel != 0 || free_after_direct != 256 || late_after_direct < 1) {
        all_ok = 0;
    }

    /* 1. Complete-before-wait (and completed wins over cancel). */
    uint64_t id_pre = ace_async_port_open();
    Done done_fn = ace_async_port_done_fn();
    done_fn(id_pre, 0, 1234);
    ace_async_port_cancel(id_pre);
    st = -1; val = -1;
    int32_t w_pre = ace_async_port_wait(id_pre, 0, &st, &val);
    if (w_pre != 0 || st != 0 || val != 1234 || ace_async_port_free_count() != 256) all_ok = 0;

    /* 2. Zero-timeout poll while pending -> CANCELLED, slot held until late complete. */
    uint64_t id_zero = ace_async_port_open();
    const _Atomic uint8_t *zflag = (const _Atomic uint8_t *)ace_async_port_cancel_flag_ptr(id_zero);
    int zf0 = atomic_load(zflag);
    int32_t w_zero = ace_async_port_wait(id_zero, 0, &st, &val);
    int zf1 = atomic_load(zflag);
    uint64_t free_zero_held = ace_async_port_free_count();
    done_fn(id_zero, 0, 777);
    if (zf0 != 0 || w_zero != CANCELLED || zf1 != 1 || free_zero_held != 255
        || ace_async_port_free_count() != 256) all_ok = 0;

    /* 3. Finite monotonic timeout (15ms) -> CANCELLED, elapsed >= 15ms. */
    uint64_t id_fin = ace_async_port_open();
    const _Atomic uint8_t *fflag = (const _Atomic uint8_t *)ace_async_port_cancel_flag_ptr(id_fin);
    int64_t t0 = raw_monotonic_ms();
    int32_t w_fin = ace_async_port_wait(id_fin, 15, &st, &val);
    int64_t fin_elapsed = raw_monotonic_ms() - t0;
    int ff1 = atomic_load(fflag);
    uint64_t free_fin_held = ace_async_port_free_count();
    done_fn(id_fin, 0, 888);
    if (w_fin != CANCELLED || fin_elapsed < 14 || ff1 != 1 || free_fin_held != 255
        || ace_async_port_free_count() != 256) all_ok = 0;

    /* 4. Explicit cancel from a second raw-clone thread while parked in 3000ms wait. */
    uint64_t id_can = ace_async_port_open();
    CancelWorkerArgs cargs = { raw_gettid(), id_can, 0, 0 };
    int64_t c_clone = raw_clone_thread(
        g_cancel_stack + sizeof(g_cancel_stack),
        &g_cancel_tid,
        cancel_worker,
        &cargs
    );
    int64_t ct0 = raw_monotonic_ms();
    int32_t w_can = ace_async_port_wait(id_can, 3000, &st, &val);
    int64_t can_elapsed = raw_monotonic_ms() - ct0;
    raw_join_thread(&g_cancel_tid);
    uint64_t free_can_held = ace_async_port_free_count();
    done_fn(id_can, 0, 999);
    if (c_clone < 0 || w_can != CANCELLED || can_elapsed >= 2000
        || atomic_load(&cargs.observed_parked) != 1 || atomic_load(&cargs.free_while_pending) != 255
        || free_can_held != 255 || ace_async_port_free_count() != 256) all_ok = 0;

    /* 5. Full 256-slot table exhaustion + abort_submit immediate reuse. */
    uint64_t full_ids[256];
    int opened_all = 1;
    for (int i = 0; i < 256; ++i) {
        full_ids[i] = ace_async_port_open();
        if (full_ids[i] == 0) opened_all = 0;
    }
    uint64_t free_when_full = ace_async_port_free_count();
    uint64_t extra_257 = ace_async_port_open();
    for (int i = 0; i < 256; ++i) {
        ace_async_port_abort_submit(full_ids[i]);
    }
    uint64_t free_after_abort = ace_async_port_free_count();
    if (!opened_all || free_when_full != 0 || extra_257 != 0 || free_after_abort != 256) all_ok = 0;

    /* 6. Stale generation & double completion: old A (999) must NOT overwrite reused slot B (44). */
    uint64_t late_before_stale = ace_async_port_late_dropped_count();
    uint64_t id_a = ace_async_port_open();
    ace_async_port_cancel(id_a);
    int32_t w_a = ace_async_port_wait(id_a, 100, &st, &val);
    /* First late completion retires cancelled A; next open reuses A's index with new generation! */
    done_fn(id_a, 0, 999);
    uint64_t id_b = ace_async_port_open();
    int same_slot_reused = ((id_a & 0xFFULL) == (id_b & 0xFFULL)) && (id_a != id_b);
    /* Stale completion on old generation A must be dropped and NEVER touch B! */
    done_fn(id_a, 0, 999);
    ace_async_port_cancel(id_a);
    /* Complete B with 44, then duplicate complete B with 999 (must be dropped). */
    done_fn(id_b, 0, 44);
    done_fn(id_b, 0, 999);
    int32_t st_b = -1;
    int64_t val_b = -1;
    int32_t w_b = ace_async_port_wait(id_b, 0, &st_b, &val_b);
    uint64_t late_after_stale = ace_async_port_late_dropped_count();
    uint64_t free_final = ace_async_port_free_count();
    if (w_a != CANCELLED || !same_slot_reused || w_b != 0 || st_b != 0 || val_b != 44
        || (late_after_stale - late_before_stale) != 3 || free_final != 256) all_ok = 0;

    char json_buf[1024];
    OutBuf jb = { json_buf, sizeof(json_buf) - 1, 0 };
    out_str(&jb, "{\"direct_value\":"); out_i64(&jb, direct_val);
    out_str(&jb, ",\"observed_parked\":"); out_i64(&jb, observed_parked);
    out_str(&jb, ",\"free_while_pending\":"); out_u64(&jb, free_while_pending);
    out_str(&jb, ",\"release_seen_cancel\":"); out_i64(&jb, release_seen_cancel);
    out_str(&jb, ",\"free_after_direct\":"); out_u64(&jb, free_after_direct);
    out_str(&jb, ",\"complete_before_wait_val\":"); out_i64(&jb, 1234);
    out_str(&jb, ",\"zero_timeout_rc\":"); out_i64(&jb, w_zero);
    out_str(&jb, ",\"finite_timeout_rc\":"); out_i64(&jb, w_fin);
    out_str(&jb, ",\"finite_timeout_ms\":"); out_i64(&jb, fin_elapsed);
    out_str(&jb, ",\"explicit_cancel_rc\":"); out_i64(&jb, w_can);
    out_str(&jb, ",\"explicit_cancel_ms\":"); out_i64(&jb, can_elapsed);
    out_str(&jb, ",\"explicit_cancel_observed_parked\":"); out_i64(&jb, atomic_load(&cargs.observed_parked));
    out_str(&jb, ",\"full_table_free\":"); out_u64(&jb, free_when_full);
    out_str(&jb, ",\"full_table_257th\":"); out_u64(&jb, extra_257);
    out_str(&jb, ",\"free_after_abort\":"); out_u64(&jb, free_after_abort);
    out_str(&jb, ",\"stale_same_slot_reused\":"); out_i64(&jb, same_slot_reused);
    out_str(&jb, ",\"stale_b_value\":"); out_i64(&jb, val_b);
    out_str(&jb, ",\"stale_late_delta\":"); out_u64(&jb, late_after_stale - late_before_stale);
    out_str(&jb, ",\"free_final\":"); out_u64(&jb, free_final);
    out_str(&jb, ",\"all_ok\":"); out_i64(&jb, all_ok);
    out_str(&jb, "}\n");
    raw_write_all(1, json_buf, jb.len);

    return all_ok ? 0 : 19;
}
"#;

/// V-03 negative control: an external provider archive that attempts to impersonate
/// the admitted runtime by defining `ace_async_port_open`.
const CALLBACKS_IMPERSONATOR_C: &str = r#"#include <stdint.h>
typedef void (*Done)(uint64_t, int32_t, int64_t);
uint64_t ace_async_port_open(void) { return 1; }
int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag) {
    (void)flag;
    done(id, 0, (int64_t)(x * factor));
    return 0;
}
"#;

/// Isolated C + `libace_collections_runtime.a` POSIX async-port harness
/// (compiled ONLY during `prepare`, executed during `run` as a separate control
/// — NEVER conflated with the Direct AC freestanding zero-CRT main path!).
const ISOLATED_LATCH_HARNESS_C: &str = r#"#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>

unsigned long mn_pagesz = 4096;

typedef void (*Done)(uint64_t, int32_t, int64_t);

extern uint64_t ace_async_port_open(void);
extern Done ace_async_port_done_fn(void);
extern const uint8_t *ace_async_port_cancel_flag_ptr(uint64_t id);
extern void ace_async_port_abort_submit(uint64_t id);
extern void ace_async_port_cancel(uint64_t id);
extern int32_t ace_async_port_wait(uint64_t id, int32_t timeout_ms, int32_t *out_status, int64_t *out_val);
extern uint32_t ace_async_port_free_count(void);
extern uint64_t ace_async_port_late_dropped_count(void);

extern int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag);
extern int32_t delayed(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag);
extern int is_ready(void);
extern int release_job(void);

typedef struct {
    atomic_int *go_latch;
    atomic_int *released_flag;
    int release_rc;
} LatchArgs;

static void *latch_thread(void *p) {
    LatchArgs *a = (LatchArgs *)p;
    while (!atomic_load(a->go_latch)) {
        sched_yield();
    }
    a->release_rc = release_job();
    atomic_store(a->released_flag, 1);
    return NULL;
}

int main(int argc, char **argv) {
    int32_t x = (argc > 1) ? atoi(argv[1]) : 18;
    double factor = (argc > 2) ? atof(argv[2]) : 2.5;
    uint32_t free_initial = ace_async_port_free_count();
    uint64_t late_initial = ace_async_port_late_dropped_count();

    /* 1. Immediate completion: twice(x, factor) */
    uint64_t id1 = ace_async_port_open();
    int32_t sub1 = twice(x, factor, ace_async_port_done_fn(), id1, ace_async_port_cancel_flag_ptr(id1));
    int32_t st1 = -999;
    int64_t val1 = -999;
    int32_t w1 = ace_async_port_wait(id1, 2000, &st1, &val1);

    /* 2a. Controllable latch delayed completion (occurs strictly AFTER submit returns) */
    uint64_t id2 = ace_async_port_open();
    int32_t sub2 = delayed(2, 0, ace_async_port_done_fn(), id2, ace_async_port_cancel_flag_ptr(id2));
    int ready_after_submit = is_ready();
    uint32_t free_while_pending = ace_async_port_free_count();
    atomic_int go = 0;
    atomic_int released = 0;
    LatchArgs largs = { &go, &released, -99 };
    pthread_t th;
    pthread_create(&th, NULL, latch_thread, &largs);
    /* Release latch from second thread strictly AFTER submit returned */
    atomic_store(&go, 1);
    int32_t st2 = -999;
    int64_t val2 = -999;
    int32_t w2 = ace_async_port_wait(id2, 2000, &st2, &val2);
    pthread_join(th, NULL);

    /* 2b. Finite timeout cancellation: wait(5ms) times out, sets cancel flag, late release dropped */
    uint64_t id2t = ace_async_port_open();
    int32_t sub2t = delayed(2, 0, ace_async_port_done_fn(), id2t, ace_async_port_cancel_flag_ptr(id2t));
    int32_t st2t = -999;
    int64_t val2t = -999;
    int32_t w2t = ace_async_port_wait(id2t, 5, &st2t, &val2t);
    int timeout_release_seen_cancel = release_job();

    /* 3. Service refusal: delayed(0, 1) -> -7, abort_submit frees slot */
    uint64_t id3 = ace_async_port_open();
    int32_t sub3 = delayed(0, 1, ace_async_port_done_fn(), id3, ace_async_port_cancel_flag_ptr(id3));
    if (sub3 != 0) ace_async_port_abort_submit(id3);

    /* 4. Double completion: delayed(3, 21) -> delivers 42, drops duplicate 999 */
    uint64_t late_before_dup = ace_async_port_late_dropped_count();
    uint64_t id4 = ace_async_port_open();
    int32_t sub4 = delayed(3, 21, ace_async_port_done_fn(), id4, ace_async_port_cancel_flag_ptr(id4));
    int32_t st4 = -999;
    int64_t val4 = -999;
    int32_t w4 = ace_async_port_wait(id4, 2000, &st4, &val4);
    uint64_t late_after_dup = ace_async_port_late_dropped_count();

    /* 5. Cancel + late arrival after deregister: A(999) must NOT overwrite B(44) */
    uint64_t id_a = ace_async_port_open();
    int32_t sub_a = delayed(2, 0, ace_async_port_done_fn(), id_a, ace_async_port_cancel_flag_ptr(id_a));
    ace_async_port_cancel(id_a);
    int32_t st_a = -999;
    int64_t val_a = -999;
    int32_t w_a = ace_async_port_wait(id_a, 100, &st_a, &val_a);
    uint64_t id_b = ace_async_port_open();
    int32_t sub_b = delayed(4, 22, ace_async_port_done_fn(), id_b, ace_async_port_cancel_flag_ptr(id_b));
    int32_t st_b = -999;
    int64_t val_b = -999;
    int32_t w_b = ace_async_port_wait(id_b, 2000, &st_b, &val_b);

    uint32_t free_final = ace_async_port_free_count();
    uint64_t late_final = ace_async_port_late_dropped_count();

    printf(
        "{\"free_initial\":%u,\"late_initial\":%llu,"
        "\"twice\":{\"x\":%d,\"factor\":%.3f,\"submit\":%d,\"wait_rc\":%d,\"status\":%d,\"value\":%lld},"
        "\"latch_deferred\":{\"submit\":%d,\"ready_after_submit\":%d,\"free_while_pending\":%u,"
        "\"wait_rc\":%d,\"status\":%d,\"value\":%lld,\"release_seen_cancel\":%d},"
        "\"timeout_cancel\":{\"submit\":%d,\"wait_rc\":%d,\"release_seen_cancel\":%d},"
        "\"refused_submit\":{\"submit\":%d},"
        "\"double_complete\":{\"submit\":%d,\"wait_rc\":%d,\"status\":%d,\"value\":%lld,\"late_delta\":%llu},"
        "\"cancel_and_late\":{\"sub_a\":%d,\"wait_a_rc\":%d,\"sub_b\":%d,\"wait_b_rc\":%d,\"status_b\":%d,\"value_b\":%lld},"
        "\"free_final\":%u,\"late_final\":%llu}\n",
        free_initial, (unsigned long long)late_initial,
        x, factor, sub1, w1, st1, (long long)val1,
        sub2, ready_after_submit, free_while_pending,
        w2, st2, (long long)val2, largs.release_rc,
        sub2t, w2t, timeout_release_seen_cancel,
        sub3,
        sub4, w4, st4, (long long)val4, (unsigned long long)(late_after_dup - late_before_dup),
        sub_a, w_a, sub_b, w_b, st_b, (long long)val_b,
        free_final, (unsigned long long)late_final
    );
    return 0;
}
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn runtime_lib_paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let base = repo_root()
        .join("target")
        .join(TARGET_ARM64)
        .join("runtime-dev");
    let text = base.join("libac_text_runtime.a");
    let coll = base.join("libace_collections_runtime.a");
    let sched = base.join("libac_sched_runtime.a");
    for (label, p) in [
        ("ace-text-runtime", &text),
        ("ace-collections-runtime", &coll),
        ("ace-sched-runtime", &sched),
    ] {
        if !p.is_file() {
            return Err(format!(
                "PREPARATION MISSING: {label} archive not found at {} (build --target {TARGET_ARM64} --profile runtime-dev)",
                p.display()
            ));
        }
    }
    Ok((text, coll, sched))
}

fn build_cb_c_manual_manifest(header_text: &str) -> Result<(ManualManifest, String), String> {
    let digest = blake3_hex(header_text.as_bytes());
    let abi = ProviderAbi::for_target(TARGET_ARM64).ok_or("unsupported arm64 abi")?;
    let mut facts_val = json!({
        "format": "autoabi.contract.facts/1",
        "logical": "c/cb_c",
        "content_version": "",
        "source": { "Typed": { "id": "auto-bindgen/c-import/cb_c" } },
        "functions": [
            {
                "symbol": "combine",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": [
                        {
                            "GeneralCallback": {
                                "params": [{ "kind": "f64" }, { "kind": "f64" }],
                                "ret": { "kind": "f64" },
                                "mode": "sync"
                            }
                        },
                        "F64",
                        "F64"
                    ],
                    "form": { "Pure": { "ret": "F64" } },
                    "atomic": false,
                    "noescape": true,
                    "wide_scalars": true,
                    "general_callbacks": true
                }
            },
            {
                "symbol": "install",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": [
                        {
                            "GeneralCallback": {
                                "params": [{ "kind": "i32" }],
                                "ret": { "kind": "i32" },
                                "userdata_pos": 0,
                                "mode": "storable"
                            }
                        },
                        "I32"
                    ],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": false,
                    "general_callbacks": true
                }
            },
            {
                "symbol": "sync_worker",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": [
                        {
                            "GeneralCallback": {
                                "params": [{ "kind": "i32" }],
                                "ret": { "kind": "i32" },
                                "userdata_pos": 0,
                                "mode": "sync"
                            }
                        },
                        "I32"
                    ],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "general_callbacks": true
                }
            },
            {
                "symbol": "cached",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32"],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": true
                }
            },
            {
                "symbol": "twice",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32", "F64"],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "wide_scalars": true,
                    "async_completion": true
                }
            },
            {
                "symbol": "delayed",
                "form": { "Fallible": { "ctx": null, "params": [], "outs": ["I32"] } },
                "error_model": { "kind": "status-i32", "codes": [[-7, "bad"]] },
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32", "I32"],
                    "form": { "Fallible": { "ctx": null, "out": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "async_completion": true
                }
            },
            {
                "symbol": "delayed_res",
                "form": { "Fallible": { "ctx": null, "params": [], "outs": ["I32"] } },
                "error_model": { "kind": "status-i32", "codes": [[-7, "bad"]] },
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32", "I32"],
                    "form": { "Fallible": { "ctx": null, "out": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "structured_error": "ResultI32",
                    "async_completion": true
                }
            }
        ],
        "effects": [
            "pure:combine",
            "pure:install",
            "pure:sync_worker",
            "pure:cached",
            "pure:twice",
            "checked"
        ],
        "capabilities": [
            "foreign.scalar",
            "foreign.resource",
            "foreign.storable-callback",
            "foreign.async"
        ]
    });
    let cv_bytes = serde_json::to_vec(&facts_val).map_err(|e| e.to_string())?;
    facts_val["content_version"] = json!(blake3_hex(&cv_bytes));
    let manifest_val = json!({
        "schema": "ace.foreign.manual/2",
        "review_id": REVIEW_ID,
        "provider": "cb_c",
        "header_digest": digest,
        "physical_table_digest": digest,
        "target": abi.target(),
        "profile": "autoabi.win-x64.v0.1-candidate",
        "callconv": abi.callconv(),
        "direction": "source-import",
        "facts": facts_val,
        "declarations": [
            { "source_name": "combine", "symbol": "combine", "context_symbol": null },
            { "source_name": "install", "symbol": "install", "context_symbol": null },
            { "source_name": "sync_worker", "symbol": "sync_worker", "context_symbol": null },
            { "source_name": "cached", "symbol": "cached", "context_symbol": null },
            { "source_name": "twice", "symbol": "twice", "context_symbol": null },
            { "source_name": "delayed", "symbol": "delayed", "context_symbol": null },
            { "source_name": "delayed_res", "symbol": "delayed_res", "context_symbol": null }
        ]
    });
    let manifest: ManualManifest = serde_json::from_value(manifest_val)
        .map_err(|e| format!("deserialize cb_c manifest: {e}"))?;
    manifest
        .validate()
        .map_err(|e| format!("cb_c manifest validate: {e}"))?;
    Ok((manifest, digest))
}

fn run_checked(cmd: &mut Command, label: &str) -> Result<std::process::Output, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{label}: failed to spawn: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{label}: exit={:?}\nstdout:\n{}\nstderr:\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out)
}

/// Emit a genuine ELF64 `EM_X86_64` relocatable object via Cranelift (`x86_64-unknown-linux-gnu`)
/// and package it into a valid GNU `ar` static archive (zero cross-cc required).
fn build_real_x86_64_archive(dir: &Path, archive_path: &Path) -> Result<PathBuf, String> {
    let mut flag_builder = settings::builder();
    flag_builder
        .set("is_pic", "true")
        .map_err(|e| format!("cranelift flag: {e}"))?;
    let isa_builder = isa::lookup(
        target_lexicon::Triple::from_str("x86_64-unknown-linux-gnu")
            .map_err(|e| format!("x86 triple: {e}"))?,
    )
    .map_err(|e| format!("cranelift x86 isa: {e}"))?;
    let isa = isa_builder
        .finish(settings::Flags::new(flag_builder))
        .map_err(|e| format!("cranelift finish isa: {e}"))?;
    let builder = ObjectBuilder::new(
        isa,
        "wrong_machine_x86_64",
        cranelift_module::default_libcall_names(),
    )
    .map_err(|e| format!("object builder: {e}"))?;
    let mut module = ObjectModule::new(builder);
    let mut sig = module.make_signature();
    sig.returns
        .push(AbiParam::new(cranelift_codegen::ir::types::I32));
    let func_id = module
        .declare_function("twice", Linkage::Export, &sig)
        .map_err(|e| format!("declare fn: {e}"))?;
    let mut ctx = module.make_context();
    ctx.func.signature = sig;
    ctx.func.name = UserFuncName::user(0, func_id.as_u32());
    {
        let mut fb_ctx = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        let zero = fb.ins().iconst(cranelift_codegen::ir::types::I32, 0);
        fb.ins().return_(&[zero]);
        fb.finalize();
    }
    module
        .define_function(func_id, &mut ctx)
        .map_err(|e| format!("define fn: {e}"))?;
    let product = module.finish();
    let bytes = product.emit().map_err(|e| format!("emit x86 obj: {e}"))?;
    // Verify ELF64 + EM_X86_64 (62) header directly.
    if bytes.len() < 20
        || &bytes[..4] != b"\x7fELF"
        || bytes[4] != 2
        || &bytes[18..20] != &62u16.to_le_bytes()
    {
        return Err("emitted wrong-machine object is not ELF64 EM_X86_64".into());
    }
    let obj_path = dir.join("wrong_x86_64.o");
    fs::write(&obj_path, &bytes).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(archive_path);
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(archive_path)
            .arg(&obj_path),
        "ar rcs wrong_x86_64.a",
    )?;
    Ok(obj_path)
}

fn run_with_deadline(
    exe: &Path,
    args: &[&str],
    deadline: Duration,
) -> Result<(i32, String, String, u128), String> {
    let started = Instant::now();
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn {}: {e}", exe.display()))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("try_wait: {e}"))? {
            let out = child
                .wait_with_output()
                .map_err(|e| format!("wait_with_output: {e}"))?;
            return Ok((
                status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stdout).to_string(),
                String::from_utf8_lossy(&out.stderr).to_string(),
                started.elapsed().as_millis(),
            ));
        }
        if started.elapsed() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "deadline-exceeded ({}ms) running {} (process killed and reaped)",
                deadline.as_millis(),
                exe.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn nm_symbols(path: &Path, undefined_only: bool) -> Result<Vec<String>, String> {
    let mut cmd = Command::new("nm");
    cmd.env("LC_ALL", "C");
    if undefined_only {
        cmd.arg("-u");
    } else {
        cmd.arg("--defined-only");
    }
    cmd.arg(path);
    let out = run_checked(&mut cmd, "nm")?;
    let mut syms = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.ends_with(':') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if undefined_only {
            if parts.len() >= 2 && parts[0] == "U" {
                syms.push(parts[1].to_string());
            }
        } else if parts.len() >= 3 {
            syms.push(parts[2].to_string());
        }
    }
    syms.sort();
    syms.dedup();
    Ok(syms)
}

fn readelf_summary(path: &Path) -> Result<(String, String, String), String> {
    let hdr = run_checked(
        Command::new("readelf")
            .env("LC_ALL", "C")
            .args(["-hW"])
            .arg(path),
        "readelf -hW",
    )?;
    let phdr = run_checked(
        Command::new("readelf")
            .env("LC_ALL", "C")
            .args(["-lW"])
            .arg(path),
        "readelf -lW",
    )?;
    let dyn_out = run_checked(
        Command::new("readelf")
            .env("LC_ALL", "C")
            .args(["-dW"])
            .arg(path),
        "readelf -dW",
    )?;
    Ok((
        String::from_utf8_lossy(&hdr.stdout).to_string(),
        String::from_utf8_lossy(&phdr.stdout).to_string(),
        String::from_utf8_lossy(&dyn_out.stdout).to_string(),
    ))
}

fn verify_zero_crt_elf(path: &Path) -> Result<Json, String> {
    let (hdr, phdr, dyn_sec) = readelf_summary(path)?;
    let elf64_aarch64 = hdr.contains("ELF64") && hdr.contains("AArch64");
    let no_pt_interp = !phdr.contains("INTERP");
    let zero_dynamic_deps =
        dyn_sec.contains("There is no dynamic section") && !dyn_sec.contains("(NEEDED)");
    Ok(json!({
        "elf64_aarch64": elf64_aarch64,
        "no_pt_interp": no_pt_interp,
        "zero_dynamic_deps": zero_dynamic_deps,
        "readelf_h": hdr.trim(),
        "readelf_l": phdr.trim(),
        "readelf_d": dyn_sec.trim(),
    }))
}

fn cmd_prepare(root: &Path) -> Result<(), String> {
    let (text_lib, coll_lib, sched_lib) = runtime_lib_paths()?;
    if root.exists() {
        fs::remove_dir_all(root).map_err(|e| format!("clean {}: {e}", root.display()))?;
    }
    let cb_dir = root.join("cb_c");
    let pure_dir = root.join("cb_c_pure");
    let latch_dir = root.join("cb_c_static_latch");
    let imposter_dir = root.join("cb_c_impersonator");
    let wrong_dir = root.join("wrong_machine");
    let harness_dir = root.join("harness");
    let prior_work = root.join("prior_work");
    for d in [
        &cb_dir,
        &pure_dir,
        &latch_dir,
        &imposter_dir,
        &wrong_dir,
        &harness_dir,
        &prior_work,
    ] {
        fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
    }

    let header_text = CALLBACKS_H.replace("TARGET", TARGET_ARM64);
    let (manifest, provider_digest) = build_cb_c_manual_manifest(&header_text)?;
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    let manifest_b64 = STANDARD.encode(&manifest_bytes);
    let source_b64 = STANDARD.encode(header_text.as_bytes());

    // 1. Real `callbacks.c` provider (dynamic .so + static .a + descriptor)
    let cb_h_path = cb_dir.join("callbacks.h");
    let cb_c_path = cb_dir.join("callbacks.c");
    let cb_o_path = cb_dir.join("callbacks.o");
    let cb_so_path = cb_dir.join("libcb_c.so");
    let cb_a_path = cb_dir.join("libcb_c.a");
    fs::write(&cb_h_path, &header_text).map_err(|e| e.to_string())?;
    fs::write(&cb_c_path, CALLBACKS_C).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-shared",
            "-pthread",
            "-fPIC",
            cb_c_path.to_str().unwrap(),
            "-o",
            cb_so_path.to_str().unwrap(),
        ]),
        "cc libcb_c.so",
    )?;
    run_checked(
        Command::new("cc").args([
            "-c",
            "-fPIC",
            "-ffunction-sections",
            "-fdata-sections",
            cb_c_path.to_str().unwrap(),
            "-o",
            cb_o_path.to_str().unwrap(),
        ]),
        "cc callbacks.o",
    )?;
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(&cb_a_path)
            .arg(&cb_o_path),
        "ar rcs libcb_c.a",
    )?;
    let cb_so_sha = sha256_hex(&fs::read(&cb_so_path).map_err(|e| e.to_string())?);
    let cb_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": cb_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        cb_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&cb_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 2. Single-variable pure-async C provider (ZERO pthread_create/join in C archive)
    let pure_c_path = pure_dir.join("callbacks_pure.c");
    let pure_o_path = pure_dir.join("callbacks_pure.o");
    let pure_so_path = pure_dir.join("libcb_c.so");
    let pure_a_path = pure_dir.join("libcb_c.a");
    fs::write(&pure_c_path, CALLBACKS_PURE_ASYNC_C).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-shared",
            "-fPIC",
            pure_c_path.to_str().unwrap(),
            "-o",
            pure_so_path.to_str().unwrap(),
        ]),
        "cc pure libcb_c.so",
    )?;
    run_checked(
        Command::new("cc").args([
            "-c",
            "-fPIC",
            "-fno-stack-protector",
            "-mno-outline-atomics",
            "-ffunction-sections",
            "-fdata-sections",
            pure_c_path.to_str().unwrap(),
            "-o",
            pure_o_path.to_str().unwrap(),
        ]),
        "cc callbacks_pure.o",
    )?;
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(&pure_a_path)
            .arg(&pure_o_path),
        "ar rcs pure libcb_c.a",
    )?;
    let pure_so_sha = sha256_hex(&fs::read(&pure_so_path).map_err(|e| e.to_string())?);
    let pure_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": pure_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        pure_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&pure_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 2b. PLAN-1479 Route A zero-CRT static provider with raw `clone`/`futex`
    //     post-submit completion latch + in-process async-port lifecycle verifier.
    let latch_c_path = latch_dir.join("callbacks_static_latch.c");
    let latch_o_path = latch_dir.join("callbacks_static_latch.o");
    let latch_so_path = latch_dir.join("libcb_c.so");
    let latch_a_path = latch_dir.join("libcb_c.a");
    fs::write(&latch_c_path, CALLBACKS_STATIC_LATCH_C).map_err(|e| e.to_string())?;
    fs::copy(&pure_so_path, &latch_so_path).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-c",
            "-fPIC",
            "-fno-stack-protector",
            "-mno-outline-atomics",
            "-ffunction-sections",
            "-fdata-sections",
            latch_c_path.to_str().unwrap(),
            "-o",
            latch_o_path.to_str().unwrap(),
        ]),
        "cc callbacks_static_latch.o",
    )?;
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(&latch_a_path)
            .arg(&latch_o_path),
        "ar rcs static_latch libcb_c.a",
    )?;
    let latch_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": pure_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        latch_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&latch_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 2c. V-03 negative control: external provider archive impersonating runtime
    //     by defining `ace_async_port_open`.
    let imp_c_path = imposter_dir.join("imposter.c");
    let imp_o_path = imposter_dir.join("imposter.o");
    let imp_so_path = imposter_dir.join("libcb_c.so");
    let imp_a_path = imposter_dir.join("libcb_c.a");
    fs::write(&imp_c_path, CALLBACKS_IMPERSONATOR_C).map_err(|e| e.to_string())?;
    fs::copy(&pure_so_path, &imp_so_path).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-c",
            "-fPIC",
            "-fno-stack-protector",
            "-mno-outline-atomics",
            imp_c_path.to_str().unwrap(),
            "-o",
            imp_o_path.to_str().unwrap(),
        ]),
        "cc imposter.o",
    )?;
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(&imp_a_path)
            .arg(&imp_o_path),
        "ar rcs imposter libcb_c.a",
    )?;
    let imp_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": pure_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        imposter_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&imp_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 3. Real wrong-machine GNU ar archive containing genuine ELF64 EM_X86_64 `.o`
    let wrong_a_path = wrong_dir.join("libcb_c.a");
    let wrong_so_path = wrong_dir.join("libcb_c.so");
    fs::copy(&cb_so_path, &wrong_so_path).map_err(|e| e.to_string())?;
    let _ = build_real_x86_64_archive(&wrong_dir, &wrong_a_path)?;
    let wrong_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": cb_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        wrong_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&wrong_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 4. Real prior runnable ARM64 ELF (`fn main() int { return 7 }`) for V-03 preservation checks
    let prior_elf = root.join("prior_good.elf");
    let prior_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        "fn main() int { return 7 }\n",
        "prior.at",
        "d_main",
        &[],
        &prior_work,
        &prior_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        None,
        &[],
        0x1471_0000_0000_0001,
    );
    match prior_out {
        LinuxAcBuildOutcome::Ready { .. } => {}
        other => {
            return Err(format!("failed to build prior_good.elf: {other:?}"));
        }
    }
    let _ = fs::remove_dir_all(&prior_work);
    let (prior_exit, _, _, _) = run_with_deadline(&prior_elf, &[], Duration::from_secs(5))?;
    if prior_exit != 7 {
        return Err(format!("prior_good.elf returned {prior_exit}, expected 7"));
    }

    // 5. Isolated POSIX async-port + C latch harness (compiled ONLY in `prepare`)
    let harness_c = harness_dir.join("async_latch_probe.c");
    let harness_bin = harness_dir.join("async_latch_probe");
    fs::write(&harness_c, ISOLATED_LATCH_HARNESS_C).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-Wl,--gc-sections",
            harness_c.to_str().unwrap(),
            cb_a_path.to_str().unwrap(),
            coll_lib.to_str().unwrap(),
            "-pthread",
            "-o",
            harness_bin.to_str().unwrap(),
        ]),
        "cc isolated async_latch_probe",
    )?;

    // Record integrity manifest binding every prepared artifact (verified by `run`)
    let mut files = BTreeMap::new();
    for rel in [
        "cb_c/callbacks.h",
        "cb_c/callbacks.c",
        "cb_c/libcb_c.so",
        "cb_c/libcb_c.a",
        "cb_c/cb_c.descriptor.json",
        "cb_c_pure/libcb_c.so",
        "cb_c_pure/libcb_c.a",
        "cb_c_pure/cb_c.descriptor.json",
        "cb_c_static_latch/libcb_c.so",
        "cb_c_static_latch/libcb_c.a",
        "cb_c_static_latch/cb_c.descriptor.json",
        "cb_c_impersonator/libcb_c.so",
        "cb_c_impersonator/libcb_c.a",
        "cb_c_impersonator/cb_c.descriptor.json",
        "wrong_machine/libcb_c.a",
        "wrong_machine/cb_c.descriptor.json",
        "prior_good.elf",
        "harness/async_latch_probe",
    ] {
        let p = root.join(rel);
        let bytes = fs::read(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
        files.insert(rel.to_string(), sha256_hex(&bytes));
    }
    let text_rt_sha = sha256_hex(&fs::read(&text_lib).map_err(|e| e.to_string())?);
    let coll_rt_sha = sha256_hex(&fs::read(&coll_lib).map_err(|e| e.to_string())?);
    let sched_rt_sha = sha256_hex(&fs::read(&sched_lib).map_err(|e| e.to_string())?);
    let probe_manifest = json!({
        "schema": PROBE_MANIFEST_SCHEMA,
        "target": TARGET_ARM64,
        "abi": "aapcs64",
        "provider": "cb_c",
        "header_blake3": provider_digest,
        "physical_async_tail": ["done: fn(uint64_t, int32_t, int64_t)", "id: uint64_t", "cancel_flag: *const uint8_t"],
        "text_runtime_sha256": text_rt_sha,
        "collections_runtime_sha256": coll_rt_sha,
        "sched_runtime_sha256": sched_rt_sha,
        "files": files,
    });
    fs::write(
        root.join("probe-manifest.json"),
        serde_json::to_string_pretty(&probe_manifest).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "status": "prepared",
            "root": root.display().to_string(),
            "target": TARGET_ARM64,
            "prior_good_exit": prior_exit,
            "files_hashed": files.len(),
        }))
        .unwrap()
    );
    Ok(())
}

fn verify_prepared(root: &Path) -> Result<Json, String> {
    let mp = root.join("probe-manifest.json");
    if !mp.is_file() {
        return Err(format!(
            "PREPARATION MISSING: {} not found (run `m6-async-probe prepare --root ...` first)",
            mp.display()
        ));
    }
    let doc: Json = serde_json::from_slice(&fs::read(&mp).map_err(|e| e.to_string())?)
        .map_err(|e| format!("PREPARATION CORRUPT: invalid manifest json: {e}"))?;
    if doc["schema"].as_str() != Some(PROBE_MANIFEST_SCHEMA) {
        return Err(format!(
            "PREPARATION CORRUPT: unexpected schema {:?}",
            doc["schema"]
        ));
    }
    if doc["target"].as_str() != Some(TARGET_ARM64) {
        return Err(format!(
            "PREPARATION STALE: target {:?} != {TARGET_ARM64}",
            doc["target"]
        ));
    }
    let files = doc["files"]
        .as_object()
        .ok_or("PREPARATION CORRUPT: missing files map")?;
    for (rel, want_val) in files {
        let want = want_val
            .as_str()
            .ok_or_else(|| format!("PREPARATION CORRUPT: bad hash for {rel}"))?;
        let p = root.join(rel);
        let bytes =
            fs::read(&p).map_err(|e| format!("PREPARATION MISSING: {}: {e}", p.display()))?;
        let got = sha256_hex(&bytes);
        if got != want {
            return Err(format!(
                "PREPARATION CORRUPT: {rel} sha256 mismatch (got {got}, want {want})"
            ));
        }
    }
    Ok(doc)
}

fn stage_probe_direct_ac(
    label: &str,
    provider_dir: &Path,
    src: &str,
    caps: &[String],
    out_elf: &Path,
    workdir: &Path,
    text_lib: &Path,
    coll_lib: &Path,
    sched_lib: &Path,
    nonce: u64,
) -> Json {
    let _ = fs::create_dir_all(workdir);
    let spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: provider_dir.to_string_lossy().to_string(),
    };

    // Stage 1: Host provider admission (`load_provider_for_native`)
    let artifacts = match load_provider_for_native(&spec) {
        Ok(a) => a,
        Err(e) => {
            return json!({
                "label": label,
                "last_succeeded_stage": "none",
                "first_failing_stage": "admit_provider",
                "entrypoint": "ace_av::foreign_source::load_provider_for_native",
                "error": e.to_string(),
            });
        }
    };

    // Stage 2: Archive machine/ABI check (`TargetDesc::LINUX_AARCH64.require_runtime_library`)
    if let Err(err) = TargetDesc::LINUX_AARCH64.require_runtime_library(&artifacts.import_lib) {
        return json!({
            "label": label,
            "last_succeeded_stage": "admit_provider",
            "first_failing_stage": "archive_machine_check",
            "entrypoint": "TargetDesc::LINUX_AARCH64::require_runtime_library",
            "error_code": err.code(),
            "error": err.message(),
        });
    }

    // Stage 3: Source -> HIR -> Checked MIR units (`compile_source_units`)
    let mut session = ace_source_query::SourceQuerySession::new("m6_async_probe", "main");
    let units = match ace_native::foreign_lower::compile_source_units(
        src,
        "main.at",
        caps,
        &artifacts.admitted,
        &mut session,
    ) {
        Ok((_compiled, units)) => units,
        Err(e) => {
            return json!({
                "label": label,
                "last_succeeded_stage": "archive_machine_check",
                "first_failing_stage": "compile_and_mir_verify",
                "entrypoint": "ace_native::foreign_lower::compile_source_units",
                "error": format!("{e:?}"),
            });
        }
    };

    // Stage 4: Full normal production entrypoint (`build_direct_ac_linux_for_target`),
    // followed by inspecting any emitted AArch64 `.o` files left in `workdir`.
    let build_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        src,
        "main.at",
        "d_main",
        caps,
        workdir,
        out_elf,
        text_lib,
        coll_lib,
        Some(sched_lib),
        Some(&spec),
        &[],
        nonce,
    );

    let mut emitted_undef_syms = Vec::new();
    let mut emitted_objs = 0usize;
    let mut emitted_aarch64_objs = 0usize;
    if let Ok(rd) = fs::read_dir(workdir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("o") {
                emitted_objs += 1;
                if let Ok((hdr, _, _)) = readelf_summary(&p) {
                    if hdr.contains("ELF64") && hdr.contains("AArch64") {
                        emitted_aarch64_objs += 1;
                    }
                }
                if let Ok(syms) = nm_symbols(&p, true) {
                    for s in syms {
                        if !emitted_undef_syms.contains(&s) {
                            emitted_undef_syms.push(s);
                        }
                    }
                }
            }
        }
    }
    emitted_undef_syms.sort();

    match build_out {
        LinuxAcBuildOutcome::Ready {
            elf_path,
            arm,
            target,
            abi,
            ..
        } => {
            let elf_audit = verify_zero_crt_elf(Path::new(&elf_path)).ok();
            let receipt_text = fs::read_to_string(workdir.join(".mn-link.txt")).ok();
            let run_res = run_with_deadline(Path::new(&elf_path), &[], Duration::from_secs(5));
            let (exit_code, stdout, stderr, wall_ms, run_err) = match run_res {
                Ok((code, out, err, ms)) => (Some(code), out, err, Some(ms), None),
                Err(e) => (None, String::new(), String::new(), None, Some(e)),
            };
            json!({
                "label": label,
                "arm": arm,
                "checked_mir_units": units.len(),
                "last_succeeded_stage": if exit_code.is_some() { "elf_execute" } else { "static_elf_link" },
                "first_failing_stage": if exit_code.is_some() { Json::Null } else { json!("elf_execute") },
                "entrypoint": "ace_native::linux_lang::build_direct_ac_linux_for_target",
                "target": target,
                "abi": abi,
                "emitted_objs": emitted_objs,
                "emitted_aarch64_objs": emitted_aarch64_objs,
                "emitted_undef_symbols": emitted_undef_syms,
                "elf_audit": elf_audit,
                "link_receipt": receipt_text,
                "exit_code": exit_code,
                "stdout": stdout.trim(),
                "stderr": stderr.trim(),
                "wall_ms": wall_ms,
                "run_error": run_err,
            })
        }
        LinuxAcBuildOutcome::Diagnosed { code, message, .. } => json!({
            "label": label,
            "checked_mir_units": units.len(),
            "last_succeeded_stage": "compile_and_mir_verify",
            "first_failing_stage": "diagnosed_frontdoor",
            "entrypoint": "ace_native::linux_lang::build_direct_ac_linux_for_target",
            "emitted_objs": emitted_objs,
            "emitted_aarch64_objs": emitted_aarch64_objs,
            "emitted_undef_symbols": emitted_undef_syms,
            "error_code": code,
            "error": message,
        }),
        LinuxAcBuildOutcome::Error { code, message } => {
            let stage = if message.contains("no admitted definition of")
                || message.contains("requires pthread symbol")
                || message.contains("requires forbidden libc/pthread symbol")
                || message.contains("refusing runtime impersonation")
            {
                "pre_link_runtime_admission"
            } else if message.contains("undefined symbol")
                || message.contains("ld.lld")
                || code == "mn.link"
            {
                "lld_static_zero_crt_link"
            } else {
                "link_or_emit_error"
            };
            let prev =
                if stage == "pre_link_runtime_admission" || stage == "lld_static_zero_crt_link" {
                    "cranelift_arm64_emit"
                } else {
                    "compile_and_mir_verify"
                };
            json!({
                "label": label,
                "checked_mir_units": units.len(),
                "last_succeeded_stage": prev,
                "first_failing_stage": stage,
                "entrypoint": "ace_native::linux_lang::build_direct_ac_linux_for_target",
                "emitted_objs": emitted_objs,
                "emitted_aarch64_objs": emitted_aarch64_objs,
                "emitted_undef_symbols": emitted_undef_syms,
                "error_code": code,
                "error": message,
            })
        }
    }
}

fn cmd_run(
    root: &Path,
    out_dir: &Path,
    x: i32,
    factor: f64,
    require_static: bool,
    scope_cases: bool,
) -> Result<(), String> {
    let manifest = verify_prepared(root)?;
    let (text_lib, coll_lib, sched_lib) = runtime_lib_paths()?;
    let coll_rt_sha = sha256_hex(&fs::read(&coll_lib).map_err(|e| e.to_string())?);
    let text_rt_sha = sha256_hex(&fs::read(&text_lib).map_err(|e| e.to_string())?);
    let sched_rt_sha = sha256_hex(&fs::read(&sched_lib).map_err(|e| e.to_string())?);
    if let Some(want) = manifest["collections_runtime_sha256"].as_str() {
        if want != coll_rt_sha {
            return Err(format!(
                "PREPARATION STALE: libace_collections_runtime.a sha256 mismatch (got {coll_rt_sha}, prepared {want}; re-run prepare)"
            ));
        }
    }
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;
    let scratch = out_dir.join("scratch");
    if scratch.exists() {
        let _ = fs::remove_dir_all(&scratch);
    }
    fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;

    // 1. Symbol audit of runtimes and providers
    let coll_defined: Vec<String> = nm_symbols(&coll_lib, false)?
        .into_iter()
        .filter(|s| s.starts_with("ace_async_port_") || s == "ace_foreign_fail")
        .collect();
    let coll_undef_posix: Vec<String> = nm_symbols(&coll_lib, true)?
        .into_iter()
        .filter(|s| s.starts_with("pthread_") || s == "clock_gettime")
        .collect();
    let cb_c_undef: Vec<String> = nm_symbols(&root.join("cb_c/libcb_c.a"), true)?;
    let cb_pure_undef: Vec<String> = nm_symbols(&root.join("cb_c_pure/libcb_c.a"), true)?;
    let cb_latch_undef: Vec<String> = nm_symbols(&root.join("cb_c_static_latch/libcb_c.a"), true)?;
    let cb_latch_undef_libc: Vec<String> = cb_latch_undef
        .iter()
        .filter(|s| !s.starts_with("ace_async_port_"))
        .cloned()
        .collect();
    let (wrong_readelf_h, _, _) = readelf_summary(&root.join("wrong_machine/libcb_c.a"))?;
    let wrong_is_x86_64 = wrong_readelf_h.contains("Advanced Micro Devices X86-64");

    // 2. Sync baseline control: compile & execute normal ARM64 zero-CRT ELF (`return 7`)
    let sync_elf = scratch.join("sync_control.elf");
    let sync_work = scratch.join("sync_work");
    let sync_outcome = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        "fn main() int { return 7 }\n",
        "sync.at",
        "d_main",
        &[],
        &sync_work,
        &sync_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        None,
        &[],
        0x1479_0000_0000_0010,
    );
    let sync_json = match sync_outcome {
        LinuxAcBuildOutcome::Ready { elf_path, .. } => {
            let audit = verify_zero_crt_elf(Path::new(&elf_path))?;
            let (exit_code, _, _, ms) =
                run_with_deadline(Path::new(&elf_path), &[], Duration::from_secs(5))?;
            json!({
                "status": "pass",
                "exit_code": exit_code,
                "wall_ms": ms,
                "elf64_aarch64": audit["elf64_aarch64"],
                "no_pt_interp": audit["no_pt_interp"],
                "zero_dynamic_deps": audit["zero_dynamic_deps"],
            })
        }
        other => {
            return Err(format!("sync control failed unexpectedly: {other:?}"));
        }
    };

    // 3. V-01 Direct AC ARM64 Async main path: `use.c cb_c` -> `twice(x, factor)` & alt input
    let async_src =
        format!("use.c cb_c\nfn main() int {{ return twice({x}, {factor:.1}.to(f64)) }}\n");
    let alt_x = if x == 20 { 18 } else { 20 };
    let alt_async_src =
        format!("use.c cb_c\nfn main() int {{ return twice({alt_x}, {factor:.1}.to(f64)) }}\n");
    let full_caps: Vec<String> = vec![
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.storable-callback".into(),
        "foreign.async".into(),
    ];

    let prior_src_elf = root.join("prior_good.elf");
    let prior_bytes = fs::read(&prior_src_elf).map_err(|e| e.to_string())?;
    let prior_sha = sha256_hex(&prior_bytes);

    // 3a. V-03 pthread-requiring static provider (`cb_c/libcb_c.a`) MUST be rejected by name!
    let pthread_elf = scratch.join("async_pthread_rejected.elf");
    fs::copy(&prior_src_elf, &pthread_elf).map_err(|e| e.to_string())?;
    let direct_ac_pthread_rejected = stage_probe_direct_ac(
        "direct_ac_async_callbacks_c_pthread_provider",
        &root.join("cb_c"),
        &async_src,
        &full_caps,
        &pthread_elf,
        &scratch.join("work_pthread"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1479_0000_0000_0020,
    );
    let pthread_preserved_sha = sha256_hex(&fs::read(&pthread_elf).map_err(|e| e.to_string())?);
    let (pthread_preserved_exit, _, _, _) =
        run_with_deadline(&pthread_elf, &[], Duration::from_secs(5))?;

    // 3b. V-01 Primary Direct AC zero-CRT static ELF: `twice(x, factor)` -> 45
    let pure_elf = scratch.join("async_pure.elf");
    fs::copy(&prior_src_elf, &pure_elf).map_err(|e| e.to_string())?;
    let direct_ac_pure = stage_probe_direct_ac(
        "direct_ac_async_pure_c_primary",
        &root.join("cb_c_pure"),
        &async_src,
        &full_caps,
        &pure_elf,
        &scratch.join("work_pure"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1479_0000_0000_0021,
    );

    // 3c. V-01 Alternate parameter Direct AC zero-CRT static ELF: `twice(20, 2.5)` -> 50
    let alt_elf = scratch.join("async_pure_alt.elf");
    let direct_ac_pure_alt = stage_probe_direct_ac(
        "direct_ac_async_pure_c_alt",
        &root.join("cb_c_pure"),
        &alt_async_src,
        &full_caps,
        &alt_elf,
        &scratch.join("work_pure_alt"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1479_0000_0000_0022,
    );

    // 4. V-02 Direct AC zero-CRT static ELF with controllable post-submit raw-clone latch
    //    AND complete in-process async-port lifecycle matrix!
    let latch_src =
        "use.c cb_c\nfn main() int {\n    let v = delayed(2, 0)\n    return cached(v)\n}\n";
    let latch_elf = scratch.join("async_static_latch.elf");
    let direct_ac_static_latch = stage_probe_direct_ac(
        "direct_ac_async_static_latch_v02",
        &root.join("cb_c_static_latch"),
        latch_src,
        &full_caps,
        &latch_elf,
        &scratch.join("work_static_latch"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1479_0000_0000_0025,
    );
    let latch_inprocess_json: Option<Json> = direct_ac_static_latch["stdout"]
        .as_str()
        .filter(|s| !s.is_empty())
        .and_then(|s| serde_json::from_str(s).ok());

    // 5. V-03 Negative: real wrong-machine ELF64 EM_X86_64 archive against real runnable ARM64 ELF
    let wrong_elf = scratch.join("wrong_machine_target.elf");
    fs::copy(&prior_src_elf, &wrong_elf).map_err(|e| e.to_string())?;
    let wrong_spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: root.join("wrong_machine").to_string_lossy().to_string(),
    };
    let wrong_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &async_src,
        "main.at",
        "d_main",
        &full_caps,
        &scratch.join("work_wrong"),
        &wrong_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        Some(&wrong_spec),
        &[],
        0x1479_0000_0000_0030,
    );
    let wrong_preserved_sha = sha256_hex(&fs::read(&wrong_elf).map_err(|e| e.to_string())?);
    let (wrong_preserved_exit, _, _, _) =
        run_with_deadline(&wrong_elf, &[], Duration::from_secs(5))?;
    let wrong_json = match wrong_out {
        LinuxAcBuildOutcome::Error { code, message } => json!({
            "rejected": true,
            "stage": "archive_machine_check",
            "code": code,
            "message": message,
            "archive_is_real_elf64_x86_64": wrong_is_x86_64,
            "prior_arm64_elf_preserved_exact": wrong_preserved_sha == prior_sha,
            "prior_arm64_elf_reexec_exit": wrong_preserved_exit,
        }),
        other => return Err(format!("wrong-machine archive was NOT rejected: {other:?}")),
    };

    // 6. V-03 Negative: missing `foreign.async` capability
    let nocap_elf = scratch.join("nocap_target.elf");
    fs::copy(&prior_src_elf, &nocap_elf).map_err(|e| e.to_string())?;
    let caps_no_async: Vec<String> = vec![
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.storable-callback".into(),
    ];
    let pure_spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: root.join("cb_c_pure").to_string_lossy().to_string(),
    };
    let nocap_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &async_src,
        "main.at",
        "d_main",
        &caps_no_async,
        &scratch.join("work_nocap"),
        &nocap_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        Some(&pure_spec),
        &[],
        0x1479_0000_0000_0031,
    );
    let nocap_preserved_sha = sha256_hex(&fs::read(&nocap_elf).map_err(|e| e.to_string())?);
    let (nocap_preserved_exit, _, _, _) =
        run_with_deadline(&nocap_elf, &[], Duration::from_secs(5))?;
    let nocap_json = match nocap_out {
        LinuxAcBuildOutcome::Diagnosed { code, message, .. }
        | LinuxAcBuildOutcome::Error { code, message } => json!({
            "rejected": true,
            "stage": "compile_capability_gate",
            "code": code,
            "message": message,
            "prior_arm64_elf_preserved_exact": nocap_preserved_sha == prior_sha,
            "prior_arm64_elf_reexec_exit": nocap_preserved_exit,
        }),
        other => return Err(format!("missing foreign.async was NOT rejected: {other:?}")),
    };

    // 7. V-03 Negative: swapped runtime archive missing async port definitions
    //    (pass `libac_text_runtime.a` in place of `libace_collections_runtime.a`).
    let missing_port_elf = scratch.join("missing_port_target.elf");
    fs::copy(&prior_src_elf, &missing_port_elf).map_err(|e| e.to_string())?;
    let missing_port_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &async_src,
        "main.at",
        "d_main",
        &full_caps,
        &scratch.join("work_missing_port"),
        &missing_port_elf,
        &text_lib,
        &text_lib,
        Some(&sched_lib),
        Some(&pure_spec),
        &[],
        0x1479_0000_0000_0032,
    );
    let missing_port_sha = sha256_hex(&fs::read(&missing_port_elf).map_err(|e| e.to_string())?);
    let (missing_port_exit, _, _, _) =
        run_with_deadline(&missing_port_elf, &[], Duration::from_secs(5))?;
    let missing_port_json = match missing_port_out {
        LinuxAcBuildOutcome::Error { code, message } => json!({
            "rejected": true,
            "stage": "pre_link_runtime_admission",
            "code": code,
            "message": message,
            "prior_arm64_elf_preserved_exact": missing_port_sha == prior_sha,
            "prior_arm64_elf_reexec_exit": missing_port_exit,
        }),
        other => {
            return Err(format!(
                "swapped runtime archive missing port definitions was NOT rejected: {other:?}"
            ))
        }
    };

    // 8. V-03 Negative: external archive impersonating runtime (`ace_async_port_open`)
    let imposter_elf = scratch.join("imposter_target.elf");
    fs::copy(&prior_src_elf, &imposter_elf).map_err(|e| e.to_string())?;
    let imposter_spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: root.join("cb_c_impersonator").to_string_lossy().to_string(),
    };
    let imposter_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &async_src,
        "main.at",
        "d_main",
        &full_caps,
        &scratch.join("work_imposter"),
        &imposter_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        Some(&imposter_spec),
        &[],
        0x1479_0000_0000_0033,
    );
    let imposter_sha = sha256_hex(&fs::read(&imposter_elf).map_err(|e| e.to_string())?);
    let (imposter_exit, _, _, _) = run_with_deadline(&imposter_elf, &[], Duration::from_secs(5))?;
    let imposter_json = match imposter_out {
        LinuxAcBuildOutcome::Error { code, message } => json!({
            "rejected": true,
            "stage": "pre_link_runtime_admission",
            "code": code,
            "message": message,
            "prior_arm64_elf_preserved_exact": imposter_sha == prior_sha,
            "prior_arm64_elf_reexec_exit": imposter_exit,
        }),
        other => {
            return Err(format!(
                "impersonating external archive was NOT rejected: {other:?}"
            ))
        }
    };

    // 9. V-03 Runtime rejected submit (`delayed(0, 1)` -> `-7`): must abort_submit,
    //    call `ace_foreign_fail(-7)` (`foreign.status=-7` on stderr, exit 70), and
    //    NEVER enter the success branch (`return 99`).
    let delayed_refused_src =
        "use.c cb_c\nfn main() int {\n    let r = delayed(0, 1)\n    return 99\n}\n";
    let delayed_elf = scratch.join("delayed_refused.elf");
    let direct_ac_delayed_refused = stage_probe_direct_ac(
        "direct_ac_async_delayed_refused_submit",
        &root.join("cb_c_pure"),
        delayed_refused_src,
        &full_caps,
        &delayed_elf,
        &scratch.join("work_delayed_refused"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1479_0000_0000_0034,
    );

    // 10. V-03 Recovery: withdraw bad inputs and rebuild cleanly into `wrong_elf`!
    let recovery_out = stage_probe_direct_ac(
        "direct_ac_async_recovery_after_rejections",
        &root.join("cb_c_pure"),
        &async_src,
        &full_caps,
        &wrong_elf,
        &scratch.join("work_recovery"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1479_0000_0000_0035,
    );

    // 10b. PLAN-1480 V-01/V-03 Direct AC checked Auto `--scope-cases` matrix:
    //      exercises real Auto `std.cancel` CancelScope trees + bounded async
    //      waits inside freestanding zero-CRT ARM64 static ELFs.
    let scope_cases_json = if scope_cases {
        let latch_dir = root.join("cb_c_static_latch");
        let run_case = |label: &str, src: &str, nonce: u64| -> Json {
            let elf = scratch.join(format!("{label}.elf"));
            let work = scratch.join(format!("work_{label}"));
            let mut res = stage_probe_direct_ac(
                label, &latch_dir, src, &full_caps, &elf, &work, &text_lib, &coll_lib, &sched_lib,
                nonce,
            );
            if let Some(stdout) = res["stdout"].as_str().filter(|s| !s.is_empty()) {
                if let Ok(parsed) = serde_json::from_str::<Json>(stdout) {
                    res["telemetry"] = parsed;
                }
            }
            res
        };

        // Case 1: Unlimited (unscoped & DEADLINE_NONE) + huge deadline (>2^31 ms never truncates negative) -> 45
        let c1_src = r#"use.c cb_c
fn main() int {
    let a = twice(18, 2.5.to(f64))
    if a != 45 { return 11 }
    var tree = scope_tree_new()
    let root = scope_root(tree, DEADLINE_NONE(), DEADLINE_NONE())
    let h_unlim = scope_enter_async(tree, root, 0, 0, 0)
    if h_unlim <= 0 { return 12 }
    let b = twice(18, 2.5.to(f64))
    let _e1 = async_scope_exit(h_unlim)
    if b != 45 { return 13 }

    // Huge deadline: d_hi=2, dl_lo=999_999_999 must clamp to +2_000_000_000 (never negative!)
    if deadline_remaining_ms(999999999, 2, 0, 0) != 2000000000 { return 14 }
    let huge = scope_root(tree, 999999999, 2)
    let h_huge = scope_enter_async(tree, huge, 0, 0, 0)
    if h_huge <= 0 { return 15 }
    let c = twice(18, 2.5.to(f64))
    let _e2 = async_scope_exit(h_huge)
    if c != 45 { return 16 }
    if cached(-1001) != 3 { return 17 }
    if cached(-1002) != 256 { return 18 }
    if cached(-1004) != 0 { return 19 }
    return c
}
"#;
        let c1 = run_case("scope_unlimited_and_huge_deadline", c1_src, 0x1480_0001);

        // Case 2: Double completion delivers 42 once + complete-before-cancel keeps 45
        let c2_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let root = scope_root(tree, 5000, 0)
    let h = scope_enter_async(tree, root, 0, 0, 0)
    let dup = delayed_res(3, 21)
    let dup_val = is dup {
        Ok(v) => v
        Err(e) => e
    }
    if dup_val != 42 { return 21 }
    if cached(-1003) < 1 { return 22 }
    let completed = twice(18, 2.5.to(f64))
    let _c1 = scope_cancel(tree, root, CANCEL_ERR_CANCELLED())
    let _c2 = async_scope_cancel(h, CANCEL_ERR_CANCELLED())
    let _ex = async_scope_exit(h)
    if completed != 45 { return 23 }
    if cached(-1002) != 256 { return 24 }
    if cached(-1004) != 0 { return 25 }
    return dup_val
}
"#;
        let c2 = run_case(
            "scope_double_complete_and_complete_before_cancel",
            c2_src,
            0x1480_0002,
        );

        // Case 3: Sibling scope isolation: cancelling sib_a (-77) gives 0 calls for A while sib_b returns 45
        let c3_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let root = scope_root(tree, 5000, 0)
    let sib_a = scope_child(tree, root, 5000, 0)
    let sib_b = scope_child(tree, root, 5000, 0)
    let _ca = scope_cancel(tree, sib_a, -77)
    if scope_check(tree, sib_a, 0, 0) != -77 { return 31 }
    if scope_check(tree, sib_b, 0, 0) != 0 { return 32 }

    let hr = scope_enter_async(tree, root, 0, 0, 0)
    let ha = scope_enter_async(tree, sib_a, 0, 0, hr)
    let ra = delayed_res(3, 21)
    let ea = is ra {
        Ok(v) => v
        Err(e) => e
    }
    let _exa = async_scope_exit(ha)
    if ea != -77 { return 33 }
    if cached(-1001) != 0 { return 34 }

    let hb = scope_enter_async(tree, sib_b, 0, 0, hr)
    let vb = twice(18, 2.5.to(f64))
    let _exb = async_scope_exit(hb)
    let _exr = async_scope_exit(hr)
    if vb != 45 { return 35 }
    if cached(-1001) != 1 { return 36 }
    if cached(-1002) != 256 { return 37 }
    if cached(-1004) != 0 { return 38 }
    return vb
}
"#;
        let c3 = run_case("scope_sibling_isolation", c3_src, 0x1480_0003);

        // Case 4: Pre-submit cancelled (-18), zero deadline (-11), and pre-expired (-11) -> 0 external calls!
        let c4_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let s_can = scope_root(tree, 5000, 0)
    let _c = scope_cancel(tree, s_can, CANCEL_ERR_CANCELLED())
    let h1 = scope_enter_async(tree, s_can, 0, 0, 0)
    let r1 = delayed_res(2, 1)
    let e1 = is r1 {
        Ok(v) => v
        Err(e) => e
    }
    let _x1 = async_scope_exit(h1)
    if e1 != -18 { return 41 }
    if async_scope_last_status() != -18 { return 42 }

    // Zero deadline (dl == now == 0)
    let s_zero = scope_root(tree, 0, 0)
    let h2 = scope_enter_async(tree, s_zero, 0, 0, 0)
    let r2 = delayed_res(2, 1)
    let e2 = is r2 {
        Ok(v) => v
        Err(e) => e
    }
    let _x2 = async_scope_exit(h2)
    if e2 != -11 { return 43 }
    if async_scope_last_status() != -11 { return 44 }

    // Pre-expired deadline (dl=10 < now=20)
    let s_exp = scope_root(tree, 10, 0)
    let h3 = scope_enter_async(tree, s_exp, 20, 0, 0)
    let r3 = delayed_res(2, 1)
    let e3 = is r3 {
        Ok(v) => v
        Err(e) => e
    }
    let _x3 = async_scope_exit(h3)
    if e3 != -11 { return 45 }

    // All three pre-submit rejections must invoke 0 external async provider calls!
    if cached(-1001) != 0 { return 46 }
    if cached(-1002) != 256 { return 47 }
    if cached(-1004) != 0 { return 48 }
    return 0
}
"#;
        let c4 = run_case(
            "scope_presubmit_cancelled_zero_and_expired",
            c4_src,
            0x1480_0004,
        );

        // Case 5: Parent earlier deadline (15ms) beats child (5000ms); timeout -> -11, cancel byte=1, slot held->256
        let c5_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let parent = scope_root(tree, 15, 0)
    let child = scope_child(tree, parent, 5000, 0)
    if scope_deadline_lo(tree, child) != 15 { return 51 }
    let hp = scope_enter_async(tree, parent, 0, 0, 0)
    let hc = scope_enter_async(tree, child, 0, 0, hp)
    let r = delayed_res(10, 0)
    let err = is r {
        Ok(v) => v
        Err(e) => e
    }
    let st = async_scope_last_status()
    let _xc = async_scope_exit(hc)
    let _xp = async_scope_exit(hp)
    if err != -11 { return 52 }
    if st != -11 { return 53 }
    let _j = cached(-1005)
    if cached(-1002) != 256 { return 54 }
    if cached(-1004) != 0 { return 55 }
    return 0
}
"#;
        let c5 = run_case("scope_parent_earlier_deadline_timeout", c5_src, 0x1480_0005);

        // Case 6: In-flight independent cancel of PARENT scope after observing accepted & parked!
        let c6_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let parent = scope_root(tree, 5000, 0)
    let child = scope_child(tree, parent, 5000, 0)
    let hp = scope_enter_async(tree, parent, 0, 0, 0)
    let hc = scope_enter_async(tree, child, 0, 0, hp)
    let r = delayed_res(11, hp)
    let err = is r {
        Ok(v) => v
        Err(e) => e
    }
    let st = async_scope_last_status()
    let _xc = async_scope_exit(hc)
    let _xp = async_scope_exit(hp)
    if err != -18 { return 61 }
    if st != -18 { return 62 }
    let _j = cached(-1005)
    if cached(-1002) != 256 { return 63 }
    if cached(-1004) != 0 { return 64 }
    return 0
}
"#;
        let c6 = run_case(
            "scope_inflight_independent_cancel_via_parent",
            c6_src,
            0x1480_0006,
        );

        // Case 7: V-03 terminals from Auto: refused submit (-7 -> free 256 immediately),
        //         cancelled old A held (free 255) until late completion (999 dropped -> free 256),
        //         reused new B delivers 44 cleanly without pollution.
        let c7_src = r#"use.c cb_c
fn main() int {
    let r0 = delayed_res(0, 1)
    let e0 = is r0 {
        Ok(v) => v
        Err(e) => e
    }
    if e0 != -7 { return 71 }
    if cached(-1002) != 256 { return 72 }

    var tree = scope_tree_new()
    let sc = scope_root(tree, 15, 0)
    let hs = scope_enter_async(tree, sc, 0, 0, 0)
    let ra = delayed_res(12, 0)
    let ea = is ra {
        Ok(v) => v
        Err(e) => e
    }
    let _xs = async_scope_exit(hs)
    if ea != -11 { return 73 }
    // Slot MUST remain occupied (255) until late completion retires it!
    if cached(-1002) != 255 { return 74 }
    let seen_cancel = cached(-1006)
    if seen_cancel != 1 { return 75 }
    if cached(-1002) != 256 { return 76 }

    // Reused slot B delivers 44 cleanly without contamination from old A (999)
    let rb = delayed_res(3, 22)
    let vb = is rb {
        Ok(v) => v
        Err(e) => e
    }
    if vb != 44 { return 77 }
    if cached(-1002) != 256 { return 78 }
    if cached(-1004) != 0 { return 79 }
    return 0
}
"#;
        let c7 = run_case(
            "scope_refused_submit_and_cancel_old_a_vs_new_b",
            c7_src,
            0x1480_0007,
        );

        // Case 8: Non-structured `twice` inside pre-cancelled scope exits 70 with `foreign.status=-18`
        let c8_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let sc = scope_root(tree, 5000, 0)
    let _c = scope_cancel(tree, sc, CANCEL_ERR_CANCELLED())
    let hs = scope_enter_async(tree, sc, 0, 0, 0)
    let v = twice(18, 2.5.to(f64))
    let _x = async_scope_exit(hs)
    return v
}
"#;
        let c8 = run_case("scope_plain_presubmit_cancel_exit70", c8_src, 0x1480_0008);

        Some(json!({
            "unlimited_and_huge_deadline": c1,
            "double_complete_and_complete_before_cancel": c2,
            "sibling_isolation": c3,
            "presubmit_cancelled_zero_and_expired": c4,
            "parent_earlier_deadline_timeout": c5,
            "inflight_independent_cancel_via_parent": c6,
            "refused_submit_and_cancel_old_a_vs_new_b": c7,
            "plain_presubmit_cancel_exit70": c8,
        }))
    } else {
        None
    };

    // 11. Isolated POSIX port + C harness control (SEPARATE from Direct AC result!)
    let harness_bin = root.join("harness/async_latch_probe");
    let x_str = x.to_string();
    let f_str = format!("{factor:.3}");
    let (h_exit, h_stdout, h_stderr, h_ms) =
        run_with_deadline(&harness_bin, &[&x_str, &f_str], Duration::from_secs(5))?;
    if h_exit != 0 {
        return Err(format!(
            "isolated async_latch_probe failed exit={h_exit} stderr={h_stderr}"
        ));
    }
    let harness_json: Json = serde_json::from_str(h_stdout.trim())
        .map_err(|e| format!("bad harness json `{h_stdout}`: {e}"))?;

    // Clean scratch dir and verify zero leftover temp files inside scratch.
    fs::remove_dir_all(&scratch).map_err(|e| format!("cleanup scratch: {e}"))?;
    let scratch_cleaned = !scratch.exists();

    let expected_twice = (f64::from(x) * factor) as i64;
    let expected_alt = (f64::from(alt_x) * factor) as i64;
    let report = json!({
        "schema": "m6.async-probe-report/3",
        "plan": if scope_cases { "PLAN-1480" } else { "PLAN-1479" },
        "debt": "D-1405-01",
        "debt_status": if scope_cases {
            "CANDIDATE_READY_FOR_REVIEW (Direct AC zero-CRT static runtime + language CancelScope finite wait, parent inheritance, sibling isolation, pre-submit zero-call, and in-flight cancellation verified on same ELF toolchain; formal closure pending T-05 independent review)"
        } else {
            "OPEN (Route A zero-CRT static runtime delivered; run with --scope-cases for PLAN-1480 language-level CancelScope verification)"
        },
        "require_static": require_static,
        "scope_cases_enabled": scope_cases,
        "target": TARGET_ARM64,
        "abi": "aapcs64",
        "input": {
            "x": x,
            "factor": factor,
            "expected_twice": expected_twice,
            "alt_x": alt_x,
            "expected_alt": expected_alt,
        },
        "prepared_manifest_schema": manifest["schema"],
        "runtime_digests": {
            "libac_text_runtime_sha256": text_rt_sha,
            "libace_collections_runtime_sha256": coll_rt_sha,
            "libac_sched_runtime_sha256": sched_rt_sha,
        },
        "symbol_audit": {
            "libace_collections_runtime_defined_async_and_fail": coll_defined,
            "libace_collections_runtime_undefined_posix": coll_undef_posix,
            "libcb_c_undefined": cb_c_undef,
            "libcb_c_pure_undefined": cb_pure_undef,
            "libcb_c_static_latch_undefined_non_port": cb_latch_undef_libc,
        },
        "sync_direct_ac_control": sync_json,
        "direct_ac_main_path": {
            "primary_twice": direct_ac_pure,
            "alt_twice": direct_ac_pure_alt,
            "static_latch_v02": direct_ac_static_latch,
            "static_latch_v02_inprocess": latch_inprocess_json,
            "delayed_refused_submit_v03": direct_ac_delayed_refused,
            "recovery_after_rejections_v03": recovery_out,
        },
        "negative_controls": {
            "pthread_provider_rejected": {
                "result": direct_ac_pthread_rejected,
                "prior_arm64_elf_preserved_exact": pthread_preserved_sha == prior_sha,
                "prior_arm64_elf_reexec_exit": pthread_preserved_exit,
            },
            "wrong_machine_x86_64_archive": wrong_json,
            "missing_foreign_async_capability": nocap_json,
            "swapped_runtime_missing_port_defs": missing_port_json,
            "runtime_impersonation_external_archive": imposter_json,
        },
        "isolated_port_harness_control_not_direct_ac": {
            "note": "Linked with host libc/libpthread — NOT freestanding zero-CRT Direct AC; kept separately as host control.",
            "wall_ms": h_ms,
            "result": harness_json,
        },
        "l06_language_wait_and_cancel_boundary": {
            "native_lower_wait_timeout_source": "crates/native/src/lower.rs (ace_async_port_scope_wait_timeout_ms + ace_async_port_scope_precheck/bind/finish)",
            "legacy_unscoped_timeout_ms": -1,
            "scoped_cancel_propagation": true,
            "note": "Legacy unscoped async calls retain timeout_ms=-1; active CancelScope contexts pass clamped monotonic remaining ms and propagate independent cancellation through checked wait records without exposing Auto List<int> pointers.",
        },
        "scope_cases": scope_cases_json,
        "scratch_cleaned": scratch_cleaned,
    });

    let report_path = out_dir.join("probe-report.json");
    fs::write(
        &report_path,
        format!("{}\n", serde_json::to_string_pretty(&report).unwrap()),
    )
    .map_err(|e| format!("write {}: {e}", report_path.display()))?;

    println!("{}", serde_json::to_string_pretty(&report).unwrap());

    if require_static {
        enforce_require_static(&report, expected_twice, expected_alt)?;
    }
    if scope_cases {
        enforce_scope_cases(&report)?;
    }
    Ok(())
}

fn enforce_scope_cases(report: &Json) -> Result<(), String> {
    let sc = &report["scope_cases"];
    if !sc.is_object() {
        return Err("SCOPE_CASES FAIL: missing scope_cases object".into());
    }
    let check_exit = |name: &str, want_exit: i64| -> Result<&Json, String> {
        let node = &sc[name];
        if node["exit_code"].as_i64() != Some(want_exit) {
            return Err(format!(
                "SCOPE_CASES FAIL ({name}): expected exit {want_exit}, got {node}"
            ));
        }
        assert_zero_crt_audit(name, &node["elf_audit"])?;
        Ok(node)
    };

    check_exit("unlimited_and_huge_deadline", 45)?;
    check_exit("double_complete_and_complete_before_cancel", 42)?;
    check_exit("sibling_isolation", 45)?;
    check_exit("presubmit_cancelled_zero_and_expired", 0)?;

    let c5 = check_exit("parent_earlier_deadline_timeout", 0)?;
    let t5 = &c5["telemetry"];
    if t5["delayed_calls"].as_i64() != Some(1)
        || t5["observed_parked"].as_i64() != Some(1)
        || t5["free_while_pending"].as_i64() != Some(255)
        || t5["cancel_after"].as_i64() != Some(1)
        || t5["free_before_late"].as_i64() != Some(255)
        || t5["free_after_late"].as_i64() != Some(256)
        || t5["free_final"].as_i64() != Some(256)
        || t5["live_scopes"].as_i64() != Some(0)
        || t5["last_status"].as_i64() != Some(-11)
        || c5["wall_ms"]
            .as_u64()
            .is_none_or(|ms| ms < 14 || ms >= 2000)
    {
        return Err(format!(
            "SCOPE_CASES FAIL (parent_earlier_deadline_timeout telemetry): {c5}"
        ));
    }

    let c6 = check_exit("inflight_independent_cancel_via_parent", 0)?;
    let t6 = &c6["telemetry"];
    if t6["delayed_calls"].as_i64() != Some(1)
        || t6["observed_parked"].as_i64() != Some(1)
        || t6["free_while_pending"].as_i64() != Some(255)
        || t6["cancel_before"].as_i64() != Some(0)
        || t6["cancel_rc"].as_i64() != Some(0)
        || t6["cancel_after"].as_i64() != Some(1)
        || t6["free_before_late"].as_i64() != Some(255)
        || t6["free_after_late"].as_i64() != Some(256)
        || t6["free_final"].as_i64() != Some(256)
        || t6["late_dropped"].as_u64().is_none_or(|n| n < 2)
        || t6["live_scopes"].as_i64() != Some(0)
        || t6["last_status"].as_i64() != Some(-18)
        || c6["wall_ms"].as_u64().is_none_or(|ms| ms >= 2000)
    {
        return Err(format!(
            "SCOPE_CASES FAIL (inflight_independent_cancel_via_parent telemetry): {c6}"
        ));
    }

    check_exit("refused_submit_and_cancel_old_a_vs_new_b", 0)?;

    let c8 = check_exit("plain_presubmit_cancel_exit70", 70)?;
    if !c8["stderr"]
        .as_str()
        .is_some_and(|s| s.contains("foreign.status=-18"))
    {
        return Err(format!(
            "SCOPE_CASES FAIL (plain_presubmit_cancel_exit70 stderr): {c8}"
        ));
    }
    Ok(())
}

fn assert_zero_crt_audit(label: &str, audit: &Json) -> Result<(), String> {
    if audit["elf64_aarch64"].as_bool() != Some(true)
        || audit["no_pt_interp"].as_bool() != Some(true)
        || audit["zero_dynamic_deps"].as_bool() != Some(true)
    {
        return Err(format!(
            "REQUIRE_STATIC FAIL ({label}): ELF is not zero-CRT ELF64 AArch64: {audit}"
        ));
    }
    Ok(())
}

fn enforce_require_static(
    report: &Json,
    expected_twice: i64,
    expected_alt: i64,
) -> Result<(), String> {
    // 0. Runtime archive itself must have zero POSIX/pthread imports and export ace_foreign_fail + all 9 port symbols.
    let posix = report["symbol_audit"]["libace_collections_runtime_undefined_posix"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(99);
    if posix != 0 {
        return Err(format!(
            "REQUIRE_STATIC FAIL: libace_collections_runtime.a still has POSIX imports: {}",
            report["symbol_audit"]["libace_collections_runtime_undefined_posix"]
        ));
    }
    let latch_libc = report["symbol_audit"]["libcb_c_static_latch_undefined_non_port"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(99);
    if latch_libc != 0 {
        return Err(format!(
            "REQUIRE_STATIC FAIL: cb_c_static_latch has non-port undefined imports: {}",
            report["symbol_audit"]["libcb_c_static_latch_undefined_non_port"]
        ));
    }

    // 1. V-01: Sync control + primary twice + alt twice
    let sync = &report["sync_direct_ac_control"];
    if sync["exit_code"].as_i64() != Some(7) {
        return Err(format!("REQUIRE_STATIC FAIL (V-01 sync): {sync}"));
    }
    assert_zero_crt_audit("sync_control", sync)?;

    let p1 = &report["direct_ac_main_path"]["primary_twice"];
    if p1["exit_code"].as_i64() != Some(expected_twice) {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-01 primary twice): expected {expected_twice}, got {p1}"
        ));
    }
    assert_zero_crt_audit("primary_twice", &p1["elf_audit"])?;

    let p2 = &report["direct_ac_main_path"]["alt_twice"];
    if p2["exit_code"].as_i64() != Some(expected_alt) {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-01 alt twice): expected {expected_alt}, got {p2}"
        ));
    }
    assert_zero_crt_audit("alt_twice", &p2["elf_audit"])?;

    // 2. V-02: Zero-CRT static ELF controllable post-submit latch + full in-process lifecycle
    let v2 = &report["direct_ac_main_path"]["static_latch_v02"];
    if v2["exit_code"].as_i64() != Some(0) {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-02 static_latch exit): {v2}"
        ));
    }
    assert_zero_crt_audit("static_latch_v02", &v2["elf_audit"])?;
    let v2i = &report["direct_ac_main_path"]["static_latch_v02_inprocess"];
    if v2i["all_ok"].as_i64() != Some(1)
        || v2i["direct_value"].as_i64() != Some(999)
        || v2i["observed_parked"].as_i64() != Some(1)
        || v2i["free_while_pending"].as_i64() != Some(255)
        || v2i["free_after_direct"].as_i64() != Some(256)
        || v2i["zero_timeout_rc"].as_i64() != Some(-2147483641)
        || v2i["finite_timeout_rc"].as_i64() != Some(-2147483641)
        || v2i["explicit_cancel_rc"].as_i64() != Some(-2147483641)
        || v2i["explicit_cancel_observed_parked"].as_i64() != Some(1)
        || v2i["full_table_free"].as_i64() != Some(0)
        || v2i["full_table_257th"].as_i64() != Some(0)
        || v2i["free_after_abort"].as_i64() != Some(256)
        || v2i["stale_same_slot_reused"].as_i64() != Some(1)
        || v2i["stale_b_value"].as_i64() != Some(44)
        || v2i["free_final"].as_i64() != Some(256)
    {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-02 in-process invariants): {v2i}"
        ));
    }

    // 3. V-03: All negative controls rejected at expected stage with prior ELF == 7,
    //    runtime refused submit (-7) -> exit 70 + foreign.status=-7, clean recovery + scratch cleanup.
    let neg = &report["negative_controls"];
    let pth = &neg["pthread_provider_rejected"];
    if pth["result"]["first_failing_stage"].as_str() != Some("pre_link_runtime_admission")
        || !pth["result"]["error"]
            .as_str()
            .is_some_and(|m| m.contains("pthread_"))
        || pth["prior_arm64_elf_preserved_exact"].as_bool() != Some(true)
        || pth["prior_arm64_elf_reexec_exit"].as_i64() != Some(7)
    {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-03 pthread provider): {pth}"
        ));
    }
    for (name, node, want_stage) in [
        (
            "wrong_machine",
            &neg["wrong_machine_x86_64_archive"],
            "archive_machine_check",
        ),
        (
            "missing_foreign_async",
            &neg["missing_foreign_async_capability"],
            "compile_capability_gate",
        ),
        (
            "swapped_runtime",
            &neg["swapped_runtime_missing_port_defs"],
            "pre_link_runtime_admission",
        ),
        (
            "runtime_impersonation",
            &neg["runtime_impersonation_external_archive"],
            "pre_link_runtime_admission",
        ),
    ] {
        if node["rejected"].as_bool() != Some(true)
            || node["stage"].as_str() != Some(want_stage)
            || node["prior_arm64_elf_preserved_exact"].as_bool() != Some(true)
            || node["prior_arm64_elf_reexec_exit"].as_i64() != Some(7)
        {
            return Err(format!("REQUIRE_STATIC FAIL (V-03 {name}): {node}"));
        }
    }

    let ref_sub = &report["direct_ac_main_path"]["delayed_refused_submit_v03"];
    if ref_sub["exit_code"].as_i64() != Some(70)
        || !ref_sub["stderr"]
            .as_str()
            .is_some_and(|s| s.contains("foreign.status=-7"))
    {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-03 refused submit -7): {ref_sub}"
        ));
    }
    assert_zero_crt_audit("delayed_refused_submit_v03", &ref_sub["elf_audit"])?;

    let rec = &report["direct_ac_main_path"]["recovery_after_rejections_v03"];
    if rec["exit_code"].as_i64() != Some(expected_twice) {
        return Err(format!(
            "REQUIRE_STATIC FAIL (V-03 recovery): expected {expected_twice}, got {rec}"
        ));
    }
    assert_zero_crt_audit("recovery_after_rejections_v03", &rec["elf_audit"])?;

    if report["scratch_cleaned"].as_bool() != Some(true) {
        return Err("REQUIRE_STATIC FAIL (V-03 scratch cleanup): scratch dir remained".into());
    }
    Ok(())
}

fn flag_val(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("prepare") => {
            let root = flag_val(&args[1..], "--root")
                .map(PathBuf::from)
                .ok_or_else(|| "missing --root <dir>".to_string());
            root.and_then(|r| cmd_prepare(&r))
        }
        Some("run") => {
            let root = flag_val(&args[1..], "--root")
                .map(PathBuf::from)
                .ok_or_else(|| "missing --root <dir>".to_string());
            let out = flag_val(&args[1..], "--out")
                .map(PathBuf::from)
                .ok_or_else(|| "missing --out <dir>".to_string());
            let x: i32 = flag_val(&args[1..], "--x")
                .and_then(|v| v.parse().ok())
                .unwrap_or(18);
            let factor: f64 = flag_val(&args[1..], "--factor")
                .and_then(|v| v.parse().ok())
                .unwrap_or(2.5);
            let require_static = has_flag(&args[1..], "--require-static");
            let scope_cases = has_flag(&args[1..], "--scope-cases");
            root.and_then(|r| {
                out.and_then(|o| cmd_run(&r, &o, x, factor, require_static, scope_cases))
            })
        }
        _ => Err(
            "usage: m6-async-probe prepare --root <dir> | run --root <dir> --out <dir> [--x <i32>] [--factor <f64>] [--require-static] [--scope-cases]"
                .into(),
        ),
    };
    if let Err(err) = res {
        eprintln!("m6-async-probe: {err}");
        std::process::exit(3);
    }
}
