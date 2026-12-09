# Legacy Test Triage & ACE/AGE Migration Gate (PLAN-1297)

> **Deletion Gate for PLAN-1277**: Physical removal of legacy AutoVM/A2R/A2C/A2TS/AAVM tests must satisfy this manifest. All `MIGRATE-NOW` items have been migrated into `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs` (`MIGRATED-1297`, 0 remaining un-migrated items).

## Summary Counts (100% Scanned File Coverage)

| Bucket | Files | `#[test]` Count | Disposition in `PLAN-1277` |
|---|---:|---:|---|
| `KEEP-NON-LEGACY` | 71 | 723 | Retain (zero legacy VM/Trans dependency) |
| `ALREADY-COVERED` | 60 | 2014 | Safe to delete with legacy engine (ACE/AGE coverage cited) |
| `MIGRATED-1297` | 7 | 26 | Migrated to `legacy_regression_parity_1297.rs` (5/5 PASS); safe to delete legacy source |
| `DEFER-WITH-DEBT` | 76 | 1581 | Tracked debt / downstream `auto-ui` & `auto-playground` scope |
| `DROP-LEGACY` | 168 | 1660 | Delete with legacy VM/Trans in `PLAN-1277` |
| **TOTAL** | **382** | **6004** | **0 uncategorized files; 0 un-migrated `MIGRATE-NOW`** |

## Migrated Regressions (`MIGRATED-1297`)

