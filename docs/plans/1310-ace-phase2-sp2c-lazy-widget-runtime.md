# PLAN-1310: ACE Phase 2 (`SP2-C`) — Lazy Widget Desugaring & On-Demand `WidgetProgram` Compilation

- **Status**: Completed & Archived
- **Track**: Design 76 (`docs/design/76-ace-demand-driven-streaming-pipeline.md`) / Roadmap (`docs/design/strategy/ace-demand-driven-streaming-roadmap.md`) — Phase 2 `SP2-C`
- **Depends On**: `PLAN-1305` (`SP1-A`), `PLAN-1308` (`SP2-A`), `PLAN-1309` (`SP2-B`)
- **Goal**: Keep startup eager compilation strictly bounded to `init` + `view` + `timers` + `watches` + startup-reachable handlers + stateless child callbacks, while materializing all untouched handlers on demand through the full semantic & security admission pipeline (`ace-core` -> `ace-lowering` -> `verify_mir` -> `admit_unit_mir` / `verify_abc`) with zero untyped fallback and full Phase 1 `ManagedStore` synergy.

## Scope

1. **`ace-core` (`experimental/ace/crates/core/src/source/`)**:
   - `item_tree.rs`:
     - `scan_store_calls_in_body`
     - `PackageLazyHints` + `scan_package_lazy_hints` (computes full-source `SourceProfile`, text/int grafting hints, HTTP capability, and per-component `(outbound, focus, navigation)` queue layout from unstubbed sources so `LazyStartup` and `SingleHandler` agree bit-for-bit on `Model` layout and `OwnerScope::schema`)
     - `compute_handler_store_closure` (computes exact transitive `store.<Msg>(...)` closure and deterministic SHA-256 `closure_hash`)
   - `age_package/widget_runtime.rs`:
     - `AgeWidgetRuntimeLazyHandler`, `WidgetRuntimeFilter` (`EagerAll`, `LazyStartup`, `SingleHandler`), and `lazy_handlers` on `AgeWidgetRuntimeComponent`
   - `age_package.rs` & `packages/binding.rs`:
     - `WidgetLazyMode` (`EagerAll`, `LazyStartup`, `SingleHandler`)
     - `compile_age_package_widget_runtime_lazy` preserving full `AgePackageDescription`, `Model` schema, child widget refs, `payload_ctors`, `handler_forwards`, and `view` in `LazyStartup`, and compiling ONLY `{target_message}` + transitive `St_*` callees in `SingleHandler`

2. **`ace-av` (`experimental/ace/crates/av/src/age_package/`)**:
   - `live_session/lazy.rs`:
     - `WidgetLazyConfig`, `LazyHandlerSpec`, `WidgetLazyStats`, `WidgetLazyMetrics`, `WidgetLazyBackend`, `WidgetSessionLazyHook`
     - Global ordinal alignment, `add_cell_call_named`, pre-`split_units` helper namespacing (`lz_<slug>_`), `admit_unit_mir` on every unit, and fail-closed `WidgetCacheStore` per-handler bundle cache (`save_lazy_unit_bundle` / `restore_lazy_unit_bundle`)
   - `live_session.rs`, `live_session/children.rs`, `live_session/cache.rs`:
     - `WidgetProgram::prepare_lazy`, `ProgramSnapshot::link_lazy` integration in `WidgetProgram::link`, `WIDGET_PROGRAM_CACHE_VERSION = "ace.widget-program-cache/v2"`, `WidgetProgram::lazy_stats`, `WidgetSession::lazy_compile_count`, `WidgetSession::is_handler_compiled`, and `[ace-lazy]` diagnostic logging when `AUTO_AV_CACHE_DIAG=1`

## Acceptance Checklist

- [x] `cargo test -p ace-av-core` passes (`196/196` PASS, zero regressions)
- [x] `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core --lib item_tree` passes (`8/8` PASS, 0 new warnings)
- [x] `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core --lib age_package` passes (`12/12` PASS)
- [x] `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --lib` passes (`61/61` PASS, including `g_demand_cold_start_leaves_untouched_handlers_uncompiled`, `g_ord_dispatch_order_independence`, `lazy_child_component_handler_with_shared_store`, and `lazy_cache_store_warm_restore_and_unit_cache_hit`)
- [x] Plan archived to `docs/plans/archive/`, merged cleanly into `master`, worktree removed
