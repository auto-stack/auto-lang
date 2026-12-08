---
id: 1308
title: "FFI-2C: Annotation-Free C Header & Rust Crate Auto-Bindgen Import"
status: archived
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

- [✅] **T-01**: Allocate `PLAN-1308`, create worktree group `D:/autostack/.wt/lang-1308/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1308/`.
- [✅] **T-02**: Add `UNSAFE_RAW_PTR_CAP` to `ace-foreign-contract` and surface missing capability names in `ace-core`.
- [✅] **T-03**: Implement `crates/auto-bindgen/src/c_auto_import.rs` with real C tokenizer/parser, shim generator, report, and unit tests.
- [✅] **T-04**: Add `syn` to `crates/auto-bindgen` and implement `crates/auto-bindgen/src/rust_auto_import.rs` with external crate shim support and unit tests.
- [✅] **T-05**: Integrate `preprocess_c_with_includes`, `open_c_provider_auto`, `build_c_auto_dll`, and `open_rust_crate_auto` in `ace-abi`.
- [✅] **T-06**: Add `ffi_2c_auto_bindgen_1308.rs` (`v01..v04`) and update `ffi-capability-gap-audit.md` + `ace-ffi-completion-roadmap.md`.
- [✅] **T-07**: Run all verification gates, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

Sequential final verification gates run on `D:/autostack/.wt/lang-1308/auto-lang` at commit base before `f0dcb0302a` (all passed with exit code 0, zero warnings in new/modified files):

1. `cargo test -q --offline --manifest-path .../Cargo.toml -p auto-bindgen` → **30 passed; 0 failed**
2. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-foreign-contract` → **62 passed (59 lib + 3 tests); 0 failed**
3. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-core foreign_resources` → **5 passed; 0 failed** (159+1172 filtered out)
4. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2c_auto_bindgen_1308` → **4 passed; 0 failed** (307 filtered out; covers unmodified `sqlite3.h` 3.46.0 on `AV/C`, unmodified `zstd`-faithful header on `AV/C` + `AC` Win64 PE + `UNSAFE_RAW_PTR_CAP` negative/positive gating, unmodified Rust crate `rlib` + shim on `AV/Rust` + unsafe gating, and legacy parity)
5. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2b_typed_handle_raii_result_1307` → **5 passed; 0 failed** (306 filtered out)
6. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2a_repr_c_struct_enum_1306` → **4 passed; 0 failed** (307 filtered out)
7. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1c_owned_str_bytes_1305` → **3 passed; 0 failed** (308 filtered out)
8. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1b_wide_scalars_1304` → **2 passed; 0 failed** (309 filtered out)
9. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a_multiarg_1303` → **2 passed; 0 failed** (309 filtered out)
10. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance c_import` → **4 passed; 0 failed** (307 filtered out)
11. `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance rust_f0` → **8 passed; 0 failed** (303 filtered out)

## §9 复审记录 (Independent Review Record)

- **Checklist Audit (AC-1 ~ AC-5)**: All 5 acceptance criteria verified against code and conformance runs (`f0dcb0302a`, merged as `b3ef74cb22`). No annotation comments (`// auto-ffi-c` / `//! auto-ffi`) required for `c_auto_import` or `rust_auto_import`.
- **Workaround / Debt Scan**: Zero temporary workarounds. C preprocessor output is bounded at 8 MiB; reserved CRT internal symbols (`_*` / `__*`) from UCRT headers are filtered unless explicitly listed in `include_symbols`; unsafe raw-pointer/fn symbols fail closed unless `allow_unsafe` + `UNSAFE_RAW_PTR_CAP` (`foreign.unsafe-raw-ptr`) are both granted; destructor auto-guessing is prohibited (only explicit `config.handles` bind as `TypedHandle`).
- **Health Check**: Zero compiler warnings across all added/modified files (`c_auto_import.rs`, `rust_auto_import.rs`, `ffi_2c_auto_bindgen_1308.rs`, `rust_provider.rs`, `ctool.rs`, `foreign_source.rs`, `resource.rs`); both `Cargo.lock` and `experimental/ace/Cargo.lock` updated cleanly with `syn 2.0.119` (offline cached).
- **Verdict**: Approved for archive (`status: archived`).
