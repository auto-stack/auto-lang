---
status: archived
parent_roadmap: docs/design/strategy/ace-demand-driven-streaming-roadmap.md
work_package: SP3-C
title: ACE Phase 3 SP3-C Native Tier A Style, Prep Audit & Syntax Absorption
created_at: 2026-12-09
archived_at: 2026-12-09
---

# PLAN-1314: ACE Phase 3 (`SP3-C`) — Native Tier A Style, Prep Audit & Syntax Absorption

- **Status**: Archived (`auto-lang` foundation delivered; companion `auto-ui` `PLAN-163` pending)
- **Track**: [Design 76](../../design/76-ace-demand-driven-streaming-pipeline.md) §4.6 / [3-Phase Roadmap](../../design/strategy/ace-demand-driven-streaming-roadmap.md) — Phase 3 `SP3-C`
- **Depends On**: `PLAN-1309` (`SP2-B`), `PLAN-1312` (`SP3-A`), `PLAN-1313` (`SP3-B`)
- **Companion Plan**: `auto-ui` `PLAN-163` (`ace_source_prep.rs` convergence)

## 1. Goal & Scope

Provide the `ace-core` foundation required to converge and retire whole-package text rewrites in `auto-ui/crates/auto-ui-runtime/src/ui/ace_source_prep.rs`:

1. **Category 1 — Tier A `style` query & folding support** (`item_tree.rs` & `packages/graph.rs`):
   - Extended `StyleSkeleton` with `StyleDefKind` (`Literal`, `Alias`, `Template`, `Call`, `Opaque`), quote-aware declaration parser `parse_style_def_decl` (supporting Tailwind colons in quoted args/defaults and `pub` word boundary), `instantiate_style_template`, and `resolve_local_styles_from_tree`.
   - Extended `LazyPackageGraph` with lazy `resolve_style_literal` and `resolve_module_styles` (supporting local literals, alias chains, and cross-module `pub style` template calls with cycle detection and `G-DEMAND` laziness).
2. **Category 2 — Tier A declaration-scoped prep audit** (`item_tree.rs`):
   - Added `ModelFieldSkeleton`, `scan_model_field_skeletons`, `extract_pure_store_skeleton`, and `ModulePrepAudit` (`audit_module_prep` / `is_native_clean`) so downstream `ace_source_prep.rs` can bypass clean native modules and scope function-local empty-list inference strictly per `FnSkeleton` body.
3. **Category 3 — Pure syntax absorption** (`fstr.rs`, `cst/project.rs` & `age_package/widget_lists.rs`):
   - Added `promote_view_interpolated_strings` / `promote_view_interpolated_strings_with_rewrites` and wired them into both `desugar_widget_source` and `desugar_backticks_age` (with composed `SourceRewrite` span restoration, char-literal skipping, and `${{...}}` guard) so plain `"${expr}"` inside `view { ... }` compiles natively in `compile_age_package`.
   - Mirrored `ExprKind::CtorNamed` unwrapping from `text g { ... }` into `element_kind || compound_element_kind` in `cst/project.rs` (with `.` prefix check via `field_span.start..value.span.start`) so bare identifiers like `button cat { style: "px-2", onclick: .Pick(cat) }` compile natively without `rewrite_bare_button_labels`.
   - Preserved `unit.source_hash` across `widget_lists::project_variant` re-projection so desugared `age-package` units with widget list parameters do not trip `source.module-stale`.

## 2. Acceptance Checklist

- [x] `item_tree.rs`: `StyleDefKind`, `ModelFieldSkeleton`, `extract_pure_store_skeleton`, `ModulePrepAudit` implemented + unit tests pass
- [x] `packages/graph.rs`: `LazyPackageGraph::resolve_style_literal` & `resolve_module_styles` implemented + lazy/visibility/cycle/Tailwind-colon tests pass
- [x] `fstr.rs` & `age_package/widget_lists.rs`: `promote_view_interpolated_strings` integrated in `desugar_widget_source` & `desugar_backticks_age` (preserving `source_hash` across widget-list re-projection) + unit tests pass
- [x] `cst/project.rs`: `element_kind || compound_element_kind` bare label unwrap (`button cat { ... }`) + native `compile_age_package` tests pass
- [x] Existing `ace-core` style/component/package contract tests (`plan980_style_surface`, `plan1072_component_style`, `plan1151_package_value_params`, `plan120_dynamic_rows`) & `ace-av --lib` all pass with zero new warnings (`ace-core --lib` remains at 26 baseline warnings)
- [x] Archived to `docs/plans/archive/`, merged `--no-ff` to `master`, worktree and branch cleaned up

## 7. Observed Verification Results

Machine occupancy checked before all runs (`Get-CimInstance Win32_Process`: 0 competing `cargo`/`rustc`/`nextest`/`link`/`lld`/`cl.exe` processes). All tests ran in debug/test profile inside `.worktree/plan-1314`.

### Module / Group Runs

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---|---|---|---|---|
| `ace-core --lib` (`item_tree \| packages::graph \| source::fstr`, nextest) | **26 passed, 0 failed** (156 skipped by filter) | 9.07s (`cargo` compile) | unmeasured separately | 0.103s | included | **9.637s** |
| `ace-core --test conformance` (`plan980_style_surface \| plan1072_component_style \| plan1151_package_value_params \| plan120_dynamic_rows`, nextest) | **52 passed, 0 failed** (1122 skipped by filter) | 0.13s (cached) | unmeasured separately | 0.487s | included | **2.963s** |
| `ace-av --lib` (nextest) | **64 passed, 0 failed** (0 skipped) | ~12.1s (`cargo` compile) | unmeasured separately | 2.813s | included | **14.951s** |
| `cargo t ace-source` (`ace-core --lib --tests`, excluding `::performance::`, `::linux::`, `aavm2_t3`) | **1353 passed, 2 pre-existing `master` baseline failures, 1 ignored** (`1355` executed; `link::tests::run_exe_60s_deadline_bounds_descendant_pipe_hold` ignored) | 396.486s (`--prepare-only`) | 2.162s | 13.175s | included in wrapper | **16.726s** (run wrapper) |

