//! # Auto-to-Rust (a2r) Transpiler
//!
//! This module transpiles AutoLang source code to Rust, providing a native code
//! compilation path for AutoLang applications. The a2r transpiler converts AutoLang's
//! high-level syntax to idiomatic Rust code.
//!
//! ## Features
//!
//! - **Full language support**: Functions, structs, enums, closures, generics
//! - **Trait system**: AutoLang specs transpile to Rust traits
//! - **Type safety**: Preserves AutoLang's type system in Rust
//! - **Pattern matching**: AutoLang `is` expressions transpile to Rust `match`
//! - **Memory safety**: Borrow checking via AutoLang's view/mut/take semantics
//!
//! ## Usage
//!
//! ```rust,ignore
//! use auto_lang::trans::rust::RustTrans;
//!
//! let code = r#"
//! fn main() {
//!     let x = 42
//!     print(x)
//! }
//! "#;
//!
//! let mut trans = RustTrans::new("test".into());
//! let mut sink = Sink::new(AutoStr::from("test"));
//! trans.trans(code.parse()?, &mut sink)?;
//! println!("{}", String::from_utf8(sink.done()?.to_vec())?);
//! ```
//!
//! ## Transpilation Mapping
//!
//! | AutoLang | Rust |
//! |-----------|------|
//! | `fn add(a int, b int) int` | `fn add(a: i32, b: i32) -> i32` |
//! | `let x = 42` | `let x: i32 = 42;` |
//! | `var x = 42` | `let mut x: i32 = 42;` |
//! | `(a, b) => a + b` | `|a: i32, b: i32| a + b` |
//! | `spec Flyer { fn fly() }` | `trait Flyer { fn fly(&self); }` |
//! | `type Point<T>` | `struct Point<T>` |
//! | `use auto.io: say` | `use crate::io::say;` |

pub mod escape;
pub mod sink;
pub use self::sink::{escape_str, Sink, ToStrError, Trans};
use auto_lang_core::ast::*;
use auto_lang_core::database::Database;
use auto_lang_core::parser::Parser;
use auto_lang_core::types::TypeStore;
// Plan 091: Universe removed
use auto_lang_core::{AutoError, AutoResult, Rc};
use auto_val::shared;
use auto_val::{AutoStr, Op};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::Arc;
use std::sync::RwLock;

mod byte_lists;
mod dynamic_json;
mod semantics;

pub enum RustEdition {
    E2021,
    E2024,
}

// Plan 387 helpers: convert an Auto task name to a Rust type / snake_case ident.
// `Counter` -> type `Counter`, spawn fn `spawn_counter`.
fn name_of(n: &auto_lang_core::ast::Name) -> &str {
    n.as_str()
}

/// Convert a CamelCase task name to snake_case for the spawn helper fn name.
/// `Counter` -> `counter`, `GreeterTask` -> `greeter_task`.
fn snake_of(n: &auto_lang_core::ast::Name) -> String {
    let s = n.as_str();
    let mut out = String::with_capacity(s.len() + 4);
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() {
            if i != 0 {
                out.push('_');
            }
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// PLAN-997: EXPLICIT versioned source-int emission profile for the legacy
/// A2R transpiler. `LegacyI64` is the frozen default (i64 carrier, all
/// certified value goldens byte-identical); `CheckedI32` is the opt-in
/// `legacy-a2r.checked-i32/1` — source-int arithmetic (+ - * / % and neg)
/// is checked at the i32 domain AT OPERATION TIME (never repaired by a
/// final `as i32`), and a domain violation emits a typed trap diagnostic
/// on stderr followed by a controlled `exit(70)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntProfile {
    LegacyI64,
    CheckedI32,
}

impl IntProfile {
    pub const CHECKED_I32_ID: &'static str = "legacy-a2r.checked-i32/1";

    /// Exact-match admission: unknown ids are None (callers must turn that
    /// into a contract error, never a silent default).
    pub fn from_id(id: &str) -> Option<Self> {
        if id == Self::CHECKED_I32_ID {
            Some(IntProfile::CheckedI32)
        } else {
            None
        }
    }

    pub fn as_id(&self) -> &'static str {
        match self {
            IntProfile::LegacyI64 => "legacy-a2r.default-i64/1",
            IntProfile::CheckedI32 => Self::CHECKED_I32_ID,
        }
    }
}

/// PLAN-998: EXPLICIT versioned resource-observation emission profile for
/// the legacy A2R transpiler. `None` is the frozen default (byte-identical
/// emission — no instrumentation, no helper block); `Observe` is the opt-in
/// `legacy-a2r.resources-observe/1` — the ACTUAL ownership paths of the
/// emitted Rust (owned bindings, moves, clones, real allocation attempts,
/// structural list mutations, loop heads) are instrumented with a private
/// typed helper block so per-owner lifecycle events (`auto.res:*` lines on
/// stdout) become observable WITHOUT changing business results. Typed
/// resource failures (fault/budget/cancel/stale) are delivered as a typed
/// `panic!` payload that unwinds through the real Drop guards (cleanup is
/// OBSERVED, not asserted); the frozen resource wrapper catches ONLY those
/// exact payloads and re-panics anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResourceProfile {
    #[default]
    None,
    Observe,
}

impl ResourceProfile {
    pub const OBSERVE_ID: &'static str = "legacy-a2r.resources-observe/1";

    /// Exact-match admission: unknown ids are None (callers must turn that
    /// into a contract error, never a silent default).
    pub fn from_id(id: &str) -> Option<Self> {
        if id == Self::OBSERVE_ID {
            Some(ResourceProfile::Observe)
        } else {
            None
        }
    }

    pub fn as_id(&self) -> &'static str {
        match self {
            ResourceProfile::None => "legacy-a2r.resources-plain/1",
            ResourceProfile::Observe => Self::OBSERVE_ID,
        }
    }
}

pub struct RustTrans {
    pub assembly_modules: HashSet<String>,
    pub assembly_references: Vec<auto_lang_core::stdlib_assembly::reference::ReferenceProof>,
    pub assembly_runtime: auto_lang_core::stdlib_assembly::host::RustRuntime,
    indent: usize,
    uses: HashSet<AutoStr>,
    dep_crates: HashSet<AutoStr>,

    // Hybrid: Support both Universe (deprecated) and Database (new)
    // Phase 066: Migrating to Database-based architecture
    db: Option<Arc<RwLock<Database>>>, // New (Phase 066)

    // Transpiler internal state (not from Database or Universe)
    _current_fn: Option<AutoStr>,
    _current_scope: Option<auto_lang_core::scope::Sid>,

    // Plan 204 Phase 3: Whether any function returns !T, requiring Err trait emission
    needs_err_trait: bool,

    // Plan 204 Phase 3: Whether current function returns !T (for Err boxing)
    current_fn_is_result: bool,

    // Inferred concrete error type for current !T function
    // If all Err(X) use the same enum E, this is Some(E) → Result<T, E>
    // Otherwise None → Result<T, Box<dyn std::error::Error>>
    current_fn_err_type: Option<AutoStr>,

    // Cache for struct field names (for positional arg mapping)
    struct_fields: HashMap<AutoStr, Vec<AutoStr>>,

    // Cache for tag type names (for tag construction detection)
    tag_types: HashSet<AutoStr>,

    // Plan 013 (B1/BUG3): Cache for locally-declared struct/type names, so
    // expression-position construction of a local type (e.g. `TierRouting{...}`)
    // is NOT spuriously qualified with an external crate prefix when a
    // `use.rust <crate>` import is present. Mirrors tag_types/known_enum_names.
    local_struct_types: HashSet<AutoStr>,

    // PLAN-009 T1 (F1, 006 S2): explicit derive traits per locally declared
    // type (struct/enum that carries `#[derive(...)]` attrs). Auto-derived
    // containers intersect their comparison-trait set with these, so a field
    // whose type explicitly derives only `Clone, Copy, Debug` no longer makes
    // the container emit `PartialEq, Eq, PartialOrd, Ord` (rustc E0369).
    explicit_derive_traits: HashMap<AutoStr, Vec<AutoStr>>,

    // PLAN-009 T1 (F1): shape info for locally AUTO-derived types (no attrs):
    // (comparison-trait mask the shape heuristics would grant, local field/
    // payload type names). Lets the restriction propagate through chains
    // (Wrapper → Inner → Grid) with order-independent memoized recursion.
    local_auto_shapes: HashMap<AutoStr, (u8, Vec<AutoStr>)>,

    // PLAN-009 T1 (F1): memo for auto_cmp_mask recursion (cycle-guarded).
    auto_cmp_mask_memo: HashMap<AutoStr, u8>,

    // PLAN-009 T1 (F1): type names whose auto-derived comparison set was
    // restricted by explicit-derive surfaces. The fix_non_ord_derives upgrade
    // pass must never re-widen them (it only sees text, so we hand it names).
    ord_restricted_names: HashSet<AutoStr>,

    // Plan 013 (B16): identifiers bound inside `is` patterns for bridge-crate
    // enum variants (e.g. `auto_val.Kid.Node(child)` binds `child: Box<Node>`).
    // When such an ident is auto-cloned at a call site, emit `(*x).clone()` so
    // the inner value is cloned, not the Box wrapper.
    bridge_pattern_bound_idents: HashSet<AutoStr>,

    // Plan 380: identifiers bound from `Some(x)` / `Ok(x)` is-patterns whose
    // scrutinee returns Option<Spec>/Result<Spec> (e.g. `is load_builtin(n) {
    // Some(prof) }` binds `prof: Box<dyn Role>`). Auto-cloning such an ident
    // at a call site is E0599 (`Box<dyn Trait>` has no Clone impl), so the
    // call-site auto-clone skips these — the value is moved instead.
    spec_bound_idents: HashSet<AutoStr>,

    // Plan 310 Phase 0.2: Cache for union type names (to rewrite construction
    // and field-access into safe accessor methods, since Rust union fields
    // require `unsafe`).
    union_types: HashSet<AutoStr>,

    // Plan 310 Phase 0.4: Ownership escape-analysis warnings.
    // Populated when a value falls back from a borrow (Tier 1) to clone (Tier 2)
    // or Rc<RefCell<T>> (Tier 3). CRITICAL: these must never be written into the
    // transpiled output (Sink), or they would corrupt .expected.rs byte diffs.
    warnings: Vec<auto_lang_core::error::Warning>,

    // Plan 310 Phase 1: Per-function escape-analysis decisions.
    // Keyed by function name → EscapeMap of that function's bindings. Populated
    // by transpile_rust (after CTEE, before trans). Phase 1: populated but NOT
    // consulted — output bytes stay identical. Phase 2 wires lookups into
    // Expr::View/Mut generation.
    escape_results: HashMap<AutoStr, crate::rust_backend::escape::EscapeMap>,

    // Plan 310 Phase 2: current function name + lexical scope depth, tracked
    // during code generation so Expr::View/Mut sites can query escape_results.
    // current_fn_name is set at fn_decl entry; current_scope_depth is reset to 0
    // at function-body entry and incremented/decremented around nested blocks.
    current_fn_name: AutoStr,
    current_scope_depth: usize,

    // Cache for struct field types: struct_name -> Vec<(field_name, field_type)>
    // Used to add .to_string() when &str is assigned to String field
    struct_field_types: HashMap<AutoStr, Vec<(AutoStr, Type)>>,
    /// Plan 399 Phase 11.4: names of loop variables that iterate a borrowed
    /// collection (`for x in &coll`). Reads `x.field` of a non-Copy type must
    /// emit `.clone()` because `x` is `&T`. Cleared per function (function-scope
    /// set; nested loops just add to it).
    borrowed_iter_vars: std::collections::HashSet<AutoStr>,
    /// PLAN-994: names of `let`/`var` locals with an EXPLICITLY DECLARED string
    /// type (str / Str / str(N)). Only these carry the Auto source semantics
    /// `.len()` = scalar-char count and `.len_bytes()` = UTF-8 byte count as
    /// self-contained std expressions (corpus T01/T02/T03). Params, record
    /// fields, pattern bindings and inferred locals keep the legacy byte-len
    /// remap (approved difference; not unified here). Maintained at store()
    /// registration time alongside local_var_types — redeclaration with a
    /// non-string type removes the name (shadowing stays correct).
    str_typed_stores: std::collections::HashSet<AutoStr>,
    /// PLAN-994: names of `let`/`var` locals explicitly declared `char`;
    /// `.to_codepoint()` lowers to `(name as u32 as i64)` (scalar value,
    /// corpus T04). Same registration lifecycle as str_typed_stores.
    char_typed_stores: std::collections::HashSet<AutoStr>,
    /// Plan 032 G2-core: `Some(x)` is-arm bindings whose scrutinee is a
    /// `.get(...)` call (Map/Vec/Value lookups — Rust returns `Option<&V>`).
    /// The binding is `&V` in the emitted Rust: returning it / binding it to
    /// an owned local must emit `.clone()`. Registered per-arm (saved/restored
    /// around the arm body) at the is-arm pattern emitters.
    get_ref_bindings: std::collections::HashSet<AutoStr>,
    /// Plan 396 §2.2: `Ok(x)` is-arm bindings whose scrutinee yields a
    /// BY-VALUE iterator (fs.read_dir → std::fs::ReadDir: IntoIterator is
    /// impl'd for ReadDir only, `&ReadDir` is not an iterator → E0277).
    /// The for-loop emitter skips the `&` borrow for these names.
    by_value_iter_bindings: std::collections::HashSet<AutoStr>,
    /// Plan 427 (DIV-A2R-STRPARAM-1): `Some(x)` is-arm bindings whose scrutinee
    /// is &str-returning (strip_prefix / strip_suffix / to_str). These really
    /// are `&str` in the emitted Rust — the call-site auto-borrow must skip
    /// them (E0658 str_as_str). Registered at the is-arm emitters alongside
    /// the local_var_types entry. Plan 396 §2.4 made `is_str_slice_var` look
    /// up StrSlice in local_var_types instead, which also matched every plain
    /// `let x str` local (an owned String in Rust) and suppressed the
    /// call-site `.as_str()` → E0308 (serde_json/url/base64 a2r). The set
    /// restores §2.4's exact intended scope. Function-scoped like
    /// local_var_types (cleared at fn_decl / transpile_body_stmts entry).
    str_slice_pattern_bindings: std::collections::HashSet<AutoStr>,
    /// Plan 399 Phase 11.5: names of `let` bindings that are mutated later in
    /// the same fn body (push/insert/extend/assign). When a `let` store matches,
    /// emit `let mut` so the mutation compiles. Populated by scanning the fn
    /// body at fn_decl entry (scan_mutated_bindings).
    mutated_let_bindings: std::collections::HashSet<AutoStr>,
    /// PLAN-010 T2: idents read by statements AFTER the current one in the
    /// enclosing body(). Gates the unconstrained-List.new/None type defaults
    /// in store() — a later read can pin the real element/Option type via
    /// inference (`return Ok(messages)`), and a forced `Vec<i64>`/`Option<i64>`
    /// annotation would override it (E0308).
    later_used_locals: std::collections::HashSet<AutoStr>,
    /// PLAN-010 T2: delegation component fields per struct type
    /// (`has core WarpDrive for Engine` → `("core", WarpDrive)`). Struct
    /// literals that omit them must default-initialize the component
    /// (`Starship {}` → `Starship { core: WarpDrive {} }`; E0063 otherwise).
    struct_delegation_types: HashMap<AutoStr, Vec<(AutoStr, Type)>>,
    /// PLAN-010 T2: every `mut fn` method name seen so far (transitive set
    /// per type, unioned across types). `let x = ...; x.mutMethod()` needs
    /// `let mut x` — the scan_mutated_bindings pass consults this set.
    all_mut_method_names: std::collections::HashSet<AutoStr>,
    /// Plan 376D: Shared TypeStore from all modules (for type inference).
    /// When Some, `run_type_inference` uses this instead of building a local one.
    shared_type_store: Option<Arc<std::sync::RwLock<auto_lang_core::types::TypeStore>>>,

    // Set of known enum names (for needs_enum_cast: Type::User may be an enum)
    known_enum_names: std::collections::HashSet<AutoStr>,

    // Cache for enum struct variants: (EnumName, VariantName) -> Vec<field_names>
    // Used to emit correct struct pattern syntax in match arms
    enum_struct_variants: HashMap<(AutoStr, AutoStr), Vec<AutoStr>>,

    // Cache for enum tuple variants: (EnumName, VariantName) -> arity
    // Used to emit (_) for bare tuple variant checks in match arms
    enum_tuple_variants: HashMap<(AutoStr, AutoStr), usize>,

