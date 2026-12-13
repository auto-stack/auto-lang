//! PLAN-1355 (Phase A): Native fingerprint distinctness for fixed-length arrays
//! (V-05) and named admission rejection before PLAN-1357 lowers them (V-06).

use ace_av_core::mir::{
    ArrayTypeRef, FnSig, ListTypeRef, MirBlock, MirConst, MirFunction, MirInstr, MirModule,
    MirSlot, MirType, OwnerScope, SlotKind, Terminator,
};
use ace_native::collections_lower::admit_unit;
use ace_native::fingerprint::sig_shape;
use ace_native::MnError;

fn owner() -> OwnerScope {
    OwnerScope {
        schema: "auto.mir.av-collections/1".into(),
        module: "plan1355".into(),
    }
}

#[test]
fn v05_native_fingerprint_distinguishes_array_len_elem_and_list() {
    let mut m = MirModule::new_collections(owner());
    let ty_i32 = m.intern_type(MirType::I32);
    let ty_bool = m.intern_type(MirType::Bool);
    let t_arr2_int = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_i32 }));
    let t_arr3_int = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
    let t_list_int = m.intern_type(MirType::List(ListTypeRef { elem: ty_i32 }));
    let t_arr2_bool = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_bool }));

    let shapes = [
        sig_shape(&m, t_arr2_int),
        sig_shape(&m, t_arr3_int),
        sig_shape(&m, t_list_int),
        sig_shape(&m, t_arr2_bool),
    ];
    for i in 0..shapes.len() {
        for j in (i + 1)..shapes.len() {
            assert_ne!(
                shapes[i], shapes[j],
                "shapes[{i}] and shapes[{j}] collided: {}",
                shapes[i]
            );
        }
    }
}

#[test]
fn v06_native_admission_rejects_fixed_array_by_name() {
    let mut m = MirModule::new_collections(owner());
    let ty_i32 = m.intern_type(MirType::I32);
    let ty_arr2 = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_i32 }));
    let sig_main = m.intern_type(MirType::Fn(FnSig {
        params: vec![],
        result: ty_i32,
    }));
    let c1 = m.intern_const(MirConst::I32(1));
    let c2 = m.intern_const(MirConst::I32(2));
    m.funcs.push(MirFunction {
        owner: owner(),
        name: "main".into(),
        sig: sig_main,
        slots: vec![
            MirSlot { kind: SlotKind::Local, ty: ty_i32, name: None },
            MirSlot { kind: SlotKind::Local, ty: ty_i32, name: None },
            MirSlot { kind: SlotKind::Local, ty: ty_arr2, name: None },
        ],
        blocks: vec![MirBlock {
            instrs: vec![
                MirInstr::Const { dst: 0, value: c1 },
                MirInstr::Const { dst: 1, value: c2 },
                MirInstr::ArrayNew { dst: 2, array_ty: ty_arr2, elems: vec![0, 1] },
            ],
            term: Terminator::Return { value: 0 },
        }],
        entry: 0,
        source_snapshot: 1,
        spans: Vec::new(),
        env: None,
    });
    let err = admit_unit(&m).expect_err("native backend must reject fixed-length arrays in Phase A");
    match err {
        MnError::Unsupported(code, _) => assert_eq!(code, "array.backend"),
        other => panic!("expected MnError::Unsupported(\"array.backend\", ..), got {other:?}"),
    }
}