**Baseline verification for the 2 failures in `cargo t ace-source`**:
- `plan116_bool_property::p116_bool_properties_emit_the_boolean_branch_shape` (`0.1831s`): fails identically on `master` (`35bf7cedf1`) with `text: " P paused"` vs expected `text: "paused"`.
- `plan1216_wave4g::plan1216_w4g_age_package_helper_to_int_returns_i32` (`0.2366s`): fails identically on `master` (`35bf7cedf1`) with `source.type-mismatch: app::libview:10:20: ?? / .?(default) requires an Option or Result operand, found i32`.
- **Conclusion**: 0 regressions introduced by `PLAN-1314`.

### New / Updated Case Timings (`<= 10.000s` gate)

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / <=10s gate |
|---|---|---|---|---|
| `ace-core::source::item_tree::tests::sp3c_style_def_kind_parses_and_resolves_local_and_dep_styles` | Parses literal/alias/template/call `style` decls incl. Tailwind `:` args/defaults and resolves against dep defs | debug/test (nextest) | 0.0425s (0.046s targeted) | **PASS** (<=10s) |
| `ace-core::source::item_tree::tests::sp3c_audit_module_prep_distinguishes_clean_vs_legacy_modules` | Distinguishes `is_native_clean()` modules vs legacy stores (`[]`, `list`, `[]str`, VM calls, control flow) & `extract_pure_store_skeleton` | debug/test (nextest) | 0.0375s (0.023s targeted) | **PASS** (<=10s) |
| `ace-core::source::packages::graph::tests::sp3c_lazy_package_graph_resolves_styles_across_modules_without_scanning_unrelated` | Lazy cross-module style alias/template/Tailwind-colon resolution, private rejection, cycle safety, and `G-DEMAND` unscanned broken module | debug/test (nextest) | 0.0262s (0.052s targeted) | **PASS** (<=10s) |
| `ace-core::source::fstr::tests::sp3c_promote_view_interpolated_strings_promotes_only_view_blocks` | Promotes `"${expr}"` only inside `view { ... }`, leaves `model`/`on`/`f"..."`/`\${}`/`${{.shown}}`/backticks intact, checks `desugar_widget_source` | debug/test (nextest) | 0.0282s (0.038s targeted) | **PASS** (<=10s) |
| `ace-core::source::fstr::tests::sp3c_desugar_backticks_age_promotes_view_interp_and_composes_span_rewrites` | Verifies `desugar_backticks_age` promotes view `"${...}"`, handles `'{'` char literal, and restores byte spans before/between/after edits | debug/test (nextest) | 0.0262s (0.026s targeted) | **PASS** (<=10s) |
| `ace-core::conformance$plan980_style_surface::sp3c_native_bare_button_label_compiles_without_prep_rewrite` | Compiles `for cat in .cats { button cat { style: "px-2", onclick: .Pick(cat) } }` + zero-arg `.Reset` via `compile_age_package` (`view_events.len() == 2`) | debug/test (nextest) | 0.2256s (0.146s targeted) | **PASS** (<=10s) |
| `ace-core::conformance$plan980_style_surface::sp3c_native_view_plain_interp_compiles_via_compile_age_package` | Compiles `text "Count: ${.count}" {}` in `view` while keeping `model`/`on` `"${...}"` literal via `compile_age_package` | debug/test (nextest) | 0.1797s (0.121s targeted) | **PASS** (<=10s) |

## 9. Independent Review Record

- **Scope & Baseline**: Independent review of `PLAN-1314` in worktree `.worktree/plan-1314` (branch `plan-1314`, base `35bf7cedf1`).
- **Verdict**: **PASS** (`reviewed`).
- **Findings Resolved During Review**:
  1. Fixed Tailwind-colon `:` / `=` splitting inside quoted style args and default parameter values (`item_tree.rs`), plus `pub` word-boundary check.
  2. Wired `promote_view_interpolated_strings_with_rewrites` into `desugar_backticks_age` (`fstr.rs`) with composed `SourceRewrite` mapping, char-literal skipping, and `${{...}}` double-brace exclusion.
  3. Fixed event leading-dot detection in `CtorNamed` unwrap (`cst/project.rs`) using `field_span.start..value.span.start` and preserved `unit.source_hash` across `widget_lists::project_variant` re-projection (`age_package/widget_lists.rs`).
- **Quality & Policy Check**: Zero new compiler warnings in all 7 modified files (`ace-core --lib` stays at 26 baseline warnings), zero debug prints, zero temporary workarounds, all 7 new cases `<= 0.23s` (`<= 10.000s` gate), and `D:/autostack/plan-artifacts/plan-1314` unused/clean.
- **Follow-up**: Companion `auto-ui` `PLAN-163` consumes these `ace-core` primitives to bypass clean modules and retire legacy text rewrites in `ace_source_prep.rs`. Periodic `cargo t all` batch regression is **not due** (`1314 % 10 != 0`).
