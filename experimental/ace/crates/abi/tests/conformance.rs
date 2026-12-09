#[path = "../src/test_scratch.rs"]
mod test_scratch;

#[path = "cases/binding.rs"]
mod binding;
#[path = "cases/c_import.rs"]
mod c_import;
#[path = "cases/cache_turnaround.rs"]
mod cache_turnaround;
#[path = "cases/calls.rs"]
mod calls;
#[path = "cases/contract_layout_admission.rs"]
mod contract_layout_admission;
#[path = "cases/db_975.rs"]
mod db_975;
#[path = "cases/f0_a2py.rs"]
mod f0_a2py;
#[path = "cases/f0_abi_axes.rs"]
mod f0_abi_axes;
#[path = "cases/f0_async.rs"]
mod f0_async;
#[path = "cases/f0_av_c.rs"]
mod f0_av_c;
#[path = "cases/f0_axr.rs"]
mod f0_axr;
#[path = "cases/f0_int1026.rs"]
mod f0_int1026;
#[path = "cases/f0_load1043.rs"]
mod f0_load1043;
#[path = "cases/avrs_stdlib_1114.rs"]
mod avrs_stdlib_1114;
#[path = "cases/avrs_tls_1123.rs"]
mod avrs_tls_1123;
#[path = "cases/avrs_l1_1290.rs"]
mod avrs_l1_1290;
#[path = "cases/f0_rich.rs"]
mod f0_rich;
#[path = "cases/f0_t13.rs"]
mod f0_t13;
#[path = "cases/f0_t14.rs"]
mod f0_t14;
#[path = "cases/f0_t15.rs"]
mod f0_t15;
#[path = "cases/feasibility.rs"]
mod feasibility;
#[path = "cases/resource.rs"]
mod resource;
#[path = "cases/resource_recovery.rs"]
mod resource_recovery;
#[path = "cases/sys973_av_foreign.rs"]
mod sys973_av_foreign;
// PLAN-1007 T-C01 (C01-AV part 2c): an event provider through the real pipeline.
#[path = "cases/p1007_event_provider.rs"]
mod p1007_event_provider;

#[path = "cases/out_frame_1064.rs"]
mod out_frame_1064;
#[path = "cases/plan980_f0_cache.rs"]
mod plan980_f0_cache;
#[cfg(windows)]
#[path = "cases/py_prepared.rs"]
mod py_prepared;
#[path = "cases/py_bridge_1026.rs"]
mod py_bridge_1026;

#[path = "cases/py_ops_1107.rs"]
mod py_ops_1107;

#[path = "cases/py_error_1107.rs"]
mod py_error_1107;
#[path = "cases/py_float_1129.rs"]
mod py_float_1129;
#[path = "cases/py_identity_1107.rs"]
mod py_identity_1107;
#[path = "cases/py_protocol_1107.rs"]
mod py_protocol_1107;
#[path = "cases/py_session_1026.rs"]
mod py_session_1026;
#[path = "cases/py_session_1107.rs"]
mod py_session_1107;
#[path = "cases/rust_f0.rs"]
mod rust_f0;
#[path = "cases/scalar_bridge.rs"]
mod scalar_bridge;
#[path = "cases/source_foreign.rs"]
mod source_foreign;
#[path = "cases/wide_bridge.rs"]
mod wide_bridge;

#[path = "cases/f0_t16_mix07.rs"]
mod f0_t16_mix07;
#[path = "cases/operator_methods_1136.rs"]
mod operator_methods_1136;
#[path = "cases/py_binop_1137.rs"]
mod py_binop_1137;
#[path = "cases/tls_sse_1195.rs"]
mod tls_sse_1195;
#[path = "cases/runtime_services_1195.rs"]
mod runtime_services_1195;
#[path = "cases/http_listen_1195.rs"]
mod http_listen_1195;
#[cfg(windows)]
#[path = "cases/avc_1219.rs"]
mod avc_1219;

#[path = "cases/project_ffi_avc_avrs_1247.rs"]
mod project_ffi_avc_avrs_1247;
#[cfg(windows)]
#[path = "cases/netpoll_1234.rs"]
mod netpoll_1234;
#[cfg(windows)]
#[path = "cases/stdlib_autodown_ffi_1293.rs"]
mod stdlib_autodown_ffi_1293;
#[cfg(windows)]
#[path = "cases/avc_avrs_l1_practical_1302.rs"]
mod avc_avrs_l1_practical_1302;
#[cfg(windows)]
#[path = "cases/ffi_1a_multiarg_1303.rs"]
mod ffi_1a_multiarg_1303;
#[cfg(windows)]
#[path = "cases/ffi_1b_wide_scalars_1304.rs"]
mod ffi_1b_wide_scalars_1304;
#[cfg(windows)]
#[path = "cases/ffi_1c_owned_str_bytes_1305.rs"]
mod ffi_1c_owned_str_bytes_1305;
#[cfg(windows)]
#[path = "cases/ffi_2a_repr_c_struct_enum_1306.rs"]
mod ffi_2a_repr_c_struct_enum_1306;
#[cfg(windows)]
#[path = "cases/ffi_2b_typed_handle_raii_result_1307.rs"]
mod ffi_2b_typed_handle_raii_result_1307;
#[cfg(windows)]
#[path = "cases/ffi_2c_auto_bindgen_1308.rs"]
mod ffi_2c_auto_bindgen_1308;
#[cfg(windows)]
#[path = "cases/ffi_3a_general_callback_1309.rs"]
mod ffi_3a_general_callback_1309;
#[cfg(windows)]
#[path = "cases/ffi_3b_slice_async_parity_1310.rs"]
mod ffi_3b_slice_async_parity_1310;
#[cfg(windows)]
#[path = "cases/ffi_i16_ptr_cstr_impl_1312.rs"]
mod ffi_i16_ptr_cstr_impl_1312;
