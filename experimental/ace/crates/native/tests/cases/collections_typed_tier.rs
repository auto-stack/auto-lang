//! V-03 container clone starts at untrusted typed MIR, not invented source syntax.
#[path = "../common/mod.rs"]
mod common;
use ace_av_core::mir::*;

fn fixture(clone_variant: bool) -> MirModule {
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.into(),
        module: "collections889".into(),
    };
    let mut m = MirModule::new_collections(owner.clone());
    m.types = vec![
        MirType::I32,
        MirType::Bool,
        MirType::Str,
        MirType::Record(RecordTypeRef {
            owner_module: owner.module.clone(),
            name: "Item".into(),
            fields: vec![
                MirFieldDef {
                    name: "name".into(),
                    ty: 2,
                },
                MirFieldDef {
                    name: "code".into(),
                    ty: 0,
                },
            ],
        }),
        MirType::Variant(VariantTypeRef {
            owner_module: owner.module.clone(),
            name: "Token".into(),
            arms: vec![
                VariantArm {
                    name: "Data".into(),
                    payload: Some(3),
                },
                VariantArm {
                    name: "End".into(),
                    payload: None,
                },
            ],
        }),
        MirType::List(ListTypeRef { elem: 4 }),
        MirType::Fn(FnSig {
            params: vec![],
            result: 0,
        }),
        MirType::StrView,
    ];
    m.consts = vec![
        MirConst::Str("中".as_bytes().into()),
        MirConst::I32(41),
        MirConst::I32(0),
    ];
    let slot_types = [
        2, 0, 3, 4, 5, 5, 0, 4, 1, 3, 2, 7, 0, 0, 0, 0, 0, 4, 1, 3, 2, 7, 0, 0, 0, 0, 4,
    ];
    let slots = slot_types
        .iter()
        .map(|ty| MirSlot {
            ty: *ty,
            kind: SlotKind::Temp,
            name: None,
        })
        .collect();
    use MirInstr::*;
    let mut first = vec![
        Const { dst: 0, value: 0 },
        Const { dst: 1, value: 1 },
        Aggregate {
            dst: 2,
            record_ty: 3,
            operands: vec![0, 1],
        },
        VariantPack {
            dst: 3,
            variant_ty: 4,
            disc: 0,
            payload: Some(2),
        },
    ];
    if clone_variant {
        first.push(Clone { dst: 26, src: 3 });
    }
    first.extend([
        ListNew {
            dst: 4,
            list_ty: 5,
            cap: 1,
        },
        ListPush {
            root: 4,
            value: if clone_variant { 26 } else { 3 },
        },
    ]);
    if clone_variant {
        first.push(Drop { slot: 3 });
    }
    first.extend([
        Clone { dst: 5, src: 4 },
        Const { dst: 6, value: 2 },
        ListRemove {
            dst: 7,
            root: 5,
            index: 6,
        },
        VariantGuard {
            dst: 8,
            src: 7,
            disc: 0,
        },
    ]);
    let second = vec![
        VariantProject {
            dst: 9,
            root: 7,
            disc: 0,
        },
        FieldGet {
            dst: 10,
            base: 9,
            path: vec![0],
        },
        View { dst: 11, src: 10 },
        StrLen { dst: 12, view: 11 },
        BorrowEnd { token: 11 },
        FieldGet {
            dst: 13,
            base: 9,
            path: vec![1],
        },
        Bin {
            op: BinOp::AddI32,
            dst: 14,
            lhs: 12,
            rhs: 13,
        },
        Drop { slot: 9 },
        Drop { slot: 10 },
        ListRemove {
            dst: 17,
            root: 4,
            index: 6,
        },
        VariantGuard {
            dst: 18,
            src: 17,
            disc: 0,
        },
    ];
    let last = vec![
        VariantProject {
            dst: 19,
            root: 17,
            disc: 0,
        },
        FieldGet {
            dst: 20,
            base: 19,
            path: vec![0],
        },
        View { dst: 21, src: 20 },
        StrLen { dst: 22, view: 21 },
        BorrowEnd { token: 21 },
        FieldGet {
            dst: 23,
            base: 19,
            path: vec![1],
        },
        Bin {
            op: BinOp::AddI32,
            dst: 24,
            lhs: 22,
            rhs: 23,
        },
        Bin {
            op: BinOp::AddI32,
            dst: 25,
            lhs: 14,
            rhs: 24,
        },
        Drop { slot: 19 },
        Drop { slot: 20 },
    ];
    m.funcs.push(MirFunction {
        owner,
        name: "d_main".into(),
        sig: 6,
        slots,
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
        blocks: vec![
            MirBlock {
                instrs: first,
                term: Terminator::Branch {
                    cond: 8,
                    then: 1,
                    else_: 2,
                },
            },
            MirBlock {
                instrs: second,
                term: Terminator::Branch {
                    cond: 18,
                    then: 3,
                    else_: 2,
                },
            },
            MirBlock {
                instrs: vec![Const { dst: 16, value: 2 }],
                term: Terminator::Return { value: 16 },
            },
            MirBlock {
                instrs: last,
                term: Terminator::Return { value: 25 },
            },
        ],
    });
    m
}

