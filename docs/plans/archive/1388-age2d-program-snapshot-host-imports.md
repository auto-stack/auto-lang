# Plan 1388: ProgramSnapshot & UnitView Support for AGE Host Imports

> **Status**: In Progress -> Done
> **Worktree**: `D:\autostack\auto-lang-p15-dap` (`plan-1388`)

## Goals
1. Exempt AGE graphics/script3 host imports (`age_gfx::is_host_symbol(&sym)`) from `ProgramSnapshot`'s link-time closure check (`link_with_maps_and_previous` & `link_lazy`) in `crates/av-core/src/program_snapshot.rs`.
2. Add `ModuleView::import_symbol_at(&self, func: u32, idx: u32)` in `crates/av-core/src/av.rs` and implement it for `UnitView<'_>` in `program_snapshot.rs` so stepped `ProgramSnapshot` execution (`PausedRun`) resolves per-unit host import symbols cleanly.

## Verification
- `cargo test --manifest-path D:\autostack\auto-lang-p15-dap\Cargo.toml -p ace-av-core --lib`
