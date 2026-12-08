---
id: 1303
title: "FFI-1A: Universal Multi-Arg ABI & Dynamic/Native Dispatch"
status: archived
created: 2026-12-08
owner: agent
branch: plan-1303-dev
worktree: D:/autostack/.wt/lang-1303/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-1A
---

# PLAN-1303: FFI-1A — Universal Multi-Arg ABI & Dynamic/Native Dispatch

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gap `G-01`), `use.c` / `use.rs` dispatch is currently constrained by the 12-variant `ForeignCallable` enum and legacy 4-param / 1-view limits in `auto-bindgen`, `ace-av-core`, `ace-av`, and `ace-abi`.

`PLAN-1303` (`FFI-1A`) removes the hard arity and single-leading-view bottleneck by introducing `ForeignCallable::Dynamic(DynamicCallable)` across `av-core` (`foreign_exec.rs`, `av.rs`), lifting parameter/view restrictions in `auto-bindgen` (`rust_import.rs`), wiring dynamic admissible fallback in `ace-av` and `ace-abi`, and verifying 0-arg, 2-`str`, and >4-param stack-spilled calls across `AV/C`, `AV/Rust`, and `AC` Cranelift native PE execution.

## 2. Acceptance Criteria

- **AC-1 (Universal Dynamic Dispatch in `ace-av-core`)**: `ForeignCallable::Dynamic(DynamicCallable)` supports arbitrary `0..=16` param combinations (`I32`, `Bool`, `ViewText`, `OutBytes`, and `Pure(I32|Bool)` / `Fallible(ctx: None, out: Some(I32))`) up to 16 physical 64-bit words, with exact identity (`sig_hash`), generation, UTF-8 (all `ViewText` params), byte budget, reentry, panic-flag, and `OutBytes` pin/commit enforcement.
- **AC-2 (`AV` Execution Wiring)**: `av-core/src/av.rs` dispatches `ForeignCallable::Dynamic` for up to 16 source arguments cleanly while keeping all 12 legacy `ForeignCallable` variants backwards compatible.
- **AC-3 (`auto-bindgen` & Loader Wiring)**: `rust_import.rs` allows multiple `&str` params in any order and up to 16 logical/physical params (preserving byte-identical legacy shim output for single leading `&str` shapes); `bind_rust_exports`, `load_prepared_c`, and `open_delivered_avc_session` bind general shapes to `ForeignCallable::Dynamic`.
- **AC-4 (End-to-End Parity)**: `ffi_1a_multiarg_1303` verifies 0-arg, 6-scalar stack-spilled, `(str, str)`, reordered mixed 7-slot, fallible multi-arg, and negative invalid-UTF-8-on-2nd-`str` controls on `AV/C`, `AV/Rust`, and `AC` Cranelift native PE (`cl.exe` + `link_driver`).
- **AC-5 (Zero Regression & Docs)**: `auto-bindgen`, `ace-av-core foreign_exec`, `c_import`, `rust_f0`, `out_frame_1064`, `avc_avrs_l1_practical_1302`, and `stdlib_autodown_ffi_1293` pass; audit & roadmap docs updated.

## 3. Task Checklist

- [x] **T-01**: Allocate `PLAN-1303`, commit skeleton on `master`, create `D:/autostack/.wt/lang-1303/{auto-lang,auto-down}` and `D:/autostack/plan-artifacts/plan-1303/`.
- [x] **T-02**: Implement `ForeignCallable::Dynamic` / `dispatch_dynamic` in `experimental/ace/crates/av-core/src/{foreign_exec.rs,av.rs}` + unit tests.
- [x] **T-03**: Lift multi-view / arity limits in `crates/auto-bindgen/src/rust_import.rs` and wire `Dynamic` in `experimental/ace/crates/{av/src/foreign_source.rs,abi/src/rust_provider.rs}` (plus `_Bool` recognition under `<stdbool.h>` in `c_import.rs`).
- [x] **T-04**: Add `experimental/ace/crates/abi/tests/cases/ffi_1a_multiarg_1303.rs` (`AV/C`, `AV/Rust`, `AC` native parity) and update audit/roadmap docs.
- [x] **T-05**: Run full verification gates in `D:/autostack/.wt/lang-1303/auto-lang`.
- [x] **T-06**: Review, merge `--no-ff` to `master`, archive plan, clean artifacts and worktrees.

## 4. Verification & Review Record

- **Commits**: `12203f3672` on `plan-1303-dev`, merged `--no-ff` into `master`.
- **Verification Gates** (all exited 0 in `D:\autostack\.wt\lang-1303\auto-lang`):
  - `cargo test --manifest-path Cargo.toml -p auto-bindgen`: `19 passed, 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av-core foreign_exec`: `15 passed, 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a_multiarg_1303 -- --nocapture`: `2 passed, 0 failed` (`AV/C`, `AV/Rust`, `AC` Cranelift native PE)
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance c_import`: `4 passed, 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance rust_f0`: `8 passed, 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance out_frame_1064`: `4 passed, 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_avrs_l1_practical_1302`: `2 passed, 0 failed`
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293`: `1 passed, 0 failed`
- **Review & Cleanup**:
  - Backwards compatibility preserved on all 12 legacy `ForeignCallable` variants and legacy shim output digests.
  - `D:/autostack/plan-artifacts/plan-1303/` deleted; `wt-guard.ps1` verified `clean` on both worktrees before removal.
