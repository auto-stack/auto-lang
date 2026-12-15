//! Tests for compiler/language fixes supporting PLAN-002 (`HarnessError`):
//! - Span-insensitive TypeRef equality in spec conformance (`dynamic`, record types)
//! - `#[readonly]` field attribute (readable/constructible, rejects field assignment on `var`, allows non-readonly `var` field mutation)
//! - `pub spec` + super-spec inheritance + cross-module `pub use` re-exports in `auto-packages`
//! - `dynamic` handle identity (`Rc::ptr_eq`) and 2-level error chain property reading

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, lower_language_program};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_source_query::modules::packages::compile_package_product_auto;
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

fn try_compile_multi_module(modules: &[(&str, &str)]) -> Result<String, String> {
    let inputs: Vec<PackageModuleInput> = modules
        .iter()
        .map(|(id, src)| PackageModuleInput {
            package: "auto".into(),
            id: (*id).into(),
            version: "0.1.0".into(),
            source: (*src).into(),
            provider: None,
        })
        .collect();
    let caps = [LANG_CAP.to_string(), PACKAGES_CAPABILITY.to_string()];
    let mut product =
        compile_package_product_auto(&inputs, "auto::main", &caps, FrontBudget::WORK_OWNED_64MIB)
            .map_err(|errs| {
                errs.into_iter()
                    .map(|e| format!("{}:{}:{}", e.module, e.diagnostic.code, e.diagnostic.message))
                    .collect::<Vec<_>>()
                    .join("\n")
            })?;
    let plan = ace_core::verify::ModuleGlobalsPlan {
        init_order: product.bound.init_order.clone(),
        init_fns: product
            .bound
            .module_init_order
            .iter()
            .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
            .collect(),
        facts: product
            .bound
            .globals
            .iter()
            .map(|(sym, decl)| ace_core::verify::GlobalFact {
                symbol: sym.clone(),
                name: decl.name.clone(),
                mutable: decl.mutable,
            })
            .collect(),
    };
    product.compiled.checked.set_module_globals(plan);
    let view = SemanticView::from_checked(&product.compiled.checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").map_err(|e| format!("lower: {e:?}"))?;
    let cfg = canonical_execution_config("dsh002", 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "hash", "sha", &cfg, "main");

    let dir = std::env::temp_dir().join(format!("dsh_002_gap_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in &fs.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let exe = dir.join(if cfg!(windows) { "prog.exe" } else { "prog" });
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(dir.join("main.rs"))
        .current_dir(&dir);
    let build = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        build.status.success(),
        "rustc failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).current_dir(&dir).output().expect("run exe");
    assert!(
        run.status.success(),
        "exe failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout).to_string();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(stdout)
}

#[test]
fn dsh_002_readonly_field_allows_read_and_mut_sibling_but_rejects_write() {
    let ok_src = r#"
pub type Item {
    #[readonly]
    pub code Str
    pub message Str
}

fn main() int {
    var it = Item { code: "E_INIT", message: "hello" }
    it.message = "updated"
    print(it.code + "|" + it.message)
    return 0
}
"#;
    let out = try_compile_multi_module(&[("main", ok_src)]).expect("mutable non-readonly field compiles");
    assert!(out.contains("E_INIT|updated"), "unexpected output:\n{out}");

    let err_src = r#"
pub type Item {
    #[readonly]
    pub code Str
    pub message Str
}

fn main() int {
    var it = Item { code: "E_INIT", message: "hello" }
    it.code = "E_MUTATED"
    return 0
}
"#;
    let err = try_compile_multi_module(&[("main", err_src)])
        .expect_err("writing #[readonly] field must be rejected");
    assert!(
        err.contains("source.immutable-field"),
        "expected source.immutable-field, got: {err}"
    );
}

#[test]
fn dsh_002_cross_module_pub_spec_super_spec_reexport_and_chain() {
    let error_src = r#"
pub spec ErrorLike {
    fn name() Str
    fn message() Str
    fn is_error() bool
    fn is_harness_error() bool
    fn as_cause() dynamic
}

pub spec HarnessErrorLike: ErrorLike {
    fn code() Str
    fn as_harness_error() HarnessError
}

pub type BaseError as ErrorLike {
    pub name Str
    pub message Str
    pub handle dynamic

    static fn new(msg Str) BaseError {
        var h dynamic = { "is_error": true, "is_harness_error": false, "name": "Error", "message": msg }
        return BaseError { name: "Error", message: msg, handle: h }
    }

    fn name() Str { return .name.clone() }
    fn message() Str { return .message.clone() }
    fn is_error() bool { return true }
    fn is_harness_error() bool { return false }
    fn as_cause() dynamic { return .handle }
}

pub type HarnessError as HarnessErrorLike {
    #[readonly]
    pub code Str
    pub name Str
    pub message Str
    pub cause_val dynamic
    pub handle dynamic

    static fn new(msg Str, code Str, cause_val dynamic) HarnessError {
        var h dynamic = {
            "is_error": true,
            "is_harness_error": true,
            "name": "HarnessError",
            "message": msg,
            "code": code,
            "cause": cause_val
        }
        return HarnessError { code: code, name: "HarnessError", message: msg, cause_val: cause_val, handle: h }
    }

    static fn derived(type_name Str, msg Str, code Str, cause_val dynamic) HarnessError {
        var h dynamic = {
            "is_error": true,
            "is_harness_error": true,
            "name": type_name,
            "message": msg,
            "code": code,
            "cause": cause_val
        }
        return HarnessError { code: code, name: type_name, message: msg, cause_val: cause_val, handle: h }
    }

    fn name() Str { return .name.clone() }
    fn message() Str { return .message.clone() }
    fn code() Str { return .code.clone() }
    fn is_error() bool { return true }
    fn is_harness_error() bool { return true }
    fn as_cause() dynamic { return .handle }
    fn as_harness_error() HarnessError {
        return HarnessError {
            code: .code.clone(),
            name: .name.clone(),
            message: .message.clone(),
            cause_val: .cause_val,
            handle: .handle
        }
    }
}
"#;

    let reexport_src = r#"
pub use error.BaseError
pub use error.HarnessError
pub use error.ErrorLike
pub use error.HarnessErrorLike

fn bool_str(b bool) Str {
    if b {
        return "true"
    }
    return "false"
}

pub fn accept_generic(e ErrorLike) Str {
    return e.name() + ":" + bool_str(e.is_error()) + ":" + bool_str(e.is_harness_error())
}

pub fn route_by_code(e HarnessErrorLike) Str {
    return "CODE=" + e.code()
}

pub fn read_code(e HarnessError) Str {
    return e.code.clone()
}
"#;

    let main_src = r#"
use error.BaseError
use error.HarnessError
use error.ErrorLike
use error.HarnessErrorLike
use reexport.accept_generic
use reexport.route_by_code
use reexport.read_code

type SampleError as HarnessErrorLike {
    base HarnessError

    static fn new(msg Str, code Str, cause_val dynamic) SampleError {
        return SampleError { base: HarnessError.derived("SampleError", msg, code, cause_val) }
    }

    fn name() Str { return .base.name() }
    fn message() Str { return .base.message() }
    fn code() Str { return .base.code() }
    fn is_error() bool { return .base.is_error() }
    fn is_harness_error() bool { return .base.is_harness_error() }
    fn as_cause() dynamic { return .base.as_cause() }
    fn as_harness_error() HarnessError { return .base.as_harness_error() }
}

type ExtraError as HarnessErrorLike {
    base HarnessError

    static fn new(msg Str, code Str, cause_val dynamic) ExtraError {
        return ExtraError { base: HarnessError.derived("ExtraError", msg, code, cause_val) }
    }

    fn name() Str { return .base.name() }
    fn message() Str { return .base.message() }
    fn code() Str { return .base.code() }
    fn is_error() bool { return .base.is_error() }
    fn is_harness_error() bool { return .base.is_harness_error() }
    fn as_cause() dynamic { return .base.as_cause() }
    fn as_harness_error() HarnessError { return .base.as_harness_error() }
}

fn main() int {
    var root = BaseError.new("root cause")
    var inner = HarnessError.new("inner fail", "INNER_ERR", root.as_cause())
    var outer = SampleError.new("outer fail", "OUTER_ERR", inner.as_cause())
    var d_nil dynamic = nil
    var extra = ExtraError.new("outer fail", "EXTRA_ERR", d_nil)

    print(accept_generic(root))
    print(accept_generic(inner))
    print(accept_generic(outer))
    print(route_by_code(inner))
    print(route_by_code(outer))
    print(route_by_code(extra))
    print("READ=" + read_code(outer.as_harness_error()))
    if outer.base.cause_val == inner.as_cause() {
        print("CHAIN1_OK")
    }
    var inner_cause dynamic = outer.base.cause_val
    var root_cause dynamic = inner_cause.cause
    if root_cause == root.as_cause() {
        print("CHAIN2_OK")
    }
    return 0
}
"#;

    let out = try_compile_multi_module(&[
        ("error", error_src),
        ("reexport", reexport_src),
        ("main", main_src),
    ])
    .expect("cross-module pub spec + super-spec + reexport must succeed");
    assert!(out.contains("Error:true:false"), "out={out}");
    assert!(out.contains("HarnessError:true:true"), "out={out}");
    assert!(out.contains("SampleError:true:true"), "out={out}");
    assert!(out.contains("CODE=INNER_ERR"), "out={out}");
    assert!(out.contains("CODE=OUTER_ERR"), "out={out}");
    assert!(out.contains("CODE=EXTRA_ERR"), "out={out}");
    assert!(out.contains("READ=OUTER_ERR"), "out={out}");
    assert!(out.contains("CHAIN1_OK"), "out={out}");
    assert!(out.contains("CHAIN2_OK"), "out={out}");
}

#[test]
fn dsh_002_record_with_dynamic_field_clone_borrow_and_temp_view() {
    let main_src = r#"
type Boxed {
    pub val dynamic

    static fn new(v dynamic) Boxed {
        return Boxed { val: v }
    }

    fn get_val() dynamic {
        return .val
    }
}

fn clone_boxed(b Boxed) Boxed {
    return Boxed { val: b.val }
}

fn inspect_dyn(v dynamic) int {
    return v.n
}

fn main() int {
    var obj dynamic = { "n": 42 }
    var b1 = Boxed.new(obj)
    var b2 = clone_boxed(b1)
    var via_method = b1.get_val()
    var n1 = inspect_dyn(b1.get_val())
    var n2 = inspect_dyn(b2.val)
    if b1.val == obj && b2.val == obj && via_method == obj && n1 == 42 && n2 == 42 {
        print("DYN_FIELD_OK")
    }
    return 0
}
"#;
    let out = try_compile_multi_module(&[("main", main_src)])
        .expect("record with dynamic field + clone + view param must compile and run");
    assert!(out.contains("DYN_FIELD_OK"), "out={out}");
}
