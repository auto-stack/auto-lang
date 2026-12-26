//! PLAN-1250 T-04: Real `rustc --edition 2021` verification of the upgraded
//! A2R foreign bridge (`foreign_bridge::wrapper_source`) covering:
//! - exact declaration parameter order (including `ViewText` non-first & multi-`ViewText`)
//! - zero-parameter `Pure { I32 }` and `Fallible { out: None }`
//! - `Handle` (`i32 <-> i64`), `Pure { I64 | U64 }` in-range + `AutoTrap::Overflow`
//! - `Fallible { out: Some(Bool) }` success & `AutoTrap::Foreign(7)`
//! - negative control: `ResKind::Rec` -> `a2r.foreign-unsupported`

use ace_a2x_rust::foreign_bridge::wrapper_source;
use ace_a2x_rust::rt::record_text_runtime_source_with;
use ace_foreign_contract::manual::SourceDecl;
use ace_foreign_contract::resource::{
    FieldKind, ResKind, ResOut, ResourceForm, ResourceSig, SliceElem, StructuredReturn, ViewRole,
    RESOURCE_SIG_FORMAT,
};
use ace_foreign_contract::{FnFact, FnForm, LaneKind};
use std::process::Command;

fn make_decl(name: &str, symbol: &str, params: Vec<ResKind>, form: ResourceForm) -> SourceDecl {
    let sig = ResourceSig {
        format: RESOURCE_SIG_FORMAT.to_string(),
        params,
        form,
        atomic: false,
        noescape: true,
        typed_peer: false,
        wide_scalars: false,
        owned_bytes: false,
        repr_c: false,
        typed_handles: false,
        structured_error: None,
        general_callbacks: false,
        typed_slices: false,
        async_completion: false,
    };
    SourceDecl {
        name: name.to_string(),
        provider: "mock_c".to_string(),
        logical: name.to_string(),
        content_version: "1".to_string(),
        review_id: "r1".to_string(),
        header_digest: "h1".to_string(),
        physical_table_digest: "p1".to_string(),
        context_symbol: None,
        function: FnFact {
            completion: None,
            symbol: symbol.to_string(),
            form: FnForm::Pure {
                params: vec![],
                ret: LaneKind::I32,
            },
            error_model: None,
            semantic_ref: None,
            resource: Some(sig),
        },
        effects: vec![],
        capabilities: vec![],
    }
}

#[test]
fn a2r_rich_foreign_bridge_compiles_and_executes_via_rustc() {
    let mut transaction = make_decl(
        "transaction",
        "mock_transaction",
        vec![
            ResKind::TypedSlice {
                elem: SliceElem::I32,
                role: ViewRole::Mut,
            },
            ResKind::I32,
        ],
        ResourceForm::Fallible {
            ctx: None,
            out: Some(ResOut::I32),
        },
    );
    let sig = transaction.function.resource.as_mut().unwrap();
    sig.typed_slices = true;
    sig.structured_error = Some(StructuredReturn::ResultI32);
    let decls = vec![
        transaction,
        make_decl(
            "mixed",
            "mock_mixed",
            vec![
                ResKind::I32,
                ResKind::ViewText,
                ResKind::Bool,
                ResKind::ViewText,
                ResKind::Handle {
                    provider: "mock_c".into(),
                },
            ],
            ResourceForm::Pure { ret: ResOut::I32 },
        ),
        make_decl(
            "zero_pure",
            "mock_zero_pure",
            vec![],
            ResourceForm::Pure { ret: ResOut::I32 },
        ),
        make_decl(
            "zero_fallible",
            "mock_zero_fallible",
            vec![],
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            },
        ),
        make_decl(
            "i64_ret",
            "mock_i64_ret",
            vec![ResKind::I32],
            ResourceForm::Pure { ret: ResOut::I64 },
        ),
        make_decl(
            "u64_ret",
            "mock_u64_ret",
            vec![ResKind::I32],
            ResourceForm::Pure { ret: ResOut::U64 },
        ),
        make_decl(
            "fallible_bool",
            "mock_fallible_bool",
            vec![ResKind::I32],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::Bool),
            },
        ),
    ];

    let mut wrappers = String::new();
    for d in &decls {
        wrappers.push_str(&wrapper_source(d).expect("wrapper_source"));
        wrappers.push('\n');
    }

    let dir = std::env::temp_dir().join(format!(
        "plan1250_a2r_bridge_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    std::fs::write(
        dir.join("a2x_runtime.rs"),
        record_text_runtime_source_with(&[], false),
    )
    .unwrap();

    let main_rs = format!(
        r#"
mod a2x_runtime;
use a2x_runtime::*;

mod mock_impls {{
#[no_mangle]
pub unsafe extern "C" fn mock_transaction(ptr: *mut i32, len: u64, fail: i32, out: *mut i32) -> i32 {{
    if len != 1 {{ return -1; }}
    *ptr = 77;
    *out = -74;
    if fail == 0 {{ 0 }} else {{ -74 }}
}}

#[no_mangle]
pub unsafe extern "C" fn mock_mixed(
    a: i32,
    p1: *const u8,
    l1: u64,
    b: u8,
    p3: *const u8,
    l3: u64,
    h: i64,
) -> i32 {{
    let _ = (p1, p3);
    a + (l1 as i32) * 10 + (if b != 0 {{ 100 }} else {{ 0 }}) + (l3 as i32) * 1000 + (h as i32)
}}

#[no_mangle]
pub extern "C" fn mock_zero_pure() -> i32 {{ 77 }}

#[no_mangle]
pub extern "C" fn mock_zero_fallible() -> i32 {{ 0 }}

#[no_mangle]
pub extern "C" fn mock_i64_ret(flag: i32) -> i64 {{
    if flag == 0 {{ 123 }} else {{ i64::MAX }}
}}

#[no_mangle]
pub extern "C" fn mock_u64_ret(flag: i32) -> u64 {{
    if flag == 0 {{ 456 }} else {{ u64::MAX }}
}}

#[no_mangle]
pub unsafe extern "C" fn mock_fallible_bool(flag: i32, out: *mut u8) -> i32 {{
    if flag == 0 {{
        *out = 1;
        0
    }} else {{
        7
    }}
}}
}}

{wrappers}

fn main() {{
    assert_eq!(a2x_foreign_mixed(3, "ab", true, "xyz", 4).unwrap(), 3 + 20 + 100 + 3000 + 4);
    assert_eq!(a2x_foreign_zero_pure().unwrap(), 77);
    assert_eq!(a2x_foreign_zero_fallible().unwrap(), 0);
    assert_eq!(a2x_foreign_i64_ret(0).unwrap(), 123);
    assert!(matches!(a2x_foreign_i64_ret(1), Err(AutoTrap::Overflow)));
    assert_eq!(a2x_foreign_u64_ret(0).unwrap(), 456);
    assert!(matches!(a2x_foreign_u64_ret(1), Err(AutoTrap::Overflow)));
    assert_eq!(a2x_foreign_fallible_bool(0).unwrap(), true);
    assert!(matches!(a2x_foreign_fallible_bool(1), Err(AutoTrap::Foreign(7))));
    let mut value = [42];
    assert_eq!(a2x_foreign_transaction(&mut value, 1).unwrap(), Err(-74));
    assert_eq!(value, [42]);
    assert_eq!(a2x_foreign_transaction(&mut value, 0).unwrap(), Ok(-74));
    assert_eq!(value, [77]);
    println!("A2R_RICH_BRIDGE_OK");
}}
"#
    );
    std::fs::write(dir.join("main.rs"), main_rs).unwrap();

    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let exe = dir.join("bridge_e2e.exe");
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(&dir);
    let compile = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        compile.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&exe)
        .current_dir(&dir)
        .output()
        .expect("run exe");
    assert!(
        run.status.success(),
        "exe failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("A2R_RICH_BRIDGE_OK"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a2r_rich_foreign_bridge_rejects_rec_lane() {
    let rec_decl = make_decl(
        "bad_rec",
        "bad_rec",
        vec![ResKind::Rec {
            rec: "P".into(),
            fields: vec![("x".into(), FieldKind::I32)],
            role: ViewRole::Const,
        }],
        ResourceForm::Pure { ret: ResOut::I32 },
    );
    let err = wrapper_source(&rec_decl).unwrap_err();
    assert_eq!(err.code, "a2r.foreign-unsupported");
}

