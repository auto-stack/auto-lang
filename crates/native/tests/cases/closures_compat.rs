//! PLAN-972/1309: both capture-free values and capturing bodies fingerprint.
use ace_av_core::mir::MirInstr;
use ace_native::fingerprint::unit_fingerprint;

#[test]
fn closure_fingerprints_distinguish_environment_fields() {
    let module = ace_av::closures_fixture::first_case_module();
    let units = ace_av::cache::split_units(&module).expect("split closures fixture");
    let mut saw_capture = false;
    let mut saw_plain = false;
    for unit in &units {
        ace_native::emit::admit_unit(unit).expect("closures profile admission");
        let original = unit_fingerprint(unit).expect("closure unit fingerprint");
        let mut changed = unit.clone();
        let read = changed.funcs[0]
            .blocks
            .iter_mut()
            .flat_map(|block| &mut block.instrs)
            .find(|instr| matches!(instr, MirInstr::EnvGet { .. }));
        if let Some(MirInstr::EnvGet { field, .. }) = read {
            saw_capture = true;
            // Change just the field in the fingerprint input. This synthetic
            // variant is never admitted for execution.
            *field ^= 1;
            assert_ne!(original, unit_fingerprint(&changed).unwrap());
        } else {
            saw_plain = true;
            assert_eq!(original, unit_fingerprint(&changed).unwrap());
        }
    }
    assert!(
        saw_capture && saw_plain,
        "exercise both closure unit shapes"
    );
}
