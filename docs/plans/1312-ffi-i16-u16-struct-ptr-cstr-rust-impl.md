---
id: 1312
title: "FFI Ergonomics & Coverage: i16/u16, Struct Pointer & const char* Fields, and Rust impl Methods"
status: executing
created: 2026-12-09
owner: agent
branch: plan-1312-dev
worktree: D:/autostack/.wt/lang-1312/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-i16-u16-ptr-cstr-impl
---

# PLAN-1312: FFI Ergonomics & Coverage (`i16`/`u16`, Struct Pointer & `const char*` Fields, Rust `impl` Methods)

## 1. Goal & Background

Complete Item 2 of the post-FFI-3B hidden-defect remediation:
1. **`i16` / `u16` FFI support**: Add `CFieldType::{I16, U16}` and `SliceElem::{I16, U16}` (checked-source `i32`/`u32` projection so unmodified C/Rust `int16_t`/`uint16_t`/`i16`/`u16` structs, typed slices, params, and returns work across `auto-bindgen`, `ace-foreign-contract`, `ace-core`, `AV`, `AC`, `A2R`, `A2C`).
2. **Struct pointer & C-string fields**: Add `CFieldType::RawPtr` (gated by `UNSAFE_RAW_PTR_CAP` / `allow_unsafe`) and `CFieldType::CStr` (`const char*` / `*const c_char`, Safe class with NUL-terminated keepalive allocation on pack & NULL-safe UTF-8 decode on unpack; rejected on `async_completion = true` entries) across all importers and all 4 backends (`AV`, `AC`, `A2R`, `A2C`).
3. **Rust `impl` method auto-import**: Extend `rust_auto_import` & `rust_import` (`RustImplCall`) so inherent `impl Type` public methods (`new`, `&self`, `&mut self`, `self` methods) auto-flatten as `Type_method(...)` for both opaque RAII handles and `#[repr(C)]` structs.

## 2. Acceptance Criteria

- **AC-1 (`ace-foreign-contract` & `ace-core`)**: `CFieldType::{I16, U16, RawPtr, CStr}` and `SliceElem::{I16, U16}` validate layout/offsets accurately; `requires_unsafe_raw_ptr()` recurses into struct `RawPtr` fields (`UNSAFE_RAW_PTR_CAP` enforced); `async_completion` rejects `RecVal` with `CStr`.
- **AC-2 (`auto-bindgen`)**: `c_auto_import` / `c_import` / `rust_import` / `rust_auto_import` support `i16`/`u16`, `RawPtr`, `CStr` struct fields and `i16`/`u16` slices/scalars; `rust_auto_import` auto-imports public inherent `impl Type` methods with `RustImplCall` (`Type_method(...)`).
- **AC-3 (4-Backend Marshaling `AV`/`AC`/`A2R`/`A2C`)**: All 4 backends marshal `I16`, `U16`, `RawPtr`, `CStr` struct fields and `SliceElem::{I16, U16}` identically, with `CStr` keepalive freed after calls and `NULL -> ""` unpack.
- **AC-4 (Tests & Offline Gates)**: `ffi_i16_ptr_cstr_impl_1312` (`V-01` 4-backend C parity + `V-02` AV/AC Rust `impl` methods) plus all 8 affected offline gates pass with zero new compiler warnings.

## 3. Task Checklist

- [ ] **T-00**: Provision `PLAN-1312`, bump `.next-id`, create worktree group `D:/autostack/.wt/lang-1312/{auto-lang,auto-down}`, and `D:/autostack/plan-artifacts/plan-1312/`.
- [ ] **T-01**: Extend `ace-foreign-contract` (`CFieldType`, `SliceElem`, `requires_unsafe_raw_ptr`, async `CStr` reject) and `ace-core` (`foreign_resources.rs`, `verify.rs`).
- [ ] **T-02**: Extend `auto-bindgen` (`c_auto_import.rs`, `c_import.rs`, `rust_import.rs`, `rust_auto_import.rs`) for `i16`/`u16`, `RawPtr`/`CStr` fields, and `RustImplCall` inherent `impl` methods.
- [ ] **T-03**: Implement 4-backend marshaling across `av-core`, `collections-runtime`, `ace-native`, `a2x-rust`, and `a2x-c`.
- [ ] **T-04**: Add `experimental/ace/crates/abi/tests/cases/ffi_i16_ptr_cstr_impl_1312.rs` (`V-01` 4-backend C parity, `V-02` Rust `impl` methods AV+AC).
- [ ] **T-05**: Run all 8 offline gates sequentially, audit diff, commit, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

(Pending execution.)

## §9 复审记录 (Independent Review Record)

(Pending execution.)