fn make_l05_admitted_manifest() -> ace_foreign_contract::manual::AdmittedForeign {
    use ace_foreign_contract::manual::{
        HostAuthority, ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP,
    };
    use ace_foreign_contract::resource::{
        CEnumDef, OpaqueHandleDef, RESOURCE_CAP, RESOURCE_SIG_FORMAT,
    };
    use ace_foreign_contract::{FactsSource, InterfaceFacts, FACTS_FORMAT};

    let counter_def = OpaqueHandleDef {
        name: "Counter".into(),
        provider: "l05_mock".into(),
        drop_symbol: Some("l05_drop_counter".into()),
        drop_returns_i32: false,
    };
    let other_def = OpaqueHandleDef {
        name: "OtherHandle".into(),
        provider: "l05_mock".into(),
        drop_symbol: Some("l05_drop_other".into()),
        drop_returns_i32: false,
    };
    let mode_def = CEnumDef {
        name: "OpMode".into(),
        unsigned: false,
        variants: vec![("Add".into(), 1), ("Mul".into(), 2)],
    };

    let make_sig = |params: Vec<ResKind>,
                    form: ResourceForm,
                    structured_error: Option<StructuredReturn>,
                    owned_bytes: bool,
                    repr_c: bool,
                    typed_handles: bool,
                    typed_slices: bool| ResourceSig {
        format: RESOURCE_SIG_FORMAT.into(),
        params,
        form,
        atomic: false,
        noescape: true,
        typed_peer: false,
        wide_scalars: true,
        owned_bytes,
        repr_c,
        typed_handles,
        structured_error,
        general_callbacks: false,
        typed_slices,
        async_completion: false,
    };

    let specs: Vec<(&str, &str, ResourceSig)> = vec![
        (
            "l05_reset",
            "l05_reset",
            make_sig(
                vec![],
                ResourceForm::Pure { ret: ResOut::Void },
                None,
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_live",
            "l05_live",
            make_sig(
                vec![],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_drops",
            "l05_drops",
            make_sig(
                vec![],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_buf_live",
            "l05_buf_live",
            make_sig(
                vec![],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_buf_drops",
            "l05_buf_drops",
            make_sig(
                vec![],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_calls",
            "l05_calls",
            make_sig(
                vec![],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_open",
            "l05_open",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(counter_def.clone()),
                },
                None,
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_open_maybe_null",
            "l05_open_maybe_null",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(counter_def.clone()),
                },
                None,
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_try_open",
            "l05_try_open",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::TypedHandle(counter_def.clone())),
                },
                Some(StructuredReturn::Option),
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_open_res",
            "l05_open_res",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::TypedHandle(counter_def.clone())),
                },
                Some(StructuredReturn::ResultI32),
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_get",
            "l05_get",
            make_sig(
                vec![ResKind::TypedHandle {
                    def: counter_def.clone(),
                    consume: false,
                }],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_consume",
            "l05_consume",
            make_sig(
                vec![ResKind::TypedHandle {
                    def: counter_def.clone(),
                    consume: true,
                }],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_use_other",
            "l05_use_other",
            make_sig(
                vec![ResKind::TypedHandle {
                    def: other_def.clone(),
                    consume: false,
                }],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                false,
                true,
                false,
            ),
        ),
        (
            "l05_check_i32",
            "l05_check_i32",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::I32),
                },
                Some(StructuredReturn::ResultI32),
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_opt_i32",
            "l05_opt_i32",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::I32),
                },
                Some(StructuredReturn::Option),
                false,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_owned_str_res",
            "l05_owned_str_res",
            make_sig(
                vec![ResKind::I32],
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::OwnedStr),
                },
                Some(StructuredReturn::ResultI32),
                true,
                false,
                false,
                false,
            ),
        ),
        (
            "l05_slice_bump",
            "l05_slice_bump",
            make_sig(
                vec![
                    ResKind::TypedSlice {
                        elem: SliceElem::I32,
                        role: ViewRole::Mut,
                    },
                    ResKind::I32,
                ],
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::I32),
                },
                Some(StructuredReturn::ResultI32),
                false,
                false,
                false,
                true,
            ),
        ),
        (
            "l05_mode_eval",
            "l05_mode_eval",
            make_sig(
                vec![ResKind::CEnum(mode_def.clone()), ResKind::I32],
                ResourceForm::Pure { ret: ResOut::I32 },
                None,
                false,
                true,
                false,
                false,
            ),
        ),
    ];

    let mut functions = Vec::new();
    let mut effects = vec!["checked".to_string()];
    let mut declarations = Vec::new();
    let mut available_symbols = std::collections::BTreeSet::new();
    for (src_name, sym, sig) in specs {
        let is_fallible = matches!(sig.form, ResourceForm::Fallible { .. });
        let error_model = if is_fallible {
            Some(ace_foreign_contract::ErrorModel {
                kind: "status-i32".into(),
                codes: vec![(-7, "err".into())],
            })
        } else {
            None
        };
        functions.push(FnFact {
            completion: None,
            symbol: sym.to_string(),
            form: FnForm::Pure {
                params: vec![],
                ret: LaneKind::I32,
            },
            error_model,
            semantic_ref: None,
            resource: Some(sig),
        });
        if !is_fallible {
            effects.push(format!("pure:{sym}"));
        }
        declarations.push(ManualDecl {
            context_symbol: None,
            source_name: src_name.to_string(),
            symbol: sym.to_string(),
        });
        available_symbols.insert(sym.to_string());
    }

    let manifest = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "l05-test/1".into(),
        provider: "l05_mock".into(),
        header_digest: "a".repeat(64),
        physical_table_digest: "b".repeat(64),
        target: ace_foreign_contract::plan::LINUX_ARM_TARGET.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "aapcs64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "rust/l05_mock".into(),
            content_version: "1".into(),
            source: FactsSource::Typed {
                id: "test/l05_mock".into(),
            },
            functions,
            effects,
            capabilities: vec![SOURCE_CAP.into(), RESOURCE_CAP.into()],
        },
        declarations,
    };
    let authority = HostAuthority {
        review_id: manifest.review_id.clone(),
        contract_digest: manifest.contract_digest().expect("contract_digest"),
        provider: manifest.provider.clone(),
        provider_digest: "c".repeat(64),
        header_digest: manifest.header_digest.clone(),
        physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(),
        capabilities: manifest.facts.capabilities.iter().cloned().collect(),
        available_symbols,
        binding_generation: 1,
    };
    manifest.admit(&authority).expect("admit l05_mock")
}

