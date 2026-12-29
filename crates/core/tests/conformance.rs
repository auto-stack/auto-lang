#[path = "cases/closures_context_913.rs"]
mod closures_context_913;
#[path = "cases/closures_fn_912.rs"]
mod closures_fn_912;
#[path = "cases/closures_surface.rs"]
mod closures_surface;
#[path = "cases/collections.rs"]
mod collections;
#[path = "cases/collections_candidates.rs"]
mod collections_candidates;
#[path = "cases/collections_function_frontend.rs"]
mod collections_function_frontend;
#[path = "cases/collections_prerequisites.rs"]
mod collections_prerequisites;
#[path = "cases/collections_rejects.rs"]
mod collections_rejects;
#[path = "cases/entry_unit.rs"]
mod entry_unit;
#[path = "cases/hir_verify.rs"]
mod hir_verify;
#[path = "cases/host_console.rs"]
mod host_console;
#[path = "cases/link_capture.rs"]
mod link_capture;
// PLAN-999 T-05: F-941-13 span-free signature digest regressions.
#[path = "cases/m1_residual_999.rs"]
mod m1_residual_999;
#[path = "cases/numeric_hir.rs"]
mod numeric_hir;
#[path = "cases/numeric_source.rs"]
mod numeric_source;
#[path = "cases/record_hir.rs"]
mod record_hir;
#[path = "cases/record_source.rs"]
mod record_source;
#[path = "cases/scalar_hir.rs"]
mod scalar_hir;
#[path = "cases/scalar_source.rs"]
mod scalar_source;
#[path = "cases/source_frontend.rs"]
mod source_frontend;
#[path = "cases/source_hir.rs"]
mod source_hir;
#[path = "cases/text_binding.rs"]
mod text_binding;
#[path = "cases/text_hir.rs"]
mod text_hir;
#[path = "cases/text_record_hir.rs"]
mod text_record_hir;
#[path = "cases/text_record_source.rs"]
mod text_record_source;
#[path = "cases/text_source.rs"]
mod text_source;

#[path = "cases/aggregates_resource_1035.rs"]
mod aggregates_resource_1035;
#[path = "cases/decl_env_roundtrip_929.rs"]
mod decl_env_roundtrip_929;
#[path = "cases/decl_events_929_t07.rs"]
mod decl_events_929_t07;
#[path = "cases/frontdoor_first_diag_941.rs"]
mod frontdoor_first_diag_941;
#[path = "cases/observation_scope_1028.rs"]
mod observation_scope_1028;
#[path = "cases/plan979_age_h0.rs"]
mod plan979_age_h0;
#[path = "cases/plan979_combined.rs"]
mod plan979_combined;
#[path = "cases/plan979_component_profile.rs"]
mod plan979_component_profile;
#[path = "cases/plan979_domain_package.rs"]
mod plan979_domain_package;
#[path = "cases/plan980_dialect_full.rs"]
mod plan980_dialect_full;
#[path = "cases/plan980_field_manifest.rs"]
mod plan980_field_manifest;
#[path = "cases/plan980_lambda_if.rs"]
mod plan980_lambda_if;
#[path = "cases/plan980_on_if.rs"]
mod plan980_on_if;
#[path = "cases/plan980_view_if.rs"]
mod plan980_view_if;
#[path = "cases/plan981_age_fields.rs"]
mod plan981_age_fields;
#[path = "cases/plan981_age_package.rs"]
mod plan981_age_package;
#[path = "cases/plan981_age_package_modules.rs"]
mod plan981_age_package_modules;
// PLAN-118（用户裁定①）：显式空参数 handler + 包模块 fn 范围循环两件表面。
#[path = "cases/plan118_package_surface.rs"]
mod plan118_package_surface;
// PLAN-116（U05 020 真语料）：handler 体裸 `return` 早退（守卫臂形）。
#[path = "cases/plan116_handler_return.rs"]
mod plan116_handler_return;
// PLAN-116（U05 020/030 真语料）：跨单元 store 导入的最小复现。
#[path = "cases/plan116_store_import.rs"]
mod plan116_store_import;
#[path = "cases/plan120_actions_member.rs"]
mod plan120_actions_member;
// PLAN-1146（015 真语料）：借来的列表元素存进未定型列表的最小复现。
#[path = "cases/plan1146_store_borrow_push.rs"]
mod plan1146_store_borrow_push;
#[path = "cases/plan1151_package_value_params.rs"]
mod plan1151_package_value_params;
// PLAN-1154（029 真语料）：AGE 包面模块 fn 体的 try/catch（CST 臂 + 负控）。
#[path = "cases/plan1154_package_module_try.rs"]
mod plan1154_package_module_try;
// PLAN-1154（027/029 真语料）：bool/int 控件属性直读＝标量读（owned clone 误包修复）。
#[path = "cases/plan1154_bool_attr_scalar_read.rs"]
mod plan1154_bool_attr_scalar_read;
// PLAN-120（U06 041）：受检控件内建（widget.editor/1、widget.host/1）的源面准入。
#[path = "cases/plan120_widget_host.rs"]
mod plan120_widget_host;
// PLAN-120（U06 041）：包内多级模块路径导入（`use pkg.a.b.mod: item`）。
#[path = "cases/plan120_deep_module_import.rs"]
mod plan120_deep_module_import;

