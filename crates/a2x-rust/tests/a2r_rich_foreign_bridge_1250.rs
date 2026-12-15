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

    std::fs::write(dir.join("a2x_runtime.rs"), record_text_runtime_source_with(&[], false)).unwrap();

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
    let run = Command::new(&exe).current_dir(&dir).output().expect("run exe");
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