    // Cache for enum tuple variant field types: (EnumName, VariantName) -> Vec<Type>
    // Used to add .to_string() when constructing with &str args for String fields
    enum_tuple_field_types: HashMap<(AutoStr, AutoStr), Vec<Type>>,

    // Plan 159 Phase 6B-2.2: Cache for spec declarations (for impl Trait for Type)
    spec_decls: HashMap<AutoStr, Vec<SpecMethod>>,

    // Plan 151: Global variables (top-level var declarations)
    // Tracks global variables that need Lazy<Mutex<T>> wrapper
    global_vars: HashSet<AutoStr>,
    /// PLAN-018: 全局 var 的声明类型(recv_is_list_like 全局 List 接收者
    /// 识别用——全局 List 的 .get(i)/.set(i,v) 需与局部同款索引改写)。
    global_var_types: HashMap<AutoStr, Type>,
    /// Plan 523 H5: 任一全局走了非字面量初始化（保留 once_cell Lazy 形态）
    /// ——决定产物头是否仍需 once_cell 导入。Phase 2 登记期置位。
    global_lazy_used: bool,
    /// Plan 523 W3:fn 体发射中旗标——fn 内名命中全局的 store 走全局写块
    /// 形(参考写穿语义),顶层 decl 走 static。
    in_fn_body: bool,

    // Plan 383: Top-level function names — used to recognize a bare function
    // name used as a value (function reference, e.g. `apply(handler)`) so the
    // auto-borrow layer emits a clean `handler` instead of `handler.clone()`.
    function_names: HashSet<AutoStr>,

    // Plan 167: Multi-file mode — local module names for mod declarations
    local_modules: HashSet<String>,
    /// PLAN-738 T-11：具名 stdlib 核心导入台账（裸名 → 核心模块）——
    /// `use auto.http: post_sync` 形态的裸名调用闭包依据。
    stdlib_named_imports: HashMap<String, String>,
    /// PLAN-738 T-11：wildcard 导入的核心模块集合——裸名调用按公共面
    /// 唯一归属闭包；§5.3 wildcard 导入本身不拒绝未引用 unsupported 声明。
    stdlib_wildcard_modules: HashSet<String>,
    // Multi-file mode: set of sibling module names (same directory)
    // Used to generate `use super::X;` instead of `use crate::X;`
    sibling_modules: HashSet<String>,
    // Multi-file mode: dir children of a directory module (mod.rs/mod.at)
    // use X for these should be skipped (pub mod X; already emitted)
    dir_children: HashSet<String>,
    // Whether current module is a directory module
    is_dir_module: bool,
    // Whether we're inside a pub type declaration (methods should be pub)
    inside_pub_type: bool,
    in_trait_impl: bool, // Plan 373 G2: true when emitting methods inside `impl Trait for Type`
    // Modules imported via `use X` → `use super::X::*;` in multi-file mode
    // These should NOT be used as source_crate prefix for type resolution
    glob_imported_modules: HashSet<String>,

    // Plan 232: Track current function's str-type parameter names
    // Used to add .to_string() when returning a &str param as String
    current_fn_str_params: HashSet<AutoStr>,

    // Track which function params are str (&str) type for auto-borrow at call sites
    // fn_name -> vec of booleans (true = param is str/&str, needs & at call site)
    fn_str_param_indices: HashMap<AutoStr, Vec<bool>>,
    /// Plan 514 W3: 当前正在发射的 type/ext 的传递性可变方法名集合
    /// (直接字段写/已知 Rust 变异方法为种子,经 self 接收者调用闭包)。
    /// fn_decl 的接收者 &mut 判定据此跨方法传递(expect→next 族)。
    current_type_mut_methods: Option<std::collections::HashSet<AutoStr>>,
    /// Plan 531 真缺陷②:当前正在发射的 type/ext 的名字。self.<field>
    /// 接收者的字段实型解析据(struct_field_types 查表)——514 W3 的
    /// `self.* 一律按 List 索引化` 使 Map 字段 .get 被改写成
    /// `[(key) as usize]`(str as usize 非法强转)。
    current_impl_type: Option<AutoStr>,

    // Track current function's return type for string coercion
    current_fn_ret_type: Option<Type>,

    /// Plan 417-E3: type-parameter names of the fn currently being emitted
    /// (`fn max_of<T has Comparable>(...)` → {"T"}). A `Type::User` whose name
    /// is in this set renders as the bare param name — never `impl T` (the
    /// PascalCase trait heuristic) and never a concrete-struct lookup.
    current_fn_type_params: std::collections::HashSet<AutoStr>,
    // Plan 417-E2 followup (F1): associated-type bindings of the TypeDecl
    // currently being emitted (`as Container<Item=int>` → Item → int). Rust is
    // static, so any reference to the assoc name inside the impl — method
    // signature, local `var x Item` annotation, field type — must render as
    // the bound type. Set around the type_decl() call site; empty elsewhere.
    current_assoc_bindings: HashMap<AutoStr, Type>,

    /// Plan 417-E4 调查: while emitting an if that IS the fn-body tail value,
    /// branch tail expressions omit the statement-context `;` (if_stmt's
    /// Plan 393 E3 rule). Nested non-last ifs restore statement mode.
    value_if_tail: bool,

    // Track local variable types for string concat detection in Op::Add
    local_var_types: HashMap<AutoStr, Type>,
    // PLAN-724 T-06: 当前发射是否处于 async 上下文（~T/Future 返回 fn、
    // async main、generator body、.go spawn 块）。HTTP 客户端分派据此选
    // async 面（.await）或同步桥接面；不支持位置回落同步发射并在运行期
    // 得到响亮诊断（内核同步桥接在 async 上下文 panic，不静默阻塞）。
    in_async_ctx: std::cell::Cell<bool>,
    // PLAN-724 T-06: 绑定自 HTTP 流生产者的变量（同步/异步分型）。
    // 异步集合决定 .next()/.is_done()/.close() 与 for-in 的发射形态。
    http_stream_vars: HashSet<AutoStr>,
    http_stream_async_vars: HashSet<AutoStr>,
    // PLAN-724 T-06: 绑定自 http.request(...) 的 builder 变量（.send 分派）。
    http_builder_vars: HashSet<AutoStr>,
    // Plan 447 H5: per-function count of `is` statements per identifier scrutinee.
    // `match &v` (borrow instead of move) is only emitted when the same ident is
    // matched >= 2 times in one function — narrower scope keeps a2r goldens stable
    // and preserves by-value payload moves in single-match arms.
    fn_is_scrutinee_counts: HashMap<AutoStr, usize>,
    // Plan 447 H4: monotonic counter for hoisted guard-arm scrutinee temps
    // (`__is_0`, `__is_1`, ...). Never reset — uniqueness is all we need.
    is_hoist_counter: usize,
    // Plan 447 ③-前置: set ONLY while emitting an is-arm's pattern list whose
    // scrutinee is int-typed — char literal patterns then render as code-point
    // decimals (Expr::Char). Bodies reset it (their char literals keep the
    // D37 comparison bridge).
    int_match_scrutinee: bool,
    // Track variables assigned from json.get() — need value_to_int/value_len helpers
    json_value_vars: HashSet<AutoStr>,
    json_null_slots: HashSet<usize>,
    byte_list_slots: HashSet<usize>,
    try_returns_option: bool,
    /// P738-R5-02：json 值生产调用（json.parse/get/get_at/get_str/get_u64）
    /// 绑定的变量 def-use 集——receiver 方法闭包判据（不改变发射行为）。
    json_value_bindings: HashSet<AutoStr>,
    // Plan 016 Phase A A.4: when true, emit json::parse_opt instead of json::parse
    // (set by is_stmt when scrutinee is json.parse matched against Some/None).
    json_parse_as_opt: bool,
    // Track function params declared as &str (StrSlice) — safe to pass without .as_str()
    fn_param_str_slice: HashSet<AutoStr>,
    // Track current function's &mut params (merge mode context types) — skip &mut at call sites
    current_fn_mut_params: HashSet<AutoStr>,

    // Track which function params are struct/enum types (need .clone() at call sites)
    fn_struct_param_indices: HashMap<AutoStr, Vec<bool>>,
    // Full parameter types per function: fn_name -> Vec<Type>
    // Used for precise type-aware call site generation (&mut, &str, etc.)
    fn_param_types: HashMap<AutoStr, Vec<Type>>,
    fn_param_names: HashMap<AutoStr, Vec<String>>,
    fn_ret_types: HashMap<AutoStr, Type>, // Plan 373: return-type cache for .await insertion
    // In merge mode, track which params use &mut (context types like Parser, TypeEnv)
    fn_merge_mut_params: HashMap<AutoStr, Vec<bool>>,
    // C11 (Plan 018 §12 a2r-11): fn_name -> which params are `mut p T` (&mut T).
    // Call sites pass `&mut arg` instead of `arg.clone()` for these.
    fn_mut_params: HashMap<AutoStr, Vec<bool>>,
    // C11 (Plan 018 §12 a2r-11): depth of assignment-LHS emission. While >0,
    // the List `.get()` → index conversion skips `.clone()` so in-place element
    // mutation (`doc.items[i].field = v`) writes the real element, not a clone.
    assign_lhs_depth: usize,
    // Track which function params are Int type (need enum→i32 cast at call sites)
    fn_int_param_indices: HashMap<AutoStr, Vec<bool>>,
    // Track which function params are spec types (need Box::new() at call sites)
    fn_spec_param_indices: HashMap<AutoStr, Vec<bool>>,
    // Track struct→spec mapping: struct_name -> spec_name (for spec array inference)
    struct_to_spec: HashMap<AutoStr, AutoStr>,
    // Track variable→spec mapping: var_name -> spec_name
    var_spec_map: HashMap<AutoStr, AutoStr>,

    // Whether to emit #![allow(...)] pragma at file top (for full files, not test fragments)
    pub emit_allow_pragma: bool,

    // Plan 376U: When true, top-level `use module: symbol` statements render as
    // `pub use crate::module::{symbol};` (re-exports) instead of private `use`.
    // Set for crate-root files (lib.at, */mod.at) whose `use` statements are
    // public re-exports, not private imports.
    pub is_crate_root: bool,

    // Merge mode: all modules compiled into single .rs file
    // When true: skip mod X; declarations, skip use crate::X::*; / use super::X::*;
    merge_mode: bool,

    // Plan 610 ⑤: the pointer bridge kit (`auto_cabi_kit` module) is emitted
    // at most once per product, ahead of the first pointer-facing #[export]
    // wrapper.
    cabi_kit_emitted: bool,

    // Plan 610 ⑥: directory of the source file being transpiled — resolves
    // relative `use.c "<file>.json"` manifest paths (source dir first, then
    // CWD). None = CWD-only (legacy single-file entry).
    pub source_dir: Option<std::path::PathBuf>,

    // Const names seen during Phase 2.5 pre-scan (for merge mode).
    // Used to convert SCREAMING_CASE() calls to bare const references.
    const_names: HashSet<AutoStr>,

    // Plan 264: Maps module name → set of type names defined in that module.
    // Used to determine if `module.Type` should be `module::Type` in Rust.
    module_types: HashMap<String, HashSet<String>>,
    // Plan 264: Name of the module currently being transpiled.
    // Types defined in the current module don't need crate:: prefix.
    current_module_name: String,

    // Plan 270: Track whether any a2r_std symbol was actually emitted.
    // When false, skip the `use auto_lang::a2r_std::*;` import so the
    // generated Rust code can compile without depending on auto_lang.
    // Uses Cell for interior mutability (avoids borrow conflicts with &self writes).
    a2r_std_used: std::cell::Cell<bool>,

    // Plan 387: set true when any `task` definition is seen, so `fn_decl` forces
    // `#[tokio::main]` + async main for the program and emits the `drain_all`
    // epilogue. Actor programs use the multi_thread runtime (current_thread
    // deadlocked — see the comment in fn_decl); stdout behavior still matches
    // the VM's single-threaded cooperative actor scheduling (Plan 317 path B).
    program_has_actors: bool,

    // Plan 387: while compiling a task hook/handler body, set true so that bare
    // state-field identifiers are rewritten to `self.<field>`. Toggled by
    // compile_task_body; read by store()/expr() (Expr::Ident) for the rewrite.
    in_task_body: bool,

    // Plan 391 D1: when true, suppress the `as i32` cast that `.len()`/`.length()`
    // normally get under Auto's int model. `fs::Metadata::len()`, `Vec::len()`,
    // `HashMap::len()`, ... all return usize in Rust; forcing `as i32` both
    // truncates and conflicts with a wider declared type (`let sz u64 = ...`).
    // Set transiently (with save/restore) in store()/assignment while emitting
    // the RHS of a binding whose declared type is a wide integer (u64/i64/usize)
    // and the RHS is a `.len()`/`.length()` call. Read at the two len/length cast
    // sites in call(). Defaults false so all other call sites keep the cast.
    len_i32_cast_suppressed: bool,
    /// PLAN-668 R-24：str 族 `let`（含 var）以 if 表达式为初始化器时，
    /// 臂尾字符串字面量需 .to_string()（String 槽不可收 &str——017 db.at
    /// bot_reply 的 sender_name/reply_text 实案，此前仅 fn 返回位有同款
    /// 强制）。save/restore 围初始化器发射（len_i32_cast_suppressed 先例）。
    let_init_str_coercion: bool,

    // Plan 387: the set of state-field names of the task currently being compiled.
    // Populated by emit_task_impl/emit_task_handle_msg; consulted (together with
    // in_task_body) to rewrite bare `count` -> `self.count`.
    task_state_fields: std::collections::HashSet<String>,

    // Plan 387: when Some, body() emits this prologue right after the opening `{`
    // (and a matching epilogue before the closing `}`). Used to inject the
    // `let mut __rt = ...;` bootstrap and `__rt.run_to_completion().await;` drain
    // into an actor program's `fn main`.
    main_actor_prologue: Option<String>,
    main_actor_epilogue: Option<String>,

    // Plan 387 W4 + follow-up: map from a task message-variant name (e.g.
    // "Add", "Reset") to the task(s) that declare it, so `h.send(Add(5))` can be
    // rewritten to the RIGHT enum (`CounterMsg::Add(5)` vs `LedgerMsg::Add(5)`).
    // Populated by task_decl; consulted by call() to rewrite send args.
    // A flat variant→enum map silently picked the LAST task's enum when two
    // tasks declared the same variant name (cross-task conflict).
    task_variants: std::collections::HashMap<String, std::collections::HashSet<String>>,

    // Plan 387 follow-up: handle variable name → task name, recorded when a
    // `let h = Task.spawn("Counter", cap)` result is bound. Lets `h.send(...)`
    // resolve the message enum from the receiver's task, disambiguating
    // same-named variants across tasks.
    handle_task_map: std::collections::HashMap<AutoStr, String>,

    // PLAN-997: explicit source-int emission profile. The default keeps the
    // frozen i64-carrier bytes byte-identical; CheckedI32 is the versioned
    // opt-in that checks source-int arithmetic at the i32 domain at
    // operation time. Never set implicitly — callers choose it explicitly
    // (the a2r adapter admits only the exact versioned id).
    pub int_profile: IntProfile,
    // PLAN-997: which checked-i32 helpers the emission actually used. The
    // helper block is appended to the module only when non-empty, so sources
    // with no checked int op keep helper-free bytes.
    pub checked_i32_used: std::collections::BTreeSet<&'static str>,

    // PLAN-998: explicit resource-observation emission profile
    // (`legacy-a2r.resources-observe/1`). Default None keeps the frozen
    // bytes byte-identical; Observe instruments the real ownership paths
    // and appends the private resource helper block when any hook fired.
    pub resource_profile: ResourceProfile,
    /// PLAN-998: set when any observation hook fired (gates the helper
    /// block append — sources with no hook keep helper-free bytes).
    pub res_obs_used: bool,
    /// PLAN-998: per-fn scope stack of guarded owned bindings (innermost
    /// last): name -> (guard rust ident, owner label). Maintained by the
    /// observe hooks; used to disarm guards at `.move` sites.
    pub res_guard_scopes: Vec<std::collections::BTreeMap<AutoStr, (AutoStr, String)>>,
    /// PLAN-998: assignment generation counter per enum-with-owned-payload
    /// binding (owner label becomes `fn:var#k`); reset per fn.
    pub res_enum_gens: std::collections::BTreeMap<AutoStr, usize>,
    /// PLAN-998: set when the statement pre-hook emitted the full statement
    /// (enum payload replace) and the original emission must be skipped.
    pub res_suppressed_last: std::cell::Cell<bool>,
    /// PLAN-998: param guards pending for the next body() opening brace.
    pub res_pending_param_guards: Vec<(AutoStr, String)>,
}