#[path = "cases/plan120_dynamic_rows.rs"]
mod plan120_dynamic_rows;
#[path = "cases/plan111_multi_store.rs"]
mod plan111_multi_store;
#[path = "cases/plan111_store_records.rs"]
mod plan111_store_records;
// PLAN-111（023 真语料）：AGE view 循环值名的软关键字 `tag` 拼写。
#[path = "cases/plan111_view_loop_soft_keyword.rs"]
mod plan111_view_loop_soft_keyword;
// PLAN-116（U05 030 真语料）：视图回调实参占位 `$0`。
#[path = "cases/plan116_view_event_arg.rs"]
mod plan116_view_event_arg;
// PLAN-116（U05 030 真语料）：视图条件与包面回调实参解析。
#[path = "cases/plan116_view_if_cond.rs"]
mod plan116_view_if_cond;
// PLAN-116（U05 030 真语料）：`use.web component` 导入与宿主元素准入。
#[path = "cases/plan116_web_component.rs"]
mod plan116_web_component;
// PLAN-116（U05 030 真语料）：store 括号列表字段的视图可观察性。
#[path = "cases/plan116_store_list_view.rs"]
mod plan116_store_list_view;
// PLAN-116（U05 020 真语料）：跨行字符串作二元运算右操作数的 parser 边界（钉住）。
#[path = "cases/plan116_app_init_gap.rs"]
mod plan116_app_init_gap;
// PLAN-116（U05 030 真语料）：布尔类型的属性值不得被 `__fstr` 包住。
#[path = "cases/plan116_bool_property.rs"]
mod plan116_bool_property;
// PLAN-116（U05 030 真语料）：顶层 helper 的 `str` 结果位是借用（边界钉住）。
#[path = "cases/plan116_helper_fn.rs"]
mod plan116_helper_fn;
// PLAN-116（U05 020 真语料）：`text { "<label>" }` 文本叶简写。
#[path = "cases/plan116_text_literal_body.rs"]
mod plan116_text_literal_body;
// PLAN-116（U05 020 真语料）：VM 方言 `json.to_value(x)` = 值入 json 值域。
#[path = "cases/plan116_json_to_value.rs"]
mod plan116_json_to_value;
#[path = "cases/plan981_age_ref.rs"]
mod plan981_age_ref;
#[path = "cases/plan981_age_resources.rs"]
mod plan981_age_resources;
#[path = "cases/plan981_attr_shape.rs"]
mod plan981_attr_shape;
#[path = "cases/plan981_cpu_surface.rs"]
mod plan981_cpu_surface;
#[path = "cases/plan981_design_slot.rs"]
mod plan981_design_slot;
#[path = "cases/plan981_event_a.rs"]
mod plan981_event_a;
#[path = "cases/plan981_event_b.rs"]
mod plan981_event_b;
#[path = "cases/plan981_g2_hooks.rs"]
mod plan981_g2_hooks;
#[path = "cases/plan981_gfx_seam.rs"]
mod plan981_gfx_seam;
#[path = "cases/plan981_grammar_scope.rs"]
mod plan981_grammar_scope;
#[path = "cases/plan981_lifecycle.rs"]
mod plan981_lifecycle;
#[path = "cases/plan981_ma_sources.rs"]
mod plan981_ma_sources;
#[path = "cases/plan981_members_slot.rs"]
mod plan981_members_slot;
#[path = "cases/plan981_model3d.rs"]
mod plan981_model3d;
#[path = "cases/plan099_tilemap.rs"]
mod plan099_tilemap;
#[path = "cases/plan981_model_field_types.rs"]
mod plan981_model_field_types;
#[path = "cases/plan981_model_handlers.rs"]
mod plan981_model_handlers;
#[path = "cases/plan981_msg_slot.rs"]
mod plan981_msg_slot;
#[path = "cases/plan981_multimodule_identity.rs"]
mod plan981_multimodule_identity;
#[path = "cases/plan981_on_if_component.rs"]
mod plan981_on_if_component;
#[path = "cases/plan981_original_g01.rs"]
mod plan981_original_g01;
#[path = "cases/plan981_param_ports.rs"]
mod plan981_param_ports;
#[path = "cases/plan981_proof_a.rs"]
mod plan981_proof_a;
#[path = "cases/plan981_ref_aggregation.rs"]
mod plan981_ref_aggregation;
#[path = "cases/plan981_resource_identity.rs"]
mod plan981_resource_identity;
#[path = "cases/plan981_resource_refs.rs"]
mod plan981_resource_refs;
#[path = "cases/plan981_scene_elements.rs"]
mod plan981_scene_elements;
#[path = "cases/plan981_text_refs.rs"]
mod plan981_text_refs;
#[path = "cases/plan981_three_views.rs"]
mod plan981_three_views;
#[path = "cases/plan981_v_harness.rs"]
mod plan981_v_harness;
#[path = "cases/plan981_view_exits.rs"]
mod plan981_view_exits;
#[path = "cases/plan981_view_if.rs"]
mod plan981_view_if;
#[path = "cases/plan981_view_select.rs"]
mod plan981_view_select;
#[path = "cases/plan982_config_document.rs"]
mod plan982_config_document;
#[path = "cases/recovered_script_first_diag_941.rs"]
mod recovered_script_first_diag_941;
#[path = "cases/retirement_gate_929.rs"]
mod retirement_gate_929;
#[path = "cases/plan017_parallel_frontend.rs"]
mod plan017_parallel_frontend;
#[path = "cases/plan018_wave1_decls.rs"]
mod plan018_wave1_decls;
#[path = "cases/plan018_wave2_stmts_exprs.rs"]
mod plan018_wave2_stmts_exprs;
#[path = "cases/plan018_wave3_diags.rs"]
mod plan018_wave3_diags;
#[path = "cases/plan018_wave4_overlays.rs"]
mod plan018_wave4_overlays;
#[path = "cases/source_alias_963.rs"]
mod source_alias_963;
#[path = "cases/source_cst_927.rs"]
mod source_cst_927;
#[path = "cases/source_ct_936.rs"]
mod source_ct_936;
#[path = "cases/source_default_args_963.rs"]
mod source_default_args_963;
#[path = "cases/source_dependency_edits_941.rs"]
mod source_dependency_edits_941;
#[path = "cases/source_ext_963.rs"]
mod source_ext_963;
#[path = "cases/source_generics_963.rs"]
mod source_generics_963;
#[path = "cases/source_instances_935.rs"]
mod source_instances_935;
#[path = "cases/source_positions_941.rs"]
mod source_positions_941;
#[path = "cases/source_restore_929_t02.rs"]
mod source_restore_929_t02;
#[path = "cases/source_spec_super_assoc_963.rs"]
mod source_spec_super_assoc_963;
#[path = "cases/source_specs_generic_963.rs"]
mod source_specs_generic_963;
#[path = "cases/source_units_928.rs"]
mod source_units_928;
#[path = "cases/source_units_928_t09.rs"]
mod source_units_928_t09;
#[path = "cases/text_replacement.rs"]
mod text_replacement;

