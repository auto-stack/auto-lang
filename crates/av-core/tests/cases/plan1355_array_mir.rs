//! PLAN-1355 (Phase A): Fixed-length array MIR type, `ArrayNew`, length
//! invariant verification, AV execution + arena release, and ABC arrays
//! generation (version 6) round-trip / rejection tests (V-01 .. V-04).

use crate::abc::{decode_abc, encode_abc};
use crate::abc_verify::verify_abc;
use crate::av::{execute_with_arena, CancelFlag, ExecLimits};
use crate::contract::{ExecOutcome, Value, ABC_ARRAYS_VERSION, ABC_COLLECTIONS_VERSION};
use crate::mir::{
    ArrayTypeRef, BinOp, CalleeRef, FnSig, ListTypeRef, MirBlock, MirConst, MirFunction, MirInstr,
    MirModule, MirSlot, MirType, OwnerScope, SlotKind, Terminator,
};
use crate::mir_verify::verify_mir;
use crate::owned_text::StrArena;

fn owner() -> OwnerScope {
    OwnerScope {
        schema: "auto.mir.av-collections/1".into(),
        module: "plan1355".into(),
    }
}

fn slot(ty: u32) -> MirSlot {
    MirSlot {
        kind: SlotKind::Local,
        ty,
        name: None,
    }
}

fn param_slot(ty: u32) -> MirSlot {
    MirSlot {
        kind: SlotKind::Param,
        ty,
        name: None,
    }
}

fn make_func(
    name: &str,
    sig: u32,
    slots: Vec<MirSlot>,
    instrs: Vec<MirInstr>,
    ret_slot: u32,
) -> MirFunction {
    MirFunction {
        owner: owner(),
        name: name.into(),
        sig,
        slots,
        blocks: vec![MirBlock {
            instrs,
            term: Terminator::Return { value: ret_slot },
        }],
        entry: 0,
        source_snapshot: 1,
        spans: Vec::new(),
        env: None,
    }
}

fn run_via_abc(m: &MirModule) -> (ExecOutcome, StrArena) {
    let _checked = verify_mir(m).expect("module must verify");
    let enc = encode_abc(m).expect("encode_abc");
    let dec = decode_abc(&enc.to_flat()).expect("decode_abc");
    let loaded = verify_abc(dec, &owner()).expect("verify_abc");
    let arena = StrArena::new();
    let (out, _trace) = execute_with_arena(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        arena.clone(),
    );
    (out, arena)
}

/// Build `main() -> i32` constructing `[3]int` with `[10, 20, 30]`,
/// reading all 3 elements + `len`, returning `10 + 20 + 30 + 3 == 63`.
fn make_basic_array_module() -> MirModule {
    let mut m = MirModule::new_collections(owner());
    let ty_i32 = m.intern_type(MirType::I32);
    let ty_arr3 = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
    let sig_main = m.intern_type(MirType::Fn(FnSig {
        params: vec![],
        result: ty_i32,
    }));
    let c10 = m.intern_const(MirConst::I32(10));
    let c20 = m.intern_const(MirConst::I32(20));
    let c30 = m.intern_const(MirConst::I32(30));
    let c0 = m.intern_const(MirConst::I32(0));
    let c1 = m.intern_const(MirConst::I32(1));
    let c2 = m.intern_const(MirConst::I32(2));

    let slots = vec![
        slot(ty_i32),  // 0: 10
        slot(ty_i32),  // 1: 20
        slot(ty_i32),  // 2: 30
        slot(ty_arr3), // 3: arr
        slot(ty_i32),  // 4: idx 0
        slot(ty_i32),  // 5: idx 1
        slot(ty_i32),  // 6: idx 2
        slot(ty_i32),  // 7: v0
        slot(ty_i32),  // 8: v1
        slot(ty_i32),  // 9: v2
        slot(ty_i32),  // 10: len
        slot(ty_i32),  // 11: v0 + v1
        slot(ty_i32),  // 12: + v2
        slot(ty_i32),  // 13: + len
    ];
    let instrs = vec![
        MirInstr::Const { dst: 0, value: c10 },
        MirInstr::Const { dst: 1, value: c20 },
        MirInstr::Const { dst: 2, value: c30 },
        MirInstr::ArrayNew {
            dst: 3,
            array_ty: ty_arr3,
            elems: vec![0, 1, 2],
        },
        MirInstr::Const { dst: 4, value: c0 },
        MirInstr::Const { dst: 5, value: c1 },
        MirInstr::Const { dst: 6, value: c2 },
        MirInstr::ListGet { dst: 7, base: 3, index: 4 },
        MirInstr::ListGet { dst: 8, base: 3, index: 5 },
        MirInstr::ListGet { dst: 9, base: 3, index: 6 },
        MirInstr::ListLen { dst: 10, src: 3 },
        MirInstr::Bin { op: BinOp::AddI32, dst: 11, lhs: 7, rhs: 8 },
        MirInstr::Bin { op: BinOp::AddI32, dst: 12, lhs: 11, rhs: 9 },
        MirInstr::Bin { op: BinOp::AddI32, dst: 13, lhs: 12, rhs: 10 },
    ];
    m.funcs.push(make_func("main", sig_main, slots, instrs, 13));
    m
}

