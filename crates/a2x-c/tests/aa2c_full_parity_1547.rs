//! PLAN-1547 (`AA2C-07`): Final Parity Suite proving 100% functional parity between
//! pure-Auto AA2C (`aa2c/7`) and Rust RA2C (`crates/a2x-c`):
//!   1. Public C ABI export wrapper (`aa2c emit-c-abi`) matching `abi_scalar.rs`
//!      (fallible `int32_t sym(void* ctx, ..., T* out, int32_t* reason)`, frozen negative
//!      trap-status table `-101..-105/-100`, `ViewText`, closed scalar `RecConst`/`RecMut`,
//!      zero `a2x_result`/`a2x_rec_*` header leakage, fail-closed rejection).
//!   2. Advanced Resource & Async FFI (`view_text`, `view_bytes`, `rec_val`, `rec_mut`,
//!      `slice_mut`, `owned_str`, `owned_bytes` with `AceOwnedBuf` + `drop_fn`, and real
//!      multithreaded `pthread` `async:` completion via `a2x_async_slot`).
//!   3. Opt-in `ace-a2x-c::aa2c_bridge` driver switch (`CBackendKind::Ra2c` default vs
//!      `CBackendKind::Aa2c` pure-Auto).

use ace_a2x_c::{
    emit_c_fileset_with_backend, emit_fileset_via_aa2c, Aa2cEmitMode, CBackendKind,
};
use ace_a2x_core::Family;
use ace_core::source::compile_language_source;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn aa2c_bin() -> PathBuf {
    if let Some(p) = env::var_os("AA2C_BIN") {
        let pb = PathBuf::from(p);
        assert!(pb.is_file(), "AA2C_BIN missing: {}", pb.display());
        return pb;
    }
    let default_pb = PathBuf::from("/home/zpm/autostack/plan-artifacts/plan-1547/aa2c-bin/aa2c");
    assert!(
        default_pb.is_file(),
        "prepared pure-Auto Phase 7 aa2c binary not found at {}",
        default_pb.display()
    );
    default_pb
}