impl RustTrans {
    pub fn new(_name: AutoStr) -> Self {
        Self {
            assembly_modules: HashSet::new(),
            assembly_references: Vec::new(),
            assembly_runtime: Default::default(),
            indent: 0,
            uses: HashSet::new(),
            dep_crates: HashSet::new(),
            db: None,
            _current_fn: None,
            _current_scope: None,
            needs_err_trait: false,
            current_fn_is_result: false,
            current_fn_err_type: None,
            struct_fields: HashMap::new(),
            struct_field_types: HashMap::new(),
            borrowed_iter_vars: std::collections::HashSet::new(),
            str_typed_stores: std::collections::HashSet::new(),
            char_typed_stores: std::collections::HashSet::new(),
            get_ref_bindings: std::collections::HashSet::new(),
            by_value_iter_bindings: std::collections::HashSet::new(),
            str_slice_pattern_bindings: std::collections::HashSet::new(),
            mutated_let_bindings: std::collections::HashSet::new(),
            later_used_locals: std::collections::HashSet::new(),
            struct_delegation_types: HashMap::new(),
            all_mut_method_names: std::collections::HashSet::new(),
            shared_type_store: None,
            known_enum_names: std::collections::HashSet::new(),
            tag_types: HashSet::new(),
            local_struct_types: HashSet::new(),
            explicit_derive_traits: HashMap::new(),
            local_auto_shapes: HashMap::new(),
            auto_cmp_mask_memo: HashMap::new(),
            ord_restricted_names: HashSet::new(),
            bridge_pattern_bound_idents: HashSet::new(),
            spec_bound_idents: HashSet::new(),
            union_types: HashSet::new(),
            warnings: Vec::new(),
            escape_results: HashMap::new(),
            current_fn_name: AutoStr::from(""),
            current_scope_depth: 0,
            enum_struct_variants: HashMap::new(),
            enum_tuple_variants: HashMap::new(),
            enum_tuple_field_types: HashMap::new(),
            spec_decls: HashMap::new(),
            global_vars: HashSet::new(),
            global_var_types: HashMap::new(),
            global_lazy_used: false,
            in_fn_body: false,
            function_names: HashSet::new(),
            local_modules: HashSet::new(),
            stdlib_named_imports: HashMap::new(),
            stdlib_wildcard_modules: HashSet::new(),
            sibling_modules: HashSet::new(),
            dir_children: HashSet::new(),
            is_dir_module: false,
            inside_pub_type: false,
            in_trait_impl: false,
            glob_imported_modules: HashSet::new(),
            current_fn_str_params: HashSet::new(),
            fn_str_param_indices: HashMap::new(),
            current_type_mut_methods: None,
            current_impl_type: None,
            current_fn_ret_type: None,
            current_fn_type_params: std::collections::HashSet::new(), // Plan 417-E3
            current_assoc_bindings: HashMap::new(),                   // Plan 417-E2 followup
            value_if_tail: false,
            local_var_types: HashMap::new(),
            in_async_ctx: std::cell::Cell::new(false),
            http_stream_vars: HashSet::new(),
            http_stream_async_vars: HashSet::new(),
            http_builder_vars: HashSet::new(),
            fn_is_scrutinee_counts: HashMap::new(),
            is_hoist_counter: 0,
            int_match_scrutinee: false,
            json_value_vars: HashSet::new(),
            json_null_slots: HashSet::new(),
            byte_list_slots: HashSet::new(),
            try_returns_option: false,
            json_value_bindings: HashSet::new(),
            json_parse_as_opt: false,
            fn_param_str_slice: HashSet::new(),
            current_fn_mut_params: HashSet::new(),
            fn_struct_param_indices: HashMap::new(),
            fn_param_types: HashMap::new(),
            fn_param_names: HashMap::new(),
            fn_ret_types: HashMap::new(),
            fn_merge_mut_params: HashMap::new(),
            fn_mut_params: HashMap::new(),
            assign_lhs_depth: 0,
            fn_int_param_indices: HashMap::new(),
            struct_to_spec: HashMap::new(),
            var_spec_map: HashMap::new(),
            fn_spec_param_indices: HashMap::new(),
            emit_allow_pragma: false,
            is_crate_root: false,
            merge_mode: false,
            cabi_kit_emitted: false, // Plan 610
            source_dir: None,        // Plan 610
            const_names: HashSet::new(),
            module_types: HashMap::new(),
            current_module_name: String::new(),
            a2r_std_used: std::cell::Cell::new(false),
            program_has_actors: false,
            in_task_body: false,
            len_i32_cast_suppressed: false,
            let_init_str_coercion: false,
            task_state_fields: std::collections::HashSet::new(),
            main_actor_prologue: None,
            main_actor_epilogue: None,
            task_variants: std::collections::HashMap::new(),
            handle_task_map: std::collections::HashMap::new(),
            int_profile: IntProfile::LegacyI64,
            checked_i32_used: std::collections::BTreeSet::new(),
            resource_profile: ResourceProfile::None,
            res_obs_used: false,
            res_guard_scopes: Vec::new(),
            res_enum_gens: std::collections::BTreeMap::new(),
            res_suppressed_last: std::cell::Cell::new(false),
            res_pending_param_guards: Vec::new(),
        }
    }

    /// Create transpiler with Database (Phase 066: new API)
    pub fn with_database(db: Arc<RwLock<Database>>) -> Self {
        Self {
            assembly_modules: HashSet::new(),
            assembly_references: Vec::new(),
            assembly_runtime: Default::default(),
            indent: 0,
            uses: HashSet::new(),
            dep_crates: HashSet::new(),
            db: Some(db),
            _current_fn: None,
            _current_scope: None,
            needs_err_trait: false,
            current_fn_is_result: false,
            current_fn_err_type: None,
            struct_fields: HashMap::new(),
            struct_field_types: HashMap::new(),
            borrowed_iter_vars: std::collections::HashSet::new(),
            str_typed_stores: std::collections::HashSet::new(),
            char_typed_stores: std::collections::HashSet::new(),
            get_ref_bindings: std::collections::HashSet::new(),
            by_value_iter_bindings: std::collections::HashSet::new(),
            str_slice_pattern_bindings: std::collections::HashSet::new(),
            mutated_let_bindings: std::collections::HashSet::new(),
            later_used_locals: std::collections::HashSet::new(),
            struct_delegation_types: HashMap::new(),
            all_mut_method_names: std::collections::HashSet::new(),
            shared_type_store: None,
            known_enum_names: std::collections::HashSet::new(),
            tag_types: HashSet::new(),
            local_struct_types: HashSet::new(),
            explicit_derive_traits: HashMap::new(),
            local_auto_shapes: HashMap::new(),
            auto_cmp_mask_memo: HashMap::new(),
            ord_restricted_names: HashSet::new(),
            bridge_pattern_bound_idents: HashSet::new(),
            spec_bound_idents: HashSet::new(),
            union_types: HashSet::new(),
            warnings: Vec::new(),
            escape_results: HashMap::new(),
            current_fn_name: AutoStr::from(""),
            current_scope_depth: 0,
            enum_struct_variants: HashMap::new(),
            enum_tuple_variants: HashMap::new(),
            enum_tuple_field_types: HashMap::new(),
            spec_decls: HashMap::new(),
            global_vars: HashSet::new(),
            global_var_types: HashMap::new(),
            global_lazy_used: false,
            in_fn_body: false,
            function_names: HashSet::new(),
            local_modules: HashSet::new(),
            stdlib_named_imports: HashMap::new(),
            stdlib_wildcard_modules: HashSet::new(),
            sibling_modules: HashSet::new(),
            dir_children: HashSet::new(),
            is_dir_module: false,
            inside_pub_type: false,
            in_trait_impl: false,
            glob_imported_modules: HashSet::new(),
            current_fn_str_params: HashSet::new(),
            fn_str_param_indices: HashMap::new(),
            current_type_mut_methods: None,
            current_impl_type: None,
            current_fn_ret_type: None,
            current_fn_type_params: std::collections::HashSet::new(), // Plan 417-E3
            current_assoc_bindings: HashMap::new(),                   // Plan 417-E2 followup
            value_if_tail: false,
            local_var_types: HashMap::new(),
            in_async_ctx: std::cell::Cell::new(false),
            http_stream_vars: HashSet::new(),
            http_stream_async_vars: HashSet::new(),
            http_builder_vars: HashSet::new(),
            fn_is_scrutinee_counts: HashMap::new(),
            is_hoist_counter: 0,
            int_match_scrutinee: false,
            json_value_vars: HashSet::new(),
            json_null_slots: HashSet::new(),
            byte_list_slots: HashSet::new(),
            try_returns_option: false,
            json_value_bindings: HashSet::new(),
            json_parse_as_opt: false,
            fn_param_str_slice: HashSet::new(),
            current_fn_mut_params: HashSet::new(),
            fn_struct_param_indices: HashMap::new(),
            fn_param_types: HashMap::new(),
            fn_param_names: HashMap::new(),
            fn_ret_types: HashMap::new(),
            fn_merge_mut_params: HashMap::new(),
            fn_mut_params: HashMap::new(),
            assign_lhs_depth: 0,
            fn_int_param_indices: HashMap::new(),
            struct_to_spec: HashMap::new(),
            var_spec_map: HashMap::new(),
            fn_spec_param_indices: HashMap::new(),
            emit_allow_pragma: false,
            is_crate_root: false,
            merge_mode: false,
            cabi_kit_emitted: false, // Plan 610
            source_dir: None,        // Plan 610
            const_names: HashSet::new(),
            module_types: HashMap::new(),
            current_module_name: String::new(),
            a2r_std_used: std::cell::Cell::new(false),
            program_has_actors: false,
            in_task_body: false,
            len_i32_cast_suppressed: false,
            let_init_str_coercion: false,
            task_state_fields: std::collections::HashSet::new(),
            main_actor_prologue: None,
            main_actor_epilogue: None,
            task_variants: std::collections::HashMap::new(),
            handle_task_map: std::collections::HashMap::new(),
            int_profile: IntProfile::LegacyI64,
            checked_i32_used: std::collections::BTreeSet::new(),
            resource_profile: ResourceProfile::None,
            res_obs_used: false,
            res_guard_scopes: Vec::new(),
            res_enum_gens: std::collections::BTreeMap::new(),
            res_suppressed_last: std::cell::Cell::new(false),
            res_pending_param_guards: Vec::new(),
        }
    }

    /// PLAN-997 (`legacy-a2r.checked-i32/1`): the private typed helper block
    /// appended to a module whose emission used at least one checked int op.
    ///
    /// Contract of the block (frozen with the profile id):
    /// - the carrier stays i64; every check is an i32-DOMAIN check made AT
    ///   OPERATION TIME (a result outside [-2^31, 2^31-1] traps immediately —
    ///   never repaired by a final `as i32`);
    /// - a trap is a TYPED event: one stderr line `auto.trap:<kind>:<op>`
    ///   (kind ∈ overflow | div-by-zero | rem-overflow, op = the stable
    ///   original operation identity add/sub/mul/div/rem/neg) followed by a
    ///   CONTROLLED `std::process::exit(70)` — never a Rust panic, never an
    ///   abort, and stdout stays clean;
    /// - div/rem distinguish zero-divisor (div-by-zero) from the i32 MIN/-1
    ///   quotient overflow (`overflow` for div, `rem-overflow` for rem);
    /// - only helpers actually used by the emission are present, in the fixed
    ///   order add, sub, mul, div, mod, neg.
    pub(crate) fn checked_i32_helper_block(&self) -> String {
        let mut s = String::from(
            "\n// a2r checked-i32 profile helpers (legacy-a2r.checked-i32/1) —\n// source-int arithmetic is domain-checked at operation time; a violation\n// emits a typed stderr diagnostic and exits controlled (code 70).\n",
        );
        if self.resource_profile == ResourceProfile::Observe {
            // PLAN-998 combined profiles (checked-i32 + resources-observe):
            // same stderr line, but delivered through the typed panic payload
            // so the real Drop guards run first; the wrapper exits 70 after
            // observing cleanup. The single-profile block stays exit(70).
            s.push_str(
                "fn __a2r_i32_trap(kind: &str, op: &str) -> ! {\n    eprintln!(\"auto.trap:{}:{}\", kind, op);\n    __a2r_trap_unwind(kind, op)\n}\n",
            );
        } else {
            s.push_str(
                "fn __a2r_i32_trap(kind: &str, op: &str) -> ! {\n    eprintln!(\"auto.trap:{}:{}\", kind, op);\n    std::process::exit(70)\n}\n",
            );
        }
        for op in ["add", "sub", "mul", "div", "mod", "neg"] {
            if !self.checked_i32_used.contains(op) {
                continue;
            }
            match op {
                "add" => s.push_str(
                    "fn __a2r_i32_add(a: i64, b: i64) -> i64 {\n    let r = a + b;\n    if r < -2147483648i64 || r > 2147483647i64 {\n        __a2r_i32_trap(\"overflow\", \"add\")\n    }\n    r\n}\n",
                ),
                "sub" => s.push_str(
                    "fn __a2r_i32_sub(a: i64, b: i64) -> i64 {\n    let r = a - b;\n    if r < -2147483648i64 || r > 2147483647i64 {\n        __a2r_i32_trap(\"overflow\", \"sub\")\n    }\n    r\n}\n",
                ),
                "mul" => s.push_str(
                    "fn __a2r_i32_mul(a: i64, b: i64) -> i64 {\n    let r = a * b;\n    if r < -2147483648i64 || r > 2147483647i64 {\n        __a2r_i32_trap(\"overflow\", \"mul\")\n    }\n    r\n}\n",
                ),
                "div" => s.push_str(
                    "fn __a2r_i32_div(a: i64, b: i64) -> i64 {\n    if b == 0 {\n        __a2r_i32_trap(\"div-by-zero\", \"div\")\n    }\n    if a == -2147483648i64 && b == -1 {\n        __a2r_i32_trap(\"overflow\", \"div\")\n    }\n    a / b\n}\n",
                ),
                "mod" => s.push_str(
                    "fn __a2r_i32_mod(a: i64, b: i64) -> i64 {\n    if b == 0 {\n        __a2r_i32_trap(\"div-by-zero\", \"rem\")\n    }\n    if a == -2147483648i64 && b == -1 {\n        __a2r_i32_trap(\"rem-overflow\", \"rem\")\n    }\n    a % b\n}\n",
                ),
                "neg" => s.push_str(
                    "fn __a2r_i32_neg(a: i64) -> i64 {\n    if a == -2147483648i64 {\n        __a2r_i32_trap(\"overflow\", \"neg\")\n    }\n    -a\n}\n",
                ),
                _ => {}
            }
        }
        s
    }