#[test]
fn typed_list_and_variant_clone_preserve_independent_owned_payloads() {
    for (root_variant, text_allocs) in [(false, 2), (true, 3)] {
        let m = fixture(root_variant);
        // The builder itself is not trusted; this is the same verifier used by codegen.
        ace_av_core::verify_mir(&m).unwrap();
        let run = common::collections::run_module(
            &m,
            if root_variant {
                "typed-variant-list-clone"
            } else {
                "typed-list-clone"
            },
            None,
        );
        assert_eq!(
            run.exit_code,
            Some(84),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        common::collections::assert_balanced(&run);
        let text = String::from_utf8_lossy(&run.stderr);
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with("CLONE id="))
                .count(),
            text_allocs - 1
        );
        assert!(
            text.contains(&format!("allocs={text_allocs} frees={text_allocs} live=0")),
            "{text}"
        );
    }
}

#[test]
fn typed_wrong_list_element_rejected_before_object_production() {
    let mut m = fixture(false);
    m.is_unit = true;
    ace_native::collections_lower::admit_unit(&m).expect("unchanged unit is a valid control");
    m.types[5] = MirType::List(ListTypeRef { elem: 0 });
    let error = ace_native::collections_lower::emit_unit_coff(&m).unwrap_err();
    assert!(
        matches!(error, ace_native::MnError::Admit("mir", _)),
        "{error}"
    );
    assert!(error.message().contains("mir.list-type"), "{error}");
}

fn clone_mutation_fixture() -> MirModule {
    use MirInstr::*;
    let mut m = fixture(false);
    let f = &mut m.funcs[0];
    f.slots.push(MirSlot {
        ty: 4,
        kind: SlotKind::Temp,
        name: None,
    }); //27, replacement End
    f.slots.push(MirSlot {
        ty: 1,
        kind: SlotKind::Temp,
        name: None,
    }); //28, switched guard
    let remove = f.blocks[0]
        .instrs
        .iter()
        .position(|i| matches!(i, ListRemove { dst: 7, .. }))
        .unwrap();
    f.blocks[0].instrs.splice(
        remove..remove,
        [
            VariantPack {
                dst: 27,
                variant_ty: 4,
                disc: 1,
                payload: None,
            },
            ListSet {
                root: 5,
                index: 6,
                value: 27,
            },
        ],
    );
    for i in &mut f.blocks[0].instrs {
        if let VariantGuard { dst: 8, disc, .. } = i {
            *disc = 1;
        }
    }
    f.blocks[0].term = Terminator::Branch {
        cond: 8,
        then: 4,
        else_: 2,
    };
    f.blocks[1].instrs[0] = VariantProject {
        dst: 9,
        root: 26,
        disc: 0,
    };
    f.blocks.push(MirBlock {
        instrs: vec![
            Clone { dst: 26, src: 7 },
            Const { dst: 0, value: 0 },
            Aggregate {
                dst: 2,
                record_ty: 3,
                operands: vec![0, 1],
            },
            VariantSwitch {
                root: 26,
                disc: 0,
                payload: Some(2),
            },
            VariantGuard {
                dst: 28,
                src: 26,
                disc: 0,
            },
        ],
        term: Terminator::Branch {
            cond: 28,
            then: 1,
            else_: 2,
        },
    });
    m
}

