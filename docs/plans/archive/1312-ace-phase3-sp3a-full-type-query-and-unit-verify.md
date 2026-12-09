---
status: archived
parent_roadmap: docs/design/strategy/ace-demand-driven-streaming-roadmap.md
work_package: SP3-A
title: ACE Phase 3 SP3-A Full-Type Query Facts & Single-Function Verify/Lower
created_at: 2026-12-09
archived_at: 2026-12-09
---

# PLAN-1312: ACE Phase 3 (`SP3-A`) — Full-Type Query Facts, Global TypeId Interner & Single-Function Verify/Lower

## 1. Goal & Scope
Implemented `SP3-A` from [Design 76](../design/76-ace-demand-driven-streaming-pipeline.md) and [the 3-phase roadmap](../design/strategy/ace-demand-driven-streaming-roadmap.md):
1. Replaced module-local `VT` table indexing (`Rec(usize)`, `List(usize)`, `Variant(usize)`, etc.) fragility with content-addressed, append-only **`GlobalTypeInterner`** & **`PortableType`** in `ace-core` (`type_interner.rs`), exposing `ResolvedProgram.task_messages` so all 26 `VT` variants resolve cleanly and order-independently (`G-ORD`).
2. Extended `ace-source-query` with full-language immutable fact pages (`full_facts.rs`) covering all Auto + AGE types and backed by `ManagedStore` layer `"S1312"` (`FULL_SQ_LAYER`) with bounded binary serialization and digest/key admission, while keeping existing scalar `SQ-A` (`PortableTy`, `SQ_SCHEMA`, `"S934"`) isolated and untouched.
3. Extended single-function verification in `ace-core::verify` (`verify_auto_language_function`, `verify_auto_language_age_function`, `verify_foreign_auto_language_function`) so Ordinary Auto & AGE package free functions and methods verify per-function against declaration context, producing per-body `CollectionsBodyFacts`, `ClosureBodyFacts`, and `ForeignCallCredential`s while refusing closure-creating/capturing bodies without `ClosuresVerifyContext` (`I-2`).
4. Extended single-function MIR lowering in `ace-lowering::hir_adapter` (`lower_function_auto_unit_checked`, `lower_function_age_unit_checked`) and verified equivalence (`G-EQ`) vs whole-module `verify_auto_language` / `lower_checked_auto_language` + `ace-av` execution.

## 2. Deliverables Checklist
- [x] `ResolvedProgram.task_messages` populated at all construction sites (`resolve.rs`, `closures_context.rs`, `decl_env.rs`, `source-query/src/apply.rs`, `source-query/src/restore.rs`).
- [x] `experimental/ace/crates/core/src/source/type_interner.rs`: `TypeId`, `PortableType`, canonical hashing, bounded binary codec, `GlobalTypeInterner`, and unit tests.
- [x] `experimental/ace/crates/source-query/src/full_facts.rs`: `FullFnSigFacts`, `FullNodeFact`, `FullBindingFact`, `FullBodyFacts`, `FullQueryKey`, bounded `S1312` `ManagedStore` persistence (`ManagedFullSink`), and unit tests.
- [x] `experimental/ace/crates/core/src/verify.rs`: `VerifyFnOptions`, `verify_auto_language_function`, `verify_auto_language_age_function`, `verify_foreign_auto_language_function`, `I-2` `verify.closure-context` guard, and unit tests.
- [x] `experimental/ace/crates/lowering/src/hir_adapter.rs` & `experimental/ace/crates/av/src/cache.rs`: `lower_function_auto_unit_checked`, `lower_function_age_unit_checked`, `auto_unit_checked_1312` conformance suite, and `G-EQ` AV execution parity test.
- [x] Verification gates pass and archived cleanly.

## 3. Observed Verification Results
All suites executed inside `.worktree/plan-1312` (`experimental/ace/Cargo.toml`):
- `cargo test -p ace-core --lib type_interner`: **3 passed, 0 failed** (`169 filtered out`)
- `cargo test -p ace-core --lib verify`: **2 passed, 0 failed** (`170 filtered out`)
- `cargo test -p ace-source-query --lib`: **108 passed, 0 failed** (plus full integration test binary suite ran green)
- `cargo test -p ace-lowering`: **12 passed, 0 failed** (`tests/conformance.rs` including `auto_unit_checked_1312`)
- `cargo test -p ace-av --lib`: **64 passed, 0 failed** (including `cache::plan1312_tests::sp3a_ge_eq_unit_pipeline_matches_whole_module_av_execution`)