    /// PLAN-998 (`legacy-a2r.resources-observe/1`): the private typed
    /// resource-observation helper block, appended when any observation
    /// hook fired. Contract of the block (frozen with the profile id):
    /// - events are one stdout line each, flushed through immediately
    ///   (they survive panic unwinding): `auto.res:<kind>[:<arg>]` with
    ///   kind ∈ create|transfer|release|alloc:<domain>|read|view|env|
    ///   fault|budget|cancel|stale; domains ∈ str|vec|clone|env;
    /// - `__A2rObsGuard` observes the REAL Rust drop of an owned binding
    ///   (release fires exactly once, at the actual drop point — per-frame
    ///   LIFO is Rust's own drop order, observed rather than asserted);
    /// - a transfer DISARMS the source guard (a move is NOT a release);
    /// - allocation attempts are counted per REAL domain: `str` (string
    ///   literals/format), `clone`, `env` (boxed closure envs), `vec`
    ///   (capacity growth, predicted at cap==len on push/insert and
    ///   verified after the call — never a blanket per-push count);
    /// - typed failures (fault/budget/cancel/stale) print one stderr line
    ///   `auto.res:fail:<kind>` and unwind via a typed panic payload so
    ///   every real Drop guard runs (cleanup OBSERVED); the frozen
    ///   resource wrapper catches ONLY these exact payloads (plus the
    ///   combined-profile trap payload) and re-panics anything foreign.
    pub(crate) fn res_obs_helper_block(&self) -> String {
        let mut s = String::from(
            "\n// a2r resources-observe profile helpers (legacy-a2r.resources-observe/1) —\n// per-owner lifecycle events over the real ownership paths; business\n// results are unchanged. Typed resource failures unwind through the real\n// Drop guards (cleanup is observed); the resource wrapper catches only the\n// exact typed payloads and re-panics anything foreign.\n",
        );
        s.push_str("#[allow(non_snake_case)]\npub struct __A2rObsGuard { owner: &'static str, live: bool }\n#[allow(non_snake_case)]\nimpl __A2rObsGuard {\n    pub fn arm(owner: &'static str) -> Self { __A2rObsGuard { owner, live: true } }\n}\nimpl std::ops::Drop for __A2rObsGuard {\n    fn drop(&mut self) {\n        if self.live { __a2r_evt(\"release\", self.owner); }\n    }\n}\n");
        s.push_str("static __A2R_STEPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);\nstatic __A2R_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\nstatic __A2R_GEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);\nstatic __A2R_HEAP_N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);\nstatic __A2R_EVT_IN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\nfn __a2r_budget() -> Option<usize> {\n    static B: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();\n    *B.get_or_init(|| {\n        let was = __A2R_EVT_IN.swap(true, std::sync::atomic::Ordering::SeqCst);\n        let r = std::env::var(\"A2R_BUDGET\").ok().and_then(|v| v.parse().ok());\n        __A2R_EVT_IN.store(was, std::sync::atomic::Ordering::SeqCst);\n        r\n    })\n}\nfn __a2r_fault_at() -> Option<usize> {\n    static F: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();\n    *F.get_or_init(|| {\n        let was = __A2R_EVT_IN.swap(true, std::sync::atomic::Ordering::SeqCst);\n        let r = std::env::var(\"A2R_FAULT\").ok().and_then(|v| {\n            let (dom, k) = v.split_once('#')?;\n            if dom != \"heap\" { return None; }\n            k.parse::<usize>().ok()\n        });\n        __A2R_EVT_IN.store(was, std::sync::atomic::Ordering::SeqCst);\n        r\n    })\n}\n");
        s.push_str("// The counting global allocator: REAL heap-allocation counting\n// (a plain atomic fetch_add - NEVER any I/O inside the allocator; std\n// output machinery during early-startup allocations deadlocks). The\n// aggregate count is printed by the frozen resource wrapper after the\n// entry completes; the fault is delivered at the safe `__a2r_chk` sentinel\n// sites instead, right before the k-th allocation happens. Boundary\n// (frozen with v1): realloc-based Vec growth and in-place growth are not\n// counted as fresh allocations - only fresh `alloc()` calls are.\n#[allow(non_snake_case)]\nstruct __A2rCountingAlloc;\nunsafe impl std::alloc::GlobalAlloc for __A2rCountingAlloc {\n    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {\n        if !__A2R_EVT_IN.load(std::sync::atomic::Ordering::SeqCst) {\n            let _ = __A2R_HEAP_N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);\n        }\n        std::alloc::System.alloc(l)\n    }\n    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {\n        std::alloc::System.dealloc(p, l)\n    }\n    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, nl: usize) -> *mut u8 {\n        std::alloc::System.realloc(p, l, nl)\n    }\n}\n#[allow(non_snake_case)]\n#[global_allocator]\nstatic __A2R_GLOBAL: __A2rCountingAlloc = __A2rCountingAlloc;\npub fn __a2r_heap_n() -> usize {\n    __A2R_HEAP_N.load(std::sync::atomic::Ordering::SeqCst)\n}");
        s.push_str("pub fn __a2r_evt(kind: &str, arg: &str) {\n    use std::io::Write;\n    let was = __A2R_EVT_IN.swap(true, std::sync::atomic::Ordering::SeqCst);\n    let mut o = std::io::stdout().lock();\n    if arg.is_empty() {\n        let _ = writeln!(o, \"auto.res:{}\", kind);\n    } else {\n        let _ = writeln!(o, \"auto.res:{}:{}\", kind, arg);\n    }\n    let _ = o.flush();\n    drop(o);\n    __A2R_EVT_IN.store(was, std::sync::atomic::Ordering::SeqCst);\n}\npub fn __a2r_step() {\n    if let Some(b) = __a2r_budget() {\n        if __A2R_STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1 > b {\n            __a2r_fail(\"budget\");\n        }\n    }\n    if __A2R_CANCEL.load(std::sync::atomic::Ordering::SeqCst) {\n        __a2r_fail(\"cancel\");\n    }\n}\npub fn __a2r_fail(kind: &'static str) -> ! {\n    __a2r_evt(kind, \"\");\n    let was = __A2R_EVT_IN.swap(true, std::sync::atomic::Ordering::SeqCst);\n    eprintln!(\"auto.res:fail:{}\", kind);\n    __A2R_EVT_IN.store(was, std::sync::atomic::Ordering::SeqCst);\n    std::panic::panic_any(format!(\"auto.res:fail:{}\", kind))\n}");
        s.push_str("static __A2R_FAULT_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\npub fn __a2r_chk() {\n    __a2r_step();\n    if !__A2R_FAULT_OFF.load(std::sync::atomic::Ordering::SeqCst) {\n        if let Some(k) = __a2r_fault_at() {\n            if __A2R_HEAP_N.load(std::sync::atomic::Ordering::SeqCst) + 1 == k {\n                __a2r_fail(\"fault\");\n            }\n        }\n    }\n}\npub fn __a2r_fault_clear() {\n    __A2R_FAULT_OFF.store(true, std::sync::atomic::Ordering::SeqCst);\n}\npub fn __a2r_reset() {\n    __A2R_HEAP_N.store(0, std::sync::atomic::Ordering::SeqCst);\n    __A2R_STEPS.store(0, std::sync::atomic::Ordering::SeqCst);\n    __A2R_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);\n}\n");
        s.push_str("pub fn __a2r_own(owner: &'static str) -> __A2rObsGuard {\n    __a2r_step();\n    __a2r_evt(\"create\", owner);\n    __A2rObsGuard::arm(owner)\n}\npub fn __a2r_xfer<T>(mut g: __A2rObsGuard, v: T) -> T {\n    g.live = false; // a transfer is NOT a release\n    let owner = g.owner;\n    __a2r_evt(\"transfer\", owner);\n    v\n}\npub fn __a2r_replace_go<T>(mut old: __A2rObsGuard, slot: &mut T, owner: &'static str, new: T) -> __A2rObsGuard {\n    let old_owner = old.owner;\n    old.live = false; // disarm: the observed release is the event below\n    drop(old); // disarmed silently — its payload's release is observed below\n    __a2r_step();\n    let prev = std::mem::replace(slot, new);\n    drop(prev); // the REAL drop of the previous payload — observed at this point\n    __a2r_evt(\"release\", old_owner);\n    __a2r_evt(\"create\", owner);\n    __A2rObsGuard::arm(owner)\n}\npub fn __a2r_read(owner: &'static str) {\n    __a2r_step();\n    __a2r_evt(\"read\", owner);\n}\n");
        s.push_str("pub fn __a2r_list_pre(owner: &'static str) {\n    __a2r_chk();\n    __a2r_evt(\"mut\", owner);\n    __A2R_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);\n}\npub fn __a2r_mut_call<T>(v: &mut Vec<T>, f: impl FnOnce(&mut Vec<T>)) {
    // A structural mutation whose ARGUMENTS are already evaluated: the
    // growth-imminent fault check runs AFTER the argument allocations and
    // immediately before the mutation's own allocation.
    if v.capacity() == v.len() {
        __a2r_chk();
    }
    f(v);
}
pub fn __a2r_view(owner: &'static str) -> usize {\n    __a2r_step();\n    __a2r_evt(\"view\", owner);\n    __A2R_GEN.load(std::sync::atomic::Ordering::SeqCst)\n}\npub fn __a2r_view_use(owner: &'static str, gen: usize) {\n    __a2r_step();\n    if gen != __A2R_GEN.load(std::sync::atomic::Ordering::SeqCst) {\n        __a2r_fail(\"stale\"); // rejected BEFORE any buffer access\n    }\n    __a2r_evt(\"read\", owner);\n}\npub fn __a2r_envgo<const N: usize>(gs: [__A2rObsGuard; N]) {\n    for mut g in gs {\n        g.live = false; // captured into the closure env: transferred, not released\n        let owner = g.owner;\n        __a2r_evt(\"transfer\", owner);\n    }\n    __a2r_evt(\"env\", \"\");\n}\npub fn __a2r_cancel_set() {\n    __A2R_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);\n}\n");
        if self.int_profile == IntProfile::CheckedI32 {
            s.push_str("// combined profiles (checked-i32 + resources-observe): the typed trap\n// keeps its stderr line and terminal exit 70, but is DELIVERED through a\n// typed panic payload so the real Drop guards run first; the resource\n// wrapper observes cleanup, then exits 70.\npub fn __a2r_trap_unwind(kind: &str, op: &str) -> ! {\n    std::panic::panic_any(format!(\"auto.trap:{}:{}\", kind, op))\n}\n");
        }
        s
    }

    /// Plan 400 Phase 2: transpile only body statements (no signature).
    /// `params` pre-populates local_var_types. Returns indented lines.
    /// PLAN-730 T-06: 独立体转译的 async 上下文置位（api_gen 的
    /// try_transpile_body 对 `~T` 异步 handler 内联体调用——await 点合法）。
    pub fn set_async_ctx(&self, on: bool) {
        self.in_async_ctx.set(on);
    }

    /// Plan 742 R1 (F-742-R1-01): per-byte code-region mask for one emitted
    /// line — `true` = ordinary code, `false` = inside a `"…"`/`'…'` literal
    /// (escape-aware) or a `//`/`/* */` comment. Body-text post-passes may
    /// only rewrite masked-true spans: the raw scans of the first 742 round
    /// rewrote literal payloads (`"List<int>.new([])"` → `"vec![]"`,
    /// `"} return secret"` split mid-string) while generation still reported
    /// Ok. Boundary: single-line scans over emitter output — raw strings and
    /// block comments spanning lines are outside the emitted-body surface
    /// this guards.
    pub fn code_region_mask(line: &str) -> Vec<bool> {
        #[derive(Clone, Copy, PartialEq)]
        enum St {
            Code,
            Str,
            Char,
            LineComment,
            BlockComment,
        }
        let bytes = line.as_bytes();
        let mut mask = vec![false; bytes.len()];
        let mut st = St::Code;
        let mut i = 0;
        while i < bytes.len() {
            match st {
                St::Code => match bytes[i] {
                    b'"' => st = St::Str,
                    b'\'' => st = St::Char,
                    b'/' if bytes.get(i + 1) == Some(&b'/') => st = St::LineComment,
                    b'/' if bytes.get(i + 1) == Some(&b'*') => st = St::BlockComment,
                    _ => mask[i] = true,
                },
                St::Str | St::Char => {
                    if bytes[i] == b'\\' {
                        i += 1; // escape: the escaped byte stays masked-out
                    } else if bytes[i] == if st == St::Str { b'"' } else { b'\'' } {
                        st = St::Code;
                    }
                }
                St::LineComment => {}
                St::BlockComment => {
                    if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                        i += 1;
                        st = St::Code;
                    }
                }
            }
            i += 1;
        }
        mask
    }

    /// Plan 376D: Set the shared TypeStore for cross-module type inference.
    pub fn set_shared_type_store(
        &mut self,
        store: Option<Arc<std::sync::RwLock<auto_lang_core::types::TypeStore>>>,
    ) {
        self.shared_type_store = store;
    }

    /// Extract the type name from a constructor expression.
    fn extract_tag_or_ctor_type(expr: &Expr) -> Option<AutoStr> {
        match expr {
            Expr::Call(call) => {
                if let Expr::Ident(name) = call.name.as_ref() {
                    Some(name.clone())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Get Database reference (Phase 066)
    pub fn db(&self) -> Option<&Arc<RwLock<Database>>> {
        self.db.as_ref()
    }

    // =========================================================================
    // Plan 151: Tauri IPC Mode - Global Variable Support
    // =========================================================================

    /// Register a global variable (top-level var declaration)

    /// PLAN-018: register with declared type(全局 List 接收者识别)。
    pub fn register_global_var_typed(&mut self, name: AutoStr, ty: Type) {
        self.global_vars.insert(name.clone());
        self.global_var_types.insert(name, ty);
    }

    /// Check if a variable is a global variable
    pub fn is_global_var(&self, name: &AutoStr) -> bool {
        self.global_vars.contains(name)
    }

    /// Plan 523 H5: 全局变量字面量初始化判定——数值/布尔/字符/字符串
    /// 字面量走 std const 通道 `static X: Mutex<T> = Mutex::new(lit);`
    /// （Rust 1.63+ const Mutex::new，产物零外部依赖——once_cell 导入使
    /// 独立 rustc 产物 E0433，b42/b43 考古）。非字面量保留 Lazy 形态。
    fn global_store_is_const_init(store: &Store) -> bool {
        matches!(
            &store.expr,
            Expr::Int(_)
                | Expr::Uint(_)
                | Expr::Float(_, _)
                | Expr::Double(_, _)
                | Expr::Bool(_)
                | Expr::Char(_)
                | Expr::Str(_)
                | Expr::CStr(_)
        )
    }

    /// Get the uppercase name for a global variable static
    pub fn global_var_static_name(&self, name: &AutoStr) -> String {
        name.to_uppercase().to_string()
    }

    // =========================================================================
    // Phase 066: Unified Helper Methods (Universe or Database)
    // =========================================================================

    /// Look up metadata by name (works with Universe or Database)
    /// Phase 066: Unified helper for Database/Universe access
    fn lookup_meta(&self, name: &str) -> Option<Rc<auto_lang_core::scope::Meta>> {
        // Plan 091: Use Database only
        if let Some(db) = &self.db {
            // New path: Database
            if let Ok(db) = db.try_read() {
                // Search through symbol tables for the symbol
                for (_sid, table) in db.get_all_symbol_tables() {
                    if let Some(meta) = table.symbols.get(name) {
                        return Some(meta.clone());
                    }
                }
                None
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Look up type by name (works with Universe or Database)
    /// Phase 066: Unified helper for Database/Universe access
    #[allow(dead_code)]
    fn lookup_type(&self, _type_name: &AutoStr) -> Type {
        // Plan 091: Use Database only
        if let Some(_db) = &self.db {
            // New path: Database
            // NOTE: TypeInfoStore doesn't store type kind (enum/struct/union)
            // Return Type::Unknown for now (conservative approach)
            // TODO: Enhance Database to store type metadata (enum/struct/union)
            Type::Unknown
        } else {
            Type::Unknown
        }
    }

    fn indent(&mut self) {
        self.indent += 1;
    }

    fn dedent(&mut self) {
        self.indent -= 1;
    }

    fn print_indent(&self, out: &mut impl Write) -> AutoResult<()> {
        for _ in 0..self.indent {
            out.write(b"    ")?;
        }
        Ok(())
    }

    /// Emit a2r standard library import
    /// Uses the crate's a2r_std module instead of embedding
    fn emit_a2r_stdlib(&self, out: &mut impl Write) -> AutoResult<()> {
        writeln!(out, "// Auto-generated by a2r transpiler")?;
        if self.emit_allow_pragma {
            writeln!(out, "#![allow(dead_code, unreachable_code, unused_imports, unused_mut, unused_parens, unused_assignments, unused_variables)]")?;
        }
        writeln!(out)?;
        Ok(())
    }

    // is_enum_type() moved to unified helper methods (line 83)
    // Old implementation removed in Phase 066

    /// Plan 373: Check if a type represents an async result (Future/~Result).
    /// Plan 382 (A.1): `Type::Result` is produced ONLY by `!T` (Plan 204 —
    /// SYNCHRONOUS `Result<T, Box<dyn Error>>`); async is `~T` → GenericInstance
    /// ("Future"). Treating `!T` as async made sync functions async + inserted
    /// `.await` (regression since d269a92d). Exclude Type::Result here.
    fn type_is_async(ty: &Type) -> bool {
        matches!(ty, Type::Handle { .. })
            || matches!(ty, Type::GenericInstance(inst) if inst.base_name == "Future")
    }

    /// Plan 364 Phase 8 F1: Does this for-loop iterable produce a `~Stream<T>`
    /// (i.e. `impl futures::Stream`)? If so, the `for` loop must be rewritten to
    /// `while let Some(x) = stream.next().await` because `impl Stream` does not
    /// implement `IntoIterator`. Only bare-name function calls are checked
    /// (qualified method-call streams are rare and can be added later).
    fn iterable_is_stream(&self, range: &Expr) -> bool {
        if let Expr::Call(call) = range {
            if let Expr::Ident(fname) = call.name.as_ref() {
                if let Some(ret) = self.fn_ret_types.get(fname.as_str()) {
                    // Plan 417-D2: ~Iter<T> generator calls ride the same
                    // stream consumption path — the generator body is wrapped
                    // in async_stream::stream! (a Stream, not an Iterator), so
                    // for-in must become the `while let ... .await` form and
                    // main must go async, exactly like ~Stream.
                    return matches!(ret,
                        Type::GenericInstance(inst)
                            if matches!(inst.base_name.as_str(), "Stream" | "Iter"));
                }
            }
        }
        false
    }

    /// Plan 018 §14 W2: is this Store (`var g = <expr>`) a Mutex guard binding?
    /// Detects `var guard = self.cache.lock().unwrap()` — the pattern whose
    /// `is guard.get(k) { None -> {} }` scrutinee would otherwise keep the
    /// guard alive past a later `lock()` in the same fn (deadlock).
    fn store_is_lock_guard(store: &Store) -> bool {
        // `var` storage only (guards are locals).
        if !matches!(store.kind, auto_lang_core::ast::StoreKind::Var) {
            return false;
        }
        // expr is `X.lock().unwrap()` — a Call whose callee is `X.lock()` and
        // method name is unwrap (or a direct `.lock()` for non-unwrap users).
        match &store.expr {
            Expr::Call(call) => {
                if let Expr::Dot(_, method) = call.name.as_ref() {
                    return method.as_str() == "lock" || method.as_str() == "unwrap";
                }
                false
            }
            _ => false,
        }
    }

    /// Plan 018 §14 W2: if the `is` scrutinee is `guard.method(args)` where
    /// guard is an Ident receiver, return the guard name. The scrutinee is a
    /// Call (`guard.get(k)`), whose callee is a Dot(Ident, method).
    fn is_scrutinee_receiver(is_stmt: &Is) -> Option<AutoStr> {
        match &is_stmt.target {
            Expr::Call(call) => {
                if let Expr::Dot(obj, _) = call.name.as_ref() {
                    if let Expr::Ident(name) = obj.as_ref() {
                        return Some(name.clone());
                    }
                }
                None
            }
            Expr::Dot(obj, _) => {
                if let Expr::Ident(name) = obj.as_ref() {
                    Some(name.clone())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Plan 018 §14 W2: does any statement in the slice reference the ident
    /// (as a bare name, or as a member receiver / call arg)? Shallow scan —
    /// covers the common guard-reuse patterns (guard.get/guard.insert/guard
    /// passed as an arg).
    fn stmts_reference_ident(stmts: &[Stmt], ident: &AutoStr) -> bool {
        for stmt in stmts {
            if Self::stmt_references_ident(stmt, ident) {
                return true;
            }
        }
        false
    }

    /// PLAN-010 T2: best-effort Option/Result-ness of an expression's type.
    /// Some(true) = Option/Result; Some(false) = known non-optional type;
    /// None = unknown (callers fall back to the legacy untyped lowering).
    fn expr_type_is_option_like(&self, e: &Expr) -> Option<bool> {
        let ty = match e {
            Expr::Ident(n) => match self.local_var_types.get(n.as_str()) {
                Some(t) => t.clone(),
                None => self.infer_type_from_expr(e),
            },
            _ => self.infer_type_from_expr(e),
        };
        match ty {
            Type::Option(_) | Type::Result(_) => Some(true),
            Type::Unknown => None,
            _ => Some(false),
        }
    }

    /// Plan musk-022: does this function body contain a `yield` expression?
    fn scan_body_has_yield(body: &Body) -> bool {
        body.stmts.iter().any(Self::stmt_has_yield)
    }

    fn stmt_has_yield(stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Expr(e) => Self::expr_has_yield(e),
            Stmt::Return(e) => Self::expr_has_yield(e),
            Stmt::If(iff) => {
                iff.branches
                    .iter()
                    .any(|br| Self::expr_has_yield(&br.cond) || Self::scan_body_has_yield(&br.body))
                    || iff
                        .else_
                        .as_ref()
                        .map_or(false, |b| Self::scan_body_has_yield(b))
            }
            Stmt::For(f) => Self::expr_has_yield(&f.range) || Self::scan_body_has_yield(&f.body),
            Stmt::Block(b) => Self::scan_body_has_yield(b),
            _ => false,
        }
    }

    fn expr_has_yield(expr: &Expr) -> bool {
        match expr {
            Expr::Yield(_) => true,
            Expr::View(e)
            | Expr::Mut(e)
            | Expr::Move(e)
            | Expr::Take(e)
            | Expr::Unary(_, e)
            | Expr::Some(e)
            | Expr::Ok(e)
            | Expr::Err(e)
            | Expr::ErrorPropagate(e)
            | Expr::BoxExpr(e)
            | Expr::ArcExpr(e) => Self::expr_has_yield(e),
            Expr::Bina(lhs, _, rhs) => Self::expr_has_yield(lhs) || Self::expr_has_yield(rhs),
            Expr::NullCoalesce(a, b) => Self::expr_has_yield(a) || Self::expr_has_yield(b),
            Expr::Dot(receiver, _) => Self::expr_has_yield(receiver),
            Expr::Call(call) => {
                Self::expr_has_yield(&call.name)
                    || call.args.args.iter().any(|arg| match arg {
                        auto_lang_core::ast::Arg::Pos(e) | auto_lang_core::ast::Arg::Pair(_, e) => {
                            Self::expr_has_yield(e)
                        }
                        _ => false,
                    })
            }
            Expr::Index(t, i) => Self::expr_has_yield(t) || Self::expr_has_yield(i),
            Expr::Array(elems) | Expr::Tuple(elems) => elems.iter().any(Self::expr_has_yield),
            Expr::Await { expr: e, .. } | Expr::Go { expr: e } => Self::expr_has_yield(e),
            _ => false,
        }
    }

    /// Plan 204 Phase 1D: Emit all statements in a loop body.
    /// Previously, only Stmt::Expr and Stmt::Store were handled, silently
    /// dropping other statement types (nested loops, if, break, return, etc.)
    fn emit_loop_body(&mut self, body: &Body, sink: &mut Sink) -> AutoResult<()> {
        // PLAN-998 (resources-observe): a per-iteration step check at the
        // loop head — the budget/cancel knobs bite inside real spins.
        // Profile-gated; default bytes untouched.
        if self.res_on() {
            self.res_mark();
            self.print_indent(&mut sink.body)?;
            sink.body.write(b"__a2r_step();\n")?;
        }
        for (i, stmt) in body.stmts.iter().enumerate() {
            sink.record();
            if i < body.source_lines.len() {
                sink.set_source_line(body.source_lines[i]);
            }
            self.print_indent(&mut sink.body)?;
            match stmt {
                Stmt::Expr(expr) => {
                    self.expr(expr, &mut sink.body)?;
                    sink.body.write(b";\n")?;
                }
                Stmt::Store(store) => {
                    self.store(store, &mut sink.body)?;
                    sink.body.write(b";\n")?;
                }
                Stmt::EmptyLine(n) => {
                    for _ in 0..*n {
                        sink.body.write(b"\n")?;
                    }
                }
                Stmt::Break => {
                    sink.body.write(b"break;\n")?;
                }
                _ => {
                    self.stmt(stmt, sink)?;
                    sink.body.write(b"\n")?;
                }
            }
        }
        sink.record();
        Ok(())
    }

    // Is statement (pattern matching)
    /// Write match arm body inline into a generic Write (for is-as-expression).
    fn write_body_inline(&mut self, body: &Body, out: &mut impl Write) -> AutoResult<()> {
        if body.stmts.len() == 1 {
            match &body.stmts[0] {
                Stmt::Expr(expr) => {
                    self.expr(expr, out)?;
                    // Auto-coerce &str literal to String in String-returning match arms
                    if self.ret_type_needs_string_coercion()
                        && self.expr_needs_string_coercion(expr)
                    {
                        write!(out, ".to_string()")?;
                    }
                }
                Stmt::Return(ret) => {
                    self.write_return_expr(ret, out, false)?;
                }
                _ => write!(out, "{{ }}")?,
            }
        } else if body.stmts.is_empty() {
            write!(out, "{{}}")?;
        } else {
            write!(out, "{{ ")?;
            for stmt in &body.stmts {
                match stmt {
                    Stmt::Expr(expr) => {
                        self.expr(expr, out)?;
                        write!(out, "; ")?;
                    }
                    Stmt::Return(ret) => {
                        self.write_return_expr(ret, out, true)?;
                        write!(out, " ")?;
                    }
                    Stmt::Break => write!(out, "break; ")?,
                    Stmt::Continue => write!(out, "continue; ")?,
                    _ => {}
                }
            }
            write!(out, "}}")?;
        }
        Ok(())
    }

    /// Plan 032 G2-core: is-arm body with mixed-arm normalization — when any
    /// sibling arm is a multi-stmt block, a single value-bearing Expr arm
    /// must be wrapped as `{ expr; }` (statement-position match, E0308
    /// otherwise). Value-bearing = a METHOD CALL (`m.insert(...)` returns
    /// Option, `tx.send(...)` …); println-style free-fn calls and literals
    /// are unit/common and stay inline (wrapping them only churns goldens).
    /// Return arms diverge and stay inline.
    fn write_is_arm_body(
        &mut self,
        body: &Body,
        sink: &mut Sink,
        has_block_arm: bool,
    ) -> AutoResult<()> {
        let is_value_bearing_method_call = matches!(body.stmts.first(),
            Some(Stmt::Expr(Expr::Call(c)))
                if matches!(c.name.as_ref(),
                    Expr::Dot(_, _) | Expr::Bina(_, Op::Dot, _)));
        if has_block_arm && body.stmts.len() == 1 && is_value_bearing_method_call {
            sink.body.write(b"{ ")?;
            self.write_match_arm_body(body, sink)?;
            sink.body.write(b"; }")?;
            Ok(())
        } else {
            self.write_match_arm_body(body, sink)
        }
    }

    /// Write a match arm body: single expression inline, or block for multiple statements
    fn write_match_arm_body(&mut self, body: &Body, sink: &mut Sink) -> AutoResult<()> {
        if body.stmts.is_empty() {
            sink.body.write(b"{}")?;
        } else if body.stmts.len() == 1 {
            // Single statement: write inline
            match &body.stmts[0] {
                Stmt::Expr(expr) => {
                    self.expr(expr, &mut sink.body)?;
                    // Auto-coerce &str literal to String in String-returning match arms
                    if self.ret_type_needs_string_coercion()
                        && self.expr_needs_string_coercion(expr)
                    {
                        sink.body.write(b".to_string()")?;
                    }
                }
                Stmt::Return(ret) => {
                    self.write_return_expr(ret, &mut sink.body, false)?;
                }
                _ => {
                    // For other statement types, use a block
                    sink.body.write(b"{\n")?;
                    self.indent();
                    for stmt in &body.stmts {
                        self.print_indent(&mut sink.body)?;
                        self.stmt(stmt, sink)?;
                        if matches!(stmt, Stmt::Expr(_)) {
                            sink.body.write(b";")?;
                        }
                        sink.body.write(b"\n")?;
                    }
                    self.dedent();
                    self.print_indent(&mut sink.body)?;
                    sink.body.write(b"}")?;
                }
            }
        } else {
            // Multiple statements: use a block
            sink.body.write(b"{\n")?;
            self.indent();
            for stmt in &body.stmts {
                self.print_indent(&mut sink.body)?;
                self.stmt(stmt, sink)?;
                if matches!(stmt, Stmt::Expr(_)) {
                    sink.body.write(b";")?;
                }
                sink.body.write(b"\n")?;
            }
            self.dedent();
            self.print_indent(&mut sink.body)?;
            sink.body.write(b"}")?;
        }
        Ok(())
    }

    /// Plan 380: true when an `is`-match scrutinee is a call whose `Some(x)`
    /// binding is `&str` (strip_prefix / strip_suffix / to_str → Option<&str>).
    /// Used to record bound vars as StrSlice so call-site auto-borrows don't
    /// append `.as_str()` (E0658 str_as_str).
    /// Plan 396 §2.2: true when the is-scrutinee yields a by-value iterator
    /// (only fs.read_dir today — std::fs::ReadDir has no &IntoIterator impl).
    fn is_by_value_iter_scrutinee(target: &Expr) -> bool {
        if let Expr::Call(call) = target {
            if let Expr::Dot(obj, method) = call.name.as_ref() {
                if let Expr::Ident(m) = obj.as_ref() {
                    return m.as_str() == "fs" && method.as_str() == "read_dir";
                }
            }
        }
        false
    }

    fn is_str_returning_scrutinee(target: &Expr) -> bool {
        if let Expr::Call(call) = target {
            let m = match call.name.as_ref() {
                Expr::Dot(_, method) => Some(method.as_str()),
                Expr::Ident(n) => Some(n.as_str()),
                _ => None,
            };
            matches!(
                m,
                Some("strip_prefix") | Some("strip_suffix") | Some("to_str")
            )
        } else {
            false
        }
    }

    /// Plan 032 G2-core: the is-scrutinee is `<expr>.get(...)` — Rust's
    /// Map/Vec/Value `get` returns `Option<&V>`, so a `Some(x)` arm binds
    /// `x: &V`. Covers both method-callee AST shapes (Dot and Bina-Dot).
    /// No-arg `.get()` (e.g. slice windows) is excluded — requires ≥1 arg.
    fn is_borrowing_get_scrutinee(target: &Expr) -> bool {
        if let Expr::Call(call) = target {
            if call.args.args.is_empty() {
                return false;
            }
            let m = match call.name.as_ref() {
                Expr::Dot(_, method) => Some(method.as_str()),
                Expr::Bina(_, Op::Dot, method) => {
                    if let Expr::Ident(m) = method.as_ref() {
                        Some(m.as_str())
                    } else {
                        None
                    }
                }
                _ => None,
            };
            matches!(m, Some("get"))
        } else {
            false
        }
    }

    /// Plan 032 G2-core: collect the `Some(x)` pattern binding names of an
    /// is-arm's pattern list into `get_ref_bindings` (call only when the
    /// scrutinee passed `is_borrowing_get_scrutinee`). Three pattern shapes:
    /// OptionPattern (the parser's canonical Some(x)/None), Expr::Some, and a
    /// Call named Some.
    fn register_get_ref_bindings(&mut self, patterns: &[Expr]) {
        for pat in patterns {
            match pat {
                Expr::OptionPattern(oc) => {
                    if let Some(b) = &oc.binding {
                        self.get_ref_bindings.insert(b.clone());
                    }
                }
                Expr::Some(inner) => {
                    if let Expr::Ident(b) = inner.as_ref() {
                        self.get_ref_bindings.insert(b.clone());
                    }
                }
                Expr::Call(c)
                    if matches!(c.name.as_ref(),
                    Expr::Ident(n) if n.as_str() == "Some") =>
                {
                    if let Some(auto_lang_core::ast::Arg::Pos(Expr::Ident(b))) = c.args.args.first() {
                        self.get_ref_bindings.insert(b.clone());
                    }
                }
                _ => {}
            }
        }
    }

    /// True when the is-scrutinee resolves to `Option<Spec>` / `Result<Spec>`
    /// (or a bare `Spec`) — `Some(x)` then binds `x` to a `Box<dyn Trait>`,
    /// which has no Clone impl (call-site auto-clone would be E0599).
    fn is_spec_returning_scrutinee(&self, target: &Expr) -> bool {
        if let Expr::Call(call) = target {
            let name = match call.name.as_ref() {
                Expr::Ident(n) => Some(n.as_str().to_string()),
                Expr::Dot(_, m) => Some(m.as_str().to_string()),
                _ => None,
            };
            if let Some(n) = name {
                return self
                    .fn_ret_types
                    .get(n.as_str())
                    .map(|t| {
                        match t {
                            Type::Spec(_) => true,
                            Type::Option(inner) | Type::Result(inner) => {
                                matches!(inner.as_ref(), Type::Spec(_))
                                // Plan 380: on the single-file CLI path a
                                // cross-module spec can be typed `User(Role)`
                                // (spec_decls knows it's a spec) rather than
                                // `Spec(Role)`.
                                || (if let Type::User(usr) = inner.as_ref() {
                                    self.spec_decls.contains_key(&usr.name)
                                } else { false })
                            }
                            _ => false,
                        }
                    })
                    .unwrap_or(false);
            }
        }
        false
    }

    /// Plan 016 Phase A A.4: detect `json.parse(x)` scrutinee expression.
    fn is_json_parse_scrutinee(&self, target: &Expr) -> bool {
        if let Expr::Call(call) = target {
            matches!(call.name.as_ref(),
                Expr::Dot(obj, m) if m.as_str() == "parse"
                    && matches!(obj.as_ref(), Expr::Ident(n) if n.as_str() == "json" || n.as_str() == "Json"))
                || matches!(call.name.as_ref(),
                    Expr::Bina(obj, op, m) if matches!(op, Op::Dot)
                        && matches!(m.as_ref(), Expr::Ident(mm) if mm.as_str() == "parse")
                        && matches!(obj.as_ref(), Expr::Ident(n) if n.as_str() == "json" || n.as_str() == "Json"))
        } else {
            false
        }
    }

    /// Plan 610 ⑥: CTypeDesc → extern-block / Symbol-fn Rust type.
    fn c_abi_ffi_type(ty: &auto_bindgen::manifest::CTypeDesc) -> String {
        use auto_bindgen::manifest::CTypeDesc as T;
        match ty {
            T::Void => "()".to_string(),
            T::Bool => "bool".to_string(),
            T::Char | T::CStr => "*const std::os::raw::c_char".to_string(),
            T::Int => "i32".to_string(),
            T::UInt => "u32".to_string(),
            T::Long => "i64".to_string(),
            T::ULong => "u64".to_string(),
            T::Size => "usize".to_string(),
            T::Float => "f32".to_string(),
            T::Double => "f64".to_string(),
            T::Ptr => "*const std::os::raw::c_void".to_string(),
            T::PtrMut => "*mut std::os::raw::c_void".to_string(),
            T::FnPtr { .. } => "auto_bindgen_unsupported_fnptr".to_string(),
        }
    }

    /// Plan 610 ⑥: the wrapper (Auto-side) parameter type for one manifest
    /// param when it differs from the ffi type (Auto int is i64; the ABI edge
    /// is i32 with a width cast at the raw call).
    fn c_abi_wrapper_param(ty: &auto_bindgen::manifest::CTypeDesc) -> Option<&'static str> {
        use auto_bindgen::manifest::CTypeDesc as T;
        match ty {
            T::Int => Some("i64"),
            T::Float => Some("f64"),
            T::CStr => Some("&str"),
            _ => None,
        }
    }

    /// PLAN-010 T2: is this expression already an Option/Result constructor
    /// shape (Some/None/Ok/Err)? Mirrors write_return_expr's
    /// already_option_shaped predicate — such exprs must never get an
    /// additional implicit `Some(...)` tail wrap.
    fn expr_is_option_shaped(expr: &Expr) -> bool {
        match expr {
            Expr::Some(_) | Expr::None | Expr::Ok(_) => true,
            Expr::Call(c) => matches!(c.name.as_ref(),
                Expr::Ident(n) if matches!(n.as_str(), "Some" | "Ok" | "None" | "Err")),
            Expr::Ident(n) => matches!(n.as_str(), "Some" | "None" | "Ok" | "Err"),
            _ => false,
        }
    }

    fn is_returnable(&self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Expr(expr) => {
                match expr {
                    // Void function calls are not returnable
                    Expr::Call(call) => {
                        if let Expr::Ident(name) = call.name.as_ref() {
                            if name == "print" || name == "println" || name == "write" {
                                return false;
                            }
                        }
                        true
                    }
                    // Nil/Null are not valid return expressions
                    Expr::Nil | Expr::Null => false,
                    // All other expressions (literals, operators, etc.) are returnable
                    _ => true,
                }
            }
            // Node (struct constructor parsed as component) is returnable
            Stmt::Node(_) => true,
            // Is (match expression) is returnable
            Stmt::Is(_) => true,
            // Plan 417-E4 调查: a tail if WITH an else carries the fn's value
            // (`if c { a } else { b }` as implicit return) — returnable.
            Stmt::If(if_) => if_.else_.is_some(),
            // Return statement already provides a value — no tail expression needed
            Stmt::Return(_) => true,
            _ => false,
        }
    }

    /// Plan 373: Detect whether a method body mutates `self` (either by direct
    /// field assignment `self.x = ...` or by calling a mutating method on a
    /// self-field like `self.vec.push(...)`). If so, the method needs `&mut self`.
    /// Plan 373: Seed known external (handwritten-Rust) struct-variant enums.
    /// These are enums whose .at port uses tuple syntax (because AutoVM can't
    /// destructure struct variants) but whose real Rust definition uses struct
    /// variants. We register the field names so construction sites emit
    /// `Type::Variant { field: val }` instead of `Type::Variant(val)`.
    fn seed_known_struct_enum_variants(&mut self) {
        let known: &[(&str, &str, &[&str])] = &[
            ("ContentBlock", "Text", &["text"]),
            ("ContentBlock", "ToolUse", &["id", "name", "input"]),
            (
                "ContentBlock",
                "ToolResult",
                &["tool_use_id", "content", "is_error"],
            ),
            // Plan 018 §Phase 3.3: auto_atom::AtomError::InvalidType is a
            // struct variant ({ expected, found }). Register it so .at
            // construction `AtomError.InvalidType("String", format!(...))`
            // emits struct syntax `AtomError::InvalidType { expected: ..., found: ... }`
            // instead of tuple syntax (E0599 no such struct variant).
            ("AtomError", "InvalidType", &["expected", "found"]),
        ];
        for (type_name, variant_name, fields) in known {
            self.enum_struct_variants.insert(
                ((*type_name).into(), (*variant_name).into()),
                fields.iter().map(|f| f.to_string().into()).collect(),
            );
            // Also register the enum name so construction sites recognize it as
            // a tag/enum type (needed in single-file mode where the enum is
            // imported from another module and not in tag_types yet).
            self.tag_types.insert((*type_name).into());
            self.known_enum_names.insert((*type_name).into());
        }
    }

    /// Plan 384 A3: Load extern function signatures from a sidecar `.at` file
    /// pointed to by the `A2R_EXTERN_SIGS` env var. The sidecar contains only
    /// `fn` declarations (no bodies) — e.g. describing an `extern_impl.rs`
    /// glue layer. We parse it and register each fn's param types (including
    /// `@T` → `Type::Reference`) into `fn_param_types` / `fn_ret_types`, so
    /// call sites can borrow owned args (`&arg`) against `&T` params. Errors
    /// are non-fatal (best-effort): a bad sidecar is ignored with a warning.
    fn load_extern_sigs(&mut self) {
        let path = match std::env::var("A2R_EXTERN_SIGS") {
            Ok(p) if !p.is_empty() => p,
            _ => return,
        };
        let code = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!(
                    "[a2r] warning: A2R_EXTERN_SIGS read failed ({}): {}",
                    path, e
                );
                return;
            }
        };
        let mut parser = auto_lang_core::parser::Parser::from(code.as_str());
        parser.set_dest(auto_lang_core::parser::CompileDest::TransRust);
        let ast = match parser.parse() {
            Ok(a) => a,
            Err(e) => {
                eprintln!("[a2r] warning: A2R_EXTERN_SIGS parse failed: {}", e);
                return;
            }
        };
        for stmt in &ast.stmts {
            if let Stmt::Fn(fn_decl) = stmt {
                let param_types: Vec<Type> = fn_decl.params.iter().map(|p| p.ty.clone()).collect();
                self.fn_param_types
                    .insert(fn_decl.name.clone(), param_types.clone());
                if let Some(parent) = &fn_decl.parent {
                    let qualified: AutoStr = format!("{}.{}", parent, fn_decl.name).into();
                    self.fn_param_types.insert(qualified, param_types);
                }
                self.fn_ret_types
                    .insert(fn_decl.name.clone(), fn_decl.ret.clone());
            }
        }
    }

    /// Only transpiles dirty fragments, caches results in Database
    pub fn trans_incremental(
        &mut self,
        session: &mut auto_lang_core::compile::CompileSession,
        file_id: auto_lang_core::database::FileId,
    ) -> AutoResult<std::collections::HashMap<auto_lang_core::database::FragId, String>> {
        use std::collections::HashMap;

        let db = session.db();

        // Get dirty fragments for the file
        let dirty_frags = {
            let db_read = db.read().unwrap();
            let all_frags = db_read.get_fragments_by_file(file_id);
            all_frags
                .into_iter()
                .filter(|frag| db_read.is_fragment_dirty(frag))
                .collect::<Vec<_>>()
        };

        let mut results = HashMap::new();

        for frag_id in dirty_frags {
            let frag_ast = {
                let db_read = db.read().unwrap();
                db_read.get_fragment(&frag_id)
            };

            if let Some(fn_ast) = frag_ast {
                // Transpile the function
                let mut sink = Sink::new(AutoStr::from(format!("{:?}", frag_id)));
                self.fn_decl(&fn_ast, &mut sink)?;
                let output = String::from_utf8(sink.done()?.to_vec())
                    .map_err(|e| format!("Invalid UTF-8: {}", e))?;

                results.insert(frag_id.clone(), output);

                // Mark as transpiled
                db.write().unwrap().mark_transpiled(&frag_id);
            }
        }

        Ok(results)
    }

    // =========================================================================
    // Post-processing: text-level fixes applied after code generation
    // Replaces the fix_transpiled.py Python script for Group B patterns
    // =========================================================================

    /// Infer variable types for a single function body and populate local_var_types.
    fn infer_fn_body(&mut self, ctx: &mut auto_lang_core::infer::InferenceContext, fn_decl: &Fn) {
        use auto_lang_core::infer::stmt::check_body;

        // Push scope, bind params, run check_body (without popping), extract types.
        ctx.push_scope();
        for param in &fn_decl.params {
            let ty = if !matches!(param.ty, Type::Unknown) {
                param.ty.clone()
            } else {
                Type::Unknown
            };
            ctx.bind_var(param.name.clone(), ty);
        }
        ctx.current_ret = Some(fn_decl.ret.clone());

        // Run inference on the body (may push/pop inner scopes for if/for blocks,
        // but function-level locals persist in our pushed scope).
        let _ = check_body(ctx, &fn_decl.body);

        // Extract all variable types from the function-level scope.
        if let Some(scope) = ctx.scopes.last() {
            for (name, ty) in scope.iter() {
                if !matches!(ty, Type::Unknown) {
                    self.local_var_types.insert(name.clone(), ty.clone());
                }
            }
        }

        ctx.pop_scope();
    }
}

lazy_static::lazy_static! {
    static ref RUST_REGEX_CACHE: std::sync::Mutex<std::collections::HashMap<String, regex::Regex>> =
        std::sync::Mutex::new(std::collections::HashMap::new());

    // Plan 014 Layer 3: per-process counters for post_process fix_* triggers.
    // Gated by env A2R_FIX_COUNTS=1: at the end of post_process each fix that
    // actually rewrote the output is tallied here, then printed as
    // `[fix-count] <name>=<n>` lines so a multi-file transpile run can be
    // aggregated (quantifies how much a2r still papers over vs skill-corrected
    // source, plan 014 预期效果 3).
    static ref FIX_COUNTS: std::sync::Mutex<std::collections::HashMap<String, u64>> =
        std::sync::Mutex::new(std::collections::HashMap::new());
}

fn cached_regex(pattern: &str) -> Option<regex::Regex> {
    let mut cache = RUST_REGEX_CACHE.lock().unwrap();
    if let Some(re) = cache.get(pattern) {
        return Some(re.clone());
    }
    match regex::Regex::new(pattern) {
        Ok(re) => {
            cache.insert(pattern.to_string(), re.clone());
            Some(re)
        }
        Err(_) => None,
    }
}

/// Helper: extract capture group 1 from all regex matches, return as HashSet.
fn regex_captures(content: &str, pattern: &str) -> std::collections::HashSet<String> {
    let mut result = std::collections::HashSet::new();
    if let Some(re) = cached_regex(pattern) {
        for caps in re.captures_iter(content) {
            if let Some(m) = caps.get(1) {
                result.insert(m.as_str().to_string());
            }
        }
    }
    result
}

/// Helper: extract capture group 1 from all regex matches, return as Vec.
fn regex_captures_vec(content: &str, pattern: &str) -> Vec<String> {
    let mut result = Vec::new();
    if let Some(re) = cached_regex(pattern) {
        for caps in re.captures_iter(content) {
            if let Some(m) = caps.get(1) {
                result.push(m.as_str().to_string());
            }
        }
    }
    result
}

impl Trans for RustTrans {
    fn trans(&mut self, ast: Code, sink: &mut Sink) -> AutoResult<()> {
        // Phase 1: Emit file header with a2r standard library (includes #![allow] pragma)
        self.emit_a2r_stdlib(&mut sink.body)?;

        // Plan 373: Seed known external (handwritten-Rust) struct-variant enums.
        // These enums are declared with tuple syntax in .at (because AutoVM can't
        // destructure struct variants), but the real Rust enum they link against
        // uses struct variants. We register them here so construction sites emit
        // struct syntax `Type::Variant { field: val, ... }` instead of tuple.
        self.seed_known_struct_enum_variants();

        // Plan 384 A3: Load extern function signatures from an optional sidecar
        // .at file (env A2R_EXTERN_SIGS). The sidecar contains only `fn`
        // declarations (no bodies) describing the glue-layer stubs (e.g.
        // extern_impl.rs) so that call sites can do reference-aware injection
        // (`&arg` for `@T` params). Loaded before any emission so all call
        // sites benefit.
        self.load_extern_sigs();

        // Plan 204 Phase 3: Pre-scan for !T / Result<T,E> return types to determine Err trait need
        for stmt in &ast.stmts {
            if let Stmt::Fn(fn_decl) = stmt {
                if matches!(fn_decl.ret, Type::Result(_))
                    || matches!(&fn_decl.ret, Type::GenericInstance(inst) if inst.base_name == "Result")
                {
                    self.needs_err_trait = true;
                    break;
                }
            }
        }

        // Plan 013 (B1/BUG3): Pre-scan for ALL locally-declared type names
        // (struct/enum/tag/union) so expression-position construction is never
        // spuriously crate-prefixed. Must run before any emission so forward
        // references (a type used before its declaration) resolve correctly.
        for stmt in &ast.stmts {
            match stmt {
                Stmt::TypeDecl(td) => {
                    self.local_struct_types.insert(td.name.clone());
                }
                Stmt::EnumDecl(ed) => {
                    self.local_struct_types.insert(ed.name.clone());
                }
                Stmt::Tag(td) => {
                    self.local_struct_types.insert(td.name.clone());
                }
                Stmt::Union(u) => {
                    self.local_struct_types.insert(u.name.clone());
                }
                _ => {}
            }
        }

        // PLAN-009 T1 (F1, 006 S2): pre-scan explicit derive surfaces of
        // locally declared types and the shape info of auto-derived ones, so
        // the auto-derive restriction at the TypeDecl/EnumDecl handlers is
        // order-independent and propagates through reference chains
        // (Wrapper → Inner → Grid). See type_cmp_mask/auto_cmp_mask below.
        for stmt in &ast.stmts {
            let (name, attrs, field_types): (AutoStr, &Vec<AutoStr>, Vec<&Type>) = match stmt {
                Stmt::TypeDecl(td) => (
                    td.name.clone(),
                    &td.attrs,
                    td.members.iter().map(|m| &m.ty).collect(),
                ),
                Stmt::EnumDecl(ed) => {
                    let mut payload_types: Vec<&Type> = Vec::new();
                    if let EnumKind::Homogeneous { payload_type } = &ed.kind {
                        payload_types.push(payload_type);
                    }
                    for item in &ed.items {
                        if let Some(pt) = &item.payload_type {
                            payload_types.push(pt);
                        }
                        for pt in &item.payload_types {
                            payload_types.push(pt);
                        }
                        for f in &item.fields {
                            payload_types.push(&f.field_type);
                        }
                    }
                    (ed.name.clone(), &ed.attrs, payload_types)
                }
                _ => continue,
            };
            let traits = Self::derive_traits_from_attrs(attrs);
            if !traits.is_empty() {
                // Explicit #[derive(...)] surface: verbatim passthrough at
                // emission; here it becomes the constraint set for containers
                // referencing this type. (Attrs WITHOUT a derive(...) attr are
                // treated as auto-shaped: manual trait impls, if any, are not
                // visible to the transpiler.)
                self.explicit_derive_traits.insert(name, traits);
            } else {
                let base = Self::shape_base_cmp_mask(&field_types);
                let mut refs: Vec<AutoStr> = Vec::new();
                for ty in &field_types {
                    Self::collect_local_type_names(ty, &self.local_struct_types, &mut refs);
                }
                self.local_auto_shapes.insert(name, (base, refs));
            }
        }

        // Pre-scan all function signatures for auto-borrow/auto-clone at call sites
        // Without this, functions declared after their callers won't have param type info
        for stmt in &ast.stmts {
            match stmt {
                Stmt::Fn(fn_decl) => {
                    let str_param_flags: Vec<bool> = fn_decl
                        .params
                        .iter()
                        .map(|p| matches!(p.ty, Type::StrFixed(_) | Type::StrSlice | Type::CStrLit))
                        .collect();
                    self.fn_str_param_indices
                        .insert(fn_decl.name.clone(), str_param_flags);

                    let struct_param_flags: Vec<bool> = fn_decl
                        .params
                        .iter()
                        .map(|p| !Self::is_copy_type(&p.ty))
                        .collect();
                    self.fn_struct_param_indices
                        .insert(fn_decl.name.clone(), struct_param_flags);

                    let int_param_flags: Vec<bool> = fn_decl
                        .params
                        .iter()
                        .map(|p| matches!(p.ty, Type::Int))
                        .collect();
                    self.fn_int_param_indices
                        .insert(fn_decl.name.clone(), int_param_flags);

                    // Plan 390 §11 Phase E (D-A): spec params need Box::new() at call
                    // sites — cache the flags in the prescan so callers declared *before*
                    // this fn still auto-box. (The emit-time insert at fn_decl emission
                    // only covers fns seen before the caller.)
                    let spec_param_flags: Vec<bool> = fn_decl
                        .params
                        .iter()
                        .map(|p| matches!(p.ty, Type::Spec(_)))
                        .collect();
                    self.fn_spec_param_indices
                        .insert(fn_decl.name.clone(), spec_param_flags);

                    let param_types: Vec<Type> =
                        fn_decl.params.iter().map(|p| p.ty.clone()).collect();
                    self.fn_param_types
                        .insert(fn_decl.name.clone(), param_types);

                    // Plan 389 R2: also cache the return type in the prescan so
                    // task state fields initialized from a fn reference
                    // (`cb = noop_event`) can infer their fn-pointer type even
                    // when the fn is declared *after* the task. (Emit-time
                    // registration below only covers fns seen before the task.)
                    self.fn_ret_types
                        .insert(fn_decl.name.clone(), fn_decl.ret.clone());

                    // C11 (Plan 018 §12 a2r-11): `mut p T` params are &mut refs —
                    // call sites must pass `&mut arg` (never arg.clone()). The
                    // emit-time registration (below) only covers fns emitted
                    // *before* the caller; prescan here makes call sites to
                    // fns declared *after* their caller (e.g. a helper fn at
                    // the bottom of the file) also inject &mut.
                    let mut_param_flags: Vec<bool> = fn_decl
                        .params
                        .iter()
                        .map(|p| p.mode == auto_lang_core::ast::ParamMode::Mut)
                        .collect();
                    self.fn_mut_params
                        .insert(fn_decl.name.clone(), mut_param_flags);
                }
                Stmt::SpecDecl(spec_decl) => {
                    // Plan 310 Phase 0.3: Pre-scan spec methods so that delegation
                    // `impl Spec for Type` generation (type_decl) can look them up
                    // regardless of declaration order. Without this, delegations to a
                    // spec declared *after* the type would miss the trait impl.
                    self.spec_decls
                        .insert(spec_decl.name.clone(), spec_decl.methods.clone());
                }
                Stmt::TypeDecl(type_decl) => {
                    // Also scan methods inside type declarations
                    let type_name = &type_decl.name;
                    for fn_decl in &type_decl.methods {
                        let str_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| {
                                matches!(p.ty, Type::StrFixed(_) | Type::StrSlice | Type::CStrLit)
                            })
                            .collect();
                        // Use qualified key "Type.method" to avoid cross-type overwrites
                        let qualified_key: AutoStr =
                            format!("{}.{}", type_name, fn_decl.name).into();
                        self.fn_str_param_indices
                            .insert(qualified_key.clone(), str_param_flags.clone());
                        // Also store unqualified for backward compat (last one wins)
                        self.fn_str_param_indices
                            .insert(fn_decl.name.clone(), str_param_flags);

                        let struct_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| !Self::is_copy_type(&p.ty))
                            .collect();
                        self.fn_struct_param_indices
                            .insert(qualified_key.clone(), struct_param_flags.clone());
                        self.fn_struct_param_indices
                            .insert(fn_decl.name.clone(), struct_param_flags);

                        let int_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| matches!(p.ty, Type::Int))
                            .collect();
                        self.fn_int_param_indices
                            .insert(qualified_key.clone(), int_param_flags.clone());
                        self.fn_int_param_indices
                            .insert(fn_decl.name.clone(), int_param_flags);

                        // Plan 390 §11 Phase E (D-A): spec params need Box::new() at
                        // call sites — mirror the str/struct/int qualified+unqualified
                        // key pattern so `r.register(t)` (Expr::Dot) resolves via the
                        // last-segment fallback (Fix B) to "Type.method".
                        let spec_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| matches!(p.ty, Type::Spec(_)))
                            .collect();
                        self.fn_spec_param_indices
                            .insert(qualified_key.clone(), spec_param_flags.clone());
                        self.fn_spec_param_indices
                            .insert(fn_decl.name.clone(), spec_param_flags);

                        let param_types: Vec<Type> =
                            fn_decl.params.iter().map(|p| p.ty.clone()).collect();
                        self.fn_param_types
                            .insert(qualified_key.clone(), param_types.clone());
                        self.fn_param_types
                            .insert(fn_decl.name.clone(), param_types);

                        // C11: same prescan for `mut p T` flags (see Stmt::Fn above).
                        let mut_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| p.mode == auto_lang_core::ast::ParamMode::Mut)
                            .collect();
                        self.fn_mut_params
                            .insert(fn_decl.name.clone(), mut_param_flags.clone());
                        self.fn_mut_params
                            .insert(qualified_key.clone(), mut_param_flags);
                    }
                }
                Stmt::Ext(ext) => {
                    // Plan 390 §11 Phase E (D-A): ext-block methods (e.g.
                    // `ext ToolRegistry { fn register(tool Tool) }`) are a separate
                    // Stmt::Ext, NOT inside Stmt::TypeDecl.methods — so the
                    // TypeDecl prescan above misses them. Mirror the same
                    // param-flag scans here (str/struct/int/spec/param_types/mut),
                    // using ext.target as the qualified-key prefix, so call sites
                    // `r.register(t)` resolve the spec-param auto-box via the
                    // last-segment fallback (Fix B).
                    let type_name = &ext.target;
                    for fn_decl in &ext.methods {
                        let qualified_key: AutoStr =
                            format!("{}.{}", type_name, fn_decl.name).into();

                        let str_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| {
                                matches!(p.ty, Type::StrFixed(_) | Type::StrSlice | Type::CStrLit)
                            })
                            .collect();
                        self.fn_str_param_indices
                            .insert(qualified_key.clone(), str_param_flags.clone());
                        self.fn_str_param_indices
                            .insert(fn_decl.name.clone(), str_param_flags);

                        let struct_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| !Self::is_copy_type(&p.ty))
                            .collect();
                        self.fn_struct_param_indices
                            .insert(qualified_key.clone(), struct_param_flags.clone());
                        self.fn_struct_param_indices
                            .insert(fn_decl.name.clone(), struct_param_flags);

                        let int_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| matches!(p.ty, Type::Int))
                            .collect();
                        self.fn_int_param_indices
                            .insert(qualified_key.clone(), int_param_flags.clone());
                        self.fn_int_param_indices
                            .insert(fn_decl.name.clone(), int_param_flags);

                        let spec_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| matches!(p.ty, Type::Spec(_)))
                            .collect();
                        self.fn_spec_param_indices
                            .insert(qualified_key.clone(), spec_param_flags.clone());
                        self.fn_spec_param_indices
                            .insert(fn_decl.name.clone(), spec_param_flags);

                        let param_types: Vec<Type> =
                            fn_decl.params.iter().map(|p| p.ty.clone()).collect();
                        self.fn_param_types
                            .insert(qualified_key.clone(), param_types.clone());
                        self.fn_param_types
                            .insert(fn_decl.name.clone(), param_types);

                        let mut_param_flags: Vec<bool> = fn_decl
                            .params
                            .iter()
                            .map(|p| p.mode == auto_lang_core::ast::ParamMode::Mut)
                            .collect();
                        self.fn_mut_params
                            .insert(fn_decl.name.clone(), mut_param_flags.clone());
                        self.fn_mut_params
                            .insert(qualified_key.clone(), mut_param_flags);
                    }
                }
                _ => {}
            }
        }

        // No custom Err trait — use Box<dyn std::error::Error> for !T error types

        // Plan 376 Pass 1: Pre-scan struct field types for assignment-time
        // type conversion (e.g., self.field = Some(&str) → Some(&str.to_string())).
        for stmt in &ast.stmts {
            if let Stmt::TypeDecl(td) = stmt {
                let fields: Vec<(AutoStr, Type)> = td
                    .members
                    .iter()
                    .map(|m| (m.name.clone(), m.ty.clone()))
                    .collect();
                if !fields.is_empty() {
                    self.struct_field_types.insert(td.name.clone(), fields);
                }
                // Plan 380: pre-register method return types so the trim-void
                // check (and other ret-type lookups) work regardless of
                // declaration order — e.g. `Memory.trim() void` must suppress
                // the str-trim `.to_string()` suffix even when a call to it
                // appears before its declaration (E0599 `()` Display).
                for method in &td.methods {
                    self.fn_ret_types
                        .insert(method.name.clone(), method.ret.clone());
                    let qualified: AutoStr = format!("{}.{}", td.name, method.name).into();
                    self.fn_ret_types.insert(qualified, method.ret.clone());
                }
            }
        }

        // Plan 376 Phase 2: Expression type inference pass.
        // For each function, run Auto's inference engine to determine the types
        // of local variables (including those inferred from expressions), then
        // populate local_var_types so codegen can make type-aware decisions.
        self.run_type_inference(&ast.stmts);

        // Phase 2: Split into declarations and main, preserving source line info
        self.global_lazy_used = false; // Plan 523 H5
        let mut decls: Vec<(Stmt, usize)> = Vec::new(); // (stmt, source_line)
        let mut main: Vec<(Stmt, usize)> = Vec::new(); // (stmt, source_line)

        let source_lines = ast.source_lines;
        for (i, stmt) in ast.stmts.into_iter().enumerate() {
            let line = source_lines.get(i).copied().unwrap_or(0);
            // Plan 151 / Fix: top-level let must go into main(), not module scope
            if let Stmt::Store(store) = &stmt {
                if matches!(store.kind, StoreKind::Var)
                    || matches!(store.kind, StoreKind::Shared)
                    || matches!(store.kind, StoreKind::Const)
                {
                    if matches!(store.kind, StoreKind::Var)
                        || matches!(store.kind, StoreKind::Shared)
                    {
                        self.register_global_var_typed(store.name.clone(), store.ty.clone());
                        // Plan 523 H5: 非字面量初始化的全局保留 Lazy 形态。
                        if !Self::global_store_is_const_init(store) {
                            self.global_lazy_used = true;
                        }
                    }
                    decls.push((stmt, line));
                } else {
                    // let → goes into main()
                    main.push((stmt, line));
                }
            } else if stmt.is_decl() {
                decls.push((stmt, line));
            } else {
                match stmt {
                    Stmt::For(_) => main.push((stmt, line)),
                    Stmt::If(_) => main.push((stmt, line)),
                    Stmt::Expr(_) => main.push((stmt, line)),
                    Stmt::Break => main.push((stmt, line)),
                    Stmt::Use(use_stmt) => {
                        sink.set_source_line(line);
                        self.use_stmt(&use_stmt, &mut sink.body)?;
                        sink.body.write(b"\n")?;
                    }
                    Stmt::Dep(dep) => {
                        // Record dep name so crate.func() → crate::func()
                        // Use separate set to avoid blocking use.rust import generation
                        self.dep_crates.insert(dep.name.clone());
                    }
                    Stmt::Fn(fn_decl) => {
                        // Plan 383: 收集顶层函数名，供 emit_borrow 识别函数引用。
                        self.function_names.insert(fn_decl.name.clone());
                    }
                    _ => {}
                }
            }
        }

        // Plan 151: Add once_cell imports if we have global variables.
        // Plan 523 H5: 字面量初始化的全局已改 std const static Mutex——
        // 仅当存在非字面量全局（Lazy 残留）时才引入 once_cell 依赖。
        if !self.global_vars.is_empty() {
            if self.global_lazy_used {
                sink.body.write(b"use once_cell::sync::Lazy;\n")?;
            }
            sink.body.write(b"use std::sync::Mutex;\n\n")?;
        }

        // Phase 3: Generate declarations
        for (i, (decl, line)) in decls.iter().enumerate() {
            sink.record();
            sink.set_source_line(*line);
            self.stmt(decl, sink)?;
            if i < decls.len() - 1 {
                // Add blank line between declarations
                // Check if we already end with a newline
                if sink.body.ends_with(b"\n") {
                    sink.body.write(b"\n")?;
                } else {
                    sink.body.write(b"\n\n")?;
                }
            }
        }
        sink.record();

        // Phase 4: Generate main function if needed
        if !main.is_empty() {
            if !decls.is_empty() {
                // Add blank line before main
                if sink.body.ends_with(b"\n") {
                    sink.body.write(b"\n")?;
                } else {
                    sink.body.write(b"\n\n")?;
                }
            }

            // Plan 163: Check for async (await) and generate #[tokio::main] if needed.
            // Plan 364 Phase 8 F1: also treat for-over-Stream as async, since the
            // rewrite injects `.next().await` (the static has_await_refs can't see it
            // because the .await is injected at transpile time, not present in the AST).
            // Plan 387: this Phase-4 path only runs when there is NO explicit
            // `fn main()` in source (main is synthesized here). Programs WITH an
            // explicit `fn main()` go through fn_decl() instead (Stmt::Fn → Phase 3),
            // which has its own actor-main handling at the `is_main_actor` branch.
            // Actor programs normally have an explicit main (they need it to spawn
            // and send), so the actor case below is rarely hit — but kept for
            // completeness. Both paths use multi_thread (NOT current_thread):
            // current_thread deadlocks when run_to_completion().await joins an actor
            // awaiting a sender drop that only happens after main returns. See the
            // detailed rationale in fn_decl()'s is_main_actor branch.
            let is_async = {
                let refs: Vec<&Stmt> = main.iter().map(|(s, _)| s).collect();
                self.program_has_actors
                    || Self::has_await_refs(&refs)
                    || self.body_has_stream_for(&refs)
            };
            if self.program_has_actors {
                sink.body.write(b"#[tokio::main]\n")?;
                sink.body.write(b"async fn main() {\n")?;
            } else if is_async {
                sink.body.write(b"#[tokio::main]\n")?;
                sink.body.write(b"async fn main() {\n")?;
            } else {
                sink.body.write(b"fn main() {\n")?;
            }
            self.indent();

            // Plan 387 §16: no `__rt` binding — spawn helpers are parameterless
            // (track_join uses a thread-local registry). Nothing to inject here.

            for (stmt, line) in main.iter() {
                sink.record();
                sink.set_source_line(*line);
                self.print_indent(&mut sink.body)?;

                match stmt {
                    Stmt::Expr(expr) => {
                        self.expr(expr, &mut sink.body)?;
                        sink.body.write(b";\n")?;
                    }
                    _ => {
                        self.stmt(stmt, sink)?;
                        match stmt {
                            Stmt::Store(_) => {
                                sink.body.write(b";\n")?;
                            }
                            _ => {}
                        }
                    }
                }
            }
            sink.record();

            // Plan 387 §16: let in-flight actor messages process before exit.
            // drain_all yields so already-sent messages get processed; mailboxes
            // close naturally when TaskRefs drop at end of main.
            if self.program_has_actors {
                self.print_indent(&mut sink.body)?;
                sink.body.write(b"a2r_std::task::drain_all().await;\n")?;
            }

            self.dedent();
            sink.body.write(b"}\n")?;
        }

        // PLAN-010 T2 (009 ledger 12_specs Arc 族): products referencing std
        // smart pointers (Arc/Mutex/Rc/RefCell/Cell) must resolve standalone —
        // inject the prelude imports once at file header. Skipped per line when
        // a use.rs import already brings the same name in (E0252).
        if !self.merge_mode {
            let text = String::from_utf8_lossy(&sink.body);
            // Text-level duplicate guard: the body may already carry explicit
            // or brace-grouped std imports emitted from use.rs statements or
            // global-var codegen (which don't register in self.uses).
            let has_text_use = |path: &str, names: &[&str]| {
                if text.contains(&format!("use {}::{{", path)) {
                    return true;
                }
                names
                    .iter()
                    .any(|n| text.contains(&format!("use {}::{};", path, n)))
            };
            let mut imports = String::new();
            if (text.contains("Arc") || text.contains("Mutex::"))
                && !has_text_use("std::sync", &["Arc", "Mutex"])
            {
                imports.push_str("#[allow(unused_imports)]\nuse std::sync::{Arc, Mutex};\n");
            }
            if text.contains("Rc::") || text.contains("Rc<") {
                if !has_text_use("std::rc", &["Rc"]) {
                    imports.push_str("#[allow(unused_imports)]\nuse std::rc::Rc;\n");
                }
            }
            if text.contains("RefCell") || text.contains("Cell::") || text.contains("Cell<") {
                if !has_text_use("std::cell", &["RefCell", "Cell"]) {
                    imports.push_str("#[allow(unused_imports)]\nuse std::cell::{RefCell, Cell};\n");
                }
            }
            if !imports.is_empty() {
                let import = imports.into_bytes();
                let body = &sink.body;
                let mut insert_pos = 0;
                for (i, line) in body.split(|&b| b == b'\n').enumerate() {
                    insert_pos += line.len() + 1;
                    if line.is_empty() && i > 0 {
                        break;
                    }
                }
                let mut new_body = Vec::with_capacity(sink.body.len() + import.len());
                new_body.extend_from_slice(&sink.body[..insert_pos]);
                new_body.extend_from_slice(&import);
                new_body.extend_from_slice(&sink.body[insert_pos..]);
                sink.body = new_body;
            }
        }

        // Add final newline only if not already ending with one
        if !sink.body.is_empty() && !sink.body.ends_with(b"\n") {
            sink.body.write(b"\n")?;
        }

        // Plan 270: Insert a2r_std import at file header if any a2r_std symbols were used.
        // Must be done AFTER all transpilation so a2r_std_used is accurate.
        // Plan 013 (B11): the import path depends on the output target. In
        // merge_mode (transpiling auto_lang's own sources) the runtime lives at
        // `auto_lang::a2r_std`. For standalone CLI output (the common case —
        // e.g. plan 013's ported crates), emit the bare `a2r_std` path so the
        // generated crate only needs `a2r-std` as a dependency, not all of
        // auto_lang.
        if !self.merge_mode && self.a2r_std_used.get() {
            // Plan 396/B3 (2026-08-20): emit the BARE `a2r_std` path again.
            // Plan 405 qualified this with `auto_lang::` claiming no standalone
            // a2r-std crate exists — but crates/a2r-std does exist and is the
            // declared dependency of external consumers (auto-ai's transpiled
            // crates path-dep it), so the qualified form broke them, and it
            // also invalidated 48 golden headers. api_gen backends (which dep
            // auto-lang instead) re-qualify the preamble in post-processing
            // (see auto-man api_gen's qualify_a2r_std).
            let import = b"// a2r Standard Library (from crate)\n#[allow(unused_imports)]\nuse a2r_std;\nuse a2r_std::*;\n\n";
            // Find the header boundary: after "#![allow]" line + blank line
            let body = &sink.body;
            let mut insert_pos = 0;
            for (i, line) in body.split(|&b| b == b'\n').enumerate() {
                insert_pos += line.len() + 1;
                if line.is_empty() && i > 0 {
                    break;
                }
            }
            let mut new_body = Vec::with_capacity(sink.body.len() + import.len());
            new_body.extend_from_slice(&sink.body[..insert_pos]);
            new_body.extend_from_slice(import);
            new_body.extend_from_slice(&sink.body[insert_pos..]);
            sink.body = new_body;
        }

        Ok(())
    }
}

