---
id: 1309
title: "FFI-3A: General Callback & Closure userdata Bridge + Storable / Cross-Thread Lease Registry"
status: executing
created: 2026-12-08
owner: agent
branch: plan-1309-dev
worktree: D:/autostack/.wt/lang-1309/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-3A
---

# PLAN-1309: FFI-3A — General Callback & Closure `userdata` Bridge + Storable / Cross-Thread Lease Registry

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gap `G-08`), existing callbacks are restricted to a single legacy `(i32, i32) -> i32` synchronous named-fn bridge (`ResKind::Callback` + `SYNC_CALLBACK`). `PLAN-1309` (`FFI-3A`) introduces general multi-signature callbacks (`ResKind::GeneralCallback(CallbackSig)`), closure capture / `userdata` forwarding across both `AV` (Win64 static trampoline pool + `CallbackLeaseRegistry` with `SendClosureSnapshot` cross-thread dispatch) and `AC` (Cranelift C-ABI callback trampolines + `ace-collections-runtime` `SRWLOCK` lease registry), plus `auto-bindgen` support for arbitrary C callback typedefs and Rust `extern "C" fn` parameters while keeping `ResKind::Callback` zero-regression.

## 2. Acceptance Criteria

- **AC-1 (`CallbackSig` Contract & Capability Gate)**: `ace-foreign-contract` adds `CallbackVal`, `CallbackMode::{Sync, Storable}`, `CallbackSig`, `ResKind::GeneralCallback`, `ResourceSig::general_callbacks`, and `STORABLE_CALLBACK_CAP` (`"foreign.storable-callback"`), failing closed when storable callbacks lack explicit capability.
- **AC-2 (Core, MIR Verify & AV Compilation)**: `ace-core`, `ace-av-core` (`mir_verify`/`ownership`), and `ace-av` type-check and compile arbitrary `CallbackSig` closure types (`f64`, `i64`, `ViewText`, `ViewBytes`, `RawPtr`, `Void`, scalars) with explicit closure environments (`Move` & `Shared`).
- **AC-3 (`AV` Trampoline Pool & Cross-Thread `CallbackLeaseRegistry`)**: `ace-av-core` provides a Win64 x86_64 trampoline pool (userdata-less pool + explicit `userdata_pos` trampolines) and generation-guarded `CallbackLeaseRegistry` supporting same-thread live VM invocation, `SendClosureSnapshot` cross-thread OS worker execution, non-Send capture rejection, and fail-closed revocation / stale-generation trapping.
- **AC-4 (`AC` Native PE Closures & `collections-runtime` Lease Registry)**: `ace-collections-runtime` replaces static `CURRENT_ENV` with Win32 TLS and provides an `SRWLOCK`-protected callback lease registry + `mn_coll_env_stage_share`; `ace-native` lowers `CreateClosure`/`EnvGet`/`CallClosure` and general C-ABI Cranelift callback trampolines for native Win64 PE parity.
- **AC-5 (`auto-bindgen` & End-to-End Conformance)**: `c_import`, `c_auto_import`, and `rust_import` import multi-signature/userdata/storable callbacks cleanly; `ffi_3a_general_callback_1309` verifies `qsort`/iterators with capturing closures, cross-thread Win32 `CreateThread` & Rust `std::thread::spawn`, early revocation & stale generation fail-closed checks on `AV/C`, `AV/Rust`, and `AC` PE, plus legacy `Callback` zero-regression.

## 3. Task Checklist

- [ ] **T-01**: Allocate `PLAN-1309`, create worktree group `D:/autostack/.wt/lang-1309/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1309/`.
- [ ] **T-02**: Extend `ace-foreign-contract` (`CallbackVal`, `CallbackMode`, `CallbackSig`, `ResKind::GeneralCallback`, `STORABLE_CALLBACK_CAP`) and update exhaustive `ResKind` matches.
- [ ] **T-03**: Wire `GeneralCallback` in `ace-core`, `ace-av-core` (`mir_verify`/`ownership`), and `ace-av`.
- [ ] **T-04**: Implement `ace-av-core::callback_bridge` (Win64 trampoline pool, `CallbackLeaseRegistry`, `SendClosureSnapshot`) and integrate into `foreign_exec.rs` + `av.rs`.
- [ ] **T-05**: Extend `ace-collections-runtime` (Win32 TLS `CURRENT_ENV`, `SRWLOCK` lease registry, `mn_coll_env_stage_share`, `ace_foreign_utf8_check`) and `ace-native` (`foreign_lower.rs`, `emit.rs`, `lower.rs`).
- [ ] **T-06**: Extend `auto-bindgen` (`c_import.rs`, `c_auto_import.rs`, `rust_import.rs`) for multi-signature, `userdata`, and `storable` callbacks.
- [ ] **T-07**: Add `ffi_3a_general_callback_1309.rs` (`v01..v05`) and update `ffi-capability-gap-audit.md` + `ace-ffi-completion-roadmap.md`.
- [ ] **T-08**: Run all 13 verification gates sequentially, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

(Pending execution.)

## §9 复审记录 (Independent Review Record)

(Pending execution.)
