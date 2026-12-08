---
id: 1304
title: "FFI-1B: Complete Scalar Types Matrix (i64/u64/u32/f32/f64/char/void)"
status: archived
created: 2026-12-08
owner: agent
branch: plan-1304-dev
worktree: D:/autostack/.wt/lang-1304/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-1B
---

# PLAN-1304: FFI-1B — Complete Scalar Types Matrix (`i64`/`u64`/`u32`/`f32`/`f64`/`char`/`void`)

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gap `G-03`), checked-source `use.c` / `use.rs` FFI calls are restricted to `i32` / `bool` scalars even after `PLAN-1303` (`FFI-1A`) enabled universal multi-argument dispatch.

`PLAN-1304` (`FFI-1B`) opens the full scalar matrix (`i64`, `u64`, `u32`, `f32`, `f64`, `char`, `void`) end-to-end across `foreign-contract`, `core`, `av-core` (`foreign_exec`, `mir_verify`, `av`), `native` (Cranelift), and `auto-bindgen` (`c_import` + `rust_import`), while preserving 100% legacy compatibility when `wide_scalars` is false.

## 2. Acceptance Criteria

- **AC-1 (`foreign-contract` & Downstream)**: `ResKind::{U32, U64, F32, F64, Char}`, `ResOut::{U32, F32, F64, Char, Void}`, `SourceResultKind::{U32, I64, U64, F32, F64, Char, Void}`, and `ResourceSig::wide_scalars` added with exhaustive downstream matches and zero legacy validation regression.
- **AC-2 (`core` & `mir_verify`)**: `foreign_resources.rs`, `verify.rs`, and `mir_verify/mod.rs` accept and check all 7 scalar parameter/return types when `wide_scalars == true`.
- **AC-3 (`AV` Win64 Float+Wide Dynamic Dispatch)**: `foreign_exec::dispatch_dynamic` + `av.rs` pass/return `u32`, `i64`, `u64`, `f32` (preserving raw IEEE-754 `-0.0`/bits across XMM `0..3` and stack `4..15`), `f64`, `char` (validating Unicode scalar and rejecting surrogates with `"foreign.char"`), and `void` (`Value::Unit`).
- **AC-4 (`AC` Cranelift Native & `auto-bindgen`)**: `foreign_lower.rs` + `lower.rs` emit native wide-scalar & float & `void` calls cleanly; `c_import.rs` + `rust_import.rs` parse/shim all 7 types (`uint32_t`/`u32`, `int64_t`/`i64`, `uint64_t`/`u64`, `float`/`f32`, `double`/`f64`, `char32_t`/`char`, `void`/`()`).
- **AC-5 (Parity & Regression Gates)**: `ffi_1b_wide_scalars_1304` passes on `AV/C`, `AV/Rust`, and `AC` Cranelift native PE (`-0.0`, `>i32::MAX` `i64/u64/u32`, mixed float+int slots `0..6`, Unicode `'中'`, `void` side effect, invalid `char` surrogate negative), and existing `auto-bindgen`, `foreign-contract`, `av-core`, `ffi_1a`, `c_import`, `rust_f0`, `source_resources`, `stdlib_autodown_ffi_1293` suites all pass.

## 3. Task Checklist

- [✅] **T-01**: Allocate `PLAN-1304`, commit skeleton on `master`, create `D:/autostack/.wt/lang-1304/{auto-lang,auto-down}` and `D:/autostack/plan-artifacts/plan-1304/`.
- [✅] **T-02**: Extend `foreign-contract` (`resource.rs`, `manual.rs`, `plan.rs`, `typed.rs`) and downstream exhaustive matches.
- [✅] **T-03**: Wire `core` (`foreign_resources.rs`, `verify.rs`), `av-core` (`mir_verify/mod.rs`, `foreign_exec.rs`, `av.rs`), and `native` (`foreign_lower.rs`, `lower.rs`).
- [✅] **T-04**: Extend `auto-bindgen` (`c_import.rs`, `rust_import.rs`) and `ace-av/src/foreign_source.rs`.
- [✅] **T-05**: Add `ffi_1b_wide_scalars_1304.rs`, update audit/roadmap docs, and run all verification gates.
- [✅] **T-06**: Review, merge `--no-ff` to `master`, archive plan, clean artifacts and worktrees.

## §7 验证记录 (Verification Record)

- `cargo test -q --offline -p auto-bindgen`: PASS (21 passed, 0 failed)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract`: PASS (56 unit + 3 conformance passed, 0 failed; frozen `LaneKind::no_f32_lane_exists` preserved)
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av-core foreign_exec`: PASS (16 passed, 0 failed; including `ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char`)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1b_wide_scalars_1304`: PASS (2 passed, 0 failed: V-01 AV/C + V-03 AC Cranelift native PE + V-02 AV/Rust + fallible/char surrogate negatives)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a_multiarg_1303`: PASS (2 passed, 0 failed)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance c_import`: PASS (4 passed, 0 failed)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance rust_f0`: PASS (8 passed, 0 failed)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test source_resources`: PASS (65 passed, 0 failed)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance stdlib_autodown_ffi_1293`: PASS (1 passed, 0 failed)
- `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_avrs_l1_practical_1302`: PASS (2 passed, 0 failed)

## §9 复审记录 (Independent Review Record)

- Verified all AC-1..AC-5 requirements against implementation and observed post-edit test outputs.
- Confirmed `wide_scalars == false` preserves 937 frozen `LaneKind` contracts and existing conformance suites with zero regressions.
- Confirmed `hir_adapter.rs` unit `dst` lowering (matching PLAN-1081 void call convention) and `native/src/lower.rs` same-type float conversion (`f32 -> f32` identity) without temporary workarounds.
- Docs updated: [ffi-capability-gap-audit.md](file:///d:/autostack/auto-lang/docs/specs/auto-abi/ffi-capability-gap-audit.md) (`G-03`), [ace-ffi-completion-roadmap.md](file:///d:/autostack/auto-lang/docs/design/strategy/ace-ffi-completion-roadmap.md) (`FFI-1B`).