#[test]
fn v01_array_new_construct_read_and_release() {
    let m = make_basic_array_module();
    let (out, arena) = run_via_abc(&m);
    assert!(matches!(out, ExecOutcome::Success { value: Value::I32(63), .. }), "got {out:?}");
    assert_eq!(arena.live(), 0, "array buffer must be released on exit");
}

#[test]
fn v02_length_invariant_rejections_and_list_controls() {
    // 1. Element count mismatch: 2 elems for [3]int
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_arr3 = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
        let sig = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let c1 = m.intern_const(MirConst::I32(1));
        let c2 = m.intern_const(MirConst::I32(2));
        m.funcs.push(make_func(
            "main",
            sig,
            vec![slot(ty_i32), slot(ty_i32), slot(ty_arr3)],
            vec![
                MirInstr::Const { dst: 0, value: c1 },
                MirInstr::Const { dst: 1, value: c2 },
                MirInstr::ArrayNew { dst: 2, array_ty: ty_arr3, elems: vec![0, 1] },
            ],
            0,
        ));
        let err = verify_mir(&m).expect_err("2 elems for [3]int must be rejected");
        assert_eq!(err.code(), "mir.array-len");
    }

    // 2. Element type mismatch: bool in [2]int
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_bool = m.intern_type(MirType::Bool);
        let ty_arr2 = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_i32 }));
        let sig = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let c1 = m.intern_const(MirConst::I32(1));
        let cb = m.intern_const(MirConst::Bool(true));
        m.funcs.push(make_func(
            "main",
            sig,
            vec![slot(ty_i32), slot(ty_bool), slot(ty_arr2)],
            vec![
                MirInstr::Const { dst: 0, value: c1 },
                MirInstr::Const { dst: 1, value: cb },
                MirInstr::ArrayNew { dst: 2, array_ty: ty_arr2, elems: vec![0, 1] },
            ],
            0,
        ));
        let err = verify_mir(&m).expect_err("bool in [2]int must be rejected");
        assert_eq!(err.code(), "mir.array-elem");
    }

    // 3. ListNew targeting an Array type
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_arr2 = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_i32 }));
        let sig = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let c0 = m.intern_const(MirConst::I32(0));
        m.funcs.push(make_func(
            "main",
            sig,
            vec![slot(ty_i32), slot(ty_arr2)],
            vec![
                MirInstr::Const { dst: 0, value: c0 },
                MirInstr::ListNew { dst: 1, list_ty: ty_arr2, cap: 2 },
            ],
            0,
        ));
        let err = verify_mir(&m).expect_err("ListNew with Array type must be rejected");
        assert!(err.code().contains("list") || err.code().contains("array"));
    }

    // 4. ListPush / ListInsert / ListRemove / ListCap on Array -> rejected
    for (name, bad_instr) in [
        ("push", MirInstr::ListPush { root: 2, value: 0 }),
        ("insert", MirInstr::ListInsert { root: 2, index: 0, value: 0 }),
        ("remove", MirInstr::ListRemove { dst: 3, root: 2, index: 0 }),
        ("cap", MirInstr::ListCap { dst: 3, src: 2 }),
    ] {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_arr2 = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_i32 }));
        let sig = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let c0 = m.intern_const(MirConst::I32(0));
        let c1 = m.intern_const(MirConst::I32(1));
        m.funcs.push(make_func(
            "main",
            sig,
            vec![slot(ty_i32), slot(ty_i32), slot(ty_arr2), slot(ty_i32)],
            vec![
                MirInstr::Const { dst: 0, value: c0 },
                MirInstr::Const { dst: 1, value: c1 },
                MirInstr::ArrayNew { dst: 2, array_ty: ty_arr2, elems: vec![0, 1] },
                bad_instr,
            ],
            0,
        ));
        let err = verify_mir(&m).expect_err(&format!("{name} on [2]int must be rejected"));
        assert!(
            err.code() == "mir.array-size" || err.code().contains("list"),
            "{name}: unexpected code {}",
            err.code()
        );
    }

    // Control: ListPush on []int passes.
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_list = m.intern_type(MirType::List(ListTypeRef { elem: ty_i32 }));
        let sig = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let c7 = m.intern_const(MirConst::I32(7));
        m.funcs.push(make_func(
            "main",
            sig,
            vec![slot(ty_i32), slot(ty_list)],
            vec![
                MirInstr::Const { dst: 0, value: c7 },
                MirInstr::ListNew { dst: 1, list_ty: ty_list, cap: 1 },
                MirInstr::ListPush { root: 1, value: 0 },
            ],
            0,
        ));
        verify_mir(&m).expect("ListPush on List<int> control must verify");
    }
}

