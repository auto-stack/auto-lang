# PLAN-1274 Independent Review Report (T-06)

- **Plan**: `PLAN-1274` — Windows ACE CLI、服务与 Rust 转译默认切换
- **Reviewer**: Independent `research` subagent (`702a31d5-2d76-4302-a809-21aff3e267db`)
- **Date**: 2026-12-07
- **Final Verdict**: **approved**

## Reviewed Revisions

- `auto-lang`: `3cf454e9b1` (Rust sources unchanged vs Stage 1 `cargo t all` frozen commit `3f9a9926f30c`)
- `auto-man`: `659ac25` (following initial `116ce20` review fix)
- `auto-shell`: `e5aea62` (following initial `590171b` review fix)
- `auto-web`: `9f2f1d4`

## Per-AC Audit

| AC | Result | Notes |
|---|---|---|
| `AC-MAP` | PASS | CLI-01..CLI-06 mapped; all 5 PLAN-1275 handoff boundaries verified intact in source. |
| `AC-CLI` | PASS | `ace.engine/legacy-retired`, `ace.engine/unknown-engine`, `ace.config/legacy-retired`, `ace.config/unknown-engine`, `ace.service/vm-retired` enforced; `man-install.py` `ace-candidate` stages `experimental/ase-m0`. |
| `AC-RUST` | PASS | Initial blocking finding (`cmd_watch.rs:482` still gating on `crate::ace_candidate::selected()`) fixed in `659ac25`; `cmd_trans.rs`, `cmd_watch.rs`, and `target.rs` all validate via `rust_engine::validate_choice()` and route default Windows builds to ACE A2R. |
| `AC-HOST` | PASS | `auto-shell` defaults `ScriptEngine` to `Av`, removes `AutovmReplSession` from `Shell`, and refuses `autovm` with `ash.engine/autovm-retired` across CLI, worker, and HTTP API; `auto-web` decouples `code_region_mask` from `RustTrans` and enforces `ace.web/legacy-retired` / `ace.web/unknown-engine`. |
| `AC-REVIEW` | PASS | Re-verified after fixes with `verdict: approved`. |

## Handoff Boundaries Confirmed for PLAN-1275

1. `auto-man/crates/auto/src/cmd_run.rs`: `ui_lane` (`run_file_dynamic_ui`) deferral for dynamic UI scripts.
2. `auto-man/crates/auto-man-runtime/src/http_service.rs`: `serve_vm` (`#[allow(dead_code)]`, refused at dispatch).
3. `auto-web/crates/auto-web/src/api_gen.rs`: non-A-slice `RustTrans` handler emission (`db.at`/custom structs).
4. `auto-lang/crates/auto-gen/src/`: standalone `AutoInterpreter` sites (`lib.rs`, `data.rs`, `template.rs`, `test_framework.rs`, `bin/autogen.rs`; excluded from `auto-man` modularity closures).
5. `auto-shell/ash-gui/ash-server/src/backend.rs`: `auto_lang::vm::backend_abi` cdylib host ABI boundary.