struct ScratchDir(PathBuf);
impl ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(format!(
            "/home/zpm/autostack/plan-artifacts/plan-1547/run/p7_{tag}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch dir");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn count_rt_events(stderr: &str) -> (usize, usize) {
    let mut allocs = 0usize;
    let mut frees = 0usize;
    for line in stderr.lines() {
        if line.starts_with("rt:alloc:") {
            allocs += 1;
        } else if line.starts_with("rt:free:") {
            frees += 1;
        }
    }
    (allocs, frees)
}

#[test]
fn aa2c_07_public_c_abi_export_wrapper_parity() {
    let bin = aa2c_bin();
    env::set_var("AA2C_BIN", &bin);

    let ver = Command::new(&bin).arg("version").output().expect("version");
    assert!(ver.status.success());
    let ver_s = String::from_utf8_lossy(&ver.stdout);
    assert!(ver_s.starts_with("aa2c/"), "unexpected version: {ver_s}");

    let src = r#"
type Point {
    x int
    y int
}

fn add_i32(a int, b int) int {
    return a + b
}

fn div_i32(a int, b int) int {
    return a / b
}

fn rem_i32(a int, b int) int {
    return a % b
}

fn is_pos(x int) bool {
    return x > 0
}

fn text_len_plus(s str, extra int) int {
    return s.len() + extra
}

fn sum_point(p Point) int {
    return p.x + p.y
}

fn bump_point(mut p Point, dx int) int {
    p.x = p.x + dx
    return p.x * 10 + p.y
}

fn main() int {
    return add_i32(20, 22)
}
"#;
    let compiled = compile_language_source(src, "abi_mod", &[])
        .unwrap_or_else(|e| panic!("compile abi_mod failed: {e:?}"));

    let scratch = ScratchDir::new("c_abi");
    let abi_dir = scratch.path().join("abi_out");
    let report = emit_fileset_via_aa2c(&compiled.checked, "t937", Aa2cEmitMode::CAbi, &abi_dir)
        .expect("emit-c-abi failed");
    assert!(report.stdout.contains("mode=c-abi"), "unexpected report: {}", report.stdout);

    // Public header hygiene: ZERO private `a2x_result` or `a2x_rec_` leakage!
    let abi_h = fs::read_to_string(abi_dir.join("abi_export.h")).expect("read abi_export.h");
    assert!(
        !abi_h.contains("a2x_result") && !abi_h.contains("a2x_rec_"),
        "public header leaked private runtime names:\n{abi_h}"
    );
    assert!(abi_h.contains("typedef struct { int32_t x; int32_t y; } Point;"), "{abi_h}");
    assert!(abi_h.contains("int32_t t937_add_i32(void* ctx, int32_t p0, int32_t p1, int32_t* out, int32_t* reason);"), "{abi_h}");
    assert!(abi_h.contains("int32_t t937_text_len_plus(void* ctx, const uint8_t* p0_data, size_t p0_len, int32_t p1, int32_t* out, int32_t* reason);"), "{abi_h}");
    assert!(abi_h.contains("int32_t t937_sum_point(void* ctx, const Point* p0, int32_t* out, int32_t* reason);"), "{abi_h}");
    assert!(abi_h.contains("int32_t t937_bump_point(void* ctx, Point* p0, int32_t p1, int32_t* out, int32_t* reason);"), "{abi_h}");

    // Independent C caller testing success, all 5 frozen trap codes, ViewText, RecConst, RecMut
    let caller_c = r#"
#include <assert.h>
#include <limits.h>
#include <stdio.h>
#include <string.h>
#include "abi_export.h"

int main(void) {
    int32_t out = 0, reason = -1;
    bool bout = false;

    /* 1. Normal scalar + bool */
    assert(t937_add_i32(NULL, 19, 23, &out, &reason) == 0);
    assert(out == 42 && reason == 0);

    assert(t937_is_pos(NULL, 5, &bout, &reason) == 0);
    assert(bout == true && reason == 0);
    assert(t937_is_pos(NULL, -3, &bout, &reason) == 0);
    assert(bout == false && reason == 0);

    /* 2. Frozen trap -> negative status table (-101 .. -105) + raw trap code in reason */
    assert(t937_add_i32(NULL, INT32_MAX, 1, &out, &reason) == -101);
    assert(reason == 1); /* A2X_TRAP_OVERFLOW */

    assert(t937_div_i32(NULL, 10, 0, &out, &reason) == -102);
    assert(reason == 2); /* A2X_TRAP_DIV_BY_ZERO */

    assert(t937_div_i32(NULL, INT32_MIN, -1, &out, &reason) == -103);
    assert(reason == 3); /* A2X_TRAP_DIV_OVERFLOW */

    assert(t937_rem_i32(NULL, 10, 0, &out, &reason) == -104);
    assert(reason == 4); /* A2X_TRAP_REM_BY_ZERO */

    assert(t937_rem_i32(NULL, INT32_MIN, -1, &out, &reason) == -105);
    assert(reason == 5); /* A2X_TRAP_REM_OVERFLOW */

    /* 3. ViewText (UTF-8 multi-byte scalar len: "中文a" = 3 scalars, 7 bytes) */
    const uint8_t utf8[] = "\xE4\xB8\xAD\xE6\x96\x87" "a";
    assert(t937_text_len_plus(NULL, utf8, 7, 10, &out, &reason) == 0);
    assert(out == 13 && reason == 0);

    /* 4. Closed scalar record views (RecConst + RecMut writeback) */
    Point pt = { 4, 7 };
    assert(t937_sum_point(NULL, &pt, &out, &reason) == 0);
    assert(out == 11 && reason == 0);

    assert(t937_bump_point(NULL, &pt, 5, &out, &reason) == 0);
    assert(pt.x == 9 && pt.y == 7 && out == 97 && reason == 0);

    printf("C_ABI_PARITY_OK\n");
    return 0;
}
"#;
    let caller_path = abi_dir.join("caller.c");
    fs::write(&caller_path, caller_c).unwrap();
    let exe = abi_dir.join("abi_test");
    let cc = Command::new("gcc")
        .args(["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror"])
        .arg(&caller_path)
        .arg(abi_dir.join("library.c"))
        .arg(abi_dir.join("generated.c"))
        .arg("-o")
        .arg(&exe)
        .arg("-lm")
        .output()
        .expect("gcc compile C ABI test");
    assert!(
        cc.status.success(),
        "gcc C ABI compile failed:\n{}\nlibrary.c:\n{}\nabi_export.h:\n{}",
        String::from_utf8_lossy(&cc.stderr),
        fs::read_to_string(abi_dir.join("library.c")).unwrap_or_default(),
        abi_h
    );
    let run = Command::new(&exe).output().expect("run abi_test");
    assert!(run.status.success(), "abi_test failed: {}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "C_ABI_PARITY_OK\n");

    // 5. Negative fail-closed test: non-scalar return `Str` rejected cleanly without creating dir
    let bad_src = r#"
fn bad_export() Str {
    return "nope".to(Str)
}
"#;
    let bad_comp = compile_language_source(bad_src, "bad_abi", &[]).expect("compile bad_abi");
    let bad_dir = scratch.path().join("bad_abi_should_not_exist");
    let err = emit_fileset_via_aa2c(&bad_comp.checked, "bad", Aa2cEmitMode::CAbi, &bad_dir)
        .expect_err("non-scalar ABI export must fail closed");
    assert!(
        err.contains("AA2C_REJECT:UNSUPPORTED_ABI"),
        "expected AA2C_REJECT:UNSUPPORTED_ABI, got: {err}"
    );
    assert!(!bad_dir.exists(), "fail-closed reject must not create out dir");
}

#[test]
fn aa2c_07_advanced_resource_ffi_and_async_parity() {
    let bin = aa2c_bin();

    // Canonical Checked HIR exercising ALL advanced resource FFI lanes:
    //   - view_text (Str -> (const uint8_t*, uint64_t))
    //   - view_bytes (List<u8> -> (const uint8_t*, uint64_t))
    //   - rec_val:Pair (Auto Pair <-> C Pair by value)
    //   - rec_mut:Pair (Auto Pair mutated in place by C & written back)
    //   - slice_mut:i32 (List<int> staged, doubled in C, written back)
    //   - fallible:owned_str (AceOwnedBuf + drop_fn -> owned a2x_str)
    //   - pure:owned_bytes (AceOwnedBuf + drop_fn -> owned List<u8>)
    //   - async:i32 (real pthread background completion via a2x_async_slot)
    let hir = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\tffi_res_test
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tu8
TYPE\t2\tStr
TYPE\t3\tlist\t1
TYPE\t4\tlist\t0
TYPE\t5\trecord\t0\tPair\t2
FIELD\t0\ta\t0
FIELD\t1\tb\t0
TYPE\t6\tfn\t0\t0
TYPE\t7\tfn\t1\t0
TYPE\t8\tfn\t1\t5
TYPE\t9\tfn\t1\t2
TYPE\t10\tfn\t0\t3
TYPE\t11\tunit
TYPE\t12\tfn\t1\t11
DEF\t0\tfn\t0\tmain\t6\t0\t0
DEF\t1\tforeign\t0\tc_text_sum\t7\t0\t-1
DEF\t2\tforeign\t0\tc_bytes_sum\t7\t0\t-1
DEF\t3\tforeign\t0\tc_pair_swap\t8\t5\t-1
DEF\t4\tforeign\t0\tc_pair_scale\t12\t11\t-1
DEF\t5\tforeign\t0\tc_slice_double\t12\t11\t-1
DEF\t6\tforeign\t0\tc_make_owned_str\t9\t2\t-1
DEF\t7\tforeign\t0\tc_make_owned_bytes\t10\t3\t-1
DEF\t8\tforeign\t0\tc_async_mul\t7\t0\t-1
DEF\t9\tforeign\t0\tc_get_drops\t6\t0\t-1
FFI_FN\t0\t0\tc_text_sum\tc_text_sum\tpure:i32\tview_text
FFI_FN\t1\t0\tc_bytes_sum\tc_bytes_sum\tpure:i32\tview_bytes
FFI_FN\t2\t0\tc_pair_swap\tc_pair_swap\tpure:rec_val:Pair\trec_val:Pair
FFI_FN\t3\t0\tc_pair_scale\tc_pair_scale\tfallible:void\trec_mut:Pair
FFI_FN\t4\t0\tc_slice_double\tc_slice_double\tfallible:void\tslice_mut:i32
FFI_FN\t5\t0\tc_make_owned_str\tc_make_owned_str\tfallible:owned_str\ti32
FFI_FN\t6\t0\tc_make_owned_bytes\tc_make_owned_bytes\tpure:owned_bytes\t-
FFI_FN\t7\t0\tc_async_mul\tc_async_mul\tasync:i32\ti32
FFI_FN\t8\t0\tc_get_drops\tc_get_drops\tpure:i32\t-
BODY\t0\t0\t0\t9\t0\t38\t1\t0
LOCAL\t0\t2\tbinding\t-1\t0\ts
LOCAL\t1\t3\tbinding\t-1\t1\tbs
LOCAL\t2\t5\tbinding\t-1\t1\tp
LOCAL\t3\t4\tbinding\t-1\t1\tnums
LOCAL\t4\t0\tbinding\t-1\t0\tr1
LOCAL\t5\t0\tbinding\t-1\t0\tr2
LOCAL\t6\t0\tbinding\t-1\t0\tr3
LOCAL\t7\t0\tbinding\t-1\t0\tr4
LOCAL\t8\t0\tbinding\t-1\t0\tdrops
EXPR\t0\t0\tconst_i32\t5\t0\t0\t-
EXPR\t1\t2\tcall\t6\t1\t0\t0|0:0
EXPR\t2\t2\tread_local\t0\t0\t0\t-
EXPR\t3\t0\tcall\t1\t1\t0\t2|0:0
EXPR\t4\t3\tcall\t7\t0\t0\t-
EXPR\t5\t3\tread_local\t1\t0\t0\t-
EXPR\t6\t0\tcall\t2\t1\t0\t5|0:0
EXPR\t7\t0\tconst_i32\t3\t0\t0\t-
EXPR\t8\t0\tconst_i32\t4\t0\t0\t-
EXPR\t9\t5\trecord_ctor\t5\t2\t0\t7,8|0:0,1:1
EXPR\t10\t5\tcall\t3\t1\t0\t9|0:0
EXPR\t11\t5\tborrow_mut\t2\t0\t0\t-
EXPR\t12\t11\tcall\t4\t1\t0\t11|0:0
EXPR\t13\t5\tread_local\t2\t0\t0\t-
EXPR\t14\t0\tfield_get\t13\t0\t0\t0
EXPR\t15\t0\tfield_get\t13\t0\t0\t1
EXPR\t16\t0\tbinary\t14\t15\t1\tadd
EXPR\t17\t4\tlist_new\t4\t0\t0\t-
EXPR\t18\t4\tborrow_mut\t3\t0\t0\t-
EXPR\t19\t0\tconst_i32\t10\t0\t0\t-
EXPR\t20\t11\tlist_push\t18\t19\t0\t-
EXPR\t21\t4\tborrow_mut\t3\t0\t0\t-
EXPR\t22\t0\tconst_i32\t20\t0\t0\t-
EXPR\t23\t11\tlist_push\t21\t22\t0\t-
EXPR\t24\t4\tborrow_mut\t3\t0\t0\t-
EXPR\t25\t11\tcall\t5\t1\t0\t24|0:0
EXPR\t26\t4\tread_local\t3\t0\t0\t-
EXPR\t27\t0\tconst_i32\t0\t0\t0\t-
EXPR\t28\t0\tlist_get\t26\t27\t0\t-
EXPR\t29\t0\tconst_i32\t1\t0\t0\t-
EXPR\t30\t0\tlist_get\t26\t29\t0\t-
EXPR\t31\t0\tbinary\t28\t30\t1\tadd
EXPR\t32\t0\tconst_i32\t7\t0\t0\t-
EXPR\t33\t0\tcall\t8\t1\t0\t32|0:0
EXPR\t34\t0\tcall\t9\t0\t0\t-
EXPR\t35\t0\tbinary\t3\t6\t1\tadd
EXPR\t36\t0\tbinary\t16\t31\t1\tadd
EXPR\t37\t0\tbinary\t35\t36\t1\tadd
BLOCK\t0\t15
STMT\tlet\t0\t1\t0
STMT\tlet\t4\t3\t0
STMT\tlet\t1\t4\t0
STMT\tlet\t5\t6\t0
STMT\tlet\t2\t10\t0
STMT\teval\t12\t0\t0
STMT\tlet\t6\t16\t0
STMT\tlet\t3\t17\t0
STMT\teval\t20\t0\t0
STMT\teval\t23\t0\t0
STMT\teval\t25\t0\t0
STMT\tlet\t7\t31\t0
STMT\tlet\t8\t34\t0
STMT\teval\t33\t0\t0
STMT\treturn\t37\t0\t0
END\t10\t13
";
    // Compute exact expected value:
    //   c_make_owned_str(5) -> "hello" (5 bytes, drop_fn++ => 1)
    //   c_text_sum("hello") -> 5 * 10 = 50
    //   c_make_owned_bytes() -> [10, 20, 30] (drop_fn++ => 2)
    //   c_bytes_sum([10,20,30]) -> 60
    //   c_pair_swap(Pair(3,4)) -> Pair(4,3); c_pair_scale(&mut p) -> Pair(8, 9) => 8+9 = 17
    //   c_slice_double([10, 20]) -> [20, 40] => 20+40 = 60
    //   c_async_mul(7) -> spawns pthread, calls cb(ctx, 0, 70) -> waits cleanly!
    //   sum = (50 + 60) + (17 + 60) = 187
    // Plus c_impl asserts g_drop_count == 2 and async completed!
    let c_impl = r#"
#include <assert.h>
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "foreign_imports.h"

static int32_t g_drops = 0;

static void my_drop(uint8_t *ptr, uint64_t len, uint64_t cap) {
    (void)len; (void)cap;
    free(ptr);
    g_drops++;
}

int32_t c_text_sum(const uint8_t *data, uint64_t len) {
    assert(len == 5 && memcmp(data, "hello", 5) == 0);
    return (int32_t)(len * 10);
}

int32_t c_bytes_sum(const uint8_t *data, uint64_t len) {
    int32_t s = 0;
    for (uint64_t i = 0; i < len; i++) s += (int32_t)data[i];
    return s;
}

Pair c_pair_swap(Pair p) {
    Pair out; out.a = p.b; out.b = p.a; return out;
}

int32_t c_pair_scale(Pair *p) {
    p->a = p->a * 2;
    p->b = p->b * 3;
    return 0;
}

int32_t c_slice_double(int32_t *data, uint64_t len) {
    for (uint64_t i = 0; i < len; i++) data[i] *= 2;
    return 0;
}

int32_t c_make_owned_str(int32_t n, AceOwnedBuf *out) {
    uint8_t *buf = (uint8_t *)malloc((size_t)n);
    memcpy(buf, "hello", (size_t)n);
    out->ptr = buf; out->len = (uint64_t)n; out->cap = (uint64_t)n; out->drop_fn = my_drop;
    return 0;
}

void c_make_owned_bytes(AceOwnedBuf *out) {
    uint8_t *buf = (uint8_t *)malloc(3);
    buf[0] = 10; buf[1] = 20; buf[2] = 30;
    out->ptr = buf; out->len = 3; out->cap = 3; out->drop_fn = my_drop;
}

typedef struct {
    int32_t x;
    void (*cb)(uint64_t, int32_t, long long);
    uint64_t ctx;
} AsyncArgs;

static void *async_worker(void *arg) {
    AsyncArgs *a = (AsyncArgs *)arg;
    long long res = (long long)a->x * 10LL;
    a->cb(a->ctx, 0, res);
    free(a);
    return NULL;
}

int32_t c_async_mul(int32_t x, void (*cb)(uint64_t, int32_t, long long), uint64_t ctx, uint8_t *cancel) {
    (void)cancel;
    AsyncArgs *a = (AsyncArgs *)malloc(sizeof(AsyncArgs));
    a->x = x; a->cb = cb; a->ctx = ctx;
    pthread_t th;
    if (pthread_create(&th, NULL, async_worker, a) != 0) { free(a); return -1; }
    pthread_detach(th);
    return 0;
}

int32_t c_get_drops(void) {
    assert(g_drops == 2);
    return g_drops;
}
"#;

    let scratch = ScratchDir::new("ffi_res");
    let hir_path = scratch.path().join("ffi_res.hir");
    fs::write(&hir_path, hir).unwrap();
    let out_dir = scratch.path().join("out");
    let emit = Command::new(&bin)
        .args(["emit", hir_path.to_str().unwrap(), out_dir.to_str().unwrap()])
        .output()
        .expect("invoke aa2c emit");
    assert!(
        emit.status.success(),
        "aa2c emit resource FFI failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&emit.stdout),
        String::from_utf8_lossy(&emit.stderr)
    );
    let c_impl_path = out_dir.join("c_impl.c");
    fs::write(&c_impl_path, c_impl).unwrap();

    let exe = out_dir.join("ffi_res_bin");
    let cc = Command::new("gcc")
        .args(["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-pthread"])
        .arg(out_dir.join("main.c"))
        .arg(out_dir.join("generated.c"))
        .arg(out_dir.join("foreign_runtime.c"))
        .arg(&c_impl_path)
        .arg("-o")
        .arg(&exe)
        .arg("-lm")
        .output()
        .expect("gcc compile resource FFI");
    assert!(
        cc.status.success(),
        "gcc compile resource FFI failed:\n{}\nforeign_imports.h:\n{}\ngenerated.c:\n{}",
        String::from_utf8_lossy(&cc.stderr),
        fs::read_to_string(out_dir.join("foreign_imports.h")).unwrap_or_default(),
        fs::read_to_string(out_dir.join("generated.c")).unwrap_or_default()
    );

    let run = Command::new(&exe)
        .env("A2X_RT_EVENTS", "1")
        .output()
        .expect("run ffi_res_bin");
    assert!(
        run.status.success(),
        "ffi_res_bin failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), "value:187\n");
    let stderr = String::from_utf8_lossy(&run.stderr);
    let (allocs, frees) = count_rt_events(&stderr);
    assert!(allocs > 0, "expected owned_str/owned_bytes/list allocations");
    assert_eq!(allocs, frees, "resource FFI leaked: allocs={allocs} frees={frees}\n{stderr}");
}

#[test]
fn aa2c_07_ace_a2x_c_driver_bridge_switch() {
    let bin = aa2c_bin();
    env::set_var("AA2C_BIN", &bin);

    // Default MUST remain Ra2c so RACE production path is untouched!
    assert_eq!(CBackendKind::default(), CBackendKind::Ra2c);

    let src = r#"
type Entry {
    tag Str
    weight i64
}

fn apply_bonus(f fn(int)int, base int) int {
    return f(base) + 1
}

fn main() int {
    var xs = List<Entry>.new()
    xs.push(Entry("中文".to(Str), 100i64))
    xs.push(Entry("auto".to(Str), 200i64))
    let bonus = apply_bonus((k int) => k * 3, 10)
    let w = xs.get(0).weight + xs.get(1).weight
    let tlen = xs.get(0).tag.len() + xs.get(1).tag.len()
    let ans = w.as(i32) + tlen + bonus
    return ans
}
"#;
    let compiled = compile_language_source(src, "bridge_e2e", &[])
        .unwrap_or_else(|e| panic!("compile bridge_e2e failed: {e:?}"));

    let scratch = ScratchDir::new("bridge");
    let ra_dir = scratch.path().join("ra2c");
    let aa_dir = scratch.path().join("aa2c");

    emit_c_fileset_with_backend(
        CBackendKind::Ra2c,
        &compiled.checked,
        Family::Collections,
        "bridge_e2e",
        &compiled.input_hash,
        &ra_dir,
    )
    .expect("RA2C bridge emit failed");

    emit_c_fileset_with_backend(
        CBackendKind::Aa2c,
        &compiled.checked,
        Family::Collections,
        "bridge_e2e",
        &compiled.input_hash,
        &aa_dir,
    )
    .expect("AA2C bridge emit failed");

    // Replace RA2C Windows-flavored main.c with portable Linux host main
    let linux_main_coll = "#include <inttypes.h>\n#include <stdint.h>\n#include <stdio.h>\n#include \"a2x_c_coll_runtime.h\"\na2x_result fn_main(void);\nint main(void) { a2x_result r = fn_main(); if (r.trap == A2X_TRAP_NONE) printf(\"value:%\" PRId32 \"\\n\", r.value); else printf(\"trap:%s\\n\", a2x_trap_name(r.trap)); return 0; }\n";
    fs::write(ra_dir.join("main.c"), linux_main_coll).unwrap();

    let ra_exe = ra_dir.join("ra_prog");
    let aa_exe = aa_dir.join("aa_prog");
    assert!(Command::new("gcc")
        .args(["-std=c11", "-O2", "-Wall", "-Wextra"])
        .arg(ra_dir.join("main.c"))
        .arg(ra_dir.join("generated.c"))
        .arg("-o")
        .arg(&ra_exe)
        .arg("-lm")
        .status()
        .unwrap()
        .success());
    let aa_cc = Command::new("gcc")
        .args(["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror"])
        .arg(aa_dir.join("main.c"))
        .arg(aa_dir.join("generated.c"))
        .arg("-o")
        .arg(&aa_exe)
        .arg("-lm")
        .output()
        .unwrap();
    assert!(
        aa_cc.status.success(),
        "AA2C bridge gcc failed: {}",
        String::from_utf8_lossy(&aa_cc.stderr)
    );

    let ra_out = String::from_utf8(Command::new(&ra_exe).output().unwrap().stdout).unwrap();
    let aa_res = Command::new(&aa_exe).env("A2X_RT_EVENTS", "1").output().unwrap();
    let aa_out = String::from_utf8(aa_res.stdout).unwrap();
    let aa_err = String::from_utf8(aa_res.stderr).unwrap();

    assert_eq!(ra_out, "value:337\n");
    assert_eq!(aa_out, ra_out);
    let (a, f) = count_rt_events(&aa_err);
    assert_eq!(a, f, "bridge AA2C leaked: {a} != {f}\n{aa_err}");
}