#[test]
fn v03_call_type_identity_and_nested_array() {
    // 1. [2]int passed to [3]int param -> rejected
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_arr2 = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_i32 }));
        let ty_arr3 = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
        let sig_main = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let sig_take3 = m.intern_type(MirType::Fn(FnSig { params: vec![ty_arr3], result: ty_i32 }));
        let c1 = m.intern_const(MirConst::I32(1));
        let c2 = m.intern_const(MirConst::I32(2));
        m.funcs.push(make_func(
            "main",
            sig_main,
            vec![slot(ty_i32), slot(ty_i32), slot(ty_arr2), slot(ty_i32)],
            vec![
                MirInstr::Const { dst: 0, value: c1 },
                MirInstr::Const { dst: 1, value: c2 },
                MirInstr::ArrayNew { dst: 2, array_ty: ty_arr2, elems: vec![0, 1] },
                MirInstr::Call { dst: 3, callee: CalleeRef::Func(1), args: vec![2] },
            ],
            3,
        ));
        m.funcs.push(make_func(
            "take3",
            sig_take3,
            vec![param_slot(ty_arr3), slot(ty_i32)],
            vec![MirInstr::ListLen { dst: 1, src: 0 }],
            1,
        ));
        assert!(verify_mir(&m).is_err(), "[2]int -> [3]int must be rejected");
    }

    // 2. []int passed to [3]int param -> rejected
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_list = m.intern_type(MirType::List(ListTypeRef { elem: ty_i32 }));
        let ty_arr3 = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
        let sig_main = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let sig_take3 = m.intern_type(MirType::Fn(FnSig { params: vec![ty_arr3], result: ty_i32 }));
        m.funcs.push(make_func(
            "main",
            sig_main,
            vec![slot(ty_list), slot(ty_i32)],
            vec![
                MirInstr::ListNew { dst: 0, list_ty: ty_list, cap: 3 },
                MirInstr::Call { dst: 1, callee: CalleeRef::Func(1), args: vec![0] },
            ],
            1,
        ));
        m.funcs.push(make_func(
            "take3",
            sig_take3,
            vec![param_slot(ty_arr3), slot(ty_i32)],
            vec![MirInstr::ListLen { dst: 1, src: 0 }],
            1,
        ));
        assert!(verify_mir(&m).is_err(), "[]int -> [3]int must be rejected");
    }

    // 3. [3]int passed to [3]int param -> passes and executes
    {
        let mut m = MirModule::new_collections(owner());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_arr3 = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
        let sig_main = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let sig_take3 = m.intern_type(MirType::Fn(FnSig { params: vec![ty_arr3], result: ty_i32 }));
        let c1 = m.intern_const(MirConst::I32(1));
        let c2 = m.intern_const(MirConst::I32(2));
        let c3 = m.intern_const(MirConst::I32(3));
        m.funcs.push(make_func(
            "main",
            sig_main,
            vec![slot(ty_i32), slot(ty_i32), slot(ty_i32), slot(ty_arr3), slot(ty_i32)],
            vec![
                MirInstr::Const { dst: 0, value: c1 },
                MirInstr::Const { dst: 1, value: c2 },
                MirInstr::Const { dst: 2, value: c3 },
                MirInstr::ArrayNew { dst: 3, array_ty: ty_arr3, elems: vec![0, 1, 2] },
                MirInstr::Call { dst: 4, callee: CalleeRef::Func(1), args: vec![3] },
            ],
            4,
        ));
        m.funcs.push(make_func(
            "take3",
            sig_take3,
            vec![param_slot(ty_arr3), slot(ty_i32)],
            vec![MirInstr::ListLen { dst: 1, src: 0 }],
            1,
        ));
        let (out, arena) = run_via_abc(&m);
        assert!(matches!(out, ExecOutcome::Success { value: Value::I32(3), .. }), "got {out:?}");
        assert_eq!(arena.live(), 0);
    }

    // 4. Nested [2][3]int: construct from two row temps, replace row 1, read back, arena live == 0
    {
        let mut m = MirModule::new_collections(owner());
        m.capabilities.push("av.aggregates/1".into());
        let ty_i32 = m.intern_type(MirType::I32);
        let ty_row = m.intern_type(MirType::Array(ArrayTypeRef { len: 3, elem: ty_i32 }));
        let ty_row_place = m.intern_type(MirType::Place(ListTypeRef { elem: ty_row }));
        let ty_mat = m.intern_type(MirType::Array(ArrayTypeRef { len: 2, elem: ty_row }));
        let sig_main = m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
        let cs: Vec<u32> = (0..10).map(|n| m.intern_const(MirConst::I32(n))).collect();
        let temp = |ty| MirSlot { kind: SlotKind::Temp, ty, name: None };
        let slots = vec![
            slot(ty_i32), slot(ty_i32), slot(ty_i32), slot(ty_row), // 0..3
            slot(ty_i32), slot(ty_i32), slot(ty_i32), slot(ty_row), // 4..7
            slot(ty_mat),                                           // 8
            slot(ty_i32), slot(ty_i32), slot(ty_i32), slot(ty_row), // 9..12
            slot(ty_i32), slot(ty_i32), slot(ty_i32),               // 13..15: idx 0, 1, 2
            slot(ty_row_place), slot(ty_row_place),                 // 16..17: row places
            temp(ty_row), temp(ty_row),                             // 18..19: row copies (Temp)
            slot(ty_i32), slot(ty_i32), slot(ty_i32),               // 20..22: v00, v12, sum
        ];
        let instrs = vec![
            MirInstr::Const { dst: 0, value: cs[1] },
            MirInstr::Const { dst: 1, value: cs[2] },
            MirInstr::Const { dst: 2, value: cs[3] },
            MirInstr::ArrayNew { dst: 3, array_ty: ty_row, elems: vec![0, 1, 2] },
            MirInstr::Const { dst: 4, value: cs[4] },
            MirInstr::Const { dst: 5, value: cs[5] },
            MirInstr::Const { dst: 6, value: cs[6] },
            MirInstr::ArrayNew { dst: 7, array_ty: ty_row, elems: vec![4, 5, 6] },
            MirInstr::ArrayNew { dst: 8, array_ty: ty_mat, elems: vec![3, 7] },
            MirInstr::Const { dst: 9, value: cs[7] },
            MirInstr::Const { dst: 10, value: cs[8] },
            MirInstr::Const { dst: 11, value: cs[9] },
            MirInstr::ArrayNew { dst: 12, array_ty: ty_row, elems: vec![9, 10, 11] },
            MirInstr::Const { dst: 13, value: cs[0] },
            MirInstr::Const { dst: 14, value: cs[1] },
            MirInstr::Const { dst: 15, value: cs[2] },
            MirInstr::ListSet { root: 8, index: 14, value: 12 },
            MirInstr::ListPlace { dst: 16, base: 8, index: 13 },
            MirInstr::PlaceGet { dst: 18, src: 16 },
            MirInstr::ListPlace { dst: 17, base: 8, index: 14 },
            MirInstr::PlaceGet { dst: 19, src: 17 },
            MirInstr::ListGet { dst: 20, base: 18, index: 13 }, // 1
            MirInstr::ListGet { dst: 21, base: 19, index: 15 }, // 9
            MirInstr::Bin { op: BinOp::AddI32, dst: 22, lhs: 20, rhs: 21 }, // 10
        ];
        m.funcs.push(make_func("main", sig_main, slots, instrs, 22));
        let (out, arena) = run_via_abc(&m);
        assert!(matches!(out, ExecOutcome::Success { value: Value::I32(10), .. }), "got {out:?}");
        assert_eq!(arena.live(), 0, "all nested array buffers must be released");
    }
}

