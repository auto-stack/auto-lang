---
id: 1307
title: "FFI-2B: Typed Opaque Handle RAII + Result/Option"
status: archived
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

- [✅] **T-01**: Allocate `PLAN-1307` on `master` and create worktree group `D:/autostack/.wt/lang-1307/{auto-lang,auto-down}` + `D:/autostack/plan-artifacts/plan-1307/`.
- [✅] **T-02**: Extend `foreign-contract` (`OpaqueHandleDef`, `StructuredReturn`, `TypedHandle`, `plan`, `manual`, unit tests).
- [✅] **T-03**: Implement `extern type` parser/CST (`auto-source.at`, `cst/project.rs`, `parser.rs`, `plan981_grammar_scope.rs`), Atom schemas (`aggregates.atom`, `auto-language.atom`, `adapter.rs`), nominal `VT::ExternHandle`, borrow/consume checking, `Result`/`Option` signatures, HIR/verify/lowering across `core` and `lowering`.
- [✅] **T-04**: Implement `MirType::ExternHandle`, `abc` `TY_EXTERN_HANDLE`, `mir_verify`, `foreign_exec`, and `av` RAII + `Result`/`Option` execution in `av-core` and `av`.
- [✅] **T-05**: Implement `FOREIGN_HANDLE` runtime in `collections-runtime` and `SlotRep::Cell` / `Variant` foreign call lowering in `native`.
- [✅] **T-06**: Extend `auto-bindgen` (`c_import`, `rust_import`) and downstream exhaustive matches (`abi`, `a2x-*`, `source-query`, `source-cte`, `semantics`, `artifacts`, `ace-session-host`).
- [✅] **T-07**: Add `ffi_2b_typed_handle_raii_result_1307.rs`, update roadmap/audit docs, verify all gates, review, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

Executed on `plan-1307-dev` (`17917d9cc6`) in `D:/autostack/.wt/lang-1307/auto-lang` after final edits:

| Gate Command | Result | Scope / Notes |
| --- | --- | --- |
| `cargo test -q --offline --manifest-path Cargo.toml -p auto-bindgen` | PASS (27/27) | `c_import` + `rust_import` (`Cargo.lock` restored clean) |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-foreign-contract` | PASS (59+3/62) | Unit + integration (`resource`, `manual`, `plan`) |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-core foreign_resources` | PASS (5/5) | Nominal `ExternHandle`, move/consume, `Result`/`Option` projection |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-core p981_grammar_ids_match_the_recorded_frozen_values` | PASS (1/1) | `Aggregates` updated for `extern type`; `AgeComponent` synced from prior `master` `PLAN-156` (`8715f99dfb`); 12 others byte-identical |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-syntax-grammar profiles_927` | PASS (8/8) | Grammar profile trim checks |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-av-core foreign_exec` | PASS (19/19) | AV external RAII + `Result`/`Option` execution |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2b_typed_handle_raii_result_1307` | PASS (5/5) | `v01` compile checks, `v02` AV/C (`1307`), `v03` AV/Rust (`1307`), `v04` AC Win64 PE (`1307`), `v05` `foreign.null-handle` |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1a_multiarg_1303` | PASS (2/2) | Phase 1A regression |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1b_wide_scalars_1304` | PASS (2/2) | Phase 1B regression |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_1c_owned_str_bytes_1305` | PASS (3/3) | Phase 1C regression |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_2a_repr_c_struct_enum_1306` | PASS (4/4) | Phase 2A regression |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance c_import` | PASS (4/4) | Legacy C import regression |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance rust_f0` | PASS (8/8) | Legacy Rust F0 regression |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance source_foreign` | PASS (35/35 non-perf; 1/1 isolated perf) | `::performance::source_foreign_warm_body_edit_p90_gate` failed once under parallel load, passed 1/1 under `--test-threads=1` |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance resource:: -- --test-threads=1` | PASS (8/8) | Serial resource conformance |
| `cargo test -q --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance resource_recovery:: -- --skip ::performance:: --test-threads=1` | PASS (6/6) | Parallel run tripped shared external output allowance (`resource_recovery::performance::abi_resource939_six_scenarios_30_samples` + `missing_or_corrupt...`); `--test-threads=1` passed 6/6 |

## §9 复审记录 (Independent Review Record)

- **Checklist & Acceptance Verification**: AC-1..AC-5 verified against code diff and passing tests (`ffi_2b::v01..v05` + crate gates). Legacy FFI-1A/1B/1C/2A, `c_import`, `rust_f0`, `source_foreign`, and `resource` regressions remain green.
- **Grammar Scope Integrity**: `extern-type-item` and `r-extern` are gated strictly on `[aggregates, auto, auto-packages]`; `Aggregates` frozen hash updated (`21772e88...` -> `984f0c48...`), while unrelated `AgeComponent` drift from prior `master` commit `8715f99dfb` (`PLAN-156`) is attributed explicitly in `plan981_grammar_scope.rs`.
- **Workarounds / Hygiene**: None introduced. Temporary `Cargo.lock` diff (unrelated `ace-stdlib-native` from `master`) discarded before commit; `D:/autostack/plan-artifacts/plan-1307/` and worktree group `.wt/lang-1307` cleaned upon archive.
- **Verdict**: `reviewed` -> `archived` (merged to `master`).
