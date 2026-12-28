#[path = "cases/aggregates_codegen_tier.rs"]
mod aggregates_codegen_tier;
#[path = "cases/alias_963.rs"]
mod alias_963;
#[path = "cases/cache_tier.rs"]
mod cache_tier;
#[path = "cases/choose_instances_935.rs"]
mod choose_instances_935;
#[path = "cases/cli.rs"]
mod cli;

#[path = "cases/closures_compat.rs"]
mod closures_compat;
#[path = "cases/closures_native_924_performance.rs"]
mod closures_native_924_performance;
#[path = "cases/closures_native_tier.rs"]
mod closures_native_tier;
#[path = "cases/closures_restore_tier.rs"]
mod closures_restore_tier;
#[path = "cases/closures_typed_tier.rs"]
mod closures_typed_tier;
#[path = "cases/codegen_tier.rs"]
mod codegen_tier;
#[path = "cases/collections_driver_tier.rs"]
mod collections_driver_tier;
#[path = "cases/collections_frontend_tier.rs"]
mod collections_frontend_tier;
#[path = "cases/collections_incremental_tier.rs"]
mod collections_incremental_tier;
#[path = "cases/collections_layout_tier.rs"]
mod collections_layout_tier;
#[path = "cases/collections_observation_tier.rs"]
mod collections_observation_tier;
#[path = "cases/collections_place_tier.rs"]
mod collections_place_tier;
#[path = "cases/collections_resources_tier.rs"]
mod collections_resources_tier;
#[path = "cases/collections_seam_tier.rs"]
mod collections_seam_tier;
#[path = "cases/collections_source_tier.rs"]
mod collections_source_tier;
#[path = "cases/collections_typed_tier.rs"]
mod collections_typed_tier;
#[path = "cases/collections_workload_tier.rs"]
mod collections_workload_tier;
#[path = "cases/console_lane.rs"]
mod console_lane;
#[path = "cases/const_instances_963.rs"]
mod const_instances_963;
#[path = "cases/control_effects_965.rs"]
mod control_effects_965;
#[path = "cases/data_owned_tier.rs"]
mod data_owned_tier;
#[path = "cases/default_args_963.rs"]
mod default_args_963;
#[path = "cases/dynamic_964.rs"]
mod dynamic_964;
#[path = "cases/ext_963.rs"]
mod ext_963;
#[path = "cases/first_case.rs"]
mod first_case;
#[path = "cases/gap_closure.rs"]
mod gap_closure;
#[path = "cases/generic_records_963.rs"]
mod generic_records_963;
#[path = "cases/host_console_compat.rs"]
mod host_console_compat;
#[path = "cases/incremental_churn_gc_1000.rs"]
mod incremental_churn_gc_1000;
#[path = "cases/incremental_tier.rs"]
mod incremental_tier;
#[path = "cases/numeric_codegen_tier.rs"]
mod numeric_codegen_tier;
#[path = "cases/p969_audit03_surface_routing.rs"]
mod p969_audit03_surface_routing;
#[path = "cases/parity_tier.rs"]
mod parity_tier;
#[path = "cases/record_method_tier.rs"]
mod record_method_tier;
#[path = "cases/resources_tier.rs"]
mod resources_tier;
#[path = "cases/shadow_tier.rs"]
mod shadow_tier;
#[path = "cases/source_diagnostics_911.rs"]
mod source_diagnostics_911;
#[path = "cases/spec_assoc_963.rs"]
mod spec_assoc_963;
#[path = "cases/spec_generic_963.rs"]
mod spec_generic_963;
#[path = "cases/transaction_tier.rs"]
mod transaction_tier;
#[path = "cases/turnaround_tier.rs"]
mod turnaround_tier;

#[path = "cases/text_clone_fault_945.rs"]
mod text_clone_fault_945;

#[path = "cases/owned_text_incremental.rs"]
mod owned_text_incremental;

#[path = "cases/owned_text_performance.rs"]
mod owned_text_performance;

// PLAN-919: per-owner lifecycle events (R01/R04/R06 ac cells).
#[path = "cases/collections_resource_events_919.rs"]
mod collections_resource_events_919;
#[path = "cases/console_out_native_1041.rs"]
mod console_out_native_1041;
#[path = "cases/observation_scope_1028.rs"]
mod observation_scope_1028;
#[path = "cases/stdlib_sys_973.rs"]
mod stdlib_sys_973;

#[path = "cases/platform_io_1039.rs"]
mod platform_io_1039;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "cases/linux_elf_1040_windows.rs"]
mod linux_elf_1040_windows;
#[path = "cases/plan1348_arrays_native.rs"]
mod plan1348_arrays_native;
#[path = "cases/plan1355_array_reject.rs"]
mod plan1355_array_reject;
// The PE conformance lane retains its original tool/SDK precondition.
// The explicit Spark lane instantiates these same seven bodies in lib tests.
#[path = "common/mod.rs"]
mod plan1338_common;
use ace_native::collections_lower::WrapperKnobs;
use ace_native::collections_observe::{decode, Outcome};
use ace_native::driver::{MnDriver, MnRequest};
macro_rules! plan1338_case {
    ($(#[$attr:meta])* fn $name:ident() $body:block) => {
        $(#[$attr])*
        fn $name() {
            if !crate::plan1338_common::tools_available() {
                eprintln!("infra-blocked: rust-lld/SDK unavailable — skipped");
                return;
            }
            $body
        }
    };
}
#[path = "cases/plan1338_memory_safety.rs"]
mod plan1338_memory_safety;