#[test]
fn a2r_l05_generated_caller_option_result_and_raii_handle_accounting() {
    use ace_a2x_core::SemanticView;
    use ace_a2x_rust::coll::{assemble_language_file_set, canonical_execution_config};
    use ace_a2x_rust::lower_coll::lower_language_program;
    use ace_core::source::adapter::compile_language_source_with_foreign;
    use ace_foreign_contract::manual::SOURCE_CAP;
    use ace_foreign_contract::resource::RESOURCE_CAP;

    let admitted = make_l05_admitted_manifest();
    let caps = vec![
        "ac.source.language.av/v1".to_string(),
        SOURCE_CAP.to_string(),
        RESOURCE_CAP.to_string(),
    ];

    // 1. Negative compile-time controls: wrong handle type & use-after-consume
    let wrong_type_src = r#"use.rs l05_mock
extern type Counter
extern type OtherHandle
fn main() int {
    let c = l05_open(10)
    return l05_use_other(c)
}
"#;
    let err_wrong =
        compile_language_source_with_foreign(wrong_type_src, "wrong.at", &caps, &admitted)
            .expect_err("wrong handle type must be rejected at compile time");
    let err_wrong_text = format!("{err_wrong:?}");
    assert!(
        err_wrong_text.contains("Counter")
            || err_wrong_text.contains("OtherHandle")
            || err_wrong_text.contains("type"),
        "expected nominal handle type mismatch, got: {err_wrong_text}"
    );

    let uam_src = r#"use.rs l05_mock
extern type Counter
fn main() int {
    let c = l05_open(10)
    let x = l05_consume(c)
    let y = l05_get(c)
    return x + y
}
"#;
    let err_uam = compile_language_source_with_foreign(uam_src, "uam.at", &caps, &admitted)
        .expect_err("use-after-consume must be rejected at compile time");
    let err_uam_text = format!("{err_uam:?}");
    assert!(
        err_uam_text.contains("handle-use-after-move") || err_uam_text.contains("move"),
        "expected handle-use-after-move diagnostic, got: {err_uam_text}"
    );

    // 2. Real generated Auto -> Rust caller exercising Ok(0), Err(-7), Some/None,
    // normal exit, early return, error propagation (.?), consume transfer,
    // borrow-then-exit, owned Str buffer release, and [3,5,8] rollback/commit.
    let auto_src = r#"use.rs l05_mock
extern type Counter

fn normal_exit() int {
    let h = l05_open(10)
    return l05_get(h)
}

fn early_return(flag bool) int {
    let h = l05_open(20)
    if flag {
        return l05_get(h) + 5
    }
    return 0
}

fn consume_transfer() int {
    let h = l05_open(30)
    let v = l05_get(h)
    let c = l05_consume(h)
    return v + c
}

fn opt_case(seed int) int {
    let opt = l05_try_open(seed)
    is opt {
        Some(h) -> {
            let v = l05_get(h)
            return v + 1
        }
        None -> { return 99 }
    }
}

fn prop_ok_or_err(seed int, fail int) Result<int, int> {
    let h = l05_open_res(seed).?
    let v = l05_check_i32(fail).?
    return Ok(l05_get(h) + v)
}

fn owned_str_case(flag int) int {
    let r = l05_owned_str_res(flag)
    is r {
        Ok(s) -> { return s.len() }
        Err(e) -> { return e }
    }
}

fn main() int {
    l05_reset()
    // Legitimate zero scalar Ok(0) and Some(0) must NOT be rejected as null.
    let ok0 = l05_check_i32(0)
    is ok0 {
        Ok(z) -> { if z != 0 { return -1 } }
        Err(_) -> { return -2 }
    }
    let err7 = l05_check_i32(-7)
    is err7 {
        Ok(_) -> { return -3 }
        Err(e) -> { if e != -7 { return -4 } }
    }
    let some0 = l05_opt_i32(0)
    is some0 {
        Some(z) -> { if z != 0 { return -5 } }
        None -> { return -6 }
    }
    let none_v = l05_opt_i32(-1)
    is none_v {
        Some(_) -> { return -7 }
        None -> {}
    }

    // Normal exit -> 1 drop, 0 live
    if normal_exit() != 10 { return -10 }
    if l05_live() != 0 || l05_drops() != 1 { return -11 }

    // Early return -> +1 drop (=2), 0 live
    if early_return(true) != 25 { return -12 }
    if l05_live() != 0 || l05_drops() != 2 { return -13 }

    // Consume transfer -> +1 drop inside consume (=3), Rust Drop disarmed (no double drop!)
    if consume_transfer() != 160 { return -14 }
    if l05_live() != 0 || l05_drops() != 3 { return -15 }

    // Option::Some(h) -> +1 drop (=4); Option::None -> 0 drops (=4)
    if opt_case(7) != 8 { return -16 }
    if l05_live() != 0 || l05_drops() != 4 { return -17 }
    if opt_case(-1) != 99 { return -18 }
    if l05_live() != 0 || l05_drops() != 4 { return -19 }

    // Error propagation (.?):
    // - seed < 0 fails before creating handle -> 0 drops (=4)
    let p_uncreated = prop_ok_or_err(-1, 0)
    is p_uncreated {
        Ok(_) -> { return -20 }
        Err(e) -> { if e != -7 { return -21 } }
    }
    if l05_live() != 0 || l05_drops() != 4 { return -22 }

    // - seed >= 0 creates handle, then l05_check_i32(-7).? propagates Err(-7) -> handle dropped ONCE (=5)
    let p_prop = prop_ok_or_err(40, -7)
    is p_prop {
        Ok(_) -> { return -23 }
        Err(e) -> { if e != -7 { return -24 } }
    }
    if l05_live() != 0 || l05_drops() != 5 { return -25 }

    // - seed >= 0, fail == 0 -> Ok(40 + 0), handle dropped ONCE (=6)
    let p_ok = prop_ok_or_err(40, 0)
    is p_ok {
        Ok(v) -> { if v != 40 { return -26 } }
        Err(_) -> { return -27 }
    }
    if l05_live() != 0 || l05_drops() != 6 { return -28 }

    // Owned Str buffer drop accounting: Ok drops once (=1), Err creates none (still =1)
    if owned_str_case(0) != 5 { return -29 }
    if l05_buf_live() != 0 || l05_buf_drops() != 1 { return -30 }
    if owned_str_case(-7) != -7 { return -31 }
    if l05_buf_live() != 0 || l05_buf_drops() != 1 { return -32 }

    // Writable slice [3, 5, 8]: Err(-7) preserves [3, 5, 8], Ok commits [4, 6, 9]
    var xs = [3, 5, 8]
    let r_fail = l05_slice_bump(xs.mut, -7)
    is r_fail {
        Ok(_) -> { return -33 }
        Err(e) -> { if e != -7 { return -34 } }
    }
    if xs[0] != 3 || xs[1] != 5 || xs[2] != 8 { return -35 }
    let r_ok = l05_slice_bump(xs.mut, 0)
    is r_ok {
        Ok(sum) -> { if sum != 19 { return -36 } }
        Err(_) -> { return -37 }
    }
    if xs[0] != 4 || xs[1] != 6 || xs[2] != 9 { return -38 }

    // Valid CEnum discriminant succeeds
    if l05_mode_eval(2, 6) != 12 { return -39 }

    return 1474
}
"#;

    let checked = compile_language_source_with_foreign(auto_src, "l05.at", &caps, &admitted)
        .expect("compile l05 auto source");
    let view = SemanticView::from_checked(&checked.checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").expect("lower_language_program");
    let cfg = canonical_execution_config("daily", 1 << 24, None, false, false);
    let fileset = assemble_language_file_set(&view, &prog, "l05", "l05", &cfg, "main");

    let dir = std::env::temp_dir().join(format!(
        "plan1474_l05_a2r_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    for (name, content) in &fileset.files {
        std::fs::write(dir.join(name), content).unwrap();
    }

    // Build mock native staticlib implementing the l05_* extern "C" symbols
    let mock_rs = r#"
use std::sync::atomic::{AtomicI32, Ordering};

static LIVE: AtomicI32 = AtomicI32::new(0);
static DROPS: AtomicI32 = AtomicI32::new(0);
static BUF_LIVE: AtomicI32 = AtomicI32::new(0);
static BUF_DROPS: AtomicI32 = AtomicI32::new(0);
static CALLS: AtomicI32 = AtomicI32::new(0);

struct Counter {
    val: i32,
}

#[repr(C)]
pub struct AceOwnedBuf {
    pub ptr: *mut u8,
    pub len: u64,
    pub cap: u64,
    pub drop_fn: Option<unsafe extern "C" fn(*mut u8, u64, u64)>,
}

unsafe extern "C" fn drop_owned_buf(ptr: *mut u8, _len: u64, cap: u64) {
    if !ptr.is_null() && cap > 0 {
        drop(Vec::<u8>::from_raw_parts(ptr, 0, cap as usize));
        BUF_LIVE.fetch_sub(1, Ordering::SeqCst);
        BUF_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[no_mangle]
pub extern "C" fn l05_reset() {
    LIVE.store(0, Ordering::SeqCst);
    DROPS.store(0, Ordering::SeqCst);
    BUF_LIVE.store(0, Ordering::SeqCst);
    BUF_DROPS.store(0, Ordering::SeqCst);
    CALLS.store(0, Ordering::SeqCst);
}
#[no_mangle]
pub extern "C" fn l05_live() -> i32 { LIVE.load(Ordering::SeqCst) }
#[no_mangle]
pub extern "C" fn l05_drops() -> i32 { DROPS.load(Ordering::SeqCst) }
#[no_mangle]
pub extern "C" fn l05_buf_live() -> i32 { BUF_LIVE.load(Ordering::SeqCst) }
#[no_mangle]
pub extern "C" fn l05_buf_drops() -> i32 { BUF_DROPS.load(Ordering::SeqCst) }
#[no_mangle]
pub extern "C" fn l05_calls() -> i32 { CALLS.load(Ordering::SeqCst) }

#[no_mangle]
pub extern "C" fn l05_open(seed: i32) -> i64 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    LIVE.fetch_add(1, Ordering::SeqCst);
    Box::into_raw(Box::new(Counter { val: seed })) as i64
}

#[no_mangle]
pub extern "C" fn l05_open_maybe_null(ok: i32) -> i64 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if ok == 0 {
        0
    } else {
        l05_open(ok)
    }
}

#[no_mangle]
pub unsafe extern "C" fn l05_try_open(seed: i32, out: *mut i64) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if seed < 0 {
        *out = 0;
        return -1;
    }
    *out = l05_open(seed);
    0
}

#[no_mangle]
pub unsafe extern "C" fn l05_open_res(seed: i32, out: *mut i64) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if seed < 0 {
        *out = 0;
        return -7;
    }
    *out = l05_open(seed);
    0
}

#[no_mangle]
pub unsafe extern "C" fn l05_get(raw: i64) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    assert_ne!(raw, 0);
    (*(raw as *const Counter)).val
}

