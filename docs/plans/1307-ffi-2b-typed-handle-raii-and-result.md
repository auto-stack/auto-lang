---
id: 1307
title: "FFI-2B: Typed Opaque Handle RAII + Result/Option"
status: executing
created: 2026-12-08
owner: agent
branch: plan-1307-dev
worktree: D:/autostack/.wt/lang-1307/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-completion-FFI-2B
---

# PLAN-1307: FFI-2B — Typed Opaque Handle RAII + Structured `Result<T, E>` / `Option<T>`

## 1. Goal & Background

Per [ACE FFI 能力补全路线图](../../docs/design/strategy/ace-ffi-completion-roadmap.md) and [ACE FFI 语言能力差距审计](../../docs/specs/auto-abi/ffi-capability-gap-audit.md) (gaps `G-05` & `G-06`), legacy opaque handles collapse to untyped `int` (`ResKind::Handle`/`ResOut::Handle`) with no compile-time nominal type distinction or automatic scope-exit destruction, and fallible foreign functions can only report errors via runtime `Trap` rather than first-class `Result<T, i32>` / `Option<T>` values with `.?` / `??` / `try..catch`.

`PLAN-1307` (`FFI-2B`) introduces `extern type <Name>` nominal opaque handles (`VT::ExternHandle`, `MirType::ExternHandle`, `ResKind::TypedHandle`, `ResOut::TypedHandle`) with automatic scope-exit / early-return / panic RAII `drop_symbol` invocation and move-on-consume checking, plus structured `StructuredReturn::{ResultI32, Option}` mapping across `foreign-contract`, `core`, `lowering`, `av-core`, `collections-runtime`, `native`, `auto-bindgen`, and `abi`.

## 2. Acceptance Criteria

- **AC-1 (`foreign-contract` & `core`)**: `OpaqueHandleDef`, `StructuredReturn::{ResultI32, Option}`, `ResKind::TypedHandle { def, consume }`, `ResOut::TypedHandle`, `ResourceSig::typed_handles`, and `ResourceSig::structured_error` added while keeping legacy 937 `LaneKind`, 939 `Handle`, and manifests byte-identical. `core` parses `extern type <Name>`, enforces nominal type safety (`FileHandle` vs `DbConn` vs `int`), disallows direct instantiation/operators, enforces move semantics on `consume: true`, and projects `Result<T, int>` / `?T` onto signatures.
- **AC-2 (`AV` RAII & Structured Errors)**: `av-core` validates `MirType::ExternHandle` ownership/consume rules, uses `Value::External(Rc<RefCell<ExternalCell>>)` with automatic last-owner C/Rust deleter execution, disarms on `consume` to prevent double-free, and maps non-trapping `FallibleErr(i32)` / `NULL` to `Result` / `Option` variants with `Mut`/`Out` rollback on error.
- **AC-3 (`collections-runtime` & `AC` Native PE Parity)**: `collections-runtime` supports `FOREIGN_HANDLE` (`mn_coll_handle_new`, `mn_coll_handle_raw`, `mn_coll_handle_take`) inside `drain_drop_stack`; `ace-native` lowers `ExternHandle` as `SlotRep::Cell` with exit-sweep / `Variant` / `Result` / `Option` parity in Win64 native PEs.
- **AC-4 (`auto-bindgen` C & Rust Importers)**: `c_import` supports `// auto-ffi-c handle <Name> drop=<fn>`, `consume=<param>`, and `ret={handle,option:handle,result,option}:...`; `rust_import` supports `// auto-ffi handle <Name>` (emitting safe `Box::from_raw` `__f0_drop_<Name>` shims), `Box<H>`, `&H`/`&mut H`, `Option<Box<H>>`, `Result<T, i32>`, and `Option<T>`. Legacy headers and shims stay byte-identical.
- **AC-5 (Conformance & Regression Gates)**: `ffi_2b_typed_handle_raii_result_1307` passes compile-time type safety/use-after-move (`V-01`), `AV/C` (`V-02`), `AV/Rust` (`V-03`), `AC` Win64 PE (`V-04`), and null-handle rejection (`V-05`) with zero leaks (`g_allocs == g_drops`, `g_live == 0`), plus all Phase 1 & FFI-2A regression gates.

## 3. Task Checklist

- [ ] **T-01**: Allocate `PLAN-1307` on `master` and create worktree group `D:/autostack/.wt/lang-1307/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1307/`.
- [ ] **T-02**: Extend `foreign-contract` (`OpaqueHandleDef`, `StructuredReturn`, `TypedHandle`, `plan`, `manual`, unit tests).
- [ ] **T-03**: Implement `extern type` parser, nominal `VT::ExternHandle`, borrow/consume checking, `Result`/`Option` signatures, HIR/verify/lowering across `core` and `lowering`.
- [ ] **T-04**: Implement `MirType::ExternHandle`, `abc` `TY_EXTERN_HANDLE`, `mir_verify`, `foreign_exec`, and `av` RAII + `Result`/`Option` execution in `av-core`.
- [ ] **T-05**: Implement `FOREIGN_HANDLE` runtime in `collections-runtime` and `SlotRep::Cell` / `Variant` foreign call lowering in `native`.
- [ ] **T-06**: Extend `auto-bindgen` (`c_import`, `rust_import`) and downstream exhaustive matches (`abi`, `a2x-*`).
- [ ] **T-07**: Add `ffi_2b_typed_handle_raii_result_1307.rs`, update roadmap/audit docs, verify all gates, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

(Pending execution.)

## §9 复审记录 (Independent Review Record)

(Pending execution.)