#[test]
fn v04_abc_arrays_generation_roundtrip_and_compat() {
    // 1. Array module encodes at ABC_ARRAYS_VERSION (6) and round-trips cleanly.
    let m = make_basic_array_module();
    let enc = encode_abc(&m).expect("encode array module");
    assert_eq!(enc.version, ABC_ARRAYS_VERSION);
    let flat = enc.to_flat();
    let dec = decode_abc(&flat).expect("decode array module");
    assert_eq!(dec.module.types, m.types);

    // 2. Downgrading the header version to old ABC_COLLECTIONS_VERSION (3)
    //    must reject TY_ARRAY / OP_ARRAY_NEW.
    let mut old_header = flat.clone();
    old_header[4..6].copy_from_slice(&ABC_COLLECTIONS_VERSION.to_le_bytes());
    assert!(
        decode_abc(&old_header).is_err(),
        "TY_ARRAY / OP_ARRAY_NEW must be rejected under collections v3"
    );

    // 3. Non-array module stays at ABC_COLLECTIONS_VERSION (3), never bumped to v6.
    let mut list_m = MirModule::new_collections(owner());
    let ty_i32 = list_m.intern_type(MirType::I32);
    let ty_list = list_m.intern_type(MirType::List(ListTypeRef { elem: ty_i32 }));
    let sig_main = list_m.intern_type(MirType::Fn(FnSig { params: vec![], result: ty_i32 }));
    let c42 = list_m.intern_const(MirConst::I32(42));
    list_m.funcs.push(make_func(
        "main",
        sig_main,
        vec![slot(ty_i32), slot(ty_list)],
        vec![
            MirInstr::Const { dst: 0, value: c42 },
            MirInstr::ListNew { dst: 1, list_ty: ty_list, cap: 0 },
        ],
        0,
    ));
    let list_enc = encode_abc(&list_m).expect("encode list module");
    assert_eq!(list_enc.version, ABC_COLLECTIONS_VERSION);
    let list_dec = decode_abc(&list_enc.to_flat()).expect("decode list module");
    assert_eq!(list_dec.module.types, list_m.types);
}
