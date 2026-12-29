//! Compatibility entry for the explicitly prepared M7 AA2R tool.
#[path = "support/m7_aa2r.rs"]
mod m7_aa2r;

fn main() {
    m7_aa2r::launch("prepare_m7_aa2r_closure_native");
}
