---
id: 1306
title: "FFI-2A: repr(C) Struct & Enum Cross-Boundary Interop"
status: archived
created: 2026-12-08
owner: agent
branch: plan-1306-dev
worktree: D:/autostack/.wt/lang-1306/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-2A
---

# PLAN-1306: FFI-2A — `#[repr(C)]` Struct & Enum Cross-Boundary Interop

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gap `G-04`), legacy `FieldKind` only admits `{I32, Bool}` flat borrowed pointers (`const S*`), blocking real C/Rust structs containing `i8`/`u8`/`u32`/`i64`/`u64`/`f32`/`f64`/`char`, nested sub-structs, fixed-size arrays, C enums/bitflags, by-value struct parameter passing (Win64 GP register `<=8B` pow2 vs indirect pointer), and by-value struct returns (Win64 `RAX` vs leading hidden `sret` pointer in `RCX` vs fallible `S* out`).

`PLAN-1306` (`FFI-2A`) implements `CFieldType`, `CStructDef` (MSVC x64 `layout()`), `CEnumDef`, `ResKind::{RecVal, RecPtr, CEnum}`, `ResOut::{RecVal, CEnum}`, and `ResourceSig::repr_c` across `foreign-contract`, `core`, `av-core`, `native`, `auto-bindgen`, and `abi`.

## 2. Acceptance Criteria

- **AC-1 (`foreign-contract` & `core`)**: `CFieldType` (10 scalars, `CEnum`, nested `Struct`, fixed `Array`), `CStructDef::layout()` (exact MSVC x64 alignment/offsets/tail padding), `CEnumDef`, `ResKind::{RecVal, RecPtr, CEnum}`, `ResOut::{RecVal, CEnum}`, and opt-in `ResourceSig::repr_c` added while preserving 937 `LaneKind`, legacy 939 `FieldKind`/`Rec`, and legacy manifests byte-identical. `core` maps records/fields/lists/enums cleanly and enforces `.mut` borrow on `Mut`/`Out` `RecPtr`.
- **AC-2 (`AV` Win64 ABI Dynamic Dispatch)**: `av-core` (`mir_verify`, `foreign_exec`, `av`) supports `RecVal` (reg-sized `<=8B` pow2 vs indirect ptr), `RecPtr` (`Const`/`Mut`/`Out` with rollback on fallible error), `CEnum`, and `ResOut::RecVal` (`RAX` vs hidden leading `sret` ptr vs fallible `out` ptr) + `foreign.bool`/`foreign.char`/`foreign.array-len` boundary checks.
- **AC-3 (`AC` Cranelift Native PE Parity)**: `native` (`layout.rs`, `foreign_lower.rs`, `lower.rs`) emits identical Win64 C struct packing/unpacking, by-value/indirect/`sret` calls, and `Mut`/`Out` shadow commit into native Win64 PEs.
- **AC-4 (`auto-bindgen` C & Rust Importers)**: `c_import` parses multi-line `typedef struct`/`enum` (including nested structs, fixed arrays, hex/shift bitflags), `ret=struct:<S>`/`ret=enum:<E>`, and `mut=`/`out=` pointer roles; `rust_import` parses `#[repr(C)] pub struct` and `#[repr(i32|u32)] pub enum` and emits matching C ABI shims while keeping legacy shim digests unchanged.
- **AC-5 (MSVC `cl.exe` Oracle & Regression Gates)**: `ffi_2a_repr_c_struct_enum_1306` passes `V-01` (live `cl.exe` `sizeof`/`_Alignof`/`offsetof` bit-for-bit oracle), `V-02` (`AV/C`), `V-03` (`AV/Rust`), `V-04` (`AC` Cranelift Win64 PE), plus all Phase 1 & core regression gates.

## 3. Task Checklist

- [x] **T-01**: Allocate `PLAN-1306` on `master` and create worktree group `D:/autostack/.wt/lang-1306/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1306/`.
- [x] **T-02**: Extend `foreign-contract` (`CStructDef`, `CEnumDef`, `ResKind`, `ResOut`, `repr_c`, layout unit tests) and `core`.
- [x] **T-03**: Implement `AV` `#[repr(C)]` struct/enum marshalling in `av-core` (`mir_verify`, `foreign_exec`, `av`).
- [x] **T-04**: Implement `AC` native `#[repr(C)]` pack/unpack, indirect/sret ABI in `native` (`layout`, `foreign_lower`, `lower`).
- [x] **T-05**: Extend `auto-bindgen` (`c_import`, `rust_import`) and downstream exhaustive matches (`abi`, `a2x-*`).
- [x] **T-06**: Add `ffi_2a_repr_c_struct_enum_1306.rs`, update roadmap/audit docs, verify all gates, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

- Commit on `plan-1306-dev`: `6ccc68fe11`
- Merge commit on `master`: `8c83966beb`
- All post-edit verification runs passed:
  - `cargo test -q --offline --manifest-path .../Cargo.toml -p auto-bindgen`: `25 passed; 0 failed` (`Cargo.lock` restored cleanly)
  - `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-foreign-contract`: `58 passed` (lib) + `3 passed` (`contract_tests`) = `61 passed; 0 failed`
  - `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-core foreign_resources`: `5 passed; 0 failed`
  - `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-av-core foreign_exec`: `18 passed; 0 failed`
  - `cargo test -q --manifest-path .../experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2a_repr_c_struct_enum_1306`: `4 passed; 0 failed` (`V-01` live MSVC `cl.exe` layout oracle, `V-02 AV/C` + `foreign.{bool,char,array-len}` + Trap atomicity, `V-03 AV/Rust`, `V-04 AC` Cranelift Win64 PE parity)
  - Regression gates on `ace-abi`:
    - `--test conformance ffi_1a_multiarg_1303`: `2 passed; 0 failed`
    - `--test conformance ffi_1b_wide_scalars_1304`: `2 passed; 0 failed`
    - `--test conformance ffi_1c_owned_str_bytes_1305`: `3 passed; 0 failed`
    - `--test conformance c_import`: `4 passed; 0 failed`
    - `--test conformance rust_f0`: `8 passed; 0 failed`
    - `--test conformance source_foreign`: `36 passed; 0 failed`
    - `--test source_resources`: `65 passed; 0 failed`

## §9 复审记录 (Independent Review Record)

- Verified AC-1..AC-5 end-to-end against real MSVC `cl.exe`, `AV/C`, `AV/Rust`, and `AC` Cranelift Win64 native PE binaries.
- Legacy 937 `LaneKind` and 939 `FieldKind`/`ResKind::Rec` manifests remain byte-compatible (`preserves_legacy_reskind_rec_when_header_uses_no_ffi_2a_features`, `c_import`, `rust_f0`, `source_foreign`, `source_resources` all pass).
- Documentation updated: `docs/specs/auto-abi/ffi-capability-gap-audit.md` (`G-04`), `docs/design/strategy/ace-ffi-completion-roadmap.md` (`FFI-2A`).
- Artifact staging directory `D:/autostack/plan-artifacts/plan-1306/` deleted; worktrees removed cleanly after `wt-guard.ps1` `clean` verification.