/// Transpile AutoLang code to Rust (test helper).
#[cfg(test)]
pub(crate) fn transpile_rust(name: impl Into<AutoStr>, code: &str) -> AutoResult<Sink> {
    transpile_rust_full_with_options(name, code, None, None, None, false).map(|(sink, _)| sink)
}

/// PLAN-738 T-11：全文件转译 + 引用闭包证明与运行形态选择。生成服务的
/// back 模块（db.at/伴生 *.at）经 `qualify_a2r_std` 链接内嵌镜像——其核心
/// producer 引用按 Embedded 运行形态收集进 manifest，不再丢弃。
pub fn transpile_rust_full_with_options(
    name: impl Into<AutoStr>,
    code: &str,
    sibling_store: Option<Arc<std::sync::RwLock<auto_lang_core::types::TypeStore>>>,
    source_dir: Option<std::path::PathBuf>,
    assembly_runtime: Option<auto_lang_core::stdlib_assembly::host::RustRuntime>,
    take_references: bool,
) -> AutoResult<(Sink, Vec<auto_lang_core::stdlib_assembly::reference::ReferenceProof>)> {
    transpile_rust_full_with_profiles(
        name,
        code,
        sibling_store,
        source_dir,
        assembly_runtime,
        take_references,
        IntProfile::LegacyI64,
        ResourceProfile::None,
    )
}