#[path = "cases/plan980_closure_dotted.rs"]
mod plan980_closure_dotted;

#[path = "cases/plan1072_component_style.rs"]
mod plan1072_component_style;

#[path = "cases/plan104_bare_tags.rs"]
mod plan104_bare_tags;

// PLAN-105 T-02（U03 W1）：组件面 entry 值解析边界（比较/逻辑绑定 vs 事件绑定）。
#[path = "cases/plan105_component_entries.rs"]
mod plan105_component_entries;
#[path = "cases/plan106_entry_if_chain.rs"]
mod plan106_entry_if_chain;
#[path = "cases/plan106_viewdata_writes.rs"]
mod plan106_viewdata_writes;

#[path = "cases/plan980_style_surface.rs"]
mod plan980_style_surface;
#[path = "cases/py_float_args_1129.rs"]
mod py_float_args_1129;
#[path = "cases/py_slicing_1127.rs"]
mod py_slicing_1127;
#[path = "cases/operator_methods_1136.rs"]
mod operator_methods_1136;

#[path = "cases/plan1134_age_numeric_compat.rs"]
mod plan1134_age_numeric_compat;
#[path = "cases/plan1153_w1_source_binding.rs"]
mod plan1153_w1_source_binding;
// PLAN-1350: checked Web function bindings on the AGE package entry (W1).
#[path = "cases/plan1350_web_bindings.rs"]
mod plan1350_web_bindings;
#[path = "cases/plan1134_age_await.rs"]
mod plan1134_age_await;
#[path = "cases/plan1135_viewport_binding.rs"]
mod plan1135_viewport_binding;
#[path = "cases/plan1135_context_rule.rs"]
mod plan1135_context_rule;
#[path = "cases/plan1156_age_029_checked_page.rs"]
mod plan1156_age_029_checked_page;