#[test]
fn typed_clone_list_set_and_variant_switch_leave_original_owned_payload_alive() {
    let m = clone_mutation_fixture();
    ace_av_core::verify_mir(&m).unwrap();
    let run = common::collections::run_module(&m, "typed-independent-set-switch", None);
    assert_eq!(
        run.exit_code,
        Some(84),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    common::collections::assert_balanced(&run);
    let text = String::from_utf8_lossy(&run.stderr);
    assert!(text.contains("allocs=3 frees=3 live=0"), "{text}");
    assert_eq!(
        text.lines().filter(|l| l.starts_with("CLONE id=")).count(),
        1,
        "{text}"
    );
}

#[test]
fn typed_double_payload_projection_and_read_after_move_reject_before_codegen() {
    let mut m = clone_mutation_fixture();
    ace_av_core::verify_mir(&m).unwrap();
    m.is_unit = true;
    m.funcs[0].blocks[1].instrs.insert(
        1,
        MirInstr::VariantProject {
            dst: 9,
            root: 26,
            disc: 0,
        },
    );
    let error = ace_native::collections_lower::emit_unit_coff(&m).unwrap_err();
    assert!(
        matches!(error, ace_native::MnError::Admit("mir", _))
            && error.message().contains("payload-moved"),
        "{error}"
    );
    let mut m = fixture(false);
    m.is_unit = true;
    let after_move = m.funcs[0].blocks[0]
        .instrs
        .iter()
        .position(|i| matches!(i, MirInstr::ListPush { .. }))
        .unwrap()
        + 1;
    m.funcs[0].blocks[0]
        .instrs
        .insert(after_move, MirInstr::Clone { dst: 26, src: 3 });
    let error = ace_native::collections_lower::emit_unit_coff(&m).unwrap_err();
    assert!(
        matches!(error, ace_native::MnError::Admit("mir", _))
            && error.message().contains("use-after-move"),
        "{error}"
    );
}

#[test]
fn typed_container_signatures_and_places_native_abi_boundary() {
    fn unit(value: MirType, parameter: bool, result_value: bool) -> MirModule {
        let mut m = MirModule::new_collections(OwnerScope {
            schema: ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.into(),
            module: "admit".into(),
        });
        m.is_unit = true;
        m.types = vec![
            MirType::I32,
            MirType::Bool,
            value,
            MirType::Fn(FnSig {
                params: if parameter { vec![2] } else { vec![] },
                result: if result_value { 2 } else { 0 },
            }),
        ];
        m.consts = vec![MirConst::I32(42)];
        let (slots, instrs, ret) = if result_value {
            (
                vec![MirSlot {
                    ty: 2,
                    kind: SlotKind::Temp,
                    name: None,
                }],
                vec![MirInstr::ListNew {
                    dst: 0,
                    list_ty: 2,
                    cap: 0,
                }],
                0,
            )
        } else if parameter {
            (
                vec![
                    MirSlot {
                        ty: 2,
                        kind: SlotKind::Param,
                        name: None,
                    },
                    MirSlot {
                        ty: 0,
                        kind: SlotKind::Temp,
                        name: None,
                    },
                ],
                vec![MirInstr::Const { dst: 1, value: 0 }],
                1,
            )
        } else {
            (
                vec![MirSlot {
                    ty: 0,
                    kind: SlotKind::Temp,
                    name: None,
                }],
                vec![MirInstr::Const { dst: 0, value: 0 }],
                0,
            )
        };
        m.funcs = vec![MirFunction {
            owner: m.owner.clone(),
            source_snapshot: 0,
            env: None,
            name: "d_main".into(),
            sig: 3,
            slots,
            blocks: vec![MirBlock {
                instrs,
                term: Terminator::Return { value: ret },
            }],
            entry: 0,
            spans: vec![],
        }];
        m
    }
    let legal = unit(MirType::List(ListTypeRef { elem: 0 }), false, false);
    ace_native::collections_lower::admit_unit(&legal).unwrap();
    // PLAN-946: container params and results now CROSS the native ABI on
    // the I64 handle carrier (the reviewed 946 contract — View-mode source
    // params keep the caller's ownership; the 889 corpus never carried
    // container signatures, so the old blanket rejection is superseded).
    for m in [
        unit(MirType::List(ListTypeRef { elem: 0 }), true, false),
        unit(
            MirType::Variant(VariantTypeRef {
                owner_module: "admit".into(),
                name: "Token".into(),
                arms: vec![VariantArm {
                    name: "End".into(),
                    payload: None,
                }],
            }),
            true,
            false,
        ),
        unit(MirType::List(ListTypeRef { elem: 0 }), false, true),
    ] {
        ace_av_core::verify_mir(&m).unwrap();
        ace_native::collections_lower::emit_unit_coff(&m)
            .unwrap_or_else(|e| panic!("container signature must emit on the handle carrier: {e}"));
    }
    let mut place = legal;
    place.types.push(MirType::Place(ListTypeRef { elem: 0 }));
    ace_av_core::verify_mir(&place).unwrap();
    // PLAN-923: a Copy-element place is now part of the typed native
    // surface (source ABI stays unchanged — source still cannot mint a
    // place); non-Copy element places are named-rejected by the admission
    // whitelist (collections_place_tier).
    ace_native::collections_lower::emit_unit_coff(&place).unwrap();
}

// ---------------------------------------------------------------------------
// PLAN-1069 / archived 1038 D04 ARITH-01..04: the i32 checked lane on a real
// PE (the extraction must keep values and trap codes -30/-31 exactly).
// ---------------------------------------------------------------------------

fn arith_module(op: BinOp, lhs: i32, rhs: i32) -> MirModule {
    use MirInstr::*;
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.into(),
        module: "arith1069".into(),
    };
    let mut m = MirModule::new_collections(owner.clone());
    m.types = vec![
        MirType::I32,
        MirType::Fn(FnSig {
            params: vec![],
            result: 0,
        }),
    ];
    m.consts = vec![MirConst::I32(lhs), MirConst::I32(rhs)];
    let slots = (0..3)
        .map(|_| MirSlot {
            ty: 0,
            kind: SlotKind::Temp,
            name: None,
        })
        .collect();
    m.funcs.push(MirFunction {
        owner,
        name: "main".into(),
        sig: 1,
        slots,
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
        blocks: vec![MirBlock {
            instrs: vec![
                Const { dst: 0, value: 0 },
                Const { dst: 1, value: 1 },
                Bin {
                    op,
                    dst: 2,
                    lhs: 0,
                    rhs: 1,
                },
            ],
            term: Terminator::Return { value: 2 },
        }],
    });
    m
}