/// PLAN-998: the two-axis profile-carrying core — the 997 source-int
/// profile plus the resource-observation profile. Both default profiles
/// keep the frozen bytes byte-identical; each opt-in appends its own
/// private helper block only when its hooks actually fired.
fn transpile_rust_full_with_profiles(
    name: impl Into<AutoStr>,
    code: &str,
    sibling_store: Option<Arc<std::sync::RwLock<auto_lang_core::types::TypeStore>>>,
    source_dir: Option<std::path::PathBuf>,
    assembly_runtime: Option<auto_lang_core::stdlib_assembly::host::RustRuntime>,
    take_references: bool,
    int_profile: IntProfile,
    resource_profile: ResourceProfile,
) -> AutoResult<(Sink, Vec<auto_lang_core::stdlib_assembly::reference::ReferenceProof>)> {
    let name = name.into();
    let _scope = shared(auto_lang_core::scope_manager::ScopeManager::new());
    let mut parser = Parser::from(code);
    parser.set_dest(auto_lang_core::parser::CompileDest::TransRust);
    // Plan 773 F-08: keep parse/CTEE failures TYPED — flattening them via
    // `.to_string()` here turned every emit-path syntax error into a plain
    // `Msg`, which the stage classifier must then treat as infrastructure.
    // Display text is unchanged (the old `Msg` wrapped the same string).
    let mut ast = parser.parse()?;
    let semantic_store = sibling_store
        .clone()
        .unwrap_or_else(|| parser.type_store.clone());
    semantics::check(&ast, Some(semantic_store))?;

    // Plan 095: Run CTEE to transform compile-time constructs
    let mut ctee = auto_lang_core::comptime::CTEE::new();
    ctee.transform(&mut ast)?;

    // Plan 310 Phase 1: Run escape analysis on every top-level function body.
    let mut escape_results: HashMap<AutoStr, crate::rust_backend::escape::EscapeMap> = HashMap::new();
    {
        use crate::rust_backend::escape::EscapeAnalyzer;
        // PLAN-917: struct-field types (shared across fns) for the escape
        // analysis Copy-projection predicate; per-fn annotated local/param
        // types are collected per function below. Unknown types stay
        // conservative (pre-917 escalation) — the predicate only ever SKIPS
        // an escalation when it can prove the projection Copy.
        let struct_fields: std::collections::HashMap<AutoStr, Vec<(AutoStr, auto_lang_core::ast::Type)>> =
            ast.stmts
                .iter()
                .filter_map(|s| match s {
                    auto_lang_core::ast::Stmt::TypeDecl(td) => Some((
                        td.name.clone(),
                        td.members
                            .iter()
                            .map(|m| (m.name.clone(), m.ty.clone()))
                            .collect(),
                    )),
                    _ => None,
                })
                .collect();
        for stmt in &ast.stmts {
            match stmt {
                auto_lang_core::ast::Stmt::Fn(func) => {
                    let local_tys = plan917_fn_local_types(&func.params, &func.body);
                    let pred = |obj: &str, field: &str| -> bool {
                        plan917_copy_projection(&struct_fields, &local_tys, obj, field)
                    };
                    let map = EscapeAnalyzer::analyze_fn_with(func, Some(&pred));
                    escape_results.insert(func.name.clone(), map);
                }
                auto_lang_core::ast::Stmt::TypeDecl(td) => {
                    for method in &td.methods {
                        let local_tys = plan917_fn_local_types(&method.params, &method.body);
                        let pred = |obj: &str, field: &str| -> bool {
                            plan917_copy_projection(&struct_fields, &local_tys, obj, field)
                        };
                        let map = EscapeAnalyzer::analyze_fn_with(method, Some(&pred));
                        let key = format!("{}.{}", td.name, method.name).into();
                        escape_results.insert(key, map);
                    }
                }
                _ => {}
            }
        }
    }

    let mut out = Sink::new(name.clone());
    let mut transpiler = RustTrans::new(name);
    transpiler.escape_results = escape_results;
    transpiler.int_profile = int_profile; // PLAN-997
    transpiler.resource_profile = resource_profile; // PLAN-998
    transpiler.source_dir = source_dir; // Plan 610 ⑥
                                        // Plan 433 A1: pre-register fn return types for the whole file so
                                        // `let x = fn()` bindings infer their type regardless of declaration
                                        // order (see scan_call_init_bindings).
    for stmt in &ast.stmts {
        if let auto_lang_core::ast::Stmt::Fn(f) = stmt {
            transpiler
                .fn_ret_types
                .insert(f.name.clone(), f.ret.clone());
        }
    }
    // Plan 376D: Share sibling TypeStore for cross-module type inference.
    transpiler.shared_type_store = sibling_store;
    if let Some(runtime) = assembly_runtime {
        transpiler.assembly_runtime = runtime;
    }
    // Plan 013 (B1/BUG3): local-type pre-scan lives in trans() so all entry
    // points (single-file, project, CLI) benefit uniformly.
    transpiler.trans(ast, &mut out)?;

    // PLAN-997: append the checked-i32 helper block when the profile emitted
    // at least one checked op (deterministic content/order — see
    // `checked_i32_helper_block`; the default profile never appends).
    if !transpiler.checked_i32_used.is_empty() {
        out.body
            .extend_from_slice(transpiler.checked_i32_helper_block().as_bytes());
    }

    // PLAN-998: append the resource-observation helper block when any
    // observation hook fired (the default profile never appends).
    if transpiler.res_obs_used {
        out.body
            .extend_from_slice(transpiler.res_obs_helper_block().as_bytes());
    }

    // Apply post-processing fixes (replaces fix_transpiled.py)
    RustTrans::post_process_with(&mut out.body, &transpiler.ord_restricted_names);

    let references = if take_references {
        std::mem::take(&mut transpiler.assembly_references)
    } else {
        Vec::new()
    };
    Ok((out, references))
}