#[path = "cases/plan1162_text_attrs_literal_body.rs"]
mod plan1162_text_attrs_literal_body;

#[path = "cases/plan1177_owned_view_elements.rs"]
mod plan1177_owned_view_elements;
#[path = "cases/plan1173_page_await_wiring.rs"]
mod plan1173_page_await_wiring;
#[path = "cases/plan1174_store_field_projection.rs"]
mod plan1174_store_field_projection;
#[path = "cases/plan1176_inline_view_events.rs"]
mod plan1176_inline_view_events;
#[path = "cases/plan1206_os064_frontdoor_and_binding.rs"]
mod plan1206_os064_frontdoor_and_binding;
#[path = "cases/plan1215_age_syntax_and_backticks.rs"]
mod plan1215_age_syntax_and_backticks;
#[path = "cases/plan1221_os064_frontdoor_and_profile.rs"]
mod plan1221_os064_frontdoor_and_profile;
#[path = "cases/plan1346_dynamic_array_type.rs"]
mod plan1346_dynamic_array_type;
#[path = "cases/plan1347_readonly_slices.rs"]
mod plan1347_readonly_slices;
#[path = "cases/plan1216_wave1.rs"]
mod plan1216_wave1;
#[path = "cases/plan1216_wave2.rs"]
mod plan1216_wave2;
#[path = "cases/plan1216_wave3.rs"]
mod plan1216_wave3;
#[path = "cases/plan1216_wave4.rs"]
mod plan1216_wave4;
#[path = "cases/plan1216_wave4b.rs"]
mod plan1216_wave4b;
#[path = "cases/plan1216_wave4c.rs"]
mod plan1216_wave4c;
#[path = "cases/plan1216_wave4d.rs"]
mod plan1216_wave4d;
#[path = "cases/plan1216_wave4e.rs"]
mod plan1216_wave4e;
#[path = "cases/plan1216_wave4f.rs"]
mod plan1216_wave4f;
#[path = "cases/plan1216_wave4g.rs"]
mod plan1216_wave4g;
#[path = "cases/plan1216_wave4h.rs"]
mod plan1216_wave4h;
#[path = "cases/plan1216_wave4i.rs"]
mod plan1216_wave4i;
#[path = "cases/plan1216_wave4j.rs"]
mod plan1216_wave4j;
#[path = "cases/plan1216_wave5a.rs"]
mod plan1216_wave5a;
#[path = "cases/plan1216_wave5b.rs"]
mod plan1216_wave5b;
#[path = "cases/plan1216_wave5c.rs"]
mod plan1216_wave5c;
#[path = "cases/plan1216_wave5d.rs"]
mod plan1216_wave5d;
#[path = "cases/plan1216_wave5g.rs"]
mod plan1216_wave5g;
#[path = "cases/plan1216_wave5h.rs"]
mod plan1216_wave5h;
#[path = "cases/plan1216_wave5i.rs"]
mod plan1216_wave5i;
#[path = "cases/plan1216_wave5j.rs"]
mod plan1216_wave5j;
#[path = "cases/plan1216_wave5l.rs"]
mod plan1216_wave5l;
#[path = "cases/plan1348_cross_package.rs"]
mod plan1348_cross_package;
#[path = "cases/plan1348_age_fixed_model.rs"]
mod plan1348_age_fixed_model;
#[path = "cases/plan1359_fixed_array_push_literal.rs"]
mod plan1359_fixed_array_push_literal;
#[path = "cases/plan1362_scope_return_recursion.rs"]
mod plan1362_scope_return_recursion;
#[path = "cases/decimal_1466.rs"]
mod decimal_1466;
#[path = "cases/static_setup.rs"]
mod static_setup;
