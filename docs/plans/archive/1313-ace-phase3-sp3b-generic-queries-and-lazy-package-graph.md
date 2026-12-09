---
status: archived
parent_roadmap: docs/design/strategy/ace-demand-driven-streaming-roadmap.md
work_package: SP3-B
title: ACE Phase 3 SP3-B Query-Driven Generic Instantiation & Non-Flattened Lazy Package Graph
created_at: 2026-12-09
archived_at: 2026-12-09
---

# PLAN-1313: ACE Phase 3 (`SP3-B`) — Query-Driven Generic Instantiation & Non-Flattened Lazy Package Graph

## 1. Goal & Scope
Implemented `SP3-B` from [Design 76](../design/76-ace-demand-driven-streaming-pipeline.md) and [the 3-phase roadmap](../design/strategy/ace-demand-driven-streaming-roadmap.md):
1. **Scoped Owner Generic Discovery (`ace-core::source::resolve_instances`)**:
   - Added `discover_auto_instance_calls_for_owners` and `AutoInstanceDiscovery` with `only_owners: Option<&BTreeSet<String>>`, allowing later fixpoint rounds in `instantiate_auto_program` to resolve ONLY dirty callers + newly materialized instances instead of re-resolving all untouched functions on every iteration.
2. **Query-Driven Generic Instantiation & Persistent Layer `"S1313"` (`ace-source-query`)**:
   - Upgraded `instantiate_auto_program_scoped` to dirty-owner worklist scheduling (`instantiate_auto_program_scoped_metered` / `instantiate_auto_program_metered`) with `AutoInstanceMetrics`.
   - Implemented `generic_query.rs`: `GenericQuerySession` (`query_fn_instance`, `query_enum_instance`), `GenericInstanceKey`, `GenericInstancePage`, bounded binary codec, and `ManagedGenericInstanceSink` on isolated store layer `"S1313"` (`GENERIC_INST_LAYER`) using content-addressed `PortableType`s (`G-ORD`, zero `unsafe`).
3. **Non-Flattened Lazy Package Graph & Demand-Driven `use`-Subgraph Init (`ace-core::source::packages::graph`)**:
   - Introduced `ModuleId`, `ModuleSpan`, `ModuleDiagnostic`, `PackageExport`, `SubgraphInitPlan`, and `LazyPackageGraph`.
   - Addressed modules and diagnostics natively via `(ModuleId, LocalSpan)` with zero string concatenation or `PackageSegment.start` coordinate shifting.
   - Scanned `ModuleItemTree` and followed `use` edges strictly on demand, computing deterministic topological `global_init_order` and `module_init_order` over ONLY the reachable `use`-subgraph of `entry` (skipping `already_initialized` and leaving unrelated/broken modules unscanned).

## 2. Deliverables Checklist
- [x] `experimental/ace/crates/core/src/source/resolve_instances.rs` & `resolve.rs`: scoped `only_owners` discovery + unit tests.
- [x] `experimental/ace/crates/source-query/src/instances.rs`: dirty-owner worklist instantiation + `AutoInstanceMetrics` + `instantiate_auto_program_metered`.
- [x] `experimental/ace/crates/source-query/src/generic_query.rs` & `lib.rs`: `GenericQuerySession`, `GenericInstanceKey`, `ManagedGenericInstanceSink` (`"S1313"`), and multi-round / cache-hit / tamper tests.
- [x] `experimental/ace/crates/core/src/source/packages/graph.rs`, `packages.rs`, `binding.rs`: `LazyPackageGraph`, native `(ModuleId, LocalSpan)` diagnostics, `SubgraphInitPlan`, `BoundPackages::locate_module_span`, and `G-DEMAND` / `G-ORD` / `G-EQ` parity tests.
- [x] All verification gates pass in `.worktree/plan-1313`, archived cleanly, and merged `--no-ff` to `master`.

## 3. Observed Verification Results
All suites executed inside `.worktree/plan-1313` (`experimental/ace/Cargo.toml`):
- `cargo test -p ace-core --lib scoped_owner_discovery`: **1 passed, 0 failed** (`176 filtered out`)
- `cargo test -p ace-core --lib packages::graph`: **4 passed, 0 failed** (`173 filtered out`)
- `cargo test -p ace-core --lib item_tree`: **8 passed, 0 failed** (`169 filtered out`)
- `cargo test -p ace-source-query --lib`: **110 passed, 0 failed** (plus full `ace-source-query` integration test binaries green)
- `cargo test -p ace-av --test conformance plan1088_generics`: **4 passed, 0 failed**
- `cargo test -p ace-av --test conformance plan1120_generic_list_hof`: **11 passed, 0 failed**
- `cargo test -p ace-av --test conformance module_packages_960`: **3 passed, 0 failed**
- `cargo test -p ace-av --lib`: **64 passed, 0 failed**