#[test]
fn test_transpile_fn_single_function() {
    use auto_lang_core::parser::Parser;
    let code = r#"
pub type Note = { id: int, title: str }
pub fn create_note(title str) Note {
    let n = Note { id: 1, title: title }
    return n
}
"#;
    let mut parser = Parser::from(code);
    let ast = parser.parse().unwrap();
    let fn_ast = ast
        .stmts
        .iter()
        .find_map(|st| match st {
            auto_lang_core::ast::Stmt::Fn(f) => Some(f.clone()),
            _ => None,
        })
        .expect("no fn found");
    let mut t = RustTrans::new(AutoStr::from("test"));
    t.register_type("Note", vec![("id", Type::Int), ("title", Type::StrOwned)]);
    let out = t.transpile_fn(&fn_ast).unwrap();
    assert!(
        out.contains("fn create_note"),
        "transpile_fn output must contain fn: {}",
        out
    );
}

#[test]
fn test_struct_pair_field_to_string() {
    use auto_lang_core::parser::Parser;
    let code = r#"
pub type Note = { id: int, title: str }
pub fn make(title str) Note {
    return Note { id: 1, title: title }
}
"#;
    let mut parser = Parser::from(code);
    let ast = parser.parse().unwrap();
    let fn_ast = ast
        .stmts
        .iter()
        .find_map(|st| match st {
            auto_lang_core::ast::Stmt::Fn(f) => Some(f.clone()),
            _ => None,
        })
        .expect("no fn found");
    let mut t = RustTrans::new(AutoStr::from("test"));
    t.register_type("Note", vec![("id", Type::Int), ("title", Type::StrOwned)]);
    let out = t.transpile_fn(&fn_ast).unwrap();
    assert!(
        out.contains("title: title.to_string()"),
        "Pair String field gets .to_string(): {}",
        out
    );
}