| Legacy Source File | Tests | Behavior Migrated | Verified ACE Test |
|---|---:|---|---|
| `crates/auto-lang/src/tests/plan341_tests.rs` | 3 | Async HTTP SSE streaming reception (http_sse_next) | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_sse_utf8_split_across_tcp_chunks` |
| `crates/auto-lang/src/tests/plan446_batch2_tests.rs` | 2 | Live local-TCP HTTP GET wire status & consecutive HTTP calls | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_error_layering_and_consecutive_requests` |
| `crates/auto-lang/src/tests/plan707_spike_tests.rs` | 3 | SSE 3-byte UTF-8 character split across TCP chunks | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_sse_utf8_split_across_tcp_chunks` |
| `crates/auto-lang/src/tests/plan712_http_error_semantics_tests.rs` | 2 | HTTP transport error (HTTP_ERR_TRANSPORT) vs HTTP 4xx value layering | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_error_layering_and_consecutive_requests` |
| `crates/auto-lang/src/tests/plan872_builtin_semantics_tests.rs` | 6 | .len() (Unicode scalars) vs .len_bytes() (UTF-8 bytes), std.conv.to_int, std.mathx.{round_f, ln_f} | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_str_utf8_bytes_vs_unicode_scalars_and_conv_math_edges` |
| `crates/auto-lang/tests/plan112_vm_sys_kill_gate.rs` | 5 | platform.process grant denial & authorized child_kill | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_process_kill_grant_denial_and_authorized_kill` |
| `crates/auto-lang/tests/storage_cross_process.rs` | 5 | Multi-process/tmp-file atomic KV replace & concurrent/sequential survival | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_storage_cross_process_atomic_replace_and_tmp_isolation` |

## Full File-by-File Triage Ledger

| File | Tests | Bucket | Evidence / Notes |
|---|---:|---|---|
| `crates/auto-lang/src/tests/a2c_tests.rs` | 134 | `ALREADY-COVERED` | crates/auto-lang/test/cases/a2c-hir-* + stdlib/sys/avc_l1_full.case.ad |
| `crates/auto-lang/src/tests/a2r_c_abi_gates.rs` | 3 | `ALREADY-COVERED` | experimental/ace/crates/a2x-rust/tests/a2r_l1_stdlib_and_c_provider_1245.rs |
| `crates/auto-lang/src/tests/a2r_std_signature_parity.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/a2r_tests.rs` | 444 | `ALREADY-COVERED` | experimental/ace/crates/a2x-rust/tests/ + language.suite.ad |
| `crates/auto-lang/src/tests/a2ts_directed_probes.rs` | 4 | `ALREADY-COVERED` | experimental/ace/crates/a2x-ts/tests/ts_named_rejections.rs |
| `crates/auto-lang/src/tests/a2ts_tests.rs` | 90 | `ALREADY-COVERED` | experimental/ace/crates/a2x-ts/tests/ |
| `crates/auto-lang/src/tests/aavm2_a2r.rs` | 6 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_corpus_runner.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_m1.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_m2.rs` | 2 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_m3.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_m4.rs` | 6 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_m5.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm2_repro_242.rs` | 2 | `ALREADY-COVERED` | experimental/ace/tests/text-runtime/tests/cases/lifecycle.rs |
| `crates/auto-lang/src/tests/aavm2_t3.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm_at_mode_tests.rs` | 2 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/aavm_runner_tests.rs` | 105 | `ALREADY-COVERED` | legacy-map.tsv + language.suite.ad (AAVM experimental) |
| `crates/auto-lang/src/tests/actor_state_tests.rs` | 10 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad + acmod_state_lane.rs |
| `crates/auto-lang/src/tests/actor_tests.rs` | 7 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad + sched_m2_1067.rs |
| `crates/auto-lang/src/tests/atom_tests.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/auto_down_vm_server_probe_tests.rs` | 6 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/autodown_tests.rs` | 36 | `KEEP-NON-LEGACY` | AutoDown lexer/parser/HTML/Typst transpiler (no VM/Trans) |
| `crates/auto-lang/src/tests/bigvm_generic_integration_tests.rs` | 34 | `ALREADY-COVERED` | 15_generics/record-templates.case.ad + list-methods.case.ad |
| `crates/auto-lang/src/tests/book_listing_tests.rs` | 69 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/conformance_tests.rs` | 38 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/02_basics/expressions.case.ad + language.suite.ad |
| `crates/auto-lang/src/tests/const_generic_integration_tests.rs` | 6 | `ALREADY-COVERED` | source-query/tests/instances_const_963.rs |
| `crates/auto-lang/src/tests/const_generic_tests.rs` | 5 | `ALREADY-COVERED` | source-query/tests/instances_const_963.rs |
| `crates/auto-lang/src/tests/cookbook_vm_tests.rs` | 108 | `ALREADY-COVERED` | crates/auto-lang/test/cases/stdlib/stdlib.suite.ad + language.suite.ad |
| `crates/auto-lang/src/tests/default_storage_tests.rs` | 5 | `ALREADY-COVERED` | experimental/ace/tests/data-runtime/tests/cases/*.rs |
| `crates/auto-lang/src/tests/diag_scope.rs` | 1 | `KEEP-NON-LEGACY` | PLAN-1066 A-NOWRITE test harness utility |
| `crates/auto-lang/src/tests/dstr_tests.rs` | 21 | `ALREADY-COVERED` | 04_text/interpolation-unicode.case.ad + experimental/ace/tests/text-runtime/ |
| `crates/auto-lang/src/tests/env_restore.rs` | 1 | `KEEP-NON-LEGACY` | Tool path RAII restore test |
| `crates/auto-lang/src/tests/error_tests.rs` | 1 | `KEEP-NON-LEGACY` | Diagnostic span/pos unit tests |
| `crates/auto-lang/src/tests/ffi_dep_parity_tests.rs` | 5 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/19_ffi/imports-callbacks.case.ad |
| `crates/auto-lang/src/tests/ffi_dual_tests.rs` | 23 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/19_ffi/ + stdlib/ |
| `crates/auto-lang/src/tests/ffi_tests.rs` | 35 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/field_access_tests.rs` | 19 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/fs_tree_parity.rs` | 1 | `ALREADY-COVERED` | stdlib/sys/fs_file_path.case.ad |
| `crates/auto-lang/src/tests/generator_tests.rs` | 5 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/14_generators/yield-close.case.ad |
| `crates/auto-lang/src/tests/generic_list_data_tests.rs` | 58 | `ALREADY-COVERED` | 15_generics/list-methods.case.ad + data-runtime |
| `crates/auto-lang/src/tests/generic_spec_tests.rs` | 6 | `ALREADY-COVERED` | 15_generics/spec-dispatch.case.ad + spec-methods.case.ad |
| `crates/auto-lang/src/tests/generic_tests.rs` | 14 | `ALREADY-COVERED` | 15_generics/*.case.ad + source-query/tests/instances_*.rs |
| `crates/auto-lang/src/tests/infer_tests.rs` | 16 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/legacy_doc.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/list_growth_tests.rs` | 2 | `ALREADY-COVERED` | experimental/ace/tests/data-runtime/tests/cases/v08_scale.rs |
| `crates/auto-lang/src/tests/list_tests.rs` | 40 | `ALREADY-COVERED` | 07_collections/list-places.case.ad + 15_generics/list-methods.case.ad |
| `crates/auto-lang/src/tests/listdata_heap_object_tests.rs` | 32 | `ALREADY-COVERED` | experimental/ace/tests/data-runtime/tests/cases/v03_lifecycle.rs |
| `crates/auto-lang/src/tests/may_tests.rs` | 17 | `ALREADY-COVERED` | 10_dynamic/objects-null.case.ad + 09_patterns/nested-match.case.ad |
| `crates/auto-lang/src/tests/mem_profile_report_tests.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/mem_tests.rs` | 10 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/memory_quick_test.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/memory_tests.rs` | 7 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/mode_tests.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/monomorphize_tests.rs` | 9 | `ALREADY-COVERED` | source-query/tests/instances_multi_963.rs |
| `crates/auto-lang/src/tests/ownership_tests.rs` | 18 | `ALREADY-COVERED` | 12_ownership/borrows-moves.case.ad |
| `crates/auto-lang/src/tests/perf_benchmark_tests.rs` | 10 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/phase3_tests.rs` | 18 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan046_obj_natives_tests.rs` | 8 | `ALREADY-COVERED` | 10_dynamic/objects-null.case.ad + acmod_json_lane.rs |
| `crates/auto-lang/src/tests/plan077_integration_tests.rs` | 50 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan082_shell_query_tests.rs` | 5 | `ALREADY-COVERED` | experimental/ace/crates/av/tests/cases/plan1150_shell_host.rs (v11_records_from_shell_query_read_by_index_and_field, v12_an_empty_query_is_an_empty_list, shell_run_writes_its_streams_to_the_console_and_returns_the_status, without_an_attached_host_the_builtin_fails_closed) |
| `crates/auto-lang/src/tests/plan1066_a_slice.rs` | 6 | `ALREADY-COVERED` | experimental/ace/tests/conformance/tests/governance.rs |
| `crates/auto-lang/src/tests/plan1066_b_slice.rs` | 17 | `DELETE-RETIRED` | PLAN-1066 N-family legacy runner document-authority controls (retired in PLAN-1277 Wave 3 alongside `vm_file_tests`/`a2r_tests`/`legacy_doc`) |
| `crates/auto-lang/src/tests/plan320_tests.rs` | 7 | `ALREADY-COVERED` | 15_generics/list-methods.case.ad |
| `crates/auto-lang/src/tests/plan341_tests.rs` | 3 | `MIGRATED-1297` | MIGRATED (Async HTTP SSE streaming reception (http_sse_next)) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_sse_utf8_split_across_tcp_chunks` |
| `crates/auto-lang/src/tests/plan348_concurrency_tests.rs` | 10 | `ALREADY-COVERED` | 17_async/tasks-actors.case.ad + native/tests/sched_m2_1067.rs |
| `crates/auto-lang/src/tests/plan349_tests.rs` | 12 | `ALREADY-COVERED` | experimental/ace/crates/av/tests/cases/ac_http_1180.rs + xfer_1147.rs |
| `crates/auto-lang/src/tests/plan352_tests.rs` | 22 | `DEFER-WITH-DEBT` | Web framework Session/Middleware/Template/OpenAPI/CookieStore (auto-web/auto-os domain, not ACE core) |
| `crates/auto-lang/src/tests/plan353_tests.rs` | 4 | `ALREADY-COVERED` | stdlib/sys/file_fs_a2x.case.ad + stdlib/sys/fs_file_path.case.ad |
| `crates/auto-lang/src/tests/plan377_bench.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan394_future_arch_tests.rs` | 17 | `DEFER-WITH-DEBT` | External future combinators (all/race) & deep async nesting >64 (beyond M2 sched_m2_1067.rs) |
| `crates/auto-lang/src/tests/plan442_musk_backend_probe_tests.rs` | 5 | `DEFER-WITH-DEBT` | auto-musk Axum server route chains (auto-musk/auto-web domain) |
| `crates/auto-lang/src/tests/plan442_parser_regress_tests.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan446_batch2_tests.rs` | 2 | `MIGRATED-1297` | MIGRATED (Live local-TCP HTTP GET wire status & consecutive HTTP calls) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_error_layering_and_consecutive_requests` |
| `crates/auto-lang/src/tests/plan510_pool_tests.rs` | 9 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan569_py_dispatch_tests.rs` | 6 | `DEFER-WITH-DEBT` | Python dynamic object dispatch (owned by PLAN-1164 Python FFI route) |
| `crates/auto-lang/src/tests/plan608_dispatch_golden_tests.rs` | 2 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan667_memory_safety_tests.rs` | 22 | `ALREADY-COVERED` | 06_functions/references-closures.case.ad + 12_ownership/borrows-moves.case.ad + closures_t04_1170.rs |
| `crates/auto-lang/src/tests/plan702_segment_tests.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan707_cancel_tests.rs` | 5 | `ALREADY-COVERED` | experimental/ace/crates/av/tests/cases/deadline_cancel_1180.rs + sync_cancel_1230.rs + httpclient_1184.rs |
| `crates/auto-lang/src/tests/plan707_client_tests.rs` | 7 | `ALREADY-COVERED` | experimental/ace/crates/av/tests/cases/deadline_cancel_1180.rs + sync_cancel_1230.rs + httpclient_1184.rs |
| `crates/auto-lang/src/tests/plan707_spike_tests.rs` | 3 | `MIGRATED-1297` | MIGRATED (SSE 3-byte UTF-8 character split across TCP chunks) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_sse_utf8_split_across_tcp_chunks` |
| `crates/auto-lang/src/tests/plan707_stream_tests.rs` | 5 | `ALREADY-COVERED` | experimental/ace/crates/av/tests/cases/deadline_cancel_1180.rs + sync_cancel_1230.rs + httpclient_1184.rs |
| `crates/auto-lang/src/tests/plan712_http_error_semantics_tests.rs` | 2 | `MIGRATED-1297` | MIGRATED (HTTP transport error (HTTP_ERR_TRANSPORT) vs HTTP 4xx value layering) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_http_error_layering_and_consecutive_requests` |
| `crates/auto-lang/src/tests/plan724_http_client_tests.rs` | 8 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan727_http_transfer_tests.rs` | 11 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan738_assembly_probe_tests.rs` | 6 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan738_stdlib_assembly_tests.rs` | 38 | `ALREADY-COVERED` | stdlib/stdlib.suite.ad + experimental/ace/tests/stdlib/ (stdlib_assembly tests kept or superseded) |
| `crates/auto-lang/src/tests/plan746_pg_mem_tests.rs` | 9 | `ALREADY-COVERED` | conformance/tests/native_lifecycle.rs (r3_parent_io_lifecycle_overcap_and_deadline) |
| `crates/auto-lang/src/tests/plan755_http_contract_tests.rs` | 2 | `KEEP-NON-LEGACY` | stdlib_assembly HTTP public-face contract check (no VM) |
| `crates/auto-lang/src/tests/plan781_budget_tests.rs` | 10 | `ALREADY-COVERED` | experimental/ace/crates/av-core/tests/cases/public_dynamic.rs (av_dynamic_budget_*) + v05_escape_billing_1180.rs + conformance/tests/native_lifecycle.rs |
| `crates/auto-lang/src/tests/plan789_lex_extraction.rs` | 3 | `KEEP-NON-LEGACY` | auto_lex re-export identity contract |
| `crates/auto-lang/src/tests/plan790_clipboard_media_provider.rs` | 7 | `ALREADY-COVERED` | auto-ui/experimental/age-ace-session + av-core/tests/foreign_resources.rs |
| `crates/auto-lang/src/tests/plan872_builtin_binding_probes.rs` | 8 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan872_builtin_semantics_tests.rs` | 6 | `MIGRATED-1297` | MIGRATED (.len() (Unicode scalars) vs .len_bytes() (UTF-8 bytes), std.conv.to_int, std.mathx.{round_f, ln_f}) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_str_utf8_bytes_vs_unicode_scalars_and_conv_math_edges` |
| `crates/auto-lang/src/tests/plan917_turnaround.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/plan_088_parser_tests.rs` | 15 | `ALREADY-COVERED` | 05_calls/binding-pipeline.case.ad + 12_ownership/borrows-moves.case.ad |
| `crates/auto-lang/src/tests/plan_088_tests.rs` | 12 | `ALREADY-COVERED` | 12_ownership/borrows-moves.case.ad |
| `crates/auto-lang/src/tests/pointer_tests.rs` | 5 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/read_text_range_parity.rs` | 1 | `ALREADY-COVERED` | stdlib/sys/file_fs_a2x.case.ad |
| `crates/auto-lang/src/tests/stdlib_tests.rs` | 20 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/storage_integration_tests.rs` | 3 | `ALREADY-COVERED` | experimental/ace/tests/data-runtime/tests/cases/*.rs |
| `crates/auto-lang/src/tests/storage_strategy_tests.rs` | 20 | `ALREADY-COVERED` | experimental/ace/tests/data-runtime/tests/cases/*.rs |
| `crates/auto-lang/src/tests/storage_tests.rs` | 23 | `ALREADY-COVERED` | 07_collections/list-places.case.ad + stdlib/core_containers.case.ad |
| `crates/auto-lang/src/tests/string_tests.rs` | 37 | `ALREADY-COVERED` | 04_text/interpolation-unicode.case.ad + stdlib/core_a2x.case.ad |
| `crates/auto-lang/src/tests/syn_report_929.rs` | 2 | `KEEP-NON-LEGACY` | PLAN-929 SYN versioned report admission |
| `crates/auto-lang/src/tests/test_cases_tests.rs` | 28 | `ALREADY-COVERED` | experimental/ace/tests/conformance/tests/batch.rs |
| `crates/auto-lang/src/tests/test_double_lexer.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_float_full.rs` | 6 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_generic_full.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_generic_parse.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_generic_simple.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_let_generic.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_parser_arrow.rs` | 5 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_util/mod.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/test_util/program_generator.rs` | 3 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/trait_vm_tests.rs` | 8 | `ALREADY-COVERED` | 15_generics/spec-dispatch.case.ad + spec-methods.case.ad |
| `crates/auto-lang/src/tests/unified_api_tests.rs` | 14 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/unified_registry_tests.rs` | 18 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/use_semantics_tests.rs` | 7 | `ALREADY-COVERED` | 11_modules/imports-globals.case.ad |
| `crates/auto-lang/src/tests/vm_file_tests.rs` | 423 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/migration/legacy-map.tsv + language.suite.ad |
| `crates/auto-lang/src/tests/vm_functions_tests.rs` | 4 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/vm_tests.rs` | 22 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/vm_types_tests.rs` | 101 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/src/tests/widget_macro_tests.rs` | 2 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/tests/ast_cross_path_identity.rs` | 2 | `KEEP-NON-LEGACY` | PLAN-799 auto_ast vs auto_lang_core::ast identity |
| `crates/auto-lang/tests/ast_facade_glob_compat.rs` | 1 | `KEEP-NON-LEGACY` | PLAN-799 auto_lang_core::{ast,error} glob compat |
| `crates/auto-lang/tests/plan112_vm_sys_kill_gate.rs` | 5 | `MIGRATED-1297` | MIGRATED (platform.process grant denial & authorized child_kill) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_process_kill_grant_denial_and_authorized_kill` |
| `crates/auto-lang/tests/plan813_hosted_input.rs` | 3 | `ALREADY-COVERED` | av-core/tests/p982_console_stdin_contract.rs + conformance/tests/console.rs |
| `crates/auto-lang/tests/plan815_t04_root_compat.rs` | 1 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang/tests/plan884_language_structure_contract.rs` | 11 | `ALREADY-COVERED` | 21_composition/ordinary-projects.case.ad + conformance/tests/host/source.rs |
| `crates/auto-lang/tests/storage_cross_process.rs` | 5 | `MIGRATED-1297` | MIGRATED (Multi-process/tmp-file atomic KV replace & concurrent/sequential survival) -> `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs::p1297_storage_cross_process_atomic_replace_and_tmp_isolation` |
| `crates/auto-lang/tests/sys_natives_vm_tests.rs` | 3 | `ALREADY-COVERED` | stdlib/sys/process_signal_tty.case.ad + stdlib/sys/env_time_rand_info.case.ad |
| `crates/auto-lang/tests/ui_focus_vm_tests.rs` | 2 | `ALREADY-COVERED` | auto-ui/experimental/age-ace-session host focus surface |
| `crates/a2r-actor-tests/src/lib.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/a2r-actor-tests/tests/actor_parity.rs` | 17 | `ALREADY-COVERED` | crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad + sched_m2_1067.rs |
| `crates/auto-playground/src/ace_runtime.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/agent_debug/controller.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/agent_debug/mod.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/agent_debug/session.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/code_runner.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/debugger/controller.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/debugger/mod.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/debugger/session.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/error.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/main.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/notebook/mod.rs` | 13 | `DEFER-WITH-DEBT` | auto-playground notebook runner (pending playground switch from legacy VM to ACE) |
| `crates/auto-playground/src/project.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/agent_debug.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/examples.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/mod.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/notebook.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/run.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/run_abt.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/run_code.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/routes/test.rs` | 8 | `DEFER-WITH-DEBT` | auto-playground /api/test route (pending playground switch to ACE) |
| `crates/auto-playground/src/routes/trans.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-playground/src/vm_runner.rs` | 0 | `DROP-LEGACY` | Legacy AutoVM/A2R/A2C/A2TS/AAVM internal test |
| `crates/auto-lang-core/src/a2r_std.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/ace_config.rs` | 9 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/ace_daemon.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/ace_entry.rs` | 5 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/api/contract.rs` | 4 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `api` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/api/diagnostic.rs` | 1 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `api` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/api/mod.rs` | 7 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `api` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/api/targets/tauri.rs` | 6 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `api` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/api/types.rs` | 4 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `api` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/ast_parse_ext.rs` | 17 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/autovm_persistent.rs` | 21 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/autovm_repl.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/back_prefix.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/compile.rs` | 18 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/comptime/transformer.rs` | 4 | `DROP-LEGACY` | auto-lang-core legacy `comptime` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/config.rs` | 4 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/database/mod.rs` | 38 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `database` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/database/ui_artifact.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `database` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/database/ui_cache.rs` | 11 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `database` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/dep.rs` | 1 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/dep_scanner.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/dependency_scan.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/entry.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/execution_engine.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/ffi.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/file_session/tests.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `file_session` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/hash.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/heavy_gate.rs` | 5 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/implicit_union.rs` | 16 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/indexer.rs` | 9 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/constraints.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/context.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/errors.rs` | 13 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/expr.rs` | 15 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/functions.rs` | 16 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/stmt.rs` | 29 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/task_types.rs` | 9 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/infer/unification.rs` | 13 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `infer` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/interpreter/mod.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `interpreter` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/lib.rs` | 3 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/libs/may.rs` | 17 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `libs` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/libs/result.rs` | 16 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `libs` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/libs/string.rs` | 9 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `libs` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/macro_/ui.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `macro_` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/mcp/ace_server.rs` | 4 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `mcp` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/mode.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/module_cache.rs` | 15 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/multi_mode.rs` | 5 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/ownership/borrow.rs` | 25 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `ownership` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/ownership/cfa.rs` | 1 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `ownership` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/ownership/lifetime.rs` | 7 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `ownership` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/parser/decls.rs` | 1 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `parser` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/parser/tests.rs` | 112 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `parser` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/parser_helpers.rs` | 4 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/patch.rs` | 8 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/py_ffi.rs` | 38 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/py_ffi_types.rs` | 7 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/query.rs` | 19 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/resolver.rs` | 14 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/runtime.rs` | 15 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/scope.rs` | 6 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/sdk_identity.rs` | 2 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/sse/decoder.rs` | 9 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `sse` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/sse/parser.rs` | 10 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `sse` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/state_file.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/ace.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/contracts/tests.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/emission.rs` | 3 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/host.rs` | 12 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/loader.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/manifest.rs` | 7 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `stdlib_assembly` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/stdlib_assembly/plan.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/stdlib_assembly/provider_selection.rs` | 9 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `stdlib_assembly` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/stdlib_assembly/reference.rs` | 7 | `DROP-LEGACY` | auto-lang-core legacy `stdlib_assembly` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/target.rs` | 5 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/test_runner.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `(root)` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trait_checker.rs` | 12 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/trans/auto_s2s.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/escape/analyzer.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/escape/escape_map.rs` | 3 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/escape/report.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/gdscript.rs` | 57 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/javascript.rs` | 9 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/python.rs` | 99 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/r2a.rs` | 124 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/rust/dynamic_json.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/rust/project_fixups.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/rust/semantics.rs` | 7 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/rust.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/trans/tscn.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `trans` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/type_registry.rs` | 1 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/types.rs` | 4 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/use_scanner.rs` | 28 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/util.rs` | 5 | `KEEP-NON-LEGACY` | auto-lang-core non-VM `(root)` unit test (no legacy VM/Trans ref) |
| `crates/auto-lang-core/src/vm/abt/tests.rs` | 14 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/alloc_fault_1000.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/budget_policy.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/codegen.rs` | 28 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/collections.rs` | 18 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/config_eval_tests.rs` | 10 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/context.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/engine.rs` | 22 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/axum_adapter.rs` | 5 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/c_ffi.rs` | 6 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/convert.rs` | 10 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/http_return_resource.rs` | 6 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/http_server/server_metadata.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/http_server/value_json.rs` | 3 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/http_server.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/http_stream.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/http_transfer.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/stdlib/strings_json.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/stdlib/sys_env.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/stdlib/zip_io.rs` | 3 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ffi/stdlib.rs` | 54 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/generic.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/generic_registry.rs` | 43 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/heap_object.rs` | 27 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/host_capabilities/http_service/bridge.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/host_capabilities/http_service/launch.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/host_capabilities/http_service/program_metadata.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/host_capabilities/http_service.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/host_capabilities.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/immutable_assign_920.rs` | 10 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/list_data.rs` | 9 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/list_storage.rs` | 12 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/message_context.rs` | 15 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/monomorphize.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/move_closures_1000.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/native/natives_host.rs` | 10 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/native.rs` | 8 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/native_catalog.rs` | 5 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/native_registry.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/pattern_matcher.rs` | 15 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/qualified_name.rs` | 6 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/refs.rs` | 4 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/scheduler.rs` | 7 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/task_handler.rs` | 9 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/task_system.rs` | 26 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/template_codegen.rs` | 6 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_bigvm.rs` | 34 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_channel.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_chart_geometry.rs` | 22 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_closures_borrow_check.rs` | 11 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_collections.rs` | 27 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_concurrency.rs` | 6 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_json_hazards.rs` | 7 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_known_limits.rs` | 7 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_loader.rs` | 1 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_parser_stack.rs` | 6 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_rc_lifecycle.rs` | 21 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_string_pool.rs` | 4 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_tag.rs` | 4 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/tests_types.rs` | 5 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `crates/auto-lang-core/src/vm/ui_console.rs` | 2 | `DROP-LEGACY` | auto-lang-core legacy `vm` unit test (retired in PLAN-1277) |
| `auto-ui/crates/auto-ui-compiler/src/app_registry.rs` | 35 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-compiler/src/ui_ast.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-compiler/src/ui_gen/ark_adapter.rs` | 17 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-compiler/src/ui_gen/import_policy.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-compiler/src/ui_gen/rust.rs` | 101 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-compiler/src/ui_gen/ts_adapter.rs` | 31 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-dialect/src/regression/trans_gdscript.rs` | 6 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-dialect/src/regression/trans_tscn.rs` | 11 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-runtime/src/host_adapters/dialog.rs` | 3 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop/package_images.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/ace_state_bridge.rs` | 5 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/ace_widget_host.rs` | 5 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/aura_view_builder/mod.rs` | 139 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/autodown_engine.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/clipboard_media_provider.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/clipboard_provider.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/code_editor_provider.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/desktop_config.rs` | 20 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/desktop_protocol/remote.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/dnd_host_provider.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/dynamic.rs` | 59 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/frame_provider.rs` | 2 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/handler_codegen.rs` | 15 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/broker_surface.rs` | 14 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/renderer/devtools.rs` | 2 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/renderer/mod.rs` | 189 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/renderer/projection.rs` | 2 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/renderer/shell_state.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/renderer/style_widgets.rs` | 7 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/iced/renderer/subscriptions.rs` | 7 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/interpreter/bridge.rs` | 6 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/memo_deps.rs` | 19 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/osconfig_daemon.rs` | 44 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/scroll_host_provider.rs` | 3 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/session.rs` | 119 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/terminal/iced/widget.rs` | 16 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/terminal_provider.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui/vm_bridge.rs` | 69 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/musk_vm_track_tests.rs` | 112 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan083_http_msg_bridge_tests.rs` | 5 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan340_tests.rs` | 12 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan485_clipboard_natives.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan606_gallery_tests.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan701_supply_probes.rs` | 7 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan710_supply_probes.rs` | 22 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan711_cpu_slice_tests.rs` | 8 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan711_init_demand_tests.rs` | 6 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan716_supply_probes.rs` | 14 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan748_breakpoint_probes.rs` | 8 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan749_read_semantics_tests.rs` | 13 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan765_active_session_stability_tests.rs` | 9 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan779_frame_provider.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan785_clipboard_provider.rs` | 6 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan794_scroll_host_provider.rs` | 6 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan802_code_editor_provider.rs` | 7 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan804_dialog_dnd_provider.rs` | 6 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan804_os_e2e.rs` | 7 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan807_text_core.rs` | 10 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan808_terminal_domain.rs` | 24 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan811_media_runtime.rs` | 7 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/plan814_v02_api_pin.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/src/ui_tests/vm_json_float_read_tests.rs` | 18 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/tests/file_dialog.rs` | 13 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/tests/plan068_routed_continuations.rs` | 14 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/tests/plan112_vm_sys_kill_policy.rs` | 4 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/tests/plan1134_kill_gate_topologies.rs` | 2 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-runtime/tests/plan114_widget_packages.rs` | 61 | `DEFER-WITH-DEBT` | auto-ui-runtime legacy VM/Trans test (covered by age-ace-session or retired with auto-ui-runtime) |
| `auto-ui/crates/auto-ui-tools/src/run_vm.rs` | 13 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-tools/src/vue.rs` | 113 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |
| `auto-ui/crates/auto-ui-tools/tests/web_consumers.rs` | 1 | `DEFER-WITH-DEBT` | auto-ui compiler/dialect/tools test importing legacy auto_lang_core (handled in auto-ui ACE/AGE migration) |

## Phase 2 Function-Level Deep Migration & Full `auto-ui` Inventory (PLAN-1297 Phase 2)

> Phase 2 expanded Phase 1's file-level triage to function/case-level harvesting across `auto-lang` legacy `.case.ad` corpora (`test/cookbook/`, `test/a2r/conformance/`, unmapped/research-hold `test/vm/`, `test/a2r/`, `test/a2p/`, `test/a2ts/`, `test/a2c/`) and key behavioral Rust suites (`Batch A -> ACE`), plus a full scan of all `auto-ui/crates/` tests (`Batch B -> AGE`).

### Phase 1 + Phase 2 Migrated Test Suites Summary

| Repo / Crate | Test File | Phase | `#[test]` Count | Legacy Sources Covered |
|---|---|---|---:|---|
| `auto-lang` (`ace-av`) | `experimental/ace/crates/av/tests/cases/legacy_regression_parity_1297.rs` | Phase 1 | 5 | `storage_cross_process`, `plan712_http_error_semantics`, `plan446_batch2`, `plan341`, `plan707_spike`, `plan872_builtin_semantics`, `plan112_vm_sys_kill_gate` |
| `auto-lang` (`ace-av`) | `experimental/ace/crates/av/tests/cases/legacy_conformance_and_vm_parity_1297.rs` | Phase 2 | 65 | `test/a2r/conformance/` (27), `test/vm/` unmapped & research-hold (32), `test/cookbook/` pure-Auto (6) |
| `auto-lang` (`ace-av`) | `experimental/ace/crates/av/tests/cases/legacy_semantics_and_vm_regressions_1297.rs` | Phase 2 | 23 | `field_access_tests`, `phase3_tests`, `stdlib_tests`, `string_tests`, `list_tests`, `may_tests`, `dstr_tests`, `ownership_tests`, `immutable_assign_920`, `tests_known_limits`, `tests_json_hazards`, `tests_rc_lifecycle`, `tests_chart_geometry`, `tests_parser_stack` |
| `auto-lang` (`ace-a2x-rust`) | `experimental/ace/crates/a2x-rust/tests/legacy_a2r_parity_1297.rs` | Phase 2 | 104 | `crates/auto-lang/test/a2r/` & `test/a2r/conformance/` |
| `auto-lang` (`ace-a2x-python`) | `experimental/ace/crates/a2x-python/tests/legacy_a2py_parity_1297.rs` | Phase 2 | 59 | `crates/auto-lang/test/a2p/` |
| `auto-lang` (`ace-a2x-ts`) | `experimental/ace/crates/a2x-ts/tests/legacy_a2ts_parity_1297.rs` | Phase 2 | 25 | `crates/auto-lang/test/a2ts/` & `test/a2r/` |
| `auto-lang` (`ace-a2x-c`) | `experimental/ace/crates/a2x-c/tests/legacy_a2c_parity_1297.rs` | Phase 2 | 3 | `crates/auto-lang/test/a2c/` |
| `auto-ui` (`age-ace-session`) | `auto-ui/experimental/age-ace-session/tests/legacy_ui_state_and_views_1297.rs` | Phase 2 | 15 | `auto-ui-runtime` model, multi-instance, multi-component, view exits, resources |
| `auto-ui` (`age-ace-session`) | `auto-ui/experimental/age-ace-session/tests/legacy_ui_events_and_lifecycle_1297.rs` | Phase 2 | 15 | `auto-ui-runtime` `send_args`, atomic reject, stop/restart PID, run/stop & async ticket balance |
| `auto-ui` (`age-ace-session`) | `auto-ui/experimental/age-ace-session/tests/legacy_ui_reload_and_diagnostics_1297.rs` | Phase 2 | 14 | `auto-ui-runtime` hot-reload, multi-module updates, atomic rollback, `source.*` diagnostics |
| **TOTAL (Phase 1 + 2)** | **10 files (7 `auto-lang`, 3 `auto-ui`)** | **P1 + P2** | **328** | **Zero legacy `auto_lang_core::{vm,trans,interpreter}` or `auto_ui_runtime` dependencies** |

### Full `auto-ui/crates/` Inventory (Closing Phase 1 Scope)

- Full scan of `auto-ui/crates/` (beyond Phase 1's direct `auto_lang_core` import filter): **607 test files / 5,958 `#[test]` functions**.
- Existing `auto-ui/experimental/` AGE + AutoGraphics test suites (`age-ace-session`, `autographics-node2d-pilot`, `autographics-auto-driver`): **248 files / 1,341 `#[test]` functions** prior to Phase 2, now **251 files / 1,385 `#[test]` functions** after adding the 3 `age-ace-session` Phase 2 suites (44 tests).

### Non-Migrated Legacy Gaps & Dialect Differences Recorded for `PLAN-1277`

1. **`test/cookbook/` external Rust crate / `use.rs` / `dep` examples (127/133)**: Require external Rust crate dependencies (`dep`), missing return-type annotations (`fn main()` without return type), or legacy `str`/`enum` dialect syntax not in ACE's `language` profile (`source.unsupported`).
2. **`test/vm/` unmapped & research-hold non-passing subset (92/129)**: Legacy dynamic object/map syntax (`type # (Dyn) exists only in av.dynamic/1 profile`), missing return-type annotations, or `enum`/escape dialect differences (`text.invalid-escape`, `source.fstr-syntax`).
3. **`test/a2c/` / `test/a2ts/` / `test/a2p/` non-lowering subset**: Legacy `console` / `scheduler` (`a2ts.sched-unsupported`) / `dyn` / `a2x.unsupported-type` cases outside each transpiler's admitted HIR family (`Scalar` / `RecordText` / `Collections`), properly rejected by name rather than falling back to legacy emitters.
4. **`auto-ui` Iced/Vue-specific renderer & desktop shell internals**: Covered at the AGE session/host contract boundary by `age-ace-session` and `autographics-auto-driver` / `autographics-node2d-pilot`; legacy `auto-ui-runtime` Iced renderer white-box unit tests retire with `auto-ui-runtime`.
