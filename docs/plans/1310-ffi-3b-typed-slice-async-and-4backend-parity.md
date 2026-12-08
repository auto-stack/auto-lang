---
id: 1310
title: "FFI-3B: Typed Slice Views, Controlled Ptr<T>, Async FFI Completion, and 4-Backend Parity"
status: executing
created: 2026-12-09
owner: agent
branch: plan-1310-dev
worktree: D:/autostack/.wt/lang-1310/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-3B
---

# PLAN-1310: FFI-3B — Typed Slice Views (`&[T]`/`&mut [T]`), Controlled `Ptr<T>`, Async FFI Completion, and 4-Backend Parity

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gaps `G-09`, `G-10`), `PLAN-1310` (`FFI-3B`) completes the final phase of the ACE FFI completion roadmap:
1. **`G-09` Typed Slice Views & Controlled `Ptr<T>`**: Add `SliceElem`, `ResKind::TypedSlice { elem, role }` (2-word `(ptr, elem_len)` ABI over scalars & flat `#[repr(C)]` records with error-branch rollback on `&mut [T]`), and `ResKind::RawPtr { elem, mutable }` (gated by `UNSAFE_RAW_PTR_CAP`).
2. **`G-10` Async FFI (`CompletionPorts` <-> `async`/`await` + `CancelScope`)**: Add `ASYNC_FFI_CAP = "foreign.async"` and `ResourceSig::async_completion` bridging OS worker completion callbacks to `CompletionPorts` (AV) and `SRWLOCK`/`CONDITION_VARIABLE` port slots (AC `collections-runtime`), with clean cancellation (`Registered -> Cancelled -> Released -> LateDropped`, UAF-safe) and deadline bounds.
3. **`G-10` 4-Backend Uniform Parity (`AV`/`AC`/`A2R`/`A2C`)**: Extend `auto-bindgen` (`c_import`, `c_auto_import`, `rust_import`), `ace-a2x-rust`, and `ace-a2x-c` for wide scalars, `ViewBytes`, `TypedSlice`, `RawPtr`, `RecVal`/`RecPtr`/`CEnum`, `TypedHandle`, and owned `Str`/`Bytes`, verified by an end-to-end 4-backend same-source conformance suite (`ffi_3b_slice_async_parity_1310`).

## 2. Acceptance Criteria

- **AC-1 (`ace-foreign-contract`)**: `ASYNC_FFI_CAP`, `SliceElem`, `ResKind::TypedSlice`, `ResKind::RawPtr`, `ResourceSig::typed_slices`, and `ResourceSig::async_completion` validate cleanly across all callers.
- **AC-2 (`ace-core` / `mir_verify` / `ace-av`)**: Foreign declarations project `TypedSlice` (`List<T>`), `RawPtr` (`u64` + `UNSAFE_RAW_PTR_CAP`), and `async_completion` (`ASYNC_FFI_CAP`).
- **AC-3 (`AV` & `AC` Runtimes)**: Zero-copy/contiguous element marshaling + error rollback for `&[T]`/`&mut [T]` (`f32`, `i32`, `repr(C)` structs), controlled `RawPtr`, and UAF-free OS-thread async completion + cancellation across both `AV` and `AC` Win64 PE.
- **AC-4 (`auto-bindgen`, `A2R`, `A2C`)**: C & Rust importers recognize typed slices, raw ptrs, and `async=true`; `A2R` (`rustc`) and `A2C` (`cl.exe`) execute shared foreign programs matching `AV`/`AC` identically.
- **AC-5 (End-to-End Parity & Gates)**: `ffi_3b_slice_async_parity_1310` (`v01..v05`) and all 17 sequential regression gates pass with 0 failures and 0 new warnings.

## 3. Task Checklist

- [ ] **T-01**: Provision `PLAN-1310`, worktree group `D:/autostack/.wt/lang-1310/{auto-lang,auto-down}`, and `D:/autostack/plan-artifacts/plan-1310/`.
- [ ] **T-02**: Extend `ace-foreign-contract` (`ASYNC_FFI_CAP`, `SliceElem`, `ResKind::TypedSlice`, `ResKind::RawPtr`, `typed_slices`, `async_completion`).
- [ ] **T-03**: Wire `TypedSlice`, `RawPtr`, and `async_completion` in `ace-core`, `ace-av-core::mir_verify`, `ace-av`, and `ace-native::foreign_lower`.
- [ ] **T-04**: Implement `AV` runtime support (`foreign_exec.rs` + `av.rs`) for `TypedSlice`, `RawPtr`, and `AsyncPortWaiter` (`CompletionPorts` + cancel/late-drop).
- [ ] **T-05**: Implement `AC` runtime (`collections-runtime` slice/async port primitives + `ace-native` lowering).
- [ ] **T-06**: Extend `auto-bindgen`, `ace-a2x-rust`, and `ace-a2x-c` for 4-backend FFI parity.
- [ ] **T-07**: Add `ffi_3b_slice_async_parity_1310.rs` (`v01..v05`) and update `ffi-capability-gap-audit.md` + `ace-ffi-completion-roadmap.md`.
- [ ] **T-08**: Run all 17 verification gates sequentially, audit, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

(Pending execution.)

## §9 复审记录 (Independent Review Record)

(Pending execution.)
