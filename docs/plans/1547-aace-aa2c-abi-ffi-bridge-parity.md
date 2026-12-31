# PLAN-1547: AA2C-07 — Public C ABI Export Wrapper + Advanced Resource FFI + `ace-a2x-c` Driver Switch (100% RA2C Parity)

- **Status**: In Progress
- **Owner**: AACE / AA2C
- **Parent Goal**: Close the final parity gaps between pure-Auto **AA2C** (`aa2c/`, zero Rust `crates/a2x-c` callbacks) and Rust **RA2C** (`crates/a2x-c/`), achieving 100% functional parity.

## Scope
1. **Public C ABI Export Wrapper (`aa2c emit-c-abi <hir> <out>`, `aa2c/core/c_abi.at`)**:
   - Mirror RA2C `crates/a2x-c/src/abi_scalar.rs` (`LIBRARY_FILESET_SCHEMA`, `abi_export.h`, `library.c`, `generated.c`, runtime header, `manifest.json`).
   - Emit public fallible C ABI wrappers `int32_t <pkg>_<fn>(void* ctx, <params...>, <ret>* out, int32_t* reason)` (with `ViewText` `(const uint8_t*, size_t)` and closed scalar `RecConst`/`RecMut` views) that NEVER leak `a2x_result` across the public boundary.
   - Map `a2x_trap_code` enum explicitly to frozen negative status codes (`-101` Overflow, `-102` DivByZero, `-103` DivOverflow, `-104` RemByZero, `-105` RemOverflow, `-100` Unknown) while preserving the raw trap code in `*reason`.
2. **Advanced Resource FFI (`aa2c/core/c_ffi_res.at` + `c_emit.at` + `c_runtime.at`)**:
   - Mirror RA2C `crates/a2x-c/src/lower_coll.rs` advanced foreign resource lanes:
     - Wide scalar lanes (`i8`/`u8`/`u32`/`i64`/`u64`/`f32`/`f64`/`char`/`handle`/`rawptr`/`cenum`).
     - Borrowed views (`view_text` -> `(const uint8_t*, uint64_t)`, `view_bytes` -> `(const uint8_t*, uint64_t)`).
     - Record value/pointer lanes (`rec_val:<Rec>`, `rec_const:<Rec>`, `rec_mut:<Rec>`, `rec_out:<Rec>`) with field pack/unpack and commit-on-success writeback.
     - Owned return buffers (`owned_str`, `owned_bytes`) using `AceOwnedBuf` + `drop_fn` release even on failure/trap.
     - Typed list slices (`slice_const:<elem>`, `slice_mut:<elem>`, `slice_out:<elem>`) with staging buffer + writeback + cleanup.
     - Cooperative async completion (`async:` prefix on `ret_spec`) with `a2x_async_slot`, `a2x_async_done_cb`, and `a2x_async_slot_wait`.
3. **Opt-in `ace-a2x-c` Driver Bridge (`crates/a2x-c/src/aa2c_bridge.rs`)**:
   - Expose `CBackendKind::{Ra2c, Aa2c}` (keeping `Ra2c` default so RACE production paths are untouched).
   - Provide `serialize_checked_to_aa2c_hir(&CheckedModule, &str)` and `emit_fileset_via_aa2c(...)` so callers in `ace-a2x-c` can invoke the pure-Auto `aa2c` binary directly with typed Rust APIs.
4. **End-to-End Parity Verification (`crates/a2x-c/tests/aa2c_full_parity_1547.rs`)**:
   - Real C caller linking & executing `aa2c emit-c-abi` output (`abi_export.h` + `library.c` + `generated.c`), verifying 0-success, negative trap-code table (`-101..-105`, `*reason`), `ViewText`, and `RecConst`/`RecMut` parity against RA2C `abi_scalar`.
   - Real C foreign library linking & executing `aa2c` advanced resource FFI (`view_text`, `view_bytes`, `rec_val`, `rec_mut`, `owned_str`, `owned_bytes`, `slice_mut`, `async` completion) with 0 leaks.
   - `ace-a2x-c::aa2c_bridge` end-to-end test (`CBackendKind::Aa2c` vs `CBackendKind::Ra2c` parity + default remains `Ra2c`).
   - Full `cargo test --offline --locked -p ace-a2x-c` green with unified pure-Auto `aa2c/7` binary.