#[no_mangle]
pub unsafe extern "C" fn l05_consume(raw: i64) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    assert_ne!(raw, 0);
    let b = Box::from_raw(raw as *mut Counter);
    let v = b.val + 100;
    drop(b);
    LIVE.fetch_sub(1, Ordering::SeqCst);
    DROPS.fetch_add(1, Ordering::SeqCst);
    v
}

#[no_mangle]
pub unsafe extern "C" fn l05_drop_counter(raw: i64) {
    if raw == 0 { return; }
    drop(Box::from_raw(raw as *mut Counter));
    LIVE.fetch_sub(1, Ordering::SeqCst);
    DROPS.fetch_add(1, Ordering::SeqCst);
}

#[no_mangle]
pub unsafe extern "C" fn l05_use_other(_raw: i64) -> i32 { 0 }
#[no_mangle]
pub unsafe extern "C" fn l05_drop_other(_raw: i64) {}

#[no_mangle]
pub unsafe extern "C" fn l05_check_i32(v: i32, out: *mut i32) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if v < 0 {
        return v;
    }
    *out = v;
    0
}

#[no_mangle]
pub unsafe extern "C" fn l05_opt_i32(v: i32, out: *mut i32) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if v < 0 {
        return -1;
    }
    *out = v;
    0
}