fn arith_trap_code(stderr: &[u8]) -> Option<i64> {
    String::from_utf8_lossy(stderr)
        .lines()
        .find_map(|line| line.strip_prefix("MN-COLL-TRAP code=")?.parse::<i64>().ok())
}

#[test]
fn i32_checked_arithmetic_keeps_values_and_trap_codes() {
    let normal = common::collections::run_module(
        &arith_module(BinOp::DivI32, 84, 2),
        "arith-1069-div",
        None,
    );
    assert_eq!(
        normal.exit_code,
        Some(42),
        "{}",
        String::from_utf8_lossy(&normal.stderr)
    );

    let div_zero = common::collections::run_module(
        &arith_module(BinOp::DivI32, 10, 0),
        "arith-1069-div0",
        None,
    );
    assert_eq!(
        div_zero.exit_code,
        Some(70),
        "{}",
        String::from_utf8_lossy(&div_zero.stderr)
    );
    assert_eq!(arith_trap_code(&div_zero.stderr), Some(31));

    let min_rem = common::collections::run_module(
        &arith_module(BinOp::RemI32, i32::MIN, -1),
        "arith-1069-minrem",
        None,
    );
    assert_eq!(
        min_rem.exit_code,
        Some(70),
        "{}",
        String::from_utf8_lossy(&min_rem.stderr)
    );
    assert_eq!(arith_trap_code(&min_rem.stderr), Some(30));

    let overflow = common::collections::run_module(
        &arith_module(BinOp::AddI32, i32::MAX, 1),
        "arith-1069-overflow",
        None,
    );
    assert_eq!(
        overflow.exit_code,
        Some(70),
        "{}",
        String::from_utf8_lossy(&overflow.stderr)
    );
    assert_eq!(arith_trap_code(&overflow.stderr), Some(30));
}

