struct ParityStores {
    shared: Option<std::path::PathBuf>,
    scratch: fn(&str) -> std::path::PathBuf,
}

impl ParityStores {
    fn new(tag: &str, scratch: fn(&str) -> std::path::PathBuf) -> Self {
        let shared = (std::env::var("ACE_TEST_SHARED_SEMANTICS").as_deref() != Ok("0"))
            .then(|| scratch(&format!("{tag}_a2x_store")));
        Self { shared, scratch }
    }

    fn path(&self, tag: &str) -> std::path::PathBuf {
        self.shared.clone().unwrap_or_else(|| (self.scratch)(tag))
    }

    fn release(&self, path: &std::path::Path) {
        if self.shared.is_none() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

impl Drop for ParityStores {
    fn drop(&mut self) {
        if let Some(path) = &self.shared {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

struct CaseTiming<'tag> {
    stages: ace_artifacts::stages::Stages,
    tag: &'tag str,
    start: Option<std::time::Instant>,
}

impl<'tag> CaseTiming<'tag> {
    fn new(tag: &'tag str, series: &'static str) -> Self {
        Self {
            stages: ace_artifacts::stages::Stages::new(series),
            tag,
            start: std::env::var_os("ACE_CASE_TIMINGS")
                .is_some_and(|value| value == "1")
                .then(std::time::Instant::now),
        }
    }

    fn mark(&mut self, stage: &str) {
        self.stages.mark(stage);
        if let Some(start) = &mut self.start {
            eprintln!(
                "ACE_STAGE\t{}\t{stage}\t{}",
                self.tag,
                start.elapsed().as_micros()
            );
            *start = std::time::Instant::now();
        }
    }
}

#[path = "cases/c_provider_1125.rs"]
mod c_provider_1125;
#[path = "cases/plan105_list_handlers.rs"]
mod plan105_list_handlers;
#[path = "cases/py_lane_probe_1094.rs"]
mod py_lane_probe_1094;
#[path = "cases/abc_semantics_tier.rs"]
mod abc_semantics_tier;
#[path = "cases/component_event_sessions_1106.rs"]
mod component_event_sessions_1106;
#[path = "cases/plan108_http_component.rs"]
mod plan108_http_component;
// PLAN-120（U06 041）：受检控件内建（widget.editor/1）的执行面。
#[path = "cases/plan120_widget_host.rs"]
mod plan120_widget_host;
#[path = "cases/plan1106_t01_probe.rs"]
mod plan1106_t01_probe;
#[path = "cases/plan1120_generic_list_hof.rs"]
mod plan1120_generic_list_hof;
#[path = "cases/plan1121_map_set.rs"]
mod plan1121_map_set;
#[path = "cases/plan1124_json_csv.rs"]
mod plan1124_json_csv;
#[path = "cases/plan1132_text_scan.rs"]
mod plan1132_text_scan;
#[path = "cases/plan1139_list_assembly_join.rs"]
mod plan1139_list_assembly_join;
#[path = "cases/plan1139_char_at_view_bounds.rs"]
mod plan1139_char_at_view_bounds;
#[path = "cases/plan1139_json_long_text_scale.rs"]
mod plan1139_json_long_text_scale;
#[path = "cases/plan1139_script_dyn_type_error.rs"]
mod plan1139_script_dyn_type_error;
#[path = "cases/plan1131_public_types.rs"]
mod plan1131_public_types;
#[path = "cases/plan1131_multi_module.rs"]
mod plan1131_multi_module;
#[path = "cases/plan1346_dynamic_array_runtime.rs"]
mod plan1346_dynamic_array_runtime;
#[path = "cases/plan1347_readonly_slices_runtime.rs"]
mod plan1347_readonly_slices_runtime;
#[path = "cases/plan980_lambda_if.rs"]
mod plan980_lambda_if;
#[path = "cases/plan980_web_6o_face.rs"]
mod plan980_web_6o_face;
#[path = "cases/plan980_web_6p_channel_call.rs"]
mod plan980_web_6p_channel_call;
#[path = "cases/plan980_web_grammar_6m.rs"]
mod plan980_web_grammar_6m;
#[path = "cases/sched_m2_968.rs"]
mod sched_m2_968;

#[path = "cases/aggregates_m2_965.rs"]
mod aggregates_m2_965;
#[path = "cases/aggregates_v_rows.rs"]
mod aggregates_v_rows;
#[path = "cases/av_closures_909_performance.rs"]
mod av_closures_909_performance;
#[path = "cases/av_closures_cache_compat.rs"]
mod av_closures_cache_compat;
#[path = "cases/av_closures_dynamic_compat.rs"]
mod av_closures_dynamic_compat;
#[path = "cases/av_closures_first_case.rs"]
mod av_closures_first_case;
#[path = "cases/av_closures_incremental.rs"]
mod av_closures_incremental;
#[path = "cases/av_closures_recipe.rs"]
mod av_closures_recipe;
#[path = "cases/av_closures_resources.rs"]
mod av_closures_resources;
#[path = "cases/av_closures_semantics.rs"]
mod av_closures_semantics;

#[path = "cases/aggregates_t01_probe.rs"]
mod aggregates_t01_probe;
#[path = "cases/av_closures_source.rs"]
mod av_closures_source;
#[path = "cases/av_collections.rs"]
mod av_collections;
#[path = "cases/av_collections_cache_compat.rs"]
mod av_collections_cache_compat;
#[path = "cases/av_collections_corpus.rs"]
mod av_collections_corpus;
#[path = "cases/av_collections_first_case.rs"]
mod av_collections_first_case;
#[path = "cases/av_collections_incremental.rs"]
mod av_collections_incremental;
#[path = "cases/av_collections_prerequisites.rs"]
mod av_collections_prerequisites;
#[path = "cases/av_collections_resources.rs"]
mod av_collections_resources;
#[path = "cases/av_collections_semantics.rs"]
mod av_collections_semantics;
#[path = "cases/av_collections_session.rs"]
mod av_collections_session;
#[path = "cases/av_data.rs"]
mod av_data;
#[path = "cases/av_data_cache_compat.rs"]
mod av_data_cache_compat;
#[path = "cases/av_data_incremental.rs"]
mod av_data_incremental;
#[path = "cases/av_data_resources.rs"]
mod av_data_resources;
#[path = "cases/av_data_semantics.rs"]
mod av_data_semantics;
#[path = "cases/av_dynamic_cache_compat.rs"]
mod av_dynamic_cache_compat;
#[path = "cases/av_dynamic_first_case.rs"]
mod av_dynamic_first_case;
#[path = "cases/av_dynamic_incremental.rs"]
mod av_dynamic_incremental;
#[path = "cases/av_dynamic_resources.rs"]
mod av_dynamic_resources;
#[path = "cases/av_dynamic_semantics.rs"]
mod av_dynamic_semantics;
#[path = "cases/av_entry.rs"]
mod av_entry;
#[path = "cases/av_method_first_case.rs"]
mod av_method_first_case;
#[path = "cases/av_method_incremental.rs"]
mod av_method_incremental;
#[path = "cases/av_method_modes.rs"]
mod av_method_modes;
#[path = "cases/av_method_owned.rs"]
mod av_method_owned;
#[path = "cases/av_method_perf.rs"]
mod av_method_perf;
#[path = "cases/av_method_semantics.rs"]
mod av_method_semantics;
#[path = "cases/av_numeric_semantics.rs"]
mod av_numeric_semantics;
#[path = "cases/av_owned_cache_compat.rs"]
mod av_owned_cache_compat;
#[path = "cases/av_owned_first_case.rs"]
mod av_owned_first_case;
#[path = "cases/av_owned_incremental.rs"]
mod av_owned_incremental;
#[path = "cases/av_owned_r1_replay.rs"]
mod av_owned_r1_replay;
#[path = "cases/av_owned_recipe.rs"]
mod av_owned_recipe;
#[path = "cases/av_owned_resources.rs"]
mod av_owned_resources;
#[path = "cases/av_owned_semantics.rs"]
mod av_owned_semantics;
#[path = "cases/av_resident.rs"]
mod av_resident;
#[path = "cases/av_runtime_baseline.rs"]
mod av_runtime_baseline;
#[path = "cases/av_runtime_first_case.rs"]
mod av_runtime_first_case;
#[path = "cases/av_runtime_incremental.rs"]
mod av_runtime_incremental;
#[path = "cases/av_runtime_semantics.rs"]
mod av_runtime_semantics;
#[path = "cases/av_source_cache.rs"]
mod av_source_cache;
#[path = "cases/av_source_first_case.rs"]
mod av_source_first_case;
#[path = "cases/av_source_incremental.rs"]
mod av_source_incremental;
#[path = "cases/av_source_semantics.rs"]
mod av_source_semantics;
#[path = "cases/av_test_batch.rs"]
mod av_test_batch;
#[path = "cases/av_wire_baseline.rs"]
mod av_wire_baseline;
#[path = "cases/av_wire_compat.rs"]
mod av_wire_compat;
#[path = "cases/av_wire_first_case.rs"]
mod av_wire_first_case;
#[path = "cases/av_wire_incremental.rs"]
mod av_wire_incremental;
#[path = "cases/av_wire_security.rs"]
mod av_wire_security;
#[path = "cases/av_wire_targeted.rs"]
mod av_wire_targeted;
#[path = "cases/binding_tier.rs"]
mod binding_tier;
#[path = "cases/cache_tier.rs"]
mod cache_tier;
#[path = "cases/case_binding.rs"]
mod case_binding;
#[path = "cases/closures_fn_912.rs"]
mod closures_fn_912;
#[path = "cases/closures_fn_912_performance.rs"]
mod closures_fn_912_performance;
#[path = "cases/closures_recovery_913.rs"]
mod closures_recovery_913;
#[path = "cases/closures_recovery_913_performance.rs"]
mod closures_recovery_913_performance;
#[path = "cases/data_diagnostics_941.rs"]
mod data_diagnostics_941;
#[path = "cases/function_incremental.rs"]
mod function_incremental;
#[path = "cases/function_incremental_b1.rs"]
mod function_incremental_b1;
#[path = "cases/function_incremental_b2.rs"]
mod function_incremental_b2;
#[path = "cases/function_incremental_contract.rs"]
mod function_incremental_contract;
#[path = "cases/function_incremental_contract_t01r.rs"]
mod function_incremental_contract_t01r;
#[path = "cases/function_incremental_mig.rs"]
mod function_incremental_mig;
#[path = "cases/function_incremental_r1.rs"]
mod function_incremental_r1;
#[path = "cases/function_protocol.rs"]
mod function_protocol;
#[path = "cases/function_reclamation.rs"]
mod function_reclamation;
#[path = "cases/host_console.rs"]
mod host_console;
#[path = "cases/mir_tier.rs"]
mod mir_tier;
#[path = "cases/p946_t01_probe.rs"]
mod p946_t01_probe;
#[path = "cases/plan1079_language_semantics.rs"]
mod plan1079_language_semantics;

#[path = "cases/plan1080_calls_binding.rs"]
mod plan1080_calls_binding;
#[path = "cases/plan1081_function_values.rs"]
mod plan1081_function_values;
#[path = "cases/plan1082_collections_places.rs"]
mod plan1082_collections_places;
#[path = "cases/plan1083_records_variants_patterns.rs"]
mod plan1083_records_variants_patterns;
#[path = "cases/plan1083_canonical_verify.rs"]
mod plan1083_canonical_verify;
#[path = "cases/plan1086_ownership.rs"]
mod plan1086_ownership;
#[path = "cases/plan1088_generics.rs"]
mod plan1088_generics;
#[path = "cases/resource_915.rs"]
mod resource_915;
#[path = "cases/resources_tier.rs"]
mod resources_tier;
#[path = "cases/stdlib_list_946.rs"]
mod stdlib_list_946;
#[path = "cases/vertical.rs"]
mod vertical;

#[path = "cases/owned_text_incremental.rs"]
mod owned_text_incremental;

#[path = "cases/text_semantics.rs"]
mod text_semantics;

// PLAN-919: per-owner lifecycle events (R01/R04/R06 av cells).
#[path = "cases/resource_events_919.rs"]
mod resource_events_919;

// PLAN-934 T-02: bounded fact-driven ordinary-source chain (source → query
// facts → resolved program → checked HIR → execution).
#[path = "cases/assembly_944.rs"]
mod assembly_944;
#[path = "cases/choose_instances_935.rs"]
mod choose_instances_935;
#[path = "cases/const_instances_963.rs"]
mod const_instances_963;
#[path = "cases/default_args_963.rs"]
mod default_args_963;
#[path = "cases/dynamic_objects_964.rs"]
mod dynamic_objects_964;
#[path = "cases/generic_records_963.rs"]
mod generic_records_963;
#[path = "cases/named_args_963.rs"]
mod named_args_963;
#[path = "cases/stdlib_core_945.rs"]
mod stdlib_core_945;

// PLAN-1043：ACE 标准库 context 装配（provider 后缀选择 + 最小 `#in` 平台臂）
// 四端真跑（A2PY 执行腿 pending PLAN-1042）。
#[path = "cases/console_coverage_1041.rs"]
mod console_coverage_1041;
#[path = "cases/console_load_1041.rs"]
mod console_load_1041;
#[path = "cases/console_out_1041.rs"]
mod console_out_1041;
#[path = "cases/stdlib_assembly_1043.rs"]
mod stdlib_assembly_1043;
// PLAN-972 T-01：有界全链前探（scratch probe；永久 fixture 由 T-02/T-03 落位）。
#[path = "cases/probe972.rs"]
mod probe972;
// PLAN-972 T-02：装配标准库（packages-aggregates-ct lane）AV 正反例。
#[path = "cases/stdlib_sys_973.rs"]
mod stdlib_sys_973;

#[path = "cases/stdlib_asm_972.rs"]
mod stdlib_asm_972;
// PLAN-972 T-08/V-08：逐操作覆盖对账——面清单奇偶校验 + 全公开符号五端演练。
#[path = "cases/v08_surface_972.rs"]
mod v08_surface_972;
// PLAN-972 T-10/V-10：core/alloc 分层——无分配 core 证明 + 分配平衡/失败注入/预算。
#[path = "cases/v10_layers_972.rs"]
mod v10_layers_972;
// PLAN-966：语句级编译期构造 + 宏调用的四端产品腿。
#[path = "cases/plan966_ct_product.rs"]
mod plan966_ct_product;

#[path = "cases/aggregates_typed_1035.rs"]
mod aggregates_typed_1035;
#[path = "cases/b1_slice_975.rs"]
mod b1_slice_975;
#[path = "cases/bstr_1064.rs"]
mod bstr_1064;
#[path = "cases/json_975.rs"]
mod json_975;
#[path = "cases/kv_zip_1064.rs"]
mod kv_zip_1064;
#[path = "cases/module_packages_960.rs"]
mod module_packages_960;
#[path = "cases/module_sources_950.rs"]
mod module_sources_950;
#[path = "cases/module_v_1064.rs"]
mod module_v_1064;
#[path = "cases/net_974.rs"]
mod net_974;
#[path = "cases/plan979_age_component_cpu.rs"]
mod plan979_age_component_cpu;
#[path = "cases/plan979_age_h0_cpu.rs"]
mod plan979_age_h0_cpu;
#[path = "cases/plan980_state_face.rs"]
mod plan980_state_face;
#[path = "cases/plan1099_mixed_showcase_av.rs"]
mod plan1099_mixed_showcase_av;
#[path = "cases/plan981_age_package_av.rs"]
mod plan981_age_package_av;
#[path = "cases/plan1146_stored_list_reads.rs"]
mod plan1146_stored_list_reads;
#[path = "cases/plan118_join.rs"]
mod plan118_join;
#[path = "cases/plan116_dynamic_equality.rs"]
mod plan116_dynamic_equality;
#[path = "cases/plan981_cross_module_nodes.rs"]
mod plan981_cross_module_nodes;
#[path = "cases/plan981_event_b_av.rs"]
mod plan981_event_b_av;
#[path = "cases/plan981_f32_surface.rs"]
mod plan981_f32_surface;
#[path = "cases/plan131_f64_state.rs"]
mod plan131_f64_state;
#[path = "cases/plan1254_wall3_self_calls.rs"]
mod plan1254_wall3_self_calls;
#[path = "cases/plan131_event_lists.rs"]
mod plan131_event_lists;
#[path = "cases/plan131_math_round.rs"]
mod plan131_math_round;
#[path = "cases/plan1149_dyn_list_values.rs"]
mod plan1149_dyn_list_values;
#[path = "cases/plan1152_dyn_row_field_reads.rs"]
mod plan1152_dyn_row_field_reads;
#[path = "cases/plan981_gfx_hooks.rs"]
mod plan981_gfx_hooks;
#[path = "cases/plan981_gfx_host.rs"]
mod plan981_gfx_host;
#[path = "cases/plan981_gfx_seam_av.rs"]
mod plan981_gfx_seam_av;
#[path = "cases/plan981_on_if_av.rs"]
mod plan981_on_if_av;
#[path = "cases/plan981_resource_ledger.rs"]
mod plan981_resource_ledger;
#[path = "cases/plan981_view_if_av.rs"]
mod plan981_view_if_av;
#[path = "cases/platform_io_1039.rs"]
mod platform_io_1039;
#[path = "cases/redis_975.rs"]
mod redis_975;
#[path = "cases/sq_source_facts_934.rs"]
mod sq_source_facts_934;
#[path = "cases/stdlib_contract_975.rs"]
mod stdlib_contract_975;
#[path = "cases/sys_d01_d06_1064.rs"]
mod sys_d01_d06_1064;

#[path = "cases/plan980_closure_av.rs"]
mod plan980_closure_av;
#[path = "cases/plan982_c_multi.rs"]
mod plan982_c_multi;

#[path = "cases/plan1087_errors.rs"]
mod plan1087_errors;

#[path = "cases/plan1090_tasks_actors.rs"]
mod plan1090_tasks_actors;

#[path = "cases/plan1095_ordinary_composition.rs"]
mod plan1095_ordinary_composition;
#[path = "cases/operator_methods_1136.rs"]
mod operator_methods_1136;

#[path = "cases/plan1134_conflict.rs"]
mod plan1134_conflict;
#[path = "cases/plan1134_stale.rs"]
mod plan1134_stale;
#[path = "cases/plan1134_slice.rs"]
mod plan1134_slice;
#[path = "cases/plan1150_shell_host.rs"]
mod plan1150_shell_host;
#[path = "cases/plan1153_age_math_pow.rs"]
mod plan1153_age_math_pow;
#[path = "cases/plan1153_dynamic_rows.rs"]
mod plan1153_dynamic_rows;
#[path = "cases/plan1157_state_carry.rs"]
mod plan1157_state_carry;
#[path = "cases/import_fixture_1148.rs"]
mod import_fixture_1148;
#[path = "cases/plan1100_platformer2d_av.rs"]
mod plan1100_platformer2d_av;

#[path = "cases/plan1101_platformer3d_av.rs"]
mod plan1101_platformer3d_av;

#[path = "cases/plan099_tilemap.rs"]
mod plan099_tilemap;
#[path = "cases/plan100_scene_asset.rs"]
mod plan100_scene_asset;
#[path = "cases/plan101_opaque_pbr.rs"]
mod plan101_opaque_pbr;
#[path = "cases/plan102_transform_clips.rs"]
mod plan102_transform_clips;

#[path = "cases/io_seam_1147.rs"]
mod io_seam_1147;

#[path = "cases/buffer_1147.rs"]
mod buffer_1147;

#[path = "cases/wait_1147.rs"]
mod wait_1147;

#[path = "cases/io_1147.rs"]
mod io_1147;

#[path = "cases/xfer_1147.rs"]
mod xfer_1147;

#[path = "cases/publish_1147.rs"]
mod publish_1147;

#[path = "cases/same_1147.rs"]
mod same_1147;

#[path = "cases/httpwire_1147.rs"]
mod httpwire_1147;

#[path = "cases/httpfile_1147.rs"]
mod httpfile_1147;

#[path = "cases/ac_net_1180.rs"]
mod ac_net_1180;

#[path = "cases/v05_escape_billing_1180.rs"]
mod v05_escape_billing_1180;

#[path = "cases/deadline_cancel_1180.rs"]
mod deadline_cancel_1180;

#[path = "cases/ac_http_1180.rs"]
mod ac_http_1180;

#[path = "cases/httpclient_1184.rs"]
mod httpclient_1184;
#[path = "cases/fs_1185.rs"]
mod fs_1185;
#[path = "cases/digest_1186.rs"]
mod digest_1186;
#[path = "cases/archive_write_1196.rs"]
mod archive_write_1196;
#[path = "cases/datetime_1202.rs"]
mod datetime_1202;
#[path = "cases/unicode_1203.rs"]
mod unicode_1203;
#[path = "cases/datastream_1204.rs"]
mod datastream_1204;
#[path = "cases/regex_1205.rs"]
mod regex_1205;
#[path = "cases/plan1206_os064_av_exec.rs"]
mod plan1206_os064_av_exec;
#[path = "cases/plan1215_av_quickwins.rs"]
mod plan1215_av_quickwins;
#[path = "cases/plan1221_dyn_place_assign.rs"]
mod plan1221_dyn_place_assign;
#[path = "cases/https_scraper_1218.rs"]
mod https_scraper_1218;
#[path = "cases/plan1216_wave3_av.rs"]
mod plan1216_wave3_av;
#[path = "cases/plan1216_wave4_av.rs"]
mod plan1216_wave4_av;
#[path = "cases/plan1216_wave4b_av.rs"]
mod plan1216_wave4b_av;
#[path = "cases/plan1216_wave4c_av.rs"]
mod plan1216_wave4c_av;
#[path = "cases/plan1216_wave4d_av.rs"]
mod plan1216_wave4d_av;
#[path = "cases/plan1216_wave4e_av.rs"]
mod plan1216_wave4e_av;
#[path = "cases/plan1216_wave4f_av.rs"]
mod plan1216_wave4f_av;
#[path = "cases/plan1216_wave4g_av.rs"]
mod plan1216_wave4g_av;
#[path = "cases/plan1216_wave4h_av.rs"]
mod plan1216_wave4h_av;
#[path = "cases/plan1216_wave4i_av.rs"]
mod plan1216_wave4i_av;
#[path = "cases/plan1216_wave5e_av.rs"]
mod plan1216_wave5e_av;
#[path = "cases/plan1216_wave5f_av.rs"]
mod plan1216_wave5f_av;
#[path = "cases/plan1216_wave5_neg_av.rs"]
mod plan1216_wave5_neg_av;
#[path = "cases/ffi_frame_1219.rs"]
mod ffi_frame_1219;
#[path = "cases/storage_io_1220.rs"]
mod storage_io_1220;
#[path = "cases/collections_algo_1228.rs"]
mod collections_algo_1228;
#[path = "cases/crypto_1229.rs"]
mod crypto_1229;
#[path = "cases/sync_cancel_1230.rs"]
mod sync_cancel_1230;
#[path = "cases/cli_log_config_1231.rs"]
mod cli_log_config_1231;
#[path = "cases/decompress_archive_1232.rs"]
mod decompress_archive_1232;
#[path = "cases/ac_stdlib_1224.rs"]
mod ac_stdlib_1224;
#[path = "cases/process_signal_tty_1233.rs"]
mod process_signal_tty_1233;
#[path = "cases/reactor_taskgroup_1234.rs"]
mod reactor_taskgroup_1234;
#[path = "cases/stdlib_matrix_audit_1235.rs"]
mod stdlib_matrix_audit_1235;
#[path = "cases/collections_iter_1238.rs"]
mod collections_iter_1238;
#[path = "cases/bits_mathx_fmt_prng_1236.rs"]
mod bits_mathx_fmt_prng_1236;
#[path = "cases/error_testing_1237.rs"]
mod error_testing_1237;
#[path = "cases/thread_atomic_1241.rs"]
mod thread_atomic_1241;
#[path = "cases/net_extended_1242.rs"]
mod net_extended_1242;
#[path = "cases/fs_info_dl_tz_1243.rs"]
mod fs_info_dl_tz_1243;
#[path = "cases/crypto_x509_1245.rs"]
mod crypto_x509_1245;

#[path = "cases/archive_binenc_db_1246.rs"]
mod archive_binenc_db_1246;
#[path = "cases/six_backend_closure_1247.rs"]
mod six_backend_closure_1247;
#[path = "cases/mac_sysplat_1257.rs"]
mod mac_sysplat_1257;
#[path = "cases/wave9a_formats_1276.rs"]
mod wave9a_formats_1276;
#[path = "cases/wave9b_numerics_1278.rs"]
mod wave9b_numerics_1278;
#[path = "cases/wave9c_protocols_1279.rs"]
mod wave9c_protocols_1279;
#[path = "cases/wave10a_noalloc_1280.rs"]
mod wave10a_noalloc_1280;
#[path = "cases/wave10b_embedded_1281.rs"]
mod wave10b_embedded_1281;
#[path = "cases/wave10c_cap_assembly_1282.rs"]
mod wave10c_cap_assembly_1282;
#[path = "cases/stdlib_a2c_a2ts_1256.rs"]
mod stdlib_a2c_a2ts_1256;
#[path = "cases/plan1273_called_fn_http.rs"]
mod plan1273_called_fn_http;
#[path = "cases/wave11a_devtools_1283.rs"]
mod wave11a_devtools_1283;
#[path = "cases/wave11b_observability_1284.rs"]
mod wave11b_observability_1284;
#[path = "cases/wave11c_db_standalone_1285.rs"]
mod wave11c_db_standalone_1285;
#[path = "cases/stdlib_autodown_runner_1286.rs"]
mod stdlib_autodown_runner_1286;
#[path = "cases/legacy_regression_parity_1297.rs"]
mod legacy_regression_parity_1297;
#[path = "cases/legacy_conformance_and_vm_parity_1297.rs"]
mod legacy_conformance_and_vm_parity_1297;
#[path = "cases/legacy_semantics_and_vm_regressions_1297.rs"]
mod legacy_semantics_and_vm_regressions_1297;
#[path = "cases/sqlite_1301.rs"]
mod sqlite_1301;
#[path = "cases/plan163_procedural_instancing.rs"]
mod plan163_procedural_instancing;

#[path = "cases/plan175_interaction_camera.rs"]
mod plan175_interaction_camera;
#[path = "cases/plan176_rapier3d_physics.rs"]
mod plan176_rapier3d_physics;
#[path = "cases/plan177_effects3d.rs"]
mod plan177_effects3d;
#[path = "cases/plan178_wave2.rs"]
mod plan178_wave2;
#[path = "cases/plan186_large_scene.rs"]
mod plan186_large_scene;
#[path = "cases/plan187_compute_shader.rs"]
mod plan187_compute_shader;
#[path = "cases/plan188_advanced_sim.rs"]
mod plan188_advanced_sim;
#[path = "cases/plan189_gaussian_splat.rs"]
mod plan189_gaussian_splat;
#[path = "cases/plan164_lighting_env.rs"]
mod plan164_lighting_env;
#[path = "cases/plan165_materials_postfx.rs"]
mod plan165_materials_postfx;
#[path = "cases/plan170_w1_ac_a2r_parity.rs"]
mod plan170_w1_ac_a2r_parity;
#[path = "cases/plan1356_fixed_arrays.rs"]
mod plan1356_fixed_arrays;
#[path = "cases/plan1359_fixed_array_store_recovery.rs"]
mod plan1359_fixed_array_store_recovery;
#[path = "cases/plan1338_memory_safety.rs"]
mod plan1338_memory_safety;
#[path = "cases/plan1466_decimal.rs"]
mod plan1466_decimal;
