---
id: 1309
title: "FFI-3A: General Callback & Closure userdata Bridge + Storable / Cross-Thread Lease Registry"
status: archived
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

- [x] **T-01**: Allocate `PLAN-1309`, create worktree group `D:/autostack/.wt/lang-1309/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1309/`.
- [x] **T-02**: Extend `ace-foreign-contract` (`CallbackVal`, `CallbackMode`, `CallbackSig`, `ResKind::GeneralCallback`, `STORABLE_CALLBACK_CAP`) and update exhaustive `ResKind` matches.
- [x] **T-03**: Wire `GeneralCallback` in `ace-core`, `ace-av-core` (`mir_verify`/`ownership`), and `ace-av`.
- [x] **T-04**: Implement `ace-av-core::callback_bridge` (Win64 trampoline pool, `CallbackLeaseRegistry`, `SendClosureSnapshot`) and integrate into `foreign_exec.rs` + `av.rs`.
- [x] **T-05**: Extend `ace-collections-runtime` (Win32 TLS `CURRENT_ENV`, `SRWLOCK` lease registry, `mn_coll_env_stage_share`, `ace_foreign_utf8_check`) and `ace-native` (`foreign_lower.rs`, `emit.rs`, `lower.rs`).
- [x] **T-06**: Extend `auto-bindgen` (`c_import.rs`, `c_auto_import.rs`, `rust_import.rs`) for multi-signature, `userdata`, and `storable` callbacks.
- [x] **T-07**: Add `ffi_3a_general_callback_1309.rs` (`v01..v05`) and update `ffi-capability-gap-audit.md` + `ace-ffi-completion-roadmap.md`.
- [x] **T-08**: Run all verification gates sequentially, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

- **Branch / Merge Commit**: `plan-1309-dev` commit `32877e856f` merged `--no-ff` onto `master`.
- **Sequential Verification Gates (0 failures, 0 new warnings in modified files)**:
  1. `cargo test -q --offline --manifest-path Cargo.toml -p auto-bindgen`: **33 passed; 0 failed** (0.03s) — includes fix for 20GB+ OOM infinite loop in `rust_import.rs` `require_pub_fn_signature` (`while p_i < raw_list.len()` where `continue` arms previously skipped incrementing `p_i`).
  2. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract`: **63 passed** (60 lib + 3 integration); 0 failed.
  3. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-core foreign_resources`: **6 passed; 0 failed**.
  4. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-av-core callback`: **5 passed; 0 failed**.
  5. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-native --lib foreign`: **0 failed** (clean compile).
  6. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_3a_general_callback_1309`: **5 passed; 0 failed** (5.40s) (`v01` AV/C multi-sig + `c_auto_import` + `Sync` fail-closed, `v02` AV/C storable + `CreateThread` + lease revoke + generation advance, `v03` AV/Rust + `std::thread::spawn` + revoke, `v04` AC Win64 PE closures + `qsort_s` + `CreateThread` + lease revoke/gen advance, `v05` legacy `Callback` zero-regression).
  7. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2c`: **4 passed; 0 failed** (8.93s).
  8. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2b`: **5 passed; 0 failed** (1.33s).
  9. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2a`: **4 passed; 0 failed** (1.57s).
  10. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1c`: **3 passed; 0 failed** (1.68s).
  11. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1b`: **2 passed; 0 failed** (1.11s).
  12. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a`: **2 passed; 0 failed** (1.02s).
  13. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance c_import`: **4 passed; 0 failed** (2.21s).
  14. `cargo test -q --offline --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance rust_f0`: **8 passed; 0 failed** (1.89s).

## §9 复审记录 (Independent Review Record)

- **AC-1..AC-5 Verified**: All 5 acceptance criteria verified against committed code (`32877e856f`), covering `CallbackSig` / `GeneralCallback` / `STORABLE_CALLBACK_CAP`, `ace-core` / `mir_verify` / `ace-av`, Win64 `av-core::callback_bridge` trampoline pool + `SendClosureSnapshot`, `collections-runtime` TLS `CURRENT_ENV` + `SRWLOCK` lease registry + `ace-native` PE lowering, and `auto-bindgen` C/Rust general callbacks.
- **Code Quality & Hygiene**: Diff audited across all 39 files — 0 stray `println!`/`eprintln!`/`dbg!`/TODOs, 0 workarounds, 0 new warnings in modified files; fixed real root causes in `cst/project.rs` (borrowed `str` in Auto-profile lambda params), `av.rs` (frame unwind on failed callback dispatch), `callback_bridge.rs` (generation-filtered `session_has_active_callbacks`), and `native/src/lower.rs` (zeroing `MirType::Closure` slots and pooling userdata-less `Sync` callbacks).
- **Docs & Cleanup**: `docs/specs/auto-abi/ffi-capability-gap-audit.md` (`G-08` closed) and `docs/design/strategy/ace-ffi-completion-roadmap.md` (`FFI-3A` completed) updated; `D:/autostack/plan-artifacts/plan-1309/` removed and worktrees cleaned after `wt-guard.ps1` clean check.
