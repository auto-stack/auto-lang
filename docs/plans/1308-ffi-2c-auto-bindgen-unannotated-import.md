---
id: 1308
title: "FFI-2C: Annotation-Free C Header & Rust Crate Auto-Bindgen Import"
status: executing
created: 2026-12-08
owner: agent
branch: plan-1308-dev
worktree: D:/autostack/.wt/lang-1308/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-2C
---

# PLAN-1308: FFI-2C — `auto-bindgen` Annotation-Free `.h` & Rust Crate Direct Import

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gap `G-07`), existing `c_import` and `rust_import` require manual `// auto-ffi-c` / `//! auto-ffi` annotations on headers and Rust sources. `PLAN-1308` (`FFI-2C`) adds annotation-free automatic extraction for real preprocessed C headers (`c_auto_import`) and unmodified Rust crates (`rust_auto_import` via `syn`), generating safe C/Rust shims for C-strings and non-void handle destructors while explicitly gating raw-pointer functions under `foreign.unsafe-raw-ptr` and skipping unsupported/variadic/generic items with a structured report.

## 2. Acceptance Criteria

- **AC-1 (`UNSAFE_RAW_PTR_CAP` Capability Gate)**: `ace-foreign-contract::resource::UNSAFE_RAW_PTR_CAP` (`"foreign.unsafe-raw-ptr"`) and `ace-core` resolution enforce explicit capability admission for unsafe raw-pointer bindings while reporting actual missing capability names.
- **AC-2 (`c_auto_import`)**: Parses real `cl /EP` preprocessed C headers (`extern "C"`, attributes/calling conventions, transitive typedef chains, opaque structs, `CStructDef`, `CEnumDef`, function prototypes), avoids destructor name-guessing (only explicit `config.handles` bind as `TypedHandle` with non-void drop shims), emits safe `const char*` -> `ViewText`/`OwnedStr` C shims, skips variadics/unsupported items cleanly, and gates raw pointers on `allow_unsafe` + `UNSAFE_RAW_PTR_CAP`.
- **AC-3 (`rust_auto_import`)**: Uses `syn` (offline) to inspect unmodified Rust crate sources, extracting `#[repr(C)]` structs, `#[repr(i32|u32)]` enums, auto-discovered `Box<H>` RAII handles, `Result`/`Option`, scalars/`String`/`Vec<u8>`, skipping generics/async/variadics cleanly, gating `unsafe fn` / raw pointers on `allow_unsafe` + `UNSAFE_RAW_PTR_CAP`, and emitting standalone `extern crate` shims.
- **AC-4 (`ace-abi` Host Integration)**: `ctool::preprocess_c_with_includes` / `compile_c_with_includes` and `rust_provider::{open_c_provider_auto, build_c_auto_dll, open_rust_crate_auto}` build and load unmodified C headers/sources and unmodified Rust crates.
- **AC-5 (End-to-End Conformance & Regressions)**: `ffi_2c_auto_bindgen_1308` verifies unmodified upstream `sqlite3.h` (real amalgamation 3.46.0) + `zstd`-faithful header (`AV/C` & `AC` Cranelift PE) and unmodified external Rust crate (`AV/Rust`), including unsafe capability gating and legacy zero-regression.

## 3. Task Checklist

- [ ] **T-01**: Allocate `PLAN-1308`, create worktree group `D:/autostack/.wt/lang-1308/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1308/`.
- [ ] **T-02**: Add `UNSAFE_RAW_PTR_CAP` to `ace-foreign-contract` and surface missing capability names in `ace-core`.
- [ ] **T-03**: Implement `crates/auto-bindgen/src/c_auto_import.rs` with real C tokenizer/parser, shim generator, report, and unit tests.
- [ ] **T-04**: Add `syn` to `crates/auto-bindgen` and implement `crates/auto-bindgen/src/rust_auto_import.rs` with external crate shim support and unit tests.
- [ ] **T-05**: Integrate `preprocess_c_with_includes`, `open_c_provider_auto`, `build_c_auto_dll`, and `open_rust_crate_auto` in `ace-abi`.
- [ ] **T-06**: Add `ffi_2c_auto_bindgen_1308.rs` (`v01..v04`) and update `ffi-capability-gap-audit.md` + `ace-ffi-completion-roadmap.md`.
- [ ] **T-07**: Run all verification gates, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

(Pending execution.)

## §9 复审记录 (Independent Review Record)

(Pending execution.)
