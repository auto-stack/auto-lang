# Plan 1387: AGE 2D Typed Script 3.0 FFI Ops (`age2d.script3`)

> **Status**: In Progress -> Done
> **Design**: `d:\autostack\auto-ui\docs\design\autographics\age-2d-phase15-typed-script3-ffi-lsp-dap-design.md` (`D-2D-53`)
> **Worktree**: `D:\autostack\auto-lang-p15` (`plan-1387`)

## Goals
1. Add `CAP_AGE2D_SCRIPT3 = "age2d.script3"` and Script 3.0 strongly-typed FFI service ops (`node2d.*`, `vec2.*`, `state.*`, `phys2d.*`, `coro.*`, `fx2d.*`) to `AGE_GFX_SERVICE_OPS` in `crates/core/src/source/age_resources.rs`.
2. Preserve all 17 frozen UI058 `AGE_GFX_SERVICE_OPS` signatures and credit costs (`query2d.segment=8`, `query2d.sweep=16`, others `1`, `GFX_CALLBACK_CREDIT_BUDGET=32`); charge `0` credits for Script 3.0 ops so node scripts can invoke unlimited math/node/state/coro FFI calls per frame.
3. Update `is_host_symbol` in `crates/av-core/src/age_gfx.rs` (and any `av` host symbol forwarding if present) to dispatch `node2d`, `vec2`, `state`, `phys2d`, `coro`, and `fx2d` symbols to `AgeGfxHost`.
4. Add unit tests verifying `is_host_symbol`, `gfx_credit_cost`, capability checks, and `execute_with_age_gfx` dispatch.

## Verification
- `cargo test -p ace-av-core age_gfx::`
- `cargo test -p ace-av age_gfx::`
- `cargo check -p ace-core`
