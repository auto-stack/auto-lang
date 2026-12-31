# PLAN-1546: AA2C Full Language & Budget/Cancel Runtime Parity (`AA2C-06`)

- **Owner**: AACE / AA2C (`AA2C-06`)
- **Design**: [87-aace-aa2c-architecture.md](../design/87-aace-aa2c-architecture.md)
- **Roadmap**: [v06-aa2c-delivery-roadmap.md](../design/strategy/v06-aa2c-delivery-roadmap.md)

## Goal
Close the first 3+1 functional parity gaps between pure-Auto `aa2c/` (`aa2c/6`) and Rust RA2C (`crates/a2x-c`):
1. **Non-capturing Closures**: `tk_closure`, `op_create_closure` (empty captures -> C function pointer designator), and `op_call_closure` (indirect call through typed C function pointer + trap propagation), across parameter, local, and call positions.
2. **`Stmt::Fail` (`A2X_TRAP_LANG_ERROR` / `"LangError"`)**: evaluates failure expression, drains statement temps & LIFO locals cleanly (zero leaks!), returns `a2x_fwd_*(A2X_TRAP_LANG_ERROR)`.
3. **Full-Width Checked Numeric Runtime (`i8`, `u8`, `i32`, `u32`, `i64`, `u64`, `f32`, `f64`)**:
   - Checked `add`/`sub`/`mul`/`div`/`rem`/`neg` and bitwise `and`/`or`/`xor`/`shl`/`shr` across all widths plus `f64` (`add`/`sub`/`mul`/`div` trapping ±0/`rem`/`neg`/comparisons/`a2x_f64_bits`), matching RA2C `runtime.rs` trap semantics (`Overflow`, `DivByZero`, `DivOverflow`, `RemByZero`, `RemOverflow`, `InvalidScalar`).
4. **Budget & Cooperative Cancellation Runtime (`A2X_RT_BUDGET`, `A2X_RT_CANCEL`)**:
   - `A2X_TRAP_BUDGET` (`"Budget"`) and `A2X_TRAP_CANCELLED` (`"Cancelled"`) in `a2x_c_rt_runtime.h`.
   - Lazy env configuration (`A2X_RT_BUDGET`, default `16777216`; `A2X_RT_CANCEL=1`), loop back-edge `a2x_rt_poll()` (on `st_loop` fall-through & `st_continue`), call/ctor/str/list budget charging, with zero-charge/zero-poll/zero-alloc cleanup paths.

## Acceptance Criteria
1. Pure-Auto `aa2c/6` compiles cleanly to Spark ARM64 static ELF64 via `prepare_aa2c_native` (zero callbacks into `crates/a2x-c`).
2. Differential parity test suite `crates/a2x-c/tests/aa2c_parity_gap_1546.rs` passes 100% vs RA2C across:
   - Non-capturing closures (higher-order `apply`, `map`/transform, trap propagation through indirect call).
   - `fail` statements (with live owned `Str`/`Record`/`List` proving zero leaks).
   - Full-width numeric ops (`i8`/`u8`/`u32`/`i64`/`u64`/`f32`/`f64` arithmetic, bitwise, shift, overflow/div0 traps).
   - `A2X_RT_BUDGET` exhaustion trap + `A2X_RT_CANCEL=1` cooperative loop cancellation (with live owned resources -> zero leaks!).
   - Both standard (`emit`) and idiomatic (`emit-opt`) modes + double-emit determinism.
3. Full `cargo test --offline --locked -p ace-a2x-c` regression suite remains 100% green.