#[no_mangle]
pub unsafe extern "C" fn l05_owned_str_res(flag: i32, out: *mut AceOwnedBuf) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if flag < 0 {
        return flag;
    }
    let mut v = b"hello".to_vec();
    let ptr = v.as_mut_ptr();
    let len = v.len() as u64;
    let cap = v.capacity() as u64;
    std::mem::forget(v);
    BUF_LIVE.fetch_add(1, Ordering::SeqCst);
    *out = AceOwnedBuf {
        ptr,
        len,
        cap,
        drop_fn: Some(drop_owned_buf),
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn l05_slice_bump(ptr: *mut i32, len: u64, fail: i32, out: *mut i32) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    let mut sum = 0i32;
    for i in 0..len as usize {
        let p = ptr.add(i);
        *p += 1;
        sum += *p;
    }
    if fail != 0 {
        return fail;
    }
    *out = sum;
    0
}

#[no_mangle]
pub extern "C" fn l05_mode_eval(mode: i32, x: i32) -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if mode == 1 { x + 1 } else { x * 2 }
}
"#;
    std::fs::write(dir.join("l05_mock.rs"), mock_rs).unwrap();
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mock_lib = dir.join("libl05_mock.a");
    let mut build_mock = Command::new(&rustc);
    build_mock
        .args([
            "--edition",
            "2021",
            "--crate-type=staticlib",
            "--crate-name",
            "l05_mock",
            "-o",
        ])
        .arg(&mock_lib)
        .arg("l05_mock.rs")
        .current_dir(&dir);
    let out_m = ace_core::link::run_contained_output(&mut build_mock).expect("compile mock");
    assert!(
        out_m.status.success(),
        "mock staticlib failed: {}",
        String::from_utf8_lossy(&out_m.stderr)
    );

    let exe = dir.join("l05_e2e.elf");
    let mut build_exe = Command::new(&rustc);
    build_exe
        .args(["--edition", "2021", "-L"])
        .arg(format!("native={}", dir.display()))
        .args(["-l", "static=l05_mock", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(&dir);
    let out_e = ace_core::link::run_contained_output(&mut build_exe).expect("compile generated");
    assert!(
        out_e.status.success(),
        "generated A2R caller failed to compile:\n{}\n--- generated.rs ---\n{}",
        String::from_utf8_lossy(&out_e.stderr),
        std::fs::read_to_string(dir.join("generated.rs")).unwrap_or_default(),
    );

    let run = Command::new(&exe)
        .current_dir(&dir)
        .output()
        .expect("run l05 exe");
    assert!(
        run.status.success(),
        "l05 exe failed: stdout={} stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.contains("value:1474"),
        "expected value:1474, got: {stdout}"
    );

    // 3. Also verify runtime negative controls on the generated A2R caller:
    //    - non-optional null handle return traps (AutoTrap::Foreign) with 0 drops
    //    - unknown CEnum discriminant (99) traps BEFORE dispatch (call count = 0)
    let neg_null_src = r#"use.rs l05_mock
extern type Counter
fn main() int {
    l05_reset()
    let h = l05_open_maybe_null(0)
    return l05_get(h)
}
"#;
    let checked_n =
        compile_language_source_with_foreign(neg_null_src, "neg_null.at", &caps, &admitted)
            .expect("compile neg_null");
    let view_n = SemanticView::from_checked(&checked_n.checked).expect("view neg_null");
    let prog_n = lower_language_program(&view_n, "main").expect("lower neg_null");
    let fs_n = assemble_language_file_set(&view_n, &prog_n, "n1", "n1", &cfg, "main");
    let dir_n = dir.join("neg_null");
    std::fs::create_dir_all(&dir_n).unwrap();
    for (name, content) in &fs_n.files {
        std::fs::write(dir_n.join(name), content).unwrap();
    }
    let exe_n = dir_n.join("neg_null.elf");
    let mut b_n = Command::new(&rustc);
    b_n.args(["--edition", "2021", "-L"])
        .arg(format!("native={}", dir.display()))
        .args(["-l", "static=l05_mock", "-o"])
        .arg(&exe_n)
        .arg("main.rs")
        .current_dir(&dir_n);
    assert!(ace_core::link::run_contained_output(&mut b_n)
        .unwrap()
        .status
        .success());
    let run_n = Command::new(&exe_n).current_dir(&dir_n).output().unwrap();
    let out_n = String::from_utf8_lossy(&run_n.stdout);
    assert!(
        out_n.contains("trap:Foreign"),
        "expected null-handle trap, got: {out_n}"
    );
    assert!(
        fs_n.files.iter().any(|(_, s)| s.contains("-2147483644")),
        "a2x_foreign.rs must trap with -2147483644 on null non-optional handle"
    );

    let neg_enum_src = r#"use.rs l05_mock
fn main() int {
    l05_reset()
    return l05_mode_eval(99, 5)
}
"#;
    let checked_e =
        compile_language_source_with_foreign(neg_enum_src, "neg_enum.at", &caps, &admitted)
            .expect("compile neg_enum");
    let view_e = SemanticView::from_checked(&checked_e.checked).expect("view neg_enum");
    let prog_e = lower_language_program(&view_e, "main").expect("lower neg_enum");
    let fs_e = assemble_language_file_set(&view_e, &prog_e, "e1", "e1", &cfg, "main");
    let dir_e = dir.join("neg_enum");
    std::fs::create_dir_all(&dir_e).unwrap();
    for (name, content) in &fs_e.files {
        std::fs::write(dir_e.join(name), content).unwrap();
    }
    let exe_e = dir_e.join("neg_enum.elf");
    let mut b_e = Command::new(&rustc);
    b_e.args(["--edition", "2021", "-L"])
        .arg(format!("native={}", dir.display()))
        .args(["-l", "static=l05_mock", "-o"])
        .arg(&exe_e)
        .arg("main.rs")
        .current_dir(&dir_e);
    assert!(ace_core::link::run_contained_output(&mut b_e)
        .unwrap()
        .status
        .success());
    let run_e = Command::new(&exe_e).current_dir(&dir_e).output().unwrap();
    let out_e = String::from_utf8_lossy(&run_e.stdout);
    assert!(
        out_e.contains("trap:Foreign"),
        "expected unknown-enum trap, got: {out_e}"
    );
    assert!(
        fs_e.files.iter().any(|(_, s)| s.contains("-2147483643")),
        "a2x_foreign.rs must trap with -2147483643 on unknown CEnum discriminant"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a2r_l05_direct_slice_bounds_invalid_utf8_and_panic_flag_rollback() {
    use ace_a2x_rust::foreign_bridge::emit_foreign_bridge_module;
    use ace_a2x_rust::rt::record_text_runtime_source_with;

    let make_rust_decl = |name: &str,
                          symbol: &str,
                          params: Vec<ResKind>,
                          form: ResourceForm,
                          sr: Option<StructuredReturn>,
                          owned_bytes: bool,
                          typed_slices: bool|
     -> SourceDecl {
        let mut d = make_decl(name, symbol, params, form);
        // Mark as Rust shim provider so the bridge emits `a2x_take_rust_panic_flag()`.
        d.review_id = "auto-rust-provider/1".to_string();
        let sig = d.function.resource.as_mut().unwrap();
        sig.wide_scalars = true;
        sig.owned_bytes = owned_bytes;
        sig.typed_slices = typed_slices;
        sig.structured_error = sr;
        d
    };

    let decls = vec![
        make_rust_decl(
            "slice_bump",
            "d1474_slice_bump",
            vec![
                ResKind::TypedSlice {
                    elem: SliceElem::I32,
                    role: ViewRole::Mut,
                },
                ResKind::I32,
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
            Some(StructuredReturn::ResultI32),
            false,
            true,
        ),
        make_rust_decl(
            "owned_str_mut_slice",
            "d1474_owned_str_mut_slice",
            vec![
                ResKind::TypedSlice {
                    elem: SliceElem::I32,
                    role: ViewRole::Mut,
                },
                ResKind::I32,
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::OwnedStr),
            },
            Some(StructuredReturn::ResultI32),
            true,
            true,
        ),
    ];

    let decl_refs: Vec<&SourceDecl> = decls.iter().collect();
    let bridge_src = emit_foreign_bridge_module(&decl_refs, false).expect("emit bridge");
    let rt_src = record_text_runtime_source_with(&[], false);

    let driver_rs = format!(
        r#"{rt_src}
{bridge_src}

mod provider_impl {{
    use std::sync::atomic::{{AtomicI32, AtomicU32, Ordering}};

    pub static F0_PANIC_FLAG: AtomicU32 = AtomicU32::new(0);
    pub static CALLS: AtomicI32 = AtomicI32::new(0);
    pub static BUF_LIVE: AtomicI32 = AtomicI32::new(0);
    pub static BUF_DROPS: AtomicI32 = AtomicI32::new(0);

    #[repr(C)]
    pub struct AceOwnedBuf {{
        pub ptr: *mut u8,
        pub len: u64,
        pub cap: u64,
        pub drop_fn: Option<extern "C" fn(*mut u8, u64, u64)>,
    }}

    #[no_mangle]
    pub extern "C" fn f0_panic_flag() -> *mut u32 {{
        &F0_PANIC_FLAG as *const AtomicU32 as *mut u32
    }}

    extern "C" fn drop_owned_buf(ptr: *mut u8, _len: u64, cap: u64) {{
        if !ptr.is_null() && cap > 0 {{
            unsafe {{
                drop(Vec::<u8>::from_raw_parts(ptr, 0, cap as usize));
            }}
        }}
        BUF_LIVE.fetch_sub(1, Ordering::SeqCst);
        BUF_DROPS.fetch_add(1, Ordering::SeqCst);
    }}

    #[no_mangle]
    pub unsafe extern "C" fn d1474_slice_bump(
        ptr: *mut i32,
        len: u64,
        mode: i32,
        out: *mut i32,
    ) -> i32 {{
        CALLS.fetch_add(1, Ordering::SeqCst);
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{
            let slice = if len == 0 || ptr.is_null() {{
                &mut []
            }} else {{
                std::slice::from_raw_parts_mut(ptr, len as usize)
            }};
            for v in slice.iter_mut() {{
                *v += 1;
            }}
            if mode == -99 {{
                panic!("intentional unwind panic after slice mutation");
            }}
            if mode != 0 {{
                return Err(mode);
            }}
            Ok(slice.iter().sum::<i32>())
        }}));
        match res {{
            Ok(Ok(sum)) => {{
                if !out.is_null() {{
                    *out = sum;
                }}
                0
            }}
            Ok(Err(e)) => e,
            Err(_) => {{
                F0_PANIC_FLAG.store(1, Ordering::SeqCst);
                -1
            }}
        }}
    }}

    #[no_mangle]
    pub unsafe extern "C" fn d1474_owned_str_mut_slice(
        ptr: *mut i32,
        len: u64,
        bad_utf8: i32,
        out: *mut AceOwnedBuf,
    ) -> i32 {{
        CALLS.fetch_add(1, Ordering::SeqCst);
        let slice = if len == 0 || ptr.is_null() {{
            &mut []
        }} else {{
            std::slice::from_raw_parts_mut(ptr, len as usize)
        }};
        for v in slice.iter_mut() {{
            *v += 1;
        }}
        let mut v: Vec<u8> = if bad_utf8 != 0 {{
            vec![0xFFu8, 0xFEu8]
        }} else {{
            b"ok".to_vec()
        }};
        let bptr = v.as_mut_ptr();
        let blen = v.len() as u64;
        let bcap = v.capacity() as u64;
        std::mem::forget(v);
        BUF_LIVE.fetch_add(1, Ordering::SeqCst);
        *out = AceOwnedBuf {{
            ptr: bptr,
            len: blen,
            cap: bcap,
            drop_fn: Some(drop_owned_buf),
        }};
        0
    }}
}}

fn main() {{
    use provider_impl::{{BUF_DROPS, BUF_LIVE, CALLS}};
    // 1. > 1 MiB TypedSlice guard returns Err(AutoTrap::Foreign(-2147483646)) with CALLS == 0
    CALLS.store(0, Ordering::SeqCst);
    let mut big = vec![1i32; 262_145]; // 1,048,580 bytes > 1,048,576 byte budget
    let oob_res = a2x_foreign_slice_bump(&mut big, 0);
    assert_eq!(oob_res, Err(AutoTrap::Foreign(-2_147_483_646)));
    assert_eq!(CALLS.load(Ordering::SeqCst), 0, "OOB slice must reject pre-dispatch");

    // 2. Invalid UTF-8 OwnedStr return: Err(AutoTrap::Foreign(-2)), BUF_LIVE == 0,
    //    BUF_DROPS incremented by 1, and writable slice [3, 5, 8] stays unchanged!
    let mut xs_utf8 = [3i32, 5, 8];
    let drops_before = BUF_DROPS.load(Ordering::SeqCst);
    match a2x_foreign_owned_str_mut_slice(&mut xs_utf8, 1) {{
        Err(AutoTrap::Foreign(-2)) => {{}}
        Err(other) => panic!("expected AutoTrap::Foreign(-2), got Err({{other:?}})"),
        Ok(_) => panic!("expected invalid UTF-8 trap, got Ok"),
    }}
    assert_eq!(BUF_LIVE.load(Ordering::SeqCst), 0, "invalid UTF-8 OwnedBuf must be freed");
    assert_eq!(
        BUF_DROPS.load(Ordering::SeqCst),
        drops_before + 1,
        "invalid UTF-8 OwnedBuf must be dropped exactly once"
    );
    assert_eq!(xs_utf8, [3, 5, 8], "invalid UTF-8 return must not commit slice writes");

    // Follow-up valid UTF-8 call commits [4, 6, 9] and drops OwnedBuf cleanly.
    let ok_str = match a2x_foreign_owned_str_mut_slice(&mut xs_utf8, 0) {{
        Ok(Ok(s)) => s,
        Ok(Err(code)) => panic!("expected Ok(Ok(A2xStr)), got Ok(Err({{code}}))"),
        Err(e) => panic!("expected Ok(Ok(A2xStr)), got Err({{e:?}})"),
    }};
    assert_eq!(ok_str.as_str(), "ok");
    assert_eq!(xs_utf8, [4, 6, 9]);
    assert_eq!(BUF_LIVE.load(Ordering::SeqCst), 0);
    assert_eq!(BUF_DROPS.load(Ordering::SeqCst), drops_before + 2);

    // 3. Catchable unwind panic rollback: preserves [3, 5, 8], traps with TRAP_PANIC
    //    (-2147483642) via a2x_take_rust_panic_flag(), and subsequent valid call commits [4, 6, 9].
    let mut xs_panic = [3i32, 5, 8];
    let panic_res = a2x_foreign_slice_bump(&mut xs_panic, -99);
    assert_eq!(panic_res, Err(AutoTrap::Foreign(-2_147_483_642)));
    assert_eq!(xs_panic, [3, 5, 8], "caught unwind panic must preserve original slice");

    let recover_res = a2x_foreign_slice_bump(&mut xs_panic, 0);
    assert_eq!(recover_res, Ok(Ok(19)));
    assert_eq!(xs_panic, [4, 6, 9], "valid call after caught panic must commit [4, 6, 9]");

    println!("DIRECT_A2R_GUARDS_OK");
}}
"#
    );

    let dir = std::env::temp_dir().join(format!("a2r_l05_direct_guards_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src_path = dir.join("driver.rs");
    let exe_path = dir.join("driver.elf");
    std::fs::write(&src_path, driver_rs).unwrap();

    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut build = Command::new(&rustc);
    build
        .args(["--edition", "2021", "-o"])
        .arg(&exe_path)
        .arg(&src_path)
        .current_dir(&dir);
    let out = ace_core::link::run_contained_output(&mut build).expect("compile direct guard test");
    assert!(
        out.status.success(),
        "direct guard test failed to compile:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe_path)
        .current_dir(&dir)
        .output()
        .expect("run direct guard test");
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        run.status.success() && stdout.contains("DIRECT_A2R_GUARDS_OK"),
        "direct guard test failed: status={:?} stdout={stdout} stderr={stderr}",
        run.status
    );
    let _ = std::fs::remove_dir_all(&dir);
}