#[test]
fn u64_checked_arithmetic_matches_av_and_native() {
    use ace_av_core::contract::TrapKind;
    use ace_av_core::{ExecOutcome, Value};
    use NumOp::{Add, Div, Eq, Mul, Rem, Sub};

    let max = u64::MAX;
    let root = std::env::temp_dir().canonicalize().expect("test output root");
    for (tag, op, lhs, rhs, expected, trap) in [
        ("add", Add, max - 1, 1, max, None),
        ("sub", Sub, max, max - 42, 42, None),
        ("mul", Mul, max / 3, 3, max, None),
        ("div", Div, max, 2, max / 2, None),
        ("rem", Rem, max, 64, 63, None),
        ("add-overflow", Add, max, 1, 0, Some(TrapKind::IntOverflow)),
        ("sub-underflow", Sub, 0, 1, 0, Some(TrapKind::IntOverflow)),
        ("mul-overflow", Mul, max, 2, 0, Some(TrapKind::IntOverflow)),
        ("div-zero", Div, max, 0, 0, Some(TrapKind::DivByZero)),
        ("rem-zero", Rem, max, 0, 0, Some(TrapKind::DivByZero)),
    ] {
        let wide = |op| BinOp::Num {
            op,
            ty: NumTy::U64,
        };
        let mut m = arith_module(wide(op), 0, 0);
        let operand_ty = m.intern_type(MirType::U64);
        let bool_ty = m.intern_type(MirType::Bool);
        let entry_sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: bool_ty,
        }));
        m.consts = vec![
            MirConst::U64(lhs),
            MirConst::U64(rhs),
            MirConst::U64(expected),
        ];
        let entry = &mut m.funcs[0];
        entry.sig = entry_sig;
        entry.slots.iter_mut().for_each(|slot| slot.ty = operand_ty);
        for ty in [operand_ty, bool_ty] {
            entry.slots.push(MirSlot {
                ty,
                kind: SlotKind::Temp,
                name: None,
            });
        }
        let block = &mut entry.blocks[0];
        block.instrs.extend([
            MirInstr::Const { dst: 3, value: 2 },
            MirInstr::Bin {
                op: wide(Eq),
                dst: 4,
                lhs: 2,
                rhs: 3,
            },
        ]);
        block.term = Terminator::Return { value: 4 };

        let bytes = ace_av_core::encode_abc(&m).expect("u64 ABC encoding");
        let decoded = ace_av_core::decode_abc(&bytes.to_flat()).expect("u64 ABC decoding");
        let checked = ace_av_core::verify_abc(decoded, &m.owner).expect("u64 ABC verification");
        let (av, _) = ace_av_core::execute(&checked, &Default::default(), &Default::default());
        match trap {
            None => assert!(
                matches!(
                    av,
                    ExecOutcome::Success {
                        value: Value::Bool(true),
                        ..
                    }
                ),
                "{tag}: {av:?}"
            ),
            Some(expected) => assert!(
                matches!(av, ExecOutcome::Trap { kind, .. } if kind == expected),
                "{tag}: {av:?}"
            ),
        }

        let units = ace_av::cache::split_units(&m).expect("split u64 native unit");
        let [unit] = units.as_slice() else {
            panic!("u64 arithmetic fixture has one function");
        };
        let object = ace_native::collections_lower::emit_unit_coff(unit).expect("emit u64 COFF");
        let symbol = ace_native::symbols::function_symbol(&m.owner, "main");
        let wrapper = ace_native::collections_lower::emit_wrapper_coff(&symbol, &Default::default())
            .expect("emit startup COFF");
        let out = root.join(format!("ace-u64-{tag}-{}", std::process::id()));
        std::fs::create_dir(&out).expect("create this invocation's test directory");
        let pe = ace_native::link_driver::link_and_run(
            &[ace_native::link_driver::ObjectInput {
                name: object.symbol,
                bytes: object.bytes,
            }],
            &wrapper,
            "ac_start",
            &out,
            common::collections::libraries(),
            ace_native::collections_lower::ABI,
        )
        .expect("link and execute u64 PE");
        std::fs::remove_dir_all(&out).expect("remove u64 test work directory");
        if let Some(kind) = trap {
            let code = if kind == TrapKind::DivByZero { 31 } else { 30 };
            assert_eq!(pe.exit_code, Some(70), "{tag}");
            assert_eq!(arith_trap_code(&pe.stderr), Some(code), "{tag}");
        } else {
            assert_eq!(pe.exit_code, Some(1), "{tag}");
        }
    }
}