/// PLAN-917: collect annotated local types (params + `let/var/const` stores)
/// for the escape-analysis Copy-projection predicate. Only *annotated* types
/// are collected — an unannotated binding simply stays unknown, and the
/// predicate conservatively keeps the pre-917 escalation for it. Nested
/// blocks / if branches / try bodies are walked; loop bodies are skipped
/// (loop-local bindings conservatively unknown).
fn plan917_fn_local_types(
    params: &[auto_lang_core::ast::Param],
    body: &auto_lang_core::ast::Body,
) -> std::collections::HashMap<AutoStr, auto_lang_core::ast::Type> {
    let mut map: std::collections::HashMap<AutoStr, auto_lang_core::ast::Type> =
        std::collections::HashMap::new();
    for p in params {
        if !matches!(p.ty, auto_lang_core::ast::Type::Unknown) {
            map.insert(p.name.clone(), p.ty.clone());
        }
    }
    plan917_collect_store_types(&body.stmts, &mut map);
    map
}

fn plan917_collect_store_types(
    stmts: &[auto_lang_core::ast::Stmt],
    map: &mut std::collections::HashMap<AutoStr, auto_lang_core::ast::Type>,
) {
    for s in stmts {
        match s {
            auto_lang_core::ast::Stmt::Store(store) => {
                if !matches!(store.ty, auto_lang_core::ast::Type::Unknown) {
                    map.insert(store.name.clone(), store.ty.clone());
                }
            }
            auto_lang_core::ast::Stmt::Block(b) => plan917_collect_store_types(&b.stmts, map),
            auto_lang_core::ast::Stmt::If(if_stmt) => {
                for b in &if_stmt.branches {
                    plan917_collect_store_types(&b.body.stmts, map);
                }
                if let Some(else_body) = &if_stmt.else_ {
                    plan917_collect_store_types(&else_body.stmts, map);
                }
            }
            auto_lang_core::ast::Stmt::Try(t) => {
                plan917_collect_store_types(&t.body.stmts, map);
                plan917_collect_store_types(&t.catch_body.stmts, map);
            }
            _ => {}
        }
    }
}

/// PLAN-917: prove `obj.field` a Copy projection: `obj` has an annotated
/// record type and the field's declared type is Copy. Any unknown step
/// returns false (the predicate may only SKIP an escalation on proof).
fn plan917_copy_projection(
    struct_fields: &std::collections::HashMap<AutoStr, Vec<(AutoStr, auto_lang_core::ast::Type)>>,
    local_tys: &std::collections::HashMap<AutoStr, auto_lang_core::ast::Type>,
    obj: &str,
    field: &str,
) -> bool {
    let ty = match local_tys.get(obj) {
        Some(t) => t,
        None => return false,
    };
    let type_name = match ty {
        auto_lang_core::ast::Type::User(td) => td.name.as_str(),
        _ => return false,
    };
    struct_fields
        .get(type_name)
        .and_then(|fields| {
            fields
                .iter()
                .find(|(n, _)| n.as_str() == field)
                .map(|(_, t)| t)
        })
        .map(|t| RustTrans::is_copy_type(t))
        .unwrap_or(false)
}


// ---- PLAN-884 T-06：主题算法模块（原样迁出 rust.rs） ----
mod ast_scans;
mod post_fixes;
use ast_scans::*;
use call_emit::{
    emit_http_verb_call, expr_root_is_builder_var, expr_root_is_http_request,
    for_range_is_http_stream,
};

// ---- PLAN-843 结构拆分：语法族主题模块（原单文件热点，纯搬移） ----
mod call_emit;
mod decl_emit;
mod expr_emit;
mod project_fixups;
mod res_obs;
mod stmt_emit;
mod ty;
