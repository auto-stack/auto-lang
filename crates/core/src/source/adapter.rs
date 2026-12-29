//! Atom text adapter: checked source frontend → Schema binder → verifier
//! (PLAN-745 T-03).
//!
//! Lowers a resolved + type-checked source program into core-i32 Atom text
//! and feeds it through the *existing* pipeline (`descriptor::bind` → span
//! re-anchoring → `verify::verify`). The binder stays the category/reference
//! binding entry point and the verifier the only way to obtain a
//! `CheckedModule`; this adapter never bypasses either.
//!
//! Deterministic encoding choices (plan §5.2/§5.3):
//! - every syntactic occurrence gets a fresh expr/block/place id — no
//!   sharing, no folding, no reordering;
//! - `true`/`false` encode as fresh `0 < 1` / `0 < 0` subgraphs whose
//!   synthesized spans point back at the literal token;
//! - `while cond { body }` lowers to `loop { if cond { body } else { break } }`
//!   so the condition is re-evaluated every iteration and after `continue`;
//!   the synthesized blocks/loop id project onto the `while` condition;
//! - statements after a terminator lower into separate unreferenced (dead)
//!   blocks — faithful to their unreachability; the verifier rejects them
//!   with `verify.block-structure` at the dead statement;
//! - a `break`/`continue` outside any loop targets a phantom loop emitted
//!   just before it in the same block, so the existing verifier owns the
//!   rejection (`verify.loop-target-scope`).
//!
//! Span re-anchoring: binder output spans live in generated-text
//! coordinates. Each table entry (type/def/body/local/place/expr/block) is
//! re-anchored to its intended source span by emission order, and every
//! emitted token records a fragment mapping used as the fallback for any
//! other generated position. Missing coverage is a controlled internal
//! diagnostic — never a panic, never a fabricated source error.

use super::ast::{BinOp, UnaryOp};
use super::resolve::{
    param_position, FStrPart, RBlock, RExprKind, RStmt, ResolvedArg, ResolvedExpr, ResolvedFn,
    ResolvedProgram, VT,
};
use super::typecheck;
use super::{SourceProfile, SOURCE_PROFILE, TRACE_CAPABILITY};
use crate::atom_text::{Diagnostic, Span, Stage};
use crate::verify::CheckedModule;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// Successful source compilation: the checked module plus the receipt data
/// traveling with the adapter result (profile identity, input content hash,
/// the generated internal Atom encoding).
#[derive(Clone, Debug)]
pub struct CompiledSource {
    pub profile: &'static str,
    /// FNV-1a 64-bit content hash of the input bytes (change detection;
    /// not cryptographic).
    pub input_hash: String,
    /// The generated Atom text (deterministic internal encoding, not a
    /// public interchange format).
    pub atom_text: String,
    pub checked: CheckedModule,
}

pub fn compile_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Core)?;
    let checked = crate::verify::verify(parts.bundle)?;
    Ok(CompiledSource {
        profile: SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// Compile under the scalar-i32 source profile (PLAN-767): parse/resolve/
/// typecheck on the scalar surface, bind against the scalar descriptor and
/// verify through the scalar entry. Receipt data mirrors [`compile_source`]
/// with the scalar profile identity.
/// PLAN-961: the descriptor a source profile's Atom text binds against.
/// The numeric profile owns its vocabulary (the closures-superset VERIFICATION
/// domain it maps to would reject the numeric kinds).
fn profile_descriptor(profile: SourceProfile) -> &'static crate::descriptor::Descriptor {
    // PLAN-1080: the ordinary Auto language face binds through its own
    // descriptor (closures vocabulary + record methods). Checked before
    // the aggregates arm — the Auto face keeps the aggregates surface but
    // is NOT the frozen aggregates descriptor.
    if profile.is_auto_language() {
        return crate::auto_language_descriptor();
    }
    // PLAN-972（T-02）：aggregates 用自身描述符（numeric 超集 + 文本
    // 表达式面）；numeric 等其余 profile 描述符不变。
    if profile.is_aggregates() {
        return crate::aggregates_descriptor();
    }
    if profile.is_numeric() {
        return crate::numeric_descriptor();
    }
    match profile.hir_domain() {
        crate::hir::HirDomain::Core => crate::descriptor(),
        crate::hir::HirDomain::Scalar => crate::scalar_descriptor(),
        crate::hir::HirDomain::Text => crate::text_descriptor(),
        crate::hir::HirDomain::Record => crate::record_descriptor(),
        crate::hir::HirDomain::TextRecord => crate::text_record_descriptor(),
        crate::hir::HirDomain::EntryUnit => crate::entry_unit_descriptor(),
        crate::hir::HirDomain::HostConsole => crate::host_console_descriptor(),
        crate::hir::HirDomain::Collections => crate::collections_descriptor(),
        crate::hir::HirDomain::Closures => crate::closures_descriptor(),
    }
}

/// PLAN-968: compile under the scheduler source profile — parse under the
/// scheduler trim (aggregates superset + task actor surface), desugar the
/// task declarations into driver functions and the operations into
/// `__sched_*` intrinsics, resolve with the task side-table, typecheck,
/// emit/bind through the closures-family descriptor and verify under the
/// closures-superset domain.
pub fn compile_scheduler_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let program = match super::parse_program_with(src, SourceProfile::Scheduler) {
        Ok(p) => p,
        Err(d) => return Err(vec![d]),
    };
    let (program, sched) = super::sched_desugar::desugar_program(&program)?;
    let resolved = super::resolve::resolve_with_sched(
        &program,
        capabilities,
        SourceProfile::Scheduler,
        &sched,
    )?;
    if let Err(ds) = typecheck::typecheck_with(&resolved, SourceProfile::Scheduler) {
        return Err(ds);
    }
    let parts = emit_whole_document(&resolved, src, module_path, SourceProfile::Scheduler)?;
    let checked = crate::verify::verify_closures(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::SCHEDULER_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// PLAN-961: compile under the numeric source profile (parse → resolve →
/// typecheck → Atom bind through the numeric descriptor → verify under
/// the closures-superset domain).
pub fn compile_numeric_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Numeric)?;
    let checked = crate::verify::verify_closures(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::NUMERIC_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// PLAN-962: compile under the aggregates source profile (numeric
/// superset + composite data structures). Same collections-family
/// verifier entry; the wider admission (nested containers, composite
/// fields) is keyed on the profile inside the resolver and, after
/// lowering, on the MIR module profile string.
pub fn compile_aggregates_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Aggregates)?;
    let checked = crate::verify::verify_closures(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::AGGREGATES_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// PLAN-1078: compile under the Auto source profile (the ordinary AV
/// language entry; first-batch semantics equal the aggregates surface —
/// same shared Schema/CST → bind → Checked HIR → MIR → ABC → AV pipeline,
/// no second parser/interpreter). The profile identity and the
/// `ac.source.language.av/v1` admission key distinguish the ordinary
/// language face from the frozen narrow profiles; later AVP batches widen
/// this surface incrementally.
pub fn compile_language_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_language_source_with(src, module_path, capabilities, |_| Ok(()))
}

/// The function name of a script entry that coexists with a declared
/// `fn main` on the Auto language face (PLAN-1182). The double underscore
/// puts it in the reserved namespace the nested-item mangling already uses.
pub const SCRIPT_ENTRY_NAME: &str = "__script__";
/// The def id of [`SCRIPT_ENTRY_NAME`] under the ordinary `d_<name>` rule.
pub const SCRIPT_ENTRY_DEF_ID: &str = "d___script__";

/// The entry def id of an ordinary Auto module, selected by entry ROLE
/// (PLAN-1182): the statement sequence's own entry when it coexists with a
/// declared `fn main`, otherwise the conventional `main`. A consumer of
/// ordinary Auto source asks here instead of spelling `d_main`.
pub fn auto_language_entry_def_id(checked: &crate::verify::CheckedModule) -> &'static str {
    let coexists = checked
        .bundle()
        .modules
        .iter()
        .any(|m| m.defs.iter().any(|d| d.id_text == SCRIPT_ENTRY_DEF_ID));
    if coexists {
        SCRIPT_ENTRY_DEF_ID
    } else {
        "d_main"
    }
}

/// PLAN-1182 (T-01): on the Auto face a declared `fn main` and a top-level
/// statement sequence may coexist. The statement sequence is the entry and
/// the declared `main` is an ordinary function that keeps its name,
/// signature and span; only the script entry takes the reserved name, so
/// the two get distinct def ids. A module without a declared `main` is
/// untouched.
fn separate_script_entry(program: &mut super::ast::Program) {
    let declared_main = program.items.iter().any(|item| {
        matches!(item, super::ast::Item::Fn(f)
            if !f.script
                && f.receiver == super::ast::Receiver::Free
                && f.name.name == "main")
    });
    if !declared_main {
        return;
    }
    for item in &mut program.items {
        if let super::ast::Item::Fn(f) = item {
            if f.script && f.name.name == "main" {
                f.name.name = SCRIPT_ENTRY_NAME.to_string();
            }
        }
    }
}

/// Instantiate an ordinary source program after projection and signature
/// completion, before binding and HIR verification. AV supplies the shared
/// source-query pass here because source-query already depends on this crate.
pub fn compile_language_source_with(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    mut prepare: impl FnMut(&mut super::ast::Program) -> Result<(), Vec<Diagnostic>>,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_language_source_prepared(
        src,
        module_path,
        capabilities,
        |program, _, has_instances| {
            if has_instances {
                prepare(program)?;
            }
            Ok(())
        },
    )
}

/// Prepare the projected program before the shared HIR gate. The AV
/// consumer supplies its source-query and source-CTE passes here.
pub fn compile_language_source_prepared(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    prepare: impl FnMut(&mut super::ast::Program, &str, bool) -> Result<(), Vec<Diagnostic>>,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_language_source_with_metadata(src, module_path, capabilities, prepare)
        .map(|(compiled, _)| compiled)
}

/// Return checked ordinary Auto source and the metadata read by the same
/// CST projection. Metadata coordinates are relative to the source unit.
///
/// PLAN-1124: the JSON and CSV modules have ordinary words as public names
/// (`parse`, `encode`), so they are grafted on the program's references, not
/// on the spelling of its text. When the program only *names* a local like a
/// library entry point, the scope analysis finds no reference, and that
/// verdict is confirmed by compiling without the graft. `prepare` runs once;
/// twice only when that compile fails while the text still names a library
/// entry point, because the analysis may have missed a reference.
pub fn compile_language_source_with_metadata(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    mut prepare: impl FnMut(&mut super::ast::Program, &str, bool) -> Result<(), Vec<Diagnostic>>,
) -> Result<(CompiledSource, super::cst::SourceMetadata), Vec<Diagnostic>> {
    // PLAN-1131: the legacy `use auto.str`/`use auto.result` import lines
    // are blanked before the parse (the face has no `use` item); every
    // byte offset and so every user span is unchanged.
    let (masked, legacy) = mask_legacy_imports(src);
    let src = masked.as_str();
    let unit = Unit {
        src,
        module_path,
        capabilities,
    };
    let parse = || {
        let (mut program, has_instances, metadata) =
            super::parser::parse_auto_program_for_instances(src).map_err(|d| vec![d])?;
        super::record_expansion::expand(&mut program, &metadata, capabilities)
            .map_err(|d| vec![d])?;
        Ok::<_, Vec<Diagnostic>>((program, has_instances, metadata))
    };
    let (program, has_instances, metadata) = parse()?;
    let names = super::stdlib_refs::analyze(&program);
    let declared = super::stdlib_refs::declared_names(&program);
    let wants = |names: &std::collections::BTreeSet<String>| ModuleGraft {
        json: needs_stdlib_json_graft(names, &declared),
        csv: needs_stdlib_csv_graft(names, &declared),
        decimal: needs_stdlib_decimal_graft(names, &declared),
    };
    let referenced = wants(&names.referenced);
    if referenced != ModuleGraft::NONE {
        return compile_grafted(
            program,
            has_instances,
            metadata,
            referenced,
            &unit,
            &declared,
            &legacy,
            &mut prepare,
        );
    }
    let named = wants(&names.mentioned);
    let without = compile_grafted(
        program,
        has_instances,
        metadata,
        ModuleGraft::NONE,
        &unit,
        &declared,
        &legacy,
        &mut prepare,
    );
    if without.is_ok() || named == ModuleGraft::NONE {
        return without;
    }
    let (program, has_instances, metadata) = parse()?;
    match compile_grafted(
        program,
        has_instances,
        metadata,
        named,
        &unit,
        &declared,
        &legacy,
        &mut prepare,
    ) {
        Ok(compiled) => Ok(compiled),
        // The graft refused a reserved name the program declares as well:
        // the program's own errors are the ones reported without it.
        Err(ds) if !ds.is_empty() && ds.iter().all(is_graft_refusal) => without,
        Err(ds) => Err(ds),
    }
}

/// The source unit one compile reads: the text the grafts append to and the
/// identity the checked bundle carries.
#[derive(Clone, Copy)]
struct Unit<'a> {
    src: &'a str,
    module_path: &'a str,
    capabilities: &'a [String],
}

/// The graft's own refusal (`compile_grafted`): a grafted function under a
/// reserved name the program declares too.
fn is_graft_refusal(diagnostic: &Diagnostic) -> bool {
    diagnostic.code == "source.duplicate"
        && diagnostic
            .message
            .strip_prefix("function `")
            .and_then(|rest| rest.strip_suffix("` is declared more than once"))
            .is_some_and(|name| name.starts_with("__"))
}

/// Which of the reference-driven stdlib modules one compile grafts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ModuleGraft {
    json: bool,
    csv: bool,
    decimal: bool,
}

impl ModuleGraft {
    const NONE: ModuleGraft = ModuleGraft {
        json: false,
        csv: false,
        decimal: false,
    };
}

/// One compile of the already parsed program, with the given module grafts.
/// The other grafts (list, map/set, text, integer parse) follow the text of
/// the source as before.
fn compile_grafted(
    program: super::ast::Program,
    has_instances: bool,
    metadata: super::cst::SourceMetadata,
    graft: ModuleGraft,
    unit: &Unit<'_>,
    declared: &std::collections::BTreeSet<String>,
    legacy: &LegacyImports,
    prepare: &mut dyn FnMut(&mut super::ast::Program, &str, bool) -> Result<(), Vec<Diagnostic>>,
) -> Result<(CompiledSource, super::cst::SourceMetadata), Vec<Diagnostic>> {
    let Unit {
        src,
        module_path,
        capabilities,
    } = *unit;
    // PLAN-1082 (T-03): graft the frozen 972 assembled stdlib list module
    // (name-mangled) onto the single-module ordinary face when the source
    // references the legacy `List.new(` constructor or a HOF method — the
    // method surface dispatches to these REAL public functions (same
    // frozen file, same compiler; never a second algorithm). Without a
    // hit the source compiles byte-identically (zero graft, zero drift).
    let profile = SourceProfile::Auto;
    let mut program = program;
    // PLAN-1182 (T-01): a declared `fn main` and the top-level statement
    // sequence are two entry forms in one module; on this face they coexist.
    separate_script_entry(&mut program);
    // PLAN-1131: the legacy import lines are already blanked by the
    // caller; the imported text names are bound by forwarders below.
    let mut grafted = graft_stdlib_integer_parse(
        src,
        graft_stdlib_decimal(
            graft.decimal,
            declared,
            graft_stdlib_csv(
                graft.csv,
                graft_stdlib_json(
                    graft.json,
                    declared,
                    graft_stdlib_text(
                        &src,
                        graft_stdlib_builder(&graft_stdlib_mapset(&graft_stdlib_list(src))),
                        !legacy.str_names.is_empty(),
                        // PLAN-1182: the script dialect's text comparison lowers
                        // to the stdlib `compare`, which the source never names.
                        capabilities
                            .iter()
                            .any(|c| c == super::shell_ops::SCRIPT_DIALECT_CAPABILITY),
                    ),
                ),
            ),
        ),
    );
    if needs_stdlib_u64_parse(src) {
        grafted.push('\n');
        grafted.push_str(&stdlib_u64_parse_source());
    }
    for (name, forwarder) in LEGACY_STR_FORWARDERS {
        // a function the program declares itself keeps its name (the
        // program's own declaration is the one its calls resolve to)
        if legacy.str_names.iter().any(|n| n == name) && !declared.contains(*name) {
            grafted.push('\n');
            grafted.push_str(forwarder);
        }
    }
    if grafted.len() != src.len() {
        // A script consumes its top-level statement tail. Project the
        // appended declarations separately, preserving user source spans.
        let helpers =
            super::parse_program_with(&grafted[src.len()..], profile).map_err(|mut d| {
                d.span.start += src.len();
                d.span.end += src.len();
                vec![d]
            })?;
        let text_optimized = helpers.items.iter().any(
            |item| matches!(item, super::ast::Item::Fn(f) if f.name.name == "__av_text_find_at"),
        );
        // PLAN-1124: a public entry point the program declares itself stays
        // the program's own. Everything else the graft adds lives in a
        // reserved namespace, so a colliding user name keeps the ordinary
        // duplicate-fn diagnostic.
        let shadowed: std::collections::BTreeSet<&str> = declared
            .iter()
            .map(String::as_str)
            .filter(|name| super::packages::stdlib::STDLIB_PUBLIC_ENTRY_POINTS.contains(name))
            .collect();
        // A grafted function under a name the program also declares is that
        // duplicate. It is reported on the program's own declaration: the
        // grafted one lies outside the submitted source.
        let own_fns: std::collections::BTreeMap<String, Span> = program
            .items
            .iter()
            .filter_map(|item| match item {
                super::ast::Item::Fn(f) => Some((f.name.name.clone(), f.span)),
                _ => None,
            })
            .collect();
        for mut item in helpers.items {
            match &mut item {
                super::ast::Item::Fn(helper) => {
                    if shadowed.contains(helper.name.name.as_str()) {
                        continue;
                    }
                    if text_optimized {
                        // Select the AV assembly implementations of these helpers.
                        // Other text helpers and their public call sites stay shared.
                        match helper.name.name.as_str() {
                            "__std_text_find_at" | "__std_text_find" | "__std_text_trim"
                            | "__std_text_split" | "__std_text_replace" | "__std_text_rep_at" => {
                                continue
                            }
                            "__av_text_find_at" => helper.name.name = "__std_text_find_at".into(),
                            "__av_text_find" => helper.name.name = "__std_text_find".into(),
                            "__av_text_trim" => helper.name.name = "__std_text_trim".into(),
                            "__av_text_split" => helper.name.name = "__std_text_split".into(),
                            "__av_text_replace" => helper.name.name = "__std_text_replace".into(),
                            _ => {}
                        }
                    }
                    if let Some(span) = own_fns.get(helper.name.name.as_str()) {
                        return Err(vec![Diagnostic::new(
                            Stage::Bind,
                            "source.duplicate",
                            format!(
                                "function `{}` is declared more than once",
                                helper.name.name
                            ),
                            *span,
                        )]);
                    }
                    super::cst::shift_fn_item(helper, src.len());
                }
                // PLAN-1121: the migration graft appends the mangled
                // HashMap/HashSet record types (span-shifted like fns).
                super::ast::Item::Type(helper) => {
                    super::cst::shift_type_item(helper, src.len());
                }
                _ => unreachable!(
                    "ordinary standard library graft contains only functions and the PLAN-1121 migration record types"
                ),
            }
            program.items.push(item);
        }
    }
    super::infer::complete(&mut program)?;
    let run_instances = has_instances || program.has_instance_templates();
    if !run_instances {
        super::json_encode_synth::synthesize_json_encodable_methods(&mut program)?;
    }
    prepare(&mut program, &grafted, run_instances)?;
    let parts = compile_program_parts(&program, &grafted, module_path, capabilities, profile)?;
    let checked = crate::verify::verify_auto_language(parts.bundle)?;
    let compiled = CompiledSource {
        profile: super::AUTO_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    };
    Ok((compiled, metadata))
}

/// The frozen 972 assembled stdlib list module — identity is the repo file
/// itself (same source the packages-aggregates-ct lane assembles).
const STDLIB_ASM_LIST_AT: &str = include_str!("../../../../stdlib/ace/asm/list.at");

/// The mangled namespace for grafted stdlib list functions on the
/// ordinary face (double-underscore prefix; a user fn colliding with it
/// keeps the ordinary duplicate-fn diagnostic).
pub const STDLIB_LIST_MANGLE: &str = "__std_list_";

/// Every function name of the frozen module (public HOF family + the
/// private sort helpers — all mangled uniformly so internal calls stay
/// connected).
const STDLIB_LIST_FNS: &[&str] = &[
    "sum",
    "find_first_gt",
    "pop",
    "total_len",
    "reduce",
    "find",
    "any",
    "all",
    "filter",
    "map",
    "sort",
    "copy_all",
    "drain_into",
    "min_index",
];

fn needs_stdlib_list_graft(src: &str) -> bool {
    src.contains("List.new(")
        || src.contains(".map(")
        || src.contains(".filter(")
        || src.contains(".reduce(")
        || src.contains(".find(")
        || src.contains(".any(")
        || src.contains(".all(")
        || src.contains(".pop(")
}

/// Rename every function of the frozen module (declarations AND internal
/// calls; method-call shapes `.name(` are excluded by the preceding-dot
/// check) into the mangled namespace. Pure text transform over frozen
/// bytes — verified byte-stable by the 1082 unit test.
fn mangle_stdlib_list(src: &str) -> String {
    mangle_stdlib_functions(src, STDLIB_LIST_FNS, STDLIB_LIST_MANGLE)
}

fn mangle_stdlib_functions(src: &str, functions: &[&str], prefix: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len() + 256);
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphanumeric() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &src[start..i];
            let prev_dot = start > 0 && bytes[start - 1] == b'.';
            let prev_word = start > 0
                && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
            let mut j = i;
            while j < bytes.len() && (bytes[j] == b' ' ) {
                j += 1;
            }
            let call_shaped = j < bytes.len() && bytes[j] == b'(';
            if word == "pub" && src[j..].starts_with("fn ") {
                // the auto face has no `pub` token (visibility is a no-op
                // in a single module) — drop the marker from the graft.
                continue;
            }
            if call_shaped && !prev_dot && !prev_word && functions.contains(&word) {
                out.push_str(prefix);
            }
            out.push_str(word);
        } else {
            let ch = src[i..].chars().next().expect("character boundary");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn graft_stdlib_list(src: &str) -> String {
    if !needs_stdlib_list_graft(src) {
        return src.to_string();
    }
    let mangled = mangle_stdlib_list(STDLIB_ASM_LIST_AT);
    format!("{src}
{mangled}
"
    )
}

/// PLAN-1480: the ordinary-face stdlib CancelScope graft — identity is the repo
/// file itself (`stdlib/ace/asm/cancel.at`), stripped of `pub ` markers for
/// single-module Auto compilation with foreign providers.
const STDLIB_ASM_CANCEL_AT: &str = include_str!("../../../../stdlib/ace/asm/cancel.at");

fn needs_stdlib_cancel_graft(src: &str) -> bool {
    !src.contains("fn scope_tree_new(")
        && (src.contains("scope_tree_new(")
            || src.contains("scope_enter_async(")
            || src.contains("async_scope_enter("))
}

fn strip_pub_fn_markers(src: &str) -> String {
    mangle_stdlib_functions(src, &[], "")
}

/// PLAN-1121: the ordinary-face HashMap/HashSet migration graft — pure
/// Auto record types (stdlib/ace/asm/map_str.at; NOT part of the 972
/// assembled surface) appended when the source mentions the legacy
/// container names. Identity is the repo file itself (same include_str
/// discipline as the list graft); a user-declared `HashMap`/`HashSet`
/// type shadows the compat entry at resolve time (the resolver only
/// falls back to the mangled grafted types when the name is undeclared).
const STDLIB_ASM_MAP_STR_AT: &str = include_str!("../../../../stdlib/ace/asm/map_str.at");

fn needs_stdlib_mapset_graft(src: &str) -> bool {
    src.contains("HashMap") || src.contains("HashSet")
}

fn graft_stdlib_mapset(src: &str) -> String {
    if !needs_stdlib_mapset_graft(src) {
        return src.to_string();
    }
    format!("{src}
{STDLIB_ASM_MAP_STR_AT}
"
    )
}

/// PLAN-1131: the ordinary-face StringBuilder legacy graft (pure Auto
/// record over List<Str> and `+`; stdlib/ace/asm/builder.at). Same
/// include_str identity and shadowing rule as the map/set graft.
const STDLIB_ASM_BUILDER_AT: &str = include_str!("../../../../stdlib/ace/asm/builder.at");

fn needs_stdlib_builder_graft(src: &str) -> bool {
    src.contains("StringBuilder")
}

fn graft_stdlib_builder(src: &str) -> String {
    if !needs_stdlib_builder_graft(src) {
        return src.to_string();
    }
    format!("{src}
{STDLIB_ASM_BUILDER_AT}
"
    )
}

/// PLAN-1131: the legacy imports the single-module ordinary face answers.
/// The legacy corpus imports the standard library by module
/// (`use auto.str: len, is_empty`, `use auto.result`); the face has no
/// `use` item, so the adapter recognises exactly these whole-line forms,
/// blanks the line (same byte length, so user spans stay put) and binds the
/// imported names to the existing public modules: the text module
/// (`__std_text_*`, through the forwarders below) and the builtin Result
/// family. Any other `use` line is left to the parser's named rejection.
#[derive(Default, PartialEq, Eq, Debug)]
struct LegacyImports {
    /// `use auto.str: ...` names, in written order, deduplicated.
    str_names: Vec<String>,
    /// `use auto.result` was written.
    result: bool,
}

/// The legacy text functions the adapter forwards onto the text module:
/// (written name, forwarder source). Every body calls the frozen
/// `stdlib/ace/asm/text.at` implementation — no second text algorithm.
const LEGACY_STR_FORWARDERS: &[(&str, &str)] = &[
    ("len", "fn len(s str) int { return __std_text_byte_len(s.clone()) }"),
    (
        "is_empty",
        "fn is_empty(s str) bool { return __std_text_byte_len(s.clone()) == 0 }",
    ),
    (
        "upper",
        "fn upper(s str) Str { return __std_text_upper_ascii(s.clone()) }",
    ),
    (
        "lower",
        "fn lower(s str) Str { return __std_text_lower_ascii(s.clone()) }",
    ),
    (
        "contains",
        "fn contains(s str, needle str) bool { return __std_text_contains(s.clone(), needle.clone()) }",
    ),
    (
        "starts_with",
        "fn starts_with(s str, prefix str) bool { return __std_text_starts_with(s.clone(), prefix.clone()) }",
    ),
    (
        "ends_with",
        "fn ends_with(s str, suffix str) bool { return __std_text_ends_with(s.clone(), suffix.clone()) }",
    ),
    (
        // the legacy `find` answers -1 when the needle is absent
        "find",
        "fn find(s str, sub str) int {\n    var at = -1\n    is __std_text_find(s.clone(), sub.clone()) {\n        Some(v) -> { at = v }\n        None -> { at = -1 }\n    }\n    return at\n}",
    ),
    ("trim", "fn trim(s str) Str { return __std_text_trim(s.clone()) }"),
    (
        "replace",
        "fn replace(s str, from str, into str) Str { return __std_text_replace(s.clone(), from.clone(), into.clone()) }",
    ),
    ("reverse", "fn reverse(s str) Str { return __std_text_reverse(s.clone()) }"),
    (
        "char_at",
        "fn char_at(s str, i int) int { return __std_text_char_code_at(s.clone(), i) }",
    ),
];

fn is_legacy_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// The byte ranges of the string and char literals of `src`, as the Auto
/// grammar's own scanner sees them (comments, escapes and multi-line
/// literals included). `None` when the scan fails: nothing is masked then,
/// and the parser's own diagnostic is the answer.
fn literal_spans(src: &str) -> Option<Vec<Span>> {
    super::cst::auto_literal_spans(src)
}

/// Recognise the legacy imports of `src` and answer the source with those
/// lines blanked (every other byte, and so every user span, is unchanged).
/// A line that meets a literal is program data and is never masked; the
/// decision comes from the lexer's literal ranges, never from a text guess.
fn mask_legacy_imports(src: &str) -> (String, LegacyImports) {
    // nothing to recognise: the source is handed on untouched and unscanned
    if !src.contains("use auto.") {
        return (src.to_string(), LegacyImports::default());
    }
    let mut out = String::with_capacity(src.len());
    let imports = LegacyImports::default();
    // a failed scan changes nothing: the source itself goes on, and the
    // parser's diagnostic is the answer
    let Some(literals) = literal_spans(src) else {
        return (src.to_string(), imports);
    };
    let mut imports = imports;
    let mut changed = false;
    let mut at = 0usize;
    for line in src.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        let literal = body.contains(['"', '\''])
            || literals
                .iter()
                .any(|span| span.start < at + body.len() && at < span.end);
        at += line.len();
        let text = body.trim();
        let mut names: Vec<String> = Vec::new();
        let mut result = false;
        if let Some(list) = text.strip_prefix("use auto.str:") {
            for name in list.split(',') {
                let name = name.trim();
                if !is_legacy_name(name) {
                    // not the legacy form: keep the line for the parser
                    names.clear();
                    break;
                }
                if !names.iter().any(|n| n == name) {
                    names.push(name.to_string());
                }
            }
        } else if text == "use auto.result" {
            result = true;
        }
        if literal || (names.is_empty() && !result) {
            out.push_str(line);
            continue;
        }
        changed = true;
        for ch in line.chars() {
            out.push(if ch == '\n' || ch == '\r' { ch } else { ' ' });
        }
        for name in names {
            if !imports.str_names.iter().any(|n| n == &name) {
                imports.str_names.push(name);
            }
        }
        imports.result |= result;
    }
    if !changed {
        return (src.to_string(), imports);
    }
    (out, imports)
}

const STDLIB_ASM_TEXT_AT: &str = include_str!("../../../../stdlib/ace/asm/text.at");
pub(super) const STDLIB_TEXT_MANGLE: &str = "__std_text_";
pub(super) const STDLIB_TEXT_FIND: &str = "__std_text_find";
const TEXT_PREDICATE_FNS: &[&str] = &["starts_with", "ends_with", "eq_at"];

/// PLAN-118：包面接枝集 = 谓词三件 + substr（master text.at 既有
/// `pub fn substr`，此前因不在这个接枝清单而 "not linked"——组件面走
/// graft_stdlib_text 全量接枝不受影响）。接枝仅在需要文本谓词或 `.substr(`
/// 时发生（age_package.rs 触发位）。
fn graft_fns() -> Vec<&'static str> {
    let mut fns: Vec<&'static str> = TEXT_PREDICATE_FNS.to_vec();
    fns.push("substr");
    // PLAN-110：`.trim()` 及其私有闭包（017 的 composer 用 `.draft.trim()`）。
    fns.push("trim");
    fns.push("trim_start_at");
    fns.push("trim_end_at");
    fns.push("is_ws_cp");
    // PLAN-1190（026/041 文本比较 `left > right` / `digits > "2147483647"`）：
    // 复用 PLAN-1182 的码点字典序 `compare`/`compare_at`。
    fns.push("compare");
    fns.push("compare_at");
    fns
}

pub(super) fn needs_linked_text_predicates(src: &str) -> bool {
    src.contains(".starts_with")
        || src.contains(".charCodeAt")
        || src.contains(".ends_with")
        || src.contains(".find(")
        || src.contains(".trim(")
        || src.contains(".to_int(")
        || src.contains(".to_float(")
        || src.contains(".parse_float(")
        || src.contains(".replace(")
}

pub(super) fn needs_text_predicates(src: &str) -> bool {
    needs_linked_text_predicates(src) || src.contains(".contains")
}

/// Link ordinary text methods with the package binder's source coordinates.
pub(super) fn graft_package_text_predicates(
    bound: &mut super::packages::BoundPackages,
    split: bool,
) -> Result<super::age_package::AgeModuleSource, Diagnostic> {
    let mut source = mangle_stdlib_functions(STDLIB_ASM_TEXT_AT, &graft_fns(), STDLIB_TEXT_MANGLE);
    // PLAN-984 B-EDIT: always attach iterative AV_TEXT_HELPERS so `.replace()`
    // uses O(1)-stack `__av_text_replace` backed by native `__ace_text_find`
    // (the recursive stdlib `find_at`/`rep_at` overflows AV's 1024-frame limit
    // on 64KB EOL probes in auto-edit).
    source.push_str(AV_TEXT_HELPERS);
    if bound.segments.iter().any(|s| s.source.contains(".charCodeAt")) {
        source.push_str(TEXT_UTF16_HELPER);
    }
    // PLAN-1190（026）：`to_int`/`to_float` 的数值解析 helper 只在源用到时接枝。
    let needs_num_parse = bound.segments.iter().any(|s| {
        s.source.contains(".to_int(")
            || s.source.contains(".to_float(")
            || s.source.contains(".parse_float(")
    });
    if needs_num_parse {
        source.push_str(AV_TEXT_NUM_PARSE_HELPERS);
    }
    let mut helpers = super::parse_program_with(&source, SourceProfile::Auto)?;
    let flat_start = bound.source_len() + 1;
    for item in &mut helpers.items {
        if let super::ast::Item::Fn(function) = item {
            if function.name.name == "__av_text_find" {
                function.name.name = format!("{STDLIB_TEXT_MANGLE}find");
            } else if split && function.name.name == "__av_text_split" {
                function.name.name = format!("{STDLIB_TEXT_MANGLE}split");
            } else if function.name.name == "__av_text_replace" {
                function.name.name = format!("{STDLIB_TEXT_MANGLE}replace");
            }
            if function.name.name.starts_with(STDLIB_TEXT_MANGLE)
                || function.name.name == "__av_text_find_option"
            {
                super::cst::shift_fn_item(function, flat_start);
            }
        }
    }
    bound.program.items.extend(helpers.items.into_iter().filter(|item| {
        matches!(
            item,
            super::ast::Item::Fn(function)
                if function.name.name.starts_with(STDLIB_TEXT_MANGLE)
                    || function.name.name == "__av_text_find_option"
        )
    }));
    let source_len = source.len();
    let package = "__ace".to_string();
    let module = "text_predicates".to_string();
    let key = super::packages::unit_key(&package, &module);
    bound.segments.push(super::packages::PackageSegment { package, module, source, start: flat_start });
    Ok(super::age_package::AgeModuleSource { key, source_len, flat_start })
}

/// Link `__std_text_compare` / `__std_text_compare_at` when an Auto-profile
/// package uses relational operators (`<`/`<=`/`>`/`>=`) without already linking
/// the full text-predicates bundle (PLAN-1216 W2 / 025-sys-monitor).
pub(super) fn graft_package_text_compare(
    bound: &mut super::packages::BoundPackages,
) -> Result<Option<super::age_package::AgeModuleSource>, Diagnostic> {
    let compare_name = format!("{STDLIB_TEXT_MANGLE}compare");
    if bound.program.items.iter().any(|item| {
        matches!(item, super::ast::Item::Fn(function) if function.name.name == compare_name)
    }) {
        return Ok(None);
    }
    let has_relop = bound.segments.iter().any(|segment| {
        if segment.package == "__ace" {
            return false;
        }
        if segment.source.contains(".sort(") {
            return true;
        }
        let bytes = segment.source.as_bytes();
        bytes.iter().enumerate().any(|(i, &b)| {
            (b == b'<' && bytes.get(i + 1) != Some(&b'-'))
                || (b == b'>' && i > 0 && bytes[i - 1] != b'-')
        })
    });
    if !has_relop {
        return Ok(None);
    }
    let source =
        mangle_stdlib_functions(STDLIB_ASM_TEXT_AT, &["compare", "compare_at"], STDLIB_TEXT_MANGLE);
    let mut helpers = super::parse_program_with(&source, SourceProfile::Auto)?;
    let flat_start = bound.source_len() + 1;
    for item in &mut helpers.items {
        if let super::ast::Item::Fn(function) = item {
            if function.name.name.starts_with(STDLIB_TEXT_MANGLE) {
                super::cst::shift_fn_item(function, flat_start);
            }
        }
    }
    bound.program.items.extend(helpers.items.into_iter().filter(|item| {
        matches!(
            item,
            super::ast::Item::Fn(function) if function.name.name.starts_with(STDLIB_TEXT_MANGLE)
        )
    }));
    let source_len = source.len();
    let package = "__ace".to_string();
    let module = "text_compare".to_string();
    let key = super::packages::unit_key(&package, &module);
    bound.input_hash = crate::runtime_contract::sha256_hex(
        format!("package/stdlib-text-compare/1\n{}\n{source}", bound.input_hash).as_bytes(),
    );
    bound
        .segments
        .push(super::packages::PackageSegment { package, module, source, start: flat_start });
    Ok(Some(super::age_package::AgeModuleSource {
        key,
        source_len,
        flat_start,
    }))
}

// PLAN-1190（020/026/030 真语料）：纯 Auto 文本数值解析 helper，经包面
// 接枝共享给 AV / AC / A2R 三端（零新内建、按需接枝）。
const AV_TEXT_NUM_PARSE_HELPERS: &str = r#"
fn __std_text_to_int(s str) int {
    let n = s.len()
    var i = 0
    for i < n && (s.char_at(i).to_codepoint() == 32 || s.char_at(i).to_codepoint() == 9) {
        i = i + 1
    }
    var neg = false
    if i < n {
        let c0 = s.char_at(i).to_codepoint()
        if c0 == 45 {
            neg = true
            i = i + 1
        } else if c0 == 43 {
            i = i + 1
        }
    }
    var acc = 0
    for i < n {
        let p = s.char_at(i).to_codepoint()
        if p < 48 || p > 57 {
            i = n
        } else {
            acc = acc * 10 + (p - 48)
            i = i + 1
        }
    }
    if neg { return -acc }
    return acc
}

fn __std_text_parse_float(s str) f32 {
    let n = s.len()
    var i = 0
    for i < n && (s.char_at(i).to_codepoint() == 32 || s.char_at(i).to_codepoint() == 9) {
        i = i + 1
    }
    var neg = false
    if i < n {
        let c0 = s.char_at(i).to_codepoint()
        if c0 == 45 {
            neg = true
            i = i + 1
        } else if c0 == 43 {
            i = i + 1
        }
    }
    var acc f32 = 0.0f32
    var frac = false
    var scale f32 = 0.1f32
    for i < n {
        let p = s.char_at(i).to_codepoint()
        if p == 46 && !frac {
            frac = true
            i = i + 1
        } else if p >= 48 && p <= 57 {
            let d = (p - 48).to(f32)
            if frac {
                acc = acc + d * scale
                scale = scale * 0.1f32
            } else {
                acc = acc * 10.0f32 + d
            }
            i = i + 1
        } else {
            i = n
        }
    }
    if neg { return -acc }
    return acc
}

fn __std_text_to_float(s str) f32 {
    return __std_text_parse_float(s)
}
"#;

/// PLAN-1188（T-07）：普通 Auto 包面的标准库文本方法接枝——对标单文件
/// `graft_stdlib_text` 与 AGE 包面 `graft_package_text_predicates`，当任意
/// 应用模块使用 `.starts_with`/`.ends_with`/`.contains`/`.lines(`/`.find(`/
/// `.trim(`/`.split(`/`.substr(`/`.replace(` 时，将冻结 `stdlib/ace/asm/text.at`
/// 与 O(1)-stack `AV_TEXT_HELPERS`（`find`/`trim`/`split`/`replace`）统一挂入
/// `__std_text_*` 命名空间并写入 `bound.input_hash`。幂等；未使用时不注入。
pub fn graft_package_stdlib_text(
    bound: &mut super::packages::BoundPackages,
) -> Result<(), Diagnostic> {
    if bound.program.items.iter().any(|item| {
        matches!(item, super::ast::Item::Fn(f) if f.name.name == STDLIB_TEXT_FIND)
    }) {
        return Ok(());
    }
    let uses_text = bound.segments.iter().any(|seg| {
        seg.package != "__ace"
            && seg.package != "std"
            && (needs_text_predicates(&seg.source)
                || seg.source.contains(".lines(")
                || [".find(", ".trim(", ".split(", ".substr(", ".replace("]
                    .iter()
                    .any(|needle| seg.source.contains(needle)))
    });
    if !uses_text {
        return Ok(());
    }
    let replaced_by_av = [
        "find",
        "trim",
        "trim_start_at",
        "trim_end_at",
        "is_ws_cp",
        "split",
        "replace",
        "rep_at",
    ];
    let functions: Vec<&str> = STDLIB_ASM_TEXT_AT
        .lines()
        .filter_map(|line| {
            line.trim_start_matches("pub ")
                .strip_prefix("fn ")?
                .split_once('(')
                .map(|(name, _)| name)
        })
        .filter(|name| !replaced_by_av.contains(name))
        .collect();
    let mut source = mangle_stdlib_functions(STDLIB_ASM_TEXT_AT, &functions, STDLIB_TEXT_MANGLE);
    source.push_str(AV_TEXT_HELPERS);
    if bound.segments.iter().any(|s| s.source.contains(".charCodeAt")) {
        source.push_str(TEXT_UTF16_HELPER);
    }
    let helpers = super::parse_program_with(&source, SourceProfile::Auto)?;
    let start = bound.source_len() + 1;
    let mut kept = Vec::new();
    for item in helpers.items {
        if let super::ast::Item::Fn(mut function) = item {
            match function.name.name.as_str() {
                "__av_text_find" => function.name.name = format!("{STDLIB_TEXT_MANGLE}find"),
                "__av_text_trim" => function.name.name = format!("{STDLIB_TEXT_MANGLE}trim"),
                "__av_text_split" => function.name.name = format!("{STDLIB_TEXT_MANGLE}split"),
                "__av_text_replace" => function.name.name = format!("{STDLIB_TEXT_MANGLE}replace"),
                _ => {}
            }
            if function.name.name.starts_with(STDLIB_TEXT_MANGLE)
                || function.name.name == "__av_text_find_option"
            {
                super::cst::shift_fn_item(&mut function, start);
                kept.push(super::ast::Item::Fn(function));
            }
        }
    }
    bound.program.items.extend(kept);
    bound.input_hash = crate::runtime_contract::sha256_hex(
        format!("package/stdlib-text/1\n{}\n{source}", bound.input_hash).as_bytes(),
    );
    bound.segments.push(super::packages::PackageSegment {
        package: "__ace".into(),
        module: "stdlib_text".into(),
        source,
        start,
    });
    Ok(())
}

// AutoUI charCodeAt indexes UTF-16 code units (including the low
// surrogate), unlike scalar char_at or codepoint_at. Keep the original
// text borrowed and the index live; out-of-range reads yield zero.
const TEXT_UTF16_HELPER: &str = r#"
fn __std_text_charCodeAt(s str, index int) int {
    if index < 0 { return 0 }
    let n = s.len()
    if s.len_bytes() == n {
        if index >= n { return 0 }
        return s.char_at(index).to_codepoint()
    }
    var left = index
    var i = 0
    for i < n {
        let cp = s.char_at(i).to_codepoint()
        if cp < 65536 {
            if left == 0 { return cp }
            left = left - 1
        } else {
            let pair = cp - 65536
            if left == 0 { return 55296 + pair / 1024 }
            if left == 1 { return 56320 + pair % 1024 }
            left = left - 2
        }
        i = i + 1
    }
    return 0
}
"#;

// The assembly helpers use exact checked intrinsic signatures. Portable
// stdlib consumers still compile the shared source implementations.
const AV_TEXT_HELPERS: &str = r#"
fn __av_text_find_option(at int) ?int {
    if at < 0 { return None }
    return Some(at)
}

fn __av_text_find_at(s Str, sub Str, start int) ?int {
    return __av_text_find_option(__ace_text_find(s.to(str), sub.to(str), start))
}

fn __av_text_find(s str, sub str) ?int {
    return __av_text_find_option(__ace_text_find(s, sub, 0))
}

fn __av_text_trim(s str) Str {
    return __ace_text_trim(s)
}

fn __av_text_split(s str, sep str) List<Str> {
    var out = List<Str>.new()
    let width = sep.len()
    if width == 0 {
        out.push(s.clone())
        return out
    }
    let end = s.len()
    var start = 0
    var at = __ace_text_find(s, sep, start)
    for at >= 0 {
        out.push(s.slice(start, at).clone())
        start = at + width
        at = __ace_text_find(s, sep, start)
    }
    out.push(s.slice(start, end).clone())
    return out
}

fn __av_text_replace(s Str, from Str, into Str) Str {
    let width = from.len()
    if width == 0 {
        return s.clone()
    }
    let end = s.len()
    var at = __ace_text_find(s.to(str), from.to(str), 0)
    if at < 0 {
        return s.clone()
    }
    let has_into = into.len() > 0
    var parts = List<Str>.new()
    var start = 0
    for at >= 0 {
        parts.push(s.slice(start, at).clone())
        if has_into {
            parts.push(into.clone())
        }
        start = at + width
        at = __ace_text_find(s.to(str), from.to(str), start)
    }
    parts.push(s.slice(start, end).clone())
    for parts.len() > 1 {
        var next = List<Str>.new()
        let n = parts.len()
        var i = 0
        for i < n {
            if i + 1 < n {
                let joined Str = parts[i].clone() + parts[i + 1].clone()
                next.push(joined.move)
            } else {
                next.push(parts[i].clone())
            }
            i = i + 2
        }
        parts = next
    }
    return parts[0].clone()
}
"#;

pub fn text_scan_signature(symbol: &str) -> Option<(&'static [VT], VT)> {
    match symbol {
        "__ace_text_find" => Some((&[VT::Str, VT::Str, VT::I32], VT::I32)),
        "__ace_text_trim" => Some((&[VT::Str], VT::StrOwned)),
        "__ace_text_trim_len" => Some((&[VT::Str], VT::I32)),
        "__ace_text_upper" | "__ace_text_lower" => Some((&[VT::Str], VT::StrOwned)),
        _ => None,
    }
}

pub(super) const STDLIB_TEXT_TO_INT: &str = "__std_conv_require_int";
pub(super) const STDLIB_TEXT_TO_INT_OPT: &str = "__std_conv_to_int";
pub(super) const STDLIB_PARSE_U64: &str = "__std_conv_parse_u64";
const STDLIB_ASM_CONV_AT: &str = include_str!("../../../../stdlib/ace/asm/conv.at");

fn needs_stdlib_u64_parse(source: &str) -> bool {
    source.match_indices('.').any(|(index, _)| {
        source[index + 1..]
            .trim_start()
            .strip_prefix("parse_u64")
            .is_some_and(|tail| tail.trim_start().starts_with('('))
    })
}

/// The checked `str.parse_u64()` helper projected from the released stdlib.
pub fn stdlib_u64_parse_source() -> String {
    let (_, suffix) = STDLIB_ASM_CONV_AT
        .split_once("pub fn parse_u64")
        .expect("stdlib unsigned parse declaration");
    let (body, _) = suffix
        .split_once("pub fn from_u64")
        .expect("stdlib unsigned format declaration");
    mangle_stdlib_functions(
        &format!("pub fn parse_u64{body}").replace("s Str", "s str"),
        &["parse_u64"],
        "__std_conv_",
    )
}

/// Link the same parser in the ordinary package lane. Give the helper its
/// own source span range and bind the injected source to the package identity.
pub fn graft_package_u64_parse(bound: &mut super::packages::BoundPackages) -> Result<(), Diagnostic> {
    if !bound
        .segments
        .iter()
        .any(|segment| needs_stdlib_u64_parse(&segment.source))
    {
        return Ok(());
    }
    let source = stdlib_u64_parse_source();
    let mut helpers = super::parse_program_with(&source, SourceProfile::Auto)?;
    let start = bound.source_len() + 1;
    for item in &mut helpers.items {
        let super::ast::Item::Fn(function) = item else {
            unreachable!("unsigned conversion graft contains one function")
        };
        super::cst::shift_fn_item(function, start);
    }
    bound.program.items.extend(helpers.items);
    bound.input_hash = crate::runtime_contract::sha256_hex(
        format!("package/stdlib-u64/1\n{}\n{source}", bound.input_hash).as_bytes(),
    );
    bound.segments.push(super::packages::PackageSegment {
        package: "__ace".into(),
        module: "stdlib_u64".into(),
        source,
        start,
    });
    Ok(())
}

/// PLAN-1131 (r2): the legacy standard-library type names the ordinary
/// language face answers through the grafted migration records.
pub fn is_migration_type_name(name: &str) -> bool {
    matches!(name, "HashMap" | "HashSet" | "StringBuilder" | "Map")
}

/// PLAN-1131 (r2): the frozen `auto.str` module of the ordinary Auto
/// package face. The legacy corpus imports the text helpers by module
/// (`use auto.str: len`), and the package face resolves that as members of
/// a module — so the module carries the same text implementation (the
/// frozen `text.at`, name-mangled) and the same forwarders the single-file
/// adapter appends, as public functions. No second text algorithm.
pub fn legacy_auto_str_module_source() -> String {
    let functions: Vec<_> = STDLIB_ASM_TEXT_AT
        .lines()
        .filter_map(|line| {
            line.trim_start_matches("pub ")
                .strip_prefix("fn ")?
                .split_once('(')
                .map(|(name, _)| name)
        })
        .collect();
    let mut source = mangle_stdlib_functions(
        STDLIB_ASM_TEXT_AT,
        &functions,
        STDLIB_TEXT_MANGLE,
    );
    for (name, forwarder) in LEGACY_STR_FORWARDERS {
        let Some(body) = forwarder.strip_prefix(&format!("fn {name}(")) else {
            continue;
        };
        source.push('\n');
        source.push_str("pub fn ");
        source.push_str(name);
        source.push('(');
        source.push_str(body);
    }
    source
}

/// PLAN-1131 (r2): the frozen `auto.result` module. The legacy corpus
/// writes `use auto.result` and then the builtin `Result.Ok`/`is_ok`
/// spellings; the module exists so the import resolves, and documents that
/// the Result family itself is builtin (no functions of its own).
pub fn legacy_auto_result_module_source() -> &'static str {
    "// PLAN-1131: the legacy `auto.result` module. Result, Ok and Err are\n\
     // builtin on the ordinary language face; this module only gives the\n\
     // legacy import a target.\n\
     pub const LEGACY_RESULT_MODULE int = 1\n"
}

/// PLAN-1131 (r2): whether a program module imports the legacy `auto.str`
/// or `auto.result` module.
pub fn legacy_auto_imports(sources: &[&str]) -> (bool, bool) {
    let mut text = false;
    let mut result = false;
    for source in sources {
        for line in source.lines() {
            let line = line.trim();
            if line.starts_with("use auto.str") {
                text = true;
            } else if line.starts_with("use auto.result") {
                result = true;
            }
        }
    }
    (text, result)
}

/// PLAN-1131 (r2): the migration containers on the ordinary Auto package
/// face. A multi-module program names `HashMap`/`HashSet`/`StringBuilder`
/// exactly like a single file; the same pure-Auto records
/// (`map_str.at`, `builder.at`) are appended to the bound program as one
/// hidden segment, so the resolver's constructor fallback, the annotation
/// fallback and the spelling rewrite apply unchanged across module borders.
/// A type a module declares under the same name wins at resolve time.
pub fn graft_package_migration_types(
    bound: &mut super::packages::BoundPackages,
) -> Result<(), Diagnostic> {
    let mentions = |names: &[&str]| {
        bound.segments.iter().any(|segment| {
            let source = &segment.source;
            if !names.iter().any(|name| source.contains(name)) {
                return false;
            }
            // Package segments also include assembled library sources. A
            // migration name in a comment or literal is no type use.
            let Ok((source, _)) = super::fstr::desugar_fstrings_auto(source) else {
                return false;
            };
            let Ok(grammar) = super::cst::profile_grammar(SourceProfile::Auto) else {
                return false;
            };
            let pages = std::rc::Rc::new(ace_syntax_runtime::snapshot::PageStore::new());
            let snapshot = ace_syntax_runtime::snapshot::Snapshot::from_text(&pages, &source);
            ace_syntax_runtime::lexer::lex_all(grammar.program(), grammar.scanner(), &snapshot)
                .is_ok_and(|scan| {
                    scan.tokens.iter().any(|token| {
                        !token.error
                            && grammar.program().token_name(token.token) == "ident"
                            && source
                                .get(token.start as usize..token.end as usize)
                                .is_some_and(|word| names.contains(&word))
                    })
                })
        })
    };
    let mut source = String::new();
    if mentions(&["HashMap", "HashSet"]) {
        source.push_str(STDLIB_ASM_MAP_STR_AT);
    }
    if mentions(&["StringBuilder"]) {
        source.push('\n');
        source.push_str(STDLIB_ASM_BUILDER_AT);
    }
    if source.is_empty() {
        return Ok(());
    }
    let mut helpers = super::parse_program_with(&source, SourceProfile::Auto)?;
    let start = bound.source_len() + 1;
    for item in &mut helpers.items {
        match item {
            super::ast::Item::Fn(function) => super::cst::shift_fn_item(function, start),
            super::ast::Item::Type(record) => super::cst::shift_type_item(record, start),
            _ => unreachable!("the migration graft holds record types only"),
        }
    }
    bound.program.items.extend(helpers.items);
    bound.input_hash = crate::runtime_contract::sha256_hex(
        format!("package/stdlib-migration/1\n{}\n{source}", bound.input_hash).as_bytes(),
    );
    bound.segments.push(super::packages::PackageSegment {
        package: "__ace".into(),
        module: "stdlib_migration".into(),
        source,
        start,
    });
    Ok(())
}
pub(super) fn needs_integer_parse(user_source: &str) -> bool {
    user_source.match_indices(".to").any(|(index, method)| {
        user_source[index + method.len()..]
            .trim_start()
            .strip_prefix('(')
            .and_then(|arguments| arguments.trim_start().strip_prefix("int"))
            .is_some_and(|remainder| remainder.trim_start().starts_with(')'))
    })
}

/// `.to(int)` 的解析实现源：stdlib to_int/parse_at 接枝 + Option 消费
/// helper（非法输入走语言 checked 错误通道——fail-closed，None 行为裁定见
/// PLAN-118 §10）。
fn stdlib_integer_parse_source() -> String {
    // Reuse the standard-library parser. An ordinary conversion consumes
    // its Option through the language's checked error channel.
    let (parse, _) = STDLIB_ASM_CONV_AT
        .split_once("pub fn is_uint")
        .expect("stdlib conversion and predicate declarations");
    let mut source = String::new();
    source.push('\n');
    source.push_str(&mangle_stdlib_functions(
        &parse.replace("s Str", "s str"),
        &["to_int", "parse_at"],
        "__std_conv_",
    ));
    source.push_str(
        r#"
fn __std_conv_require_int(s str) int {
    let parsed = __std_conv_to_int(s)
    is parsed {
        Some(n) -> { return n }
        else -> { return __std_conv_bad_int() }
    }
}
fn __std_conv_bad_int() int {
    fail("ValueError: invalid integer text")
}
"#,
    );
    source
}

fn graft_stdlib_integer_parse(user_source: &str, mut source: String) -> String {
    if !needs_integer_parse(user_source) {
        return source;
    }
    source.push_str(&stdlib_integer_parse_source());
    source
}

fn needs_optional_int_parse(user_source: &str) -> bool {
    user_source.match_indices('.').any(|(index, _)| {
        user_source[index + 1..]
            .trim_start()
            .strip_prefix("to_int")
            .is_some_and(|tail| tail.trim_start().starts_with('('))
    })
}

fn stdlib_optional_int_parse_source() -> String {
    let (parse, _) = STDLIB_ASM_CONV_AT
        .split_once("pub fn is_uint")
        .expect("stdlib conversion and predicate declarations");
    let mut source = String::new();
    source.push('\n');
    source.push_str(&mangle_stdlib_functions(
        &parse.replace("s Str", "s str"),
        &["to_int", "parse_at"],
        "__std_conv_",
    ));
    source
}

/// PLAN-118：包面 `.to(int)` / `.to_int()` 接枝——镜像 graft_package_u64_parse 的包绑定
/// 通道（paint 的 PaintHit `id.substr(2,…).to(int)` 及普通包 `s.to_int()` 消费；
/// 仅用 `.to_int()` 时只挂 `__std_conv_to_int`/`parse_at`，不注入 `fail` helper）。
pub fn graft_package_integer_parse(
    bound: &mut super::packages::BoundPackages,
) -> Result<(), Diagnostic> {
    let want_strict = bound
        .segments
        .iter()
        .any(|segment| segment.package != "__ace" && needs_integer_parse(&segment.source));
    let want_opt = bound
        .segments
        .iter()
        .any(|segment| segment.package != "__ace" && needs_optional_int_parse(&segment.source));
    if !want_strict && !want_opt {
        return Ok(());
    }
    if bound.program.items.iter().any(|item| {
        matches!(item, super::ast::Item::Fn(f) if f.name.name == STDLIB_TEXT_TO_INT_OPT)
    }) {
        return Ok(());
    }
    let source = if want_strict {
        stdlib_integer_parse_source()
    } else {
        stdlib_optional_int_parse_source()
    };
    let mut helpers = super::parse_program_with(&source, SourceProfile::Auto)?;
    let start = bound.source_len() + 1;
    for item in &mut helpers.items {
        let super::ast::Item::Fn(function) = item else {
            unreachable!("integer-parse graft contains only functions")
        };
        super::cst::shift_fn_item(function, start);
    }
    bound.program.items.extend(helpers.items);
    bound.input_hash = crate::runtime_contract::sha256_hex(
        format!("package/stdlib-int-parse/1\n{}\n{source}", bound.input_hash).as_bytes(),
    );
    bound.segments.push(super::packages::PackageSegment {
        package: "__ace".into(),
        module: "stdlib_int_parse".into(),
        source,
        start,
    });
    Ok(())
}

fn graft_stdlib_text(
    user_source: &str,
    mut src: String,
    legacy_text: bool,
    script_dialect: bool,
) -> String {
    if legacy_text
        || script_dialect
        || needs_text_predicates(user_source)
        || user_source.contains(".lines(")
        || [".find(", ".trim(", ".split(", ".substr(", ".replace("]
            .iter()
            .any(|name| user_source.contains(name))
    {
        let functions: Vec<_> = STDLIB_ASM_TEXT_AT
            .lines()
            .filter_map(|line| {
                line.trim_start_matches("pub ")
                    .strip_prefix("fn ")?
                    .split_once('(')
                    .map(|(name, _)| name)
            })
            .collect();
        src.push('\n');
        src.push_str(&mangle_stdlib_functions(
            STDLIB_ASM_TEXT_AT,
            &functions,
            STDLIB_TEXT_MANGLE,
        ));
        src.push_str(AV_TEXT_HELPERS);
        if user_source.contains(".charCodeAt") {
            src.push_str(TEXT_UTF16_HELPER);
        }
    }
    src
}

fn strip_pub_prefix(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        out.push_str(line.strip_prefix("pub ").unwrap_or(line));
        out.push('\n');
    }
    out
}

/// PLAN-1124: the single-file JSON and CSV modules carry ordinary words as
/// public names. Like the list graft they move every free function into a
/// reserved namespace and re-export the public names as forwarders, so a
/// program's own `fn parse` or `fn json_cp` can never be mistaken for the
/// library's, and a user name that collides with a reserved one keeps the
/// ordinary duplicate-fn diagnostic.
const STDLIB_JSON_MANGLE: &str = "__std_json_";
const STDLIB_CSV_MANGLE: &str = "__std_csv_";
const STDLIB_DECIMAL_MANGLE: &str = "__std_dec_";

/// The generic entry points are not mangled (a generic declaration is not
/// call-shaped, and nothing in the modules calls them), so they need no
/// forwarder.
const STDLIB_JSON_FORWARDERS: &str = r#"
fn parse(s str) ?JsonValue { return __std_json_parse(s) }
fn parse_strict(s str) JsonValue { return __std_json_parse_strict(s) }
fn is_valid(s str) bool { return __std_json_is_valid(s) }
fn minify(s str) Str { return __std_json_minify(s) }
fn prettify(s str) Str { return __std_json_prettify(s) }
"#;
const STDLIB_CSV_FORWARDERS: &str = r#"
fn csv_parse(text str) Str { return __std_csv_csv_parse(text) }
fn csv_parse_with_delimiter(text str, delim str) Str { return __std_csv_csv_parse_with_delimiter(text, delim) }
fn csv_encode(data str) Str { return __std_csv_csv_encode(data) }
fn csv_encode_with_delimiter(data str, delim str) Str { return __std_csv_csv_encode_with_delimiter(data, delim) }
fn csv_parse_rows(text str, delim str = ",") List<List<Str>> { return __std_csv_csv_parse_rows(text, delim) }
fn csv_encode_rows(rows List<List<Str>>, delim str = ",") Str { return __std_csv_csv_encode_rows(rows, delim) }
"#;
const STDLIB_DECIMAL_FORWARDERS: &str = r#"
fn DEC_ROUND_HALF_UP() int { return __std_dec_DEC_ROUND_HALF_UP() }
fn DEC_ROUND_HALF_EVEN() int { return __std_dec_DEC_ROUND_HALF_EVEN() }
fn DEC_ROUND_DOWN() int { return __std_dec_DEC_ROUND_DOWN() }
fn DEC_ROUND_UP() int { return __std_dec_DEC_ROUND_UP() }
fn DEC_ROUND_FLOOR() int { return __std_dec_DEC_ROUND_FLOOR() }
fn DEC_ROUND_CEILING() int { return __std_dec_DEC_ROUND_CEILING() }
"#;

fn uses_stdlib_names(
    references: &std::collections::BTreeSet<String>,
    declared: &std::collections::BTreeSet<String>,
    names: &[&str],
) -> bool {
    references
        .iter()
        .any(|name| !declared.contains(name) && names.contains(&name.as_str()))
}

fn needs_stdlib_json_graft(
    references: &std::collections::BTreeSet<String>,
    declared: &std::collections::BTreeSet<String>,
) -> bool {
    uses_stdlib_names(
        references,
        declared,
        super::packages::stdlib::AUTO_JSON_NAMES,
    )
}

fn needs_stdlib_csv_graft(
    references: &std::collections::BTreeSet<String>,
    declared: &std::collections::BTreeSet<String>,
) -> bool {
    uses_stdlib_names(
        references,
        declared,
        super::packages::stdlib::AUTO_CSV_NAMES,
    )
}

fn needs_stdlib_decimal_graft(
    references: &std::collections::BTreeSet<String>,
    declared: &std::collections::BTreeSet<String>,
) -> bool {
    uses_stdlib_names(
        references,
        declared,
        super::packages::stdlib::AUTO_DECIMAL_NAMES,
    )
}

/// `mangle_stdlib_functions` over a module that also declares record
/// methods: an indented `fn name(` is a method and keeps its name, while
/// the calls in its body are renamed like every other call site.
fn mangle_stdlib_module(source: &str, functions: &[&str], prefix: &str) -> String {
    source
        .lines()
        .map(|line| {
            let method_decl = line.starts_with(' ') && line.trim_start().starts_with("fn ");
            if method_decl {
                line.to_string()
            } else {
                mangle_stdlib_functions(line, functions, prefix)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The module with its plain-named free functions under `prefix`, followed
/// by `forwarders`.
fn stdlib_module_graft(source: &str, prefix: &str, forwarders: &str) -> String {
    let plain: Vec<&str> = source
        .lines()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("pub fn ")
                .or_else(|| line.strip_prefix("fn "))?;
            let at = rest.find(['(', '<'])?;
            let generic = rest.as_bytes()[at] == b'<';
            let name = &rest[..at];
            (!generic && !name.starts_with("__")).then_some(name)
        })
        .collect();
    format!(
        "{}\n{}\n",
        mangle_stdlib_module(&strip_pub_prefix(source), &plain, prefix),
        forwarders
    )
}

/// The JSON module's record type. A program that declares the same name
/// keeps its own: the grafted record then moves into the reserved
/// namespace, as the free functions always do.
const STDLIB_JSON_RECORD: &str = "JsonValue";
const STDLIB_DECIMAL_RECORD: &str = "Decimal";

/// Every whole identifier `from` in `src` becomes `to`. In the JSON module
/// the record's name appears only where it names the type.
fn rename_identifier(src: &str, from: &str, to: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_alphanumeric() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if &src[start..i] == from {
                out.push_str(to);
            } else {
                out.push_str(&src[start..i]);
            }
        } else {
            let ch = src[i..].chars().next().expect("character boundary");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn stdlib_json_graft_text(record_taken: bool) -> &'static str {
    static PLAIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    static RENAMED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    if !record_taken {
        return PLAIN.get_or_init(|| {
            stdlib_module_graft(
                super::packages::stdlib::auto_json_source(),
                STDLIB_JSON_MANGLE,
                STDLIB_JSON_FORWARDERS,
            )
        });
    }
    RENAMED.get_or_init(|| {
        rename_identifier(
            &stdlib_module_graft(
                super::packages::stdlib::auto_json_source(),
                STDLIB_JSON_MANGLE,
                STDLIB_JSON_FORWARDERS,
            ),
            STDLIB_JSON_RECORD,
            &format!("{STDLIB_JSON_MANGLE}{STDLIB_JSON_RECORD}"),
        )
    })
}

fn graft_stdlib_json(
    graft: bool,
    declared: &std::collections::BTreeSet<String>,
    mut src: String,
) -> String {
    if graft {
        src.push('\n');
        src.push_str(stdlib_json_graft_text(
            declared.contains(STDLIB_JSON_RECORD),
        ));
    }
    src
}

fn stdlib_decimal_graft_text(record_taken: bool) -> &'static str {
    static PLAIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    static RENAMED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    if !record_taken {
        return PLAIN.get_or_init(|| {
            stdlib_module_graft(
                super::packages::stdlib::auto_decimal_source(),
                STDLIB_DECIMAL_MANGLE,
                STDLIB_DECIMAL_FORWARDERS,
            )
        });
    }
    RENAMED.get_or_init(|| {
        rename_identifier(
            &stdlib_module_graft(
                super::packages::stdlib::auto_decimal_source(),
                STDLIB_DECIMAL_MANGLE,
                STDLIB_DECIMAL_FORWARDERS,
            ),
            STDLIB_DECIMAL_RECORD,
            &format!("{STDLIB_DECIMAL_MANGLE}{STDLIB_DECIMAL_RECORD}"),
        )
    })
}

fn graft_stdlib_decimal(
    graft: bool,
    declared: &std::collections::BTreeSet<String>,
    mut src: String,
) -> String {
    if graft {
        src.push('\n');
        src.push_str(stdlib_decimal_graft_text(
            declared.contains(STDLIB_DECIMAL_RECORD),
        ));
    }
    src
}

fn graft_stdlib_csv(graft: bool, mut src: String) -> String {
    if graft {
        static GRAFT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let graft = GRAFT.get_or_init(|| {
            stdlib_module_graft(
                super::packages::stdlib::auto_csv_source(),
                STDLIB_CSV_MANGLE,
                STDLIB_CSV_FORWARDERS,
            )
        });
        src.push('\n');
        src.push_str(graft);
    }
    src
}

#[cfg(test)]
mod plan118_package_graft_tests {
    use super::*;

    /// PLAN-118 件①：包面文本接枝集含 substr（master text.at 既有 fn），
    /// 且 mangle 后声明恰好一次。
    #[test]
    fn package_text_graft_includes_substr() {
        let m = mangle_stdlib_functions(STDLIB_ASM_TEXT_AT, &graft_fns(), STDLIB_TEXT_MANGLE);
        let decl = format!("fn {STDLIB_TEXT_MANGLE}substr(");
        assert_eq!(
            m.matches(&decl).count(),
            1,
            "grafted substr declaration must appear exactly once"
        );
    }

    /// PLAN-118 件③：`.to(int)` 触发词形检测（成对/空白变体）+ 接枝源含
    /// require_int/bad_int 两个 helper。
    #[test]
    fn integer_parse_graft_trigger_and_source() {
        assert!(needs_integer_parse("var n = s.to(int)"));
        assert!(needs_integer_parse("f( x.to( int ) )"));
        assert!(!needs_integer_parse("var n = s.to(str)"));
        let src = stdlib_integer_parse_source();
        assert!(src.contains(STDLIB_TEXT_TO_INT));
        assert!(src.contains("__std_conv_bad_int"));
        assert!(src.contains("__std_conv_to_int"));
    }
}

mod stdlib_list_graft_tests {
    use super::*;

    /// PLAN-1082: the graft transform is byte-stable over the frozen
    /// module — every declared fn mangled exactly once, internal calls
    /// connected, method-call shapes untouched, `pub` markers dropped,
    /// and no bare set-name call survives.
    #[test]
    fn mangle_is_stable_and_complete() {
        let m = mangle_stdlib_list(STDLIB_ASM_LIST_AT);
        for name in STDLIB_LIST_FNS {
            assert!(
                m.contains(&format!("fn {STDLIB_LIST_MANGLE}{name}(")),
                "declaration of {name} must be mangled"
            );
        }
        // method-call shapes on receivers stay unmangled
        assert!(m.contains("ys.push(x)"));
        assert!(m.contains("xs.len()"));
        assert!(m.contains("work.remove(mi)"));
        // internal free-fn calls are renamed
        assert!(m.contains("__std_list_copy_all(xs, work, 0)"));
        assert!(m.contains("__std_list_drain_into(work, ys, xs.len())"));
        assert!(m.contains("__std_list_min_index(work, 0, 1, work.get(0))"));
        // no bare public-name declarations remain
        assert!(!m.contains("
fn sort("));
        assert!(!m.contains("
fn map("));
        // pub markers dropped (auto face has no pub token)
        assert!(!m.contains("pub "));
        // zero-graft identity for sources without the trigger faces
        let plain = "fn main() int { return 1 }";
        assert_eq!(graft_stdlib_list(plain), plain);
        assert!(graft_stdlib_list("fn main() int { let xs = List.new(1, 2)
 return xs[0] }").len() > 100);
    }

    /// PLAN-1121: the map/set migration graft fires on the legacy names
    /// and stays byte-identical otherwise.
    #[test]
    fn stdlib_mapset_graft_trigger_and_identity() {
        let plain = "fn main() int { return 1 }";
        assert_eq!(graft_stdlib_mapset(plain), plain);
        let hit = graft_stdlib_mapset("fn main() int { var m = HashMap.new()
 return 0 }");
        assert!(hit.contains("type __std_HashMap {"));
        assert!(hit.contains("type __std_HashSet {"));
        let hit = graft_stdlib_mapset("fn main() int { var s = HashSet.new()
 return 0 }");
        assert!(hit.contains("type __std_HashSet {"));
    }

    /// PLAN-1131: the StringBuilder graft fires on the legacy name only and
    /// stays byte-identical otherwise.
    #[test]
    fn stdlib_builder_graft_trigger_and_identity() {
        let plain = "fn main() int { return 1 }";
        assert_eq!(graft_stdlib_builder(plain), plain);
        // the name inside a string literal is still the trigger (the same
        // text rule as the other grafts); the graft is appended after it
        let hit = graft_stdlib_builder("fn main() int { var s = \"StringBuilder\".len()\n return 0 }");
        assert!(hit.ends_with(&format!("\n{STDLIB_ASM_BUILDER_AT}\n")));
        let hit = graft_stdlib_builder("var sb = StringBuilder.new(1024)\nsb.drop()\n0\n");
        assert!(hit.starts_with("var sb = StringBuilder.new(1024)"));
        assert!(hit.contains("type __std_StringBuilder {"));
        // no second text or container algorithm: the graft composes the
        // List surface, `+` and the f-string only
        assert!(!STDLIB_ASM_BUILDER_AT.contains("fn __std_text_"));
        assert!(!STDLIB_ASM_BUILDER_AT.contains("__ace_text_"));
    }

    /// PLAN-1131 r2 (review notes R-1131-08/09): a source without a legacy
    /// import is handed on untouched, and the byte length is preserved for
    /// every input — including a scan that cannot succeed.
    #[test]
    fn legacy_import_mask_changes_nothing_without_an_import() {
        for src in [
            "",
            "fn main() int {\n    var s = \"quotes and 'chars'\"\n    return s.len()\n}\n",
            "fn f() int { return 1 }\n// use auto.result in a comment is not an import line\n",
            "\0\u{7f}use auto.result\n",
        ] {
            let (masked, imports) = mask_legacy_imports(src);
            assert_eq!(masked.len(), src.len(), "{src:?}");
            assert_eq!(imports, LegacyImports::default(), "{src:?}");
        }
        let src = "fn main() int { return 1 }\n";
        assert_eq!(mask_legacy_imports(src), (src.to_string(), LegacyImports::default()));
    }

    /// PLAN-1131 r2: the package-face pieces — the type names the binder
    /// lets through, the import detector, and the frozen legacy modules.
    #[test]
    fn package_face_legacy_pieces() {
        for name in ["HashMap", "HashSet", "StringBuilder", "Map"] {
            assert!(is_migration_type_name(name));
        }
        for name in ["List", "Result", "HashMapper", "stringbuilder", ""] {
            assert!(!is_migration_type_name(name));
        }
        let imports = |sources: &[&str]| legacy_auto_imports(sources);
        assert_eq!(imports(&["fn main() int { return 1 }"]), (false, false));
        assert_eq!(
            imports(&["use auto.str: len\nfn main() int { return 1 }"]),
            (true, false)
        );
        assert_eq!(imports(&["use auto.result\n"]), (false, true));
        assert_eq!(
            imports(&[
                "// use auto.str: len\nfn main() int { return 1 }",
                "  use auto.result\n",
                "  use auto.str: upper\n",
            ]),
            (true, true),
            "indented lines count; a commented one does not start the line"
        );
        let text = legacy_auto_str_module_source();
        for (name, _) in LEGACY_STR_FORWARDERS {
            assert!(text.contains(&format!("pub fn {name}(")), "{name} is a public member");
        }
        assert!(text.contains("__std_text_byte_len"), "the frozen text module is inlined");
        assert!(!text.contains("__ace_text_"), "no intrinsic the package binder cannot bind");
        assert!(!text.contains("pub fn __std_text_"), "the implementation stays private");
        assert!(legacy_auto_result_module_source().contains("pub const LEGACY_RESULT_MODULE int = 1"));
    }

    /// PLAN-1131: the legacy import lines are blanked byte for byte; every
    /// other byte (and so every user span) is unchanged.
    #[test]
    fn legacy_imports_are_masked_in_place() {
        let plain = "fn main() int {\n    return 1\n}\n";
        assert_eq!(
            mask_legacy_imports(plain),
            (plain.to_string(), LegacyImports::default())
        );
        let src = "use auto.str: len, is_empty, len\nfn main() int {\n    return len(\"x\")\n}\nuse auto.result\n";
        let (masked, imports) = mask_legacy_imports(src);
        assert_eq!(masked.len(), src.len(), "byte length is preserved");
        let first = "use auto.str: len, is_empty, len\n";
        let last = "use auto.result\n";
        let blank = |line: &str| format!("{}\n", " ".repeat(line.len() - 1));
        assert!(masked.starts_with(&blank(first)), "{masked:?}");
        assert!(masked.ends_with(&blank(last)), "{masked:?}");
        assert_eq!(src.find("fn main()").unwrap(), masked.find("fn main()").unwrap());
        assert_eq!(
            imports.str_names,
            vec!["len".to_string(), "is_empty".to_string()],
            "written order, deduplicated"
        );
        assert!(imports.result);
        // CRLF endings keep their line breaks
        let (masked, imports) = mask_legacy_imports("use auto.str: len\r\nvar a = 1\r\n");
        assert!(masked.starts_with("                 \r\n"));
        assert_eq!(imports.str_names, vec!["len".to_string()]);
    }

    /// PLAN-1131: anything that is not the exact legacy form is left to the
    /// parser's ordinary named rejection.
    #[test]
    fn legacy_import_mask_leaves_other_lines_alone() {
        for src in [
            "use auto.nope: len\n",
            "use std.text.byte_len\n",
            "use auto.str\n",
            "use auto.str: a b\n",
            "use auto.str:\n",
            "use auto.str: len is_empty\n",
            "use auto.result: Ok\n",
            "use auto.result.extra\n",
            "fn f() int { return len(use auto.str: 1) }\n",
        ] {
            let (masked, imports) = mask_legacy_imports(src);
            assert_eq!(masked, src, "{src:?}");
            assert_eq!(imports, LegacyImports::default(), "{src:?}");
        }
        // the words as program text inside a line are not an import
        let src = "fn main() int {\n    var s = \"use auto.result\"\n    return s.len()\n}\n";
        assert_eq!(mask_legacy_imports(src), (src.to_string(), LegacyImports::default()));
        // a quoted line is not the bare import line (the quotes are part of
        // the trimmed text), so a string holding the words is program text
        assert_eq!(
            mask_legacy_imports("\"use auto.result\"\n"),
            ("\"use auto.result\"\n".to_string(), LegacyImports::default())
        );
    }

    /// PLAN-1131: every legacy text forwarder calls the frozen text module;
    /// the names are the ones the legacy corpus imports.
    #[test]
    fn legacy_str_forwarders_call_the_text_module() {
        let names: Vec<&str> = LEGACY_STR_FORWARDERS.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            vec![
                "len", "is_empty", "upper", "lower", "contains", "starts_with", "ends_with",
                "find", "trim", "replace", "reverse", "char_at",
            ]
        );
        for (name, body) in LEGACY_STR_FORWARDERS {
            assert!(body.starts_with(&format!("fn {name}(")), "{name}");
            assert!(body.contains("__std_text_"), "{name} forwards to the text module");
        }
        // the grafted module is the repo file, so every callee exists there
        for callee in [
            "byte_len", "upper_ascii", "lower_ascii", "contains", "starts_with", "ends_with",
            "find", "trim", "replace", "reverse", "char_code_at",
        ] {
            assert!(
                STDLIB_ASM_TEXT_AT
                    .lines()
                    .any(|line| line.trim_start().starts_with(&format!("pub fn {callee}("))),
                "text.at declares {callee}"
            );
        }
    }

    fn names(
        src: &str,
    ) -> (
        std::collections::BTreeSet<String>,
        std::collections::BTreeSet<String>,
    ) {
        let (program, _, _) = crate::source::parser::parse_auto_program_for_instances(src)
            .expect("test source parses");
        let names = crate::source::stdlib_refs::analyze(&program);
        (
            names.referenced,
            crate::source::stdlib_refs::declared_names(&program),
        )
    }

    /// Bind through the shared front door. The generic `encode` of a JSON
    /// graft is a template: as in the ordinary pipeline, the templates leave
    /// before binding (their instances are the consumer's pass).
    fn compiles(src: &str) -> Result<(), Vec<Diagnostic>> {
        compile_language_source_with(src, "main.at", &[], |program| {
            program.items.retain(
                |item| !matches!(item, crate::source::ast::Item::Fn(f) if !f.type_params.is_empty()),
            );
            Ok(())
        })
        .map(|_| ())
    }

    /// Declaring a reserved name of a graft must be an ordinary clash.
    const RESERVED: &str =
        "fn __json_num_core() int { return 1 }\nfn __std_csv_csv_parse() int { return 1 }\n";

    /// PLAN-1124: a name inside a comment or a string literal, or a name the
    /// program declares itself, is not a reference to the library.
    #[test]
    fn stdlib_json_csv_graft_follows_references() {
        let (refs, own) = names(
            "// encode minify prettify parse_strict JsonValue csv_parse(\n\
             fn label() Str { return \"prettify and minify and csv_parse(\" }\n\
             fn main() int { return 0 }\n",
        );
        assert!(refs.is_empty(), "{refs:?}");
        assert_eq!(
            own.iter().map(String::as_str).collect::<Vec<_>>(),
            ["label", "main"]
        );
        assert!(!needs_stdlib_json_graft(&refs, &own));
        assert!(!needs_stdlib_csv_graft(&refs, &own));

        let (refs, own) = names(
            "type JsonValue { v int }\n\
             fn parse(s Str) Str { return s }\n\
             // encode\n\
             fn main() int {\n\
                 let j JsonValue = JsonValue { v: 3 }\n\
                 let t Str = parse(\"x\")\n\
                 return j.v + t.len()\n\
             }\n",
        );
        // The program's own declarations are referenced, not the library's.
        // A method name (`len`) belongs to its type and is no reference.
        assert!(
            refs.contains("JsonValue") && refs.contains("parse"),
            "{refs:?}"
        );
        assert!(!refs.contains("len"), "{refs:?}");
        assert!(own.contains("JsonValue") && own.contains("parse"));
        assert!(!needs_stdlib_json_graft(&refs, &own));

        let (refs, own) = names("fn main() int {\n    let v = parse_strict(\"1\")\n    return v.as_int()\n}\nfn f() int { let _u = csv_encode(csv_parse(\"a,b\")) \n return 0 }");
        assert!(needs_stdlib_json_graft(&refs, &own));
        assert!(needs_stdlib_csv_graft(&refs, &own));

        let (refs, own) = names("type Item as JsonEncodable { x int }\nfn main() int { return 0 }");
        assert!(needs_stdlib_json_graft(&refs, &own));

        // A reference nested in every syntactic position counts.
        for src in [
            "fn f(v JsonValue) int { return 1 }",
            "fn f() ?JsonValue { return None }",
            "fn f() int { var xs = List<JsonValue>.new() \n return xs.len() }",
            "fn f() int { let a = [minify(\"1\")] \n return a.len() }",
            "fn f() int { if parse_strict(\"1\").is_object() { return 1 } else { return 0 } }",
            "fn f() int { for 0 < 1 { if is_valid(\"1\") { break } } \n return 0 }",
            "fn f() int { try { let _u = encode(1) } catch e { } \n return 0 }",
            "fn f() int { let g = prettify \n return 0 }",
            "enum E { A(Str) }\nfn f() int { return 0 }",
        ] {
            let (refs, own) = names(src);
            let wants_json = !src.starts_with("enum");
            assert_eq!(needs_stdlib_json_graft(&refs, &own), wants_json, "{src}");
        }
    }

    /// Where a local binding can be declared, with `{n}` for its name.
    const BINDINGS: &[(&str, &str)] = &[
        ("local", "fn main() int {\n    let {n} = 1\n    return {n}\n}\n"),
        (
            "mutable local",
            "fn main() int {\n    var {n} = 1\n    {n} = {n} + 1\n    return {n}\n}\n",
        ),
        (
            "parameter",
            "fn helper({n} int) int {\n    return {n} + 1\n}\nfn main() int {\n    return helper(4)\n}\n",
        ),
        (
            "nested function",
            "fn main() int {\n    fn {n}(x int) int {\n        return x + 1\n    }\n    return {n}(1)\n}\n",
        ),
        (
            "closure",
            "fn main() int {\n    var {n} = fn (x int) int {\n        return x + 2\n    }\n    return {n}(1)\n}\n",
        ),
        (
            "loop binding",
            "fn main() int {\n    var xs = List.new(1, 2)\n    var total = 0\n    for {n} in xs {\n        total = total + {n}\n    }\n    return total\n}\n",
        ),
        (
            "catch binding",
            "fn main() int {\n    var {n} = 0\n    try {\n        {n} = 1\n    } catch {n} {\n        return 1\n    }\n    return {n}\n}\n",
        ),
        (
            "destructured local",
            "fn main() int {\n    let ({n}, other) = (1, 2)\n    return {n} + other\n}\n",
        ),
        (
            "inner block",
            "fn main() int {\n    var total = 0\n    if 0 < 1 {\n        let {n} = 3\n        total = {n}\n    }\n    return total\n}\n",
        ),
    ];

    /// PLAN-1124 (review r2, F-13): a local binding that carries a library
    /// name is no reference, in every position a binding can be declared and
    /// for every public name of both modules. Such a program compiles without
    /// the graft.
    #[test]
    fn stdlib_json_csv_graft_ignores_local_bindings() {
        let public = crate::source::packages::stdlib::AUTO_JSON_NAMES
            .iter()
            .chain(crate::source::packages::stdlib::AUTO_CSV_NAMES);
        for name in public {
            for (position, template) in BINDINGS {
                let src = template.replace("{n}", name);
                let (refs, own) = names(&src);
                assert!(
                    !needs_stdlib_json_graft(&refs, &own) && !needs_stdlib_csv_graft(&refs, &own),
                    "{position} `{name}`: {refs:?}"
                );
                compiles(&src).unwrap_or_else(|e| panic!("{position} `{name}`: {e:?}"));
            }
        }

        // A real reference is still found next to a binding of the same name.
        for src in [
            "fn main() int {\n    let parse = 1\n    let v = parse_strict(\"[1]\")\n    return v.len() + parse\n}\n",
            "fn a() int {\n    let parse_strict = 1\n    return parse_strict\n}\nfn main() int {\n    let v = parse_strict(\"[1]\")\n    return v.len()\n}\n",
            // A use before a later `let` in the same block counts as a
            // reference: the rule could be read either way.
            "fn main() int {\n    let v = parse_strict(\"[1]\")\n    let parse_strict = 2\n    return v.len() + parse_strict\n}\n",
            // A binding of an inner block is not visible outside it.
            "fn main() int {\n    if 0 < 1 {\n        let parse_strict = 1\n    }\n    let v = parse_strict(\"[1]\")\n    return v.len()\n}\n",
            // A local never shadows a type.
            "fn main() int {\n    let JsonValue = 1\n    let v JsonValue = parse_strict(\"[1]\")\n    return v.len() + JsonValue\n}\n",
        ] {
            let (refs, own) = names(src);
            assert!(needs_stdlib_json_graft(&refs, &own), "{src}");
        }
        compiles(
            "fn a() int {\n    let parse_strict = 1\n    return parse_strict\n}\nfn main() int {\n    let v = parse_strict(\"[1]\")\n    return v.len()\n}\n",
        )
        .expect("the program's own binding in one function, the library in another");
        for src in [
            "fn main() int {\n    let csv_encode = 1\n    let t = csv_parse(\"a,b\")\n    return t.len() + csv_encode\n}\n",
            "fn a() int {\n    let csv_parse = 1\n    return csv_parse\n}\nfn main() int {\n    let t = csv_parse(\"a,b\")\n    return t.len()\n}\n",
        ] {
            let (refs, own) = names(src);
            assert!(needs_stdlib_csv_graft(&refs, &own), "{src}");
        }

        // The review's canary: a reserved library name next to a local that
        // carries a public one compiles, since no library is referenced.
        compiles(&format!(
            "{RESERVED}\
             fn main() int {{\n\
                 let parse = 1\n\
                 return parse\n\
             }}\n"
        ))
        .expect("a local named like an entry point does not bring the library");
    }

    /// PLAN-1124 (review r2, F-13): the graft decision costs one compile. A
    /// second one runs only when the program fails without the graft while
    /// its text names a library entry point.
    #[test]
    fn stdlib_graft_prepares_once_unless_the_graft_is_in_doubt() {
        let runs = |src: &str| {
            let mut prepared = 0;
            // The three-argument entry reports every compile, with or without
            // instance templates.
            let result = compile_language_source_prepared(src, "main.at", &[], |program, _, _| {
                prepared += 1;
                program.items.retain(
                    |item| !matches!(item, crate::source::ast::Item::Fn(f) if !f.type_params.is_empty()),
                );
                Ok(())
            });
            (result.map(|_| ()), prepared)
        };
        for src in [
            "fn main() int {\n    return 0\n}\n",
            "fn main() int {\n    let v = parse_strict(\"[1]\")\n    return v.len()\n}\n",
            "fn main() int {\n    let parse = 1\n    return parse\n}\n",
            "fn main() int {\n    return missing_fn(1)\n}\n",
        ] {
            assert_eq!(
                runs(src).1,
                1,
                "one compile when the graft is not in doubt: {src}"
            );
        }
        // The program has its own error and names a local like an entry
        // point: the graft is tried once more, and the error is its own.
        let own_error = "fn main() int {\n    let parse = 1\n    return missing_fn(parse)\n}\n";
        let (result, prepared) = runs(own_error);
        assert_eq!(prepared, 2);
        let error = result.expect_err("the program's own error");
        assert!(
            error[0].message.contains("missing_fn"),
            "not a refusal of the graft: {error:?}"
        );
        // With a reserved library name declared, the graft refuses the
        // second compile before any preparation; the first result is the
        // one reported.
        let canary = format!(
            "{RESERVED}\
             fn main() int {{\n\
                 let parse = 1\n\
                 return missing_fn(parse)\n\
             }}\n"
        );
        let (result, prepared) = runs(&canary);
        assert_eq!(prepared, 1);
        let error = result.expect_err("the program's own error");
        assert!(
            error[0].message.contains("missing_fn"),
            "not a refusal of the graft: {error:?}"
        );
    }

    #[test]
    fn stdlib_json_csv_graft_keeps_the_programs_own_names() {
        // Nothing grafted: a reserved library name stays free to declare.
        compiles(&format!(
            "{RESERVED}\
             // encode minify prettify parse_strict JsonValue\n\
             type JsonValue {{ v int }}\n\
             fn parse(s Str) Str {{ return s }}\n\
             fn json_cp(s str, i int) int {{ return 65 }}\n\
             fn main() int {{\n\
                 let j JsonValue = JsonValue {{ v: 3 }}\n\
                 let t Str = parse(j.v.to(Str))\n\
                 return t.len() + json_cp(\"ab\", 0) - 65\n\
             }}\n"
        ))
        .expect("no library name is referenced, so nothing is grafted");

        // The program's `parse` and `minify` stay its own next to the library.
        compiles(
            "fn parse(s Str) Str { return \"mine\" }\n\
             fn minify(s Str) Str { return \"mine\" }\n\
             fn main() int {\n\
                 let v = parse_strict(\"[1.5]\")\n\
                 let a = v.at(0)\n\
                 if a.as_f64() != 1.5d { return 1 }\n\
                 if is_valid(\"{\") { return 2 }\n\
                 if minify(\"x\") != \"mine\" { return 3 }\n\
                 if parse(\"x\") != \"mine\" { return 4 }\n\
                 return 0\n\
             }\n",
        )
        .expect("the program's own entry points coexist with the library");

        // The program's own record under the library's record name stays its
        // own while the library is in use.
        compiles(
            "type JsonValue { v int }\n\
             fn main() int {\n\
                 let j = JsonValue { v: 3 }\n\
                 let doc = parse_strict(\"[1,2]\")\n\
                 if doc.len() + j.v != 5 { return 1 }\n\
                 return 0\n\
             }\n",
        )
        .expect("the library's record moves aside for the program's own");

        // A user function under a reserved library name is an ordinary clash,
        // for the JSON module, the CSV module and the list module alike. The
        // diagnostic addresses the program's declaration, not the graft.
        for src in [
            format!(
                "{RESERVED}\
                 fn main() int {{ let v = parse_strict(\"[1.5]\") \n return v.len() }}\n"
            ),
            format!(
                "{RESERVED}\
                 fn main() int {{ let _t = csv_parse(\"a,b\") \n return 0 }}\n"
            ),
            "fn __std_list_map(xs List<int>) int { return 1 }\n\
             fn main() int { let xs = List.new(1, 2) \n return xs[0] }\n"
                .to_string(),
        ] {
            let err = compiles(&src).expect_err("the graft adds the reserved name");
            let duplicate = err
                .iter()
                .find(|d| d.code.contains("duplicate"))
                .unwrap_or_else(|| panic!("ordinary duplicate diagnostic, got {err:?}"));
            assert!(
                duplicate.span.end <= src.len(),
                "the span addresses the submitted source, got {:?}",
                duplicate.span
            );
        }
    }

    /// PLAN-1124: the graft moves plain-named free functions into the
    /// reserved namespace, re-exports the public ones as forwarders and
    /// leaves record methods and `__`-prefixed helpers alone.
    #[test]
    fn stdlib_module_graft_shape() {
        let json = stdlib_json_graft_text(false);
        for line in [
            "fn __std_json_parse_strict(s str) JsonValue {",
            "fn __std_json_json_str(value Str) Str {",
            "fn parse_strict(s str) JsonValue { return __std_json_parse_strict(s) }",
            "    fn minify() Str {",
            "fn __json_num_core(d str, exp int) f64 {",
            "fn encode<T has JsonEncodable>(value T) Str {",
            "type JsonValue as JsonEncodable {",
        ] {
            assert!(json.contains(line), "missing {line:?}");
        }
        // The plain name survives once, as the forwarder.
        assert_eq!(json.matches("\nfn parse_strict(").count(), 1);
        assert!(!json.contains("\nfn json_str("));
        assert!(!json.contains("pub "));
        // A record method keeps its name and still reaches the `__`-prefixed
        // helpers, which never move.
        assert!(json.contains("    fn kind() Str {"));
        assert!(json.contains("        return __json_tag_name(.tags.get(.root))"));
        assert!(json.contains("__std_json_json_str("));

        // A program that declares the record's name gets the same graft with
        // that one identifier moved into the reserved namespace.
        let taken = stdlib_json_graft_text(true);
        assert_eq!(
            taken,
            rename_identifier(
                json,
                STDLIB_JSON_RECORD,
                &format!("{STDLIB_JSON_MANGLE}{STDLIB_JSON_RECORD}")
            )
        );
        assert!(taken.contains("type __std_json_JsonValue as JsonEncodable {"));
        assert!(taken.contains(
            "fn parse_strict(s str) __std_json_JsonValue { return __std_json_parse_strict(s) }"
        ));
        assert_eq!(
            rename_identifier(taken, "__std_json_JsonValue", "R")
                .matches(STDLIB_JSON_RECORD)
                .count(),
            0
        );

        let csv = stdlib_module_graft(
            crate::source::packages::stdlib::auto_csv_source(),
            STDLIB_CSV_MANGLE,
            STDLIB_CSV_FORWARDERS,
        );
        for line in [
            "fn __std_csv_csv_parse(text str) Str {",
            "return __std_csv_csv_parse_with_delimiter(text, \",\")",
            "fn csv_parse_rows(text str, delim str = \",\") List<List<Str>> { return __std_csv_csv_parse_rows(text, delim) }",
            "fn __csv_check_delim(delim str) int {",
        ] {
            assert!(csv.contains(line), "missing {line:?}");
        }
        // The plain name survives once, as the forwarder.
        assert_eq!(csv.matches("\nfn csv_encode(").count(), 1);
    }
}

/// PLAN-1026: the py training lane — the AGGREGATES surface with the
/// py-bridge adapter's declared frame ops grafted in (use.py member
/// imports and the Python op sugar ride this entry).
pub fn compile_aggregates_source_with_foreign(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_source_with_foreign(
        src,
        module_path,
        capabilities,
        foreign,
        SourceProfile::Aggregates,
        true,
    )
}

/// Ordinary Auto with an explicitly admitted foreign provider.
pub fn compile_language_source_with_foreign(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_source_with_foreign(
        src, module_path, capabilities, foreign, SourceProfile::Auto, true,
    )
}

/// PLAN-1007 C01: scheduler source (task/await) against an explicitly
/// admitted foreign provider — the combined entry; `compile_scheduler_source`
/// admits no provider and `compile_language_source_with_foreign` is not
/// the scheduler surface.
pub fn compile_scheduler_source_with_foreign(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_source_with_foreign(
        src,
        module_path,
        capabilities,
        foreign,
        SourceProfile::Scheduler,
        true,
    )
}

/// The A2PY script source admits the Python provider only for an actual
/// `use.py` import. Pure Auto scripts use the same List graft and source
/// coordinates without carrying unused Python declarations into the view.
pub fn compile_python_script_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_source_with_foreign(
        src, module_path, capabilities, foreign, SourceProfile::Auto, false,
    )
}

fn compile_source_with_foreign(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
    profile: SourceProfile,
    explicit_foreign: bool,
) -> Result<CompiledSource, Vec<Diagnostic>> {
    // PLAN-1107 T-02: arm the shared py-op recorder for this compile. The
    // recorder is thread-local and only records while armed, so every other
    // compile path is untouched. The plan is always disarmed (taken) below,
    // including on error, and pinned onto the verified module only when
    // operations were actually recorded.
    crate::py_ops::begin_recording();
    let compiled = (|| {
        let mut program = match super::parse_program_with(src, profile) {
            Ok(p) => p,
            Err(d) => return Err(vec![d]),
        };
        let foreign = (explicit_foreign || super::py::has_use_py(&program)).then_some(foreign);
        let mut helper_start = src.len();
        if profile.is_auto_language() && needs_stdlib_list_graft(src) {
            let grafted = graft_stdlib_list(src);
            // Parse the declarations separately because a script consumes
            // its statement tail. Both sets of helpers get disjoint spans.
            let suffix = &grafted[src.len()..];
            let helpers = super::parse_program_with(suffix, profile).map_err(|mut d| {
                d.span.start += src.len();
                d.span.end += src.len();
                vec![d]
            })?;
            for mut item in helpers.items {
                if let super::ast::Item::Fn(helper) = &mut item {
                    super::cst::shift_fn_item(helper, src.len());
                }
                program.items.push(item);
            }
            helper_start = grafted.len();
        }
        if profile.is_auto_language() && needs_stdlib_cancel_graft(src) {
            let cancel_src = strip_pub_fn_markers(STDLIB_ASM_CANCEL_AT);
            let helpers = super::parse_program_with(&cancel_src, profile).map_err(|mut d| {
                d.span.start += helper_start;
                d.span.end += helper_start;
                vec![d]
            })?;
            for mut item in helpers.items {
                if let super::ast::Item::Fn(helper) = &mut item {
                    super::cst::shift_fn_item(helper, helper_start);
                }
                program.items.push(item);
            }
            helper_start += cancel_src.len();
        }
        super::py::front_door(&mut program, helper_start);
        let parts = compile_program_observed_with_age(
            &program,
            src,
            module_path,
            capabilities,
            profile,
            None,
            foreign,
            false,
        )?;
        let checked = match foreign {
            Some(env) if profile.is_auto_language() => {
                crate::verify::verify_foreign_auto_language(parts.bundle, env)?
            }
            Some(env) => crate::verify::verify_foreign_closures(parts.bundle, env)?,
            None => crate::verify::verify_auto_language(parts.bundle)?,
        };
        Ok(CompiledSource {
            profile: if profile.is_auto_language() {
                super::AUTO_SOURCE_PROFILE
            } else {
                super::AGGREGATES_SOURCE_PROFILE
            },
            input_hash: parts.input_hash,
            atom_text: parts.atom_text,
            checked,
        })
    })();
    let plan = crate::py_ops::take_plan();
    match compiled {
        Ok(mut compiled) => {
            if !plan.is_empty() {
                compiled.checked.set_py_ops(plan);
            }
            Ok(compiled)
        }
        Err(diags) => Err(diags),
    }
}

pub fn compile_scalar_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Scalar)?;
    let checked = crate::verify::verify_scalar(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::SCALAR_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// Compile under the entry-unit source profile (PLAN-862, T-03a): the
/// frontend half (parse → resolve → typecheck, including the frozen entry
/// matrix) is implemented; the Atom/HIR emission for this profile is NOT
/// (T-03b), so this entry returns the controlled `source.unsupported`
/// gate rather than emitting another domain's document. Frontend-level
/// consumers drive [`super::parse_program_with`] +
/// [`super::resolve_with`] + [`super::typecheck_with`] directly.
pub fn compile_entry_unit_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::EntryUnit)?;
    // Unreachable while the emit gate is in place; kept so the shape of
    // this entry matches the other profiles when T-03b lands.
    let checked = crate::verify::verify_entry_unit(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::ENTRY_UNIT_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// Compile under the text source profile (PLAN-770): parse/resolve/
/// typecheck on the text surface, bind against the text descriptor and
/// verify through the text entry (which also runs the resource walk and
/// attaches the `TextResourcePlan`).
pub fn compile_text_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Text)?;
    let checked = crate::verify::verify_text(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::TEXT_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// Compile under the collections source profile (PLAN-864): the
/// source-domain twin of `av.collections/1` — parse/resolve/typecheck on
/// the collections surface, bind against the collections descriptor,
/// verify through the collections entry (no text resource plan; profile 4
/// owns cleanup at runtime).
pub fn compile_collections_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Collections)?;
    let checked = crate::verify::verify_collections(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::COLLECTIONS_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// Compile under PLAN-865's source-closures profile. The frontend inherits
/// collections and entry-unit syntax but emits the separate closures HIR
/// identity and verifier entry.
pub fn compile_closures_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Closures)?;
    let checked = crate::verify::verify_closures(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::CLOSURES_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// PLAN-909 §5.5 observed frontend stages of one closures compile. The
/// maps are the REAL body-work ledger (`crate::body_work` records, per
/// function): a reused owner appears with zero resolve/typecheck walks;
/// plan (module atom emission) and bind (module descriptor binding) stay
/// whole-module steps and are reported as they run — never zeroed out.
#[derive(Clone, Debug, Default)]
pub struct ClosuresFrontendLedger {
    pub parse: u32,
    /// resolve walks per function name (cached owners absent entirely).
    pub resolve_walks: BTreeMap<String, u64>,
    /// typecheck walks per function name (skipped bodies absent).
    pub typecheck_walks: BTreeMap<String, u64>,
    /// atom-emission walks per function name (module-level today).
    pub plan_walks: BTreeMap<String, u64>,
    /// descriptor-bind walks per function name (module-level today).
    pub bind_walks: BTreeMap<String, u64>,
    /// owners reused verbatim from the previous apply's cache.
    pub reused_owners: BTreeSet<String>,
    /// owners re-resolved this apply.
    pub changed_owners: BTreeSet<String>,
}

/// PLAN-909 §5.5: the closures compile with an owner-granular warm cache.
/// On a body-only edit (declaration context unchanged), every owner whose
/// item text is unchanged reuses its resolved entry — ZERO resolve and
/// typecheck walks for it — and its lambda unit identities (owner-stable
/// names) are untouched. Emission and binding remain whole-module steps,
/// visible as such in the returned ledger. Verification is the same
/// whole-module `verify_closures` gate as the cold path.
pub fn compile_closures_source_incremental(
    prev: Option<&super::resolve::ClosuresOwnerCache>,
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<
    (
        CompiledSource,
        super::resolve::ClosuresOwnerCache,
        ClosuresFrontendLedger,
    ),
    Vec<Diagnostic>,
> {
    type WarmFrontendParts = Result<
        (
            String,
            crate::hir::Bundle,
            super::resolve::ClosuresOwnerCache,
            std::collections::BTreeSet<String>,
        ),
        Vec<Diagnostic>,
    >;
    let (parts, work) = crate::body_work::capture_body_work(|| -> WarmFrontendParts {
        let program =
            super::parse_program_with(src, SourceProfile::Closures).map_err(|d| vec![d])?;
        let (resolved, cache, reused) =
            super::resolve::resolve_closures_cached(&program, src, capabilities, prev)?;
        // Skipped typecheck set: every reused owner plus its lambdas.
        let mut skip = BTreeSet::new();
        for owner in &reused {
            if let Some(entry) = cache.owners.get(owner) {
                skip.insert(entry.resolved.name.clone());
                for lambda in &entry.lambdas {
                    skip.insert(lambda.name.clone());
                }
            }
        }
        super::typecheck::typecheck_with_skip(&resolved, false, &skip)?;
        let mut em = Emitter::new(&resolved, src.len(), SourceProfile::Closures);
        em.plan_module();
        let atom_text = em.render(module_path);
        let bundle = crate::descriptor::bind(crate::closures_descriptor(), &atom_text)?;
        Ok((atom_text, bundle, cache, reused))
    });
    let (atom_text, bundle, cache, reused) = parts?;
    let checked = crate::verify::verify_closures(bundle)?;
    let mut ledger = ClosuresFrontendLedger {
        parse: 1,
        ..Default::default()
    };
    for (name, counts) in work {
        if counts.resolve > 0 {
            ledger.resolve_walks.insert(name.clone(), counts.resolve);
        }
        if counts.typecheck > 0 {
            ledger
                .typecheck_walks
                .insert(name.clone(), counts.typecheck);
        }
        if counts.plan > 0 {
            ledger.plan_walks.insert(name.clone(), counts.plan);
        }
        if counts.bind > 0 {
            ledger.bind_walks.insert(name.clone(), counts.bind);
        }
    }
    ledger.reused_owners = reused.clone();
    let changed: BTreeSet<String> = cache
        .owners
        .keys()
        .filter(|o| !reused.contains(*o))
        .cloned()
        .collect();
    ledger.changed_owners = changed;
    let parts_input = fnv1a_hex(src.as_bytes());
    Ok((
        CompiledSource {
            profile: super::CLOSURES_SOURCE_PROFILE,
            input_hash: parts_input,
            atom_text,
            checked,
        },
        cache,
        ledger,
    ))
}

/// Compile under the record source profile (PLAN-771): the scalar surface
/// plus records — parse/resolve/typecheck, bind against the record
/// descriptor, verify through the record entry.
pub fn compile_record_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::Record)?;
    let checked = crate::verify::verify_record(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::RECORD_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// Compile under the text-record source profile (PLAN-782): the union of
/// the text and record surfaces — parse/resolve/typecheck, bind against
/// the text-record descriptor and verify through the combination entry
/// (T-02 structural gates; the extended resource walk lands in T-04).
pub fn compile_text_record_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::TextRecord)?;
    let checked = crate::verify::verify_text_record(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::TEXT_RECORD_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// One frontend stage boundary (PLAN-788 T-03 observation seam). The
/// source frontend reports parse/resolve/typecheck failures all as
/// `Stage::Text` + `source.*` codes; the boundary that produced them is
/// only observable here — never from the rendered string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStage {
    Parse,
    Resolve,
    Typecheck,
    Emit,
    Bind,
}

impl SourceStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceStage::Parse => "parse",
            SourceStage::Resolve => "resolve",
            SourceStage::Typecheck => "typecheck",
            SourceStage::Emit => "emit",
            SourceStage::Bind => "bind",
        }
    }
}

/// Narrow structured observation for the source frontend (PLAN-788 T-03):
/// one callback per COMPLETED stage boundary with the diagnostics that
/// boundary produced (empty slice = success). The pipeline is not
/// duplicated — [`compile_parts_with_observer`] runs the exact same
/// sequence as [`compile_parts_with`] and existing callers are unchanged.
pub trait SourceObserver {
    fn stage(&mut self, _stage: SourceStage, _diagnostics: &[Diagnostic]) {}
}

/// PLAN-979：自由函数在 HIR/目标符号面的固定命名（单一真源——emitter 与
/// 领域消费者共用，禁止各自拼前缀）。
pub(crate) fn free_fn_symbol(name: &str) -> String {
    format!("sf_{name}")
}

/// PLAN-979：自由函数的 HIR def id（`d_<source name>`），见 [`free_fn_symbol`]。
pub(crate) fn free_fn_def_id(name: &str) -> String {
    format!("d_{name}")
}

/// [`compile_parts_with`] with stage-boundary observation (PLAN-788 T-03).
pub fn compile_parts_with_observer(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    observer: &mut dyn SourceObserver,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_parts_observed(
        src,
        module_path,
        capabilities,
        profile,
        Some(observer),
        false,
    )
}

/// Compile up to (but not including) verification under the explicit
/// profile: the span-projected bundle plus the adapter receipt data. This
/// is the seam the §6 mutation matrix exercises — a tampered bundle must
/// go back through the real verifier of ITS domain and can never reuse
/// Checked credentials.
pub fn compile_parts_with(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_parts_observed(src, module_path, capabilities, profile, None, false)
}

/// PLAN-980 on-if 刀：AGE 检查函数模块的编译变体——str/Str 相等性放行
/// （typecheck 层；与 verify_text_record_age 成对；仅 age_component 两处调用）。
pub fn compile_parts_with_age(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_parts_observed(src, module_path, capabilities, profile, None, true)
}

fn compile_parts_observed(
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    mut observer: Option<&mut dyn SourceObserver>,
    age_eq: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    let mut program = match super::parse_program_with(src, profile) {
        Ok(p) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Parse, &[]);
            }
            p
        }
        Err(d) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Parse, std::slice::from_ref(&d));
            }
            return Err(vec![d]);
        }
    };
    // PLAN-1080 (D-04/D-05)：普通 Auto 面在 parse 与 resolve 之间补全旧
    // 无类型签名（省略形参/返回注解、`fn f(..) R;` 原型）。冻结窄面文法
    // 不产 Inferred/proto 形状，此处恒为快路径 no-op。
    if profile.is_auto_language() {
        super::infer::complete(&mut program)?;
    }
    compile_program_observed_with_age(
        &program,
        src,
        module_path,
        capabilities,
        profile,
        observer,
        None,
        age_eq,
    )
}

/// Compile an already-parsed program up to (but not including) verification
/// (PLAN-828 T-02): the function-incremental session supplies the program
/// assembled from the CST projection of the changed declaration plus
/// signature-stub items, so no whole-module parse runs on the edit path.
/// `src` is only used for span re-anchoring; unchanged-entry completions are
/// identical to [`compile_parts_with`].
pub fn compile_program_parts(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_parts_opts(program, src, module_path, capabilities, profile, false)
}

/// PLAN-980 on-if 刀：AGE 检查函数模块的程序级编译变体——str/Str 相等性
/// 放行（typecheck 层；与 verify_text_record_age 成对）。
pub fn compile_program_parts_age(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_parts_opts(program, src, module_path, capabilities, profile, true)
}

/// PLAN-105 T-02（U03 真语料 013）：AGE 组件面的**元素视图**变体——
/// 与 [`compile_program_parts_age`] 相同，另外放行 `xs[i].f` / `xs.get(i).f`
/// 的元素视图（verify 层按 ElemView 规则判定）。
pub fn compile_program_parts_age_elem_view(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_parts_opts_view(program, src, module_path, capabilities, profile, true, true)
}

#[allow(clippy::too_many_arguments)]
fn compile_program_parts_opts(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    age_eq: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_parts_opts_view(program, src, module_path, capabilities, profile, age_eq, false)
}

#[allow(clippy::too_many_arguments)]
fn compile_program_parts_opts_view(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    age_eq: bool,
    elem_view: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    // PLAN-979 F2：领域 profile 只经领域前门消费——这里显式拒绝，避免一个
    // 已投影程序把领域声明静默丢在共享管线之外。
    if let Some(d) = crate::source::age_h0::domain_profile_refusal(profile, src.len()) {
        return Err(vec![d]);
    }
    // PLAN-982：配置文档行同理只经 `source::config_document` 前门物化。
    if let Some(d) = crate::source::config_document::config_profile_refusal(profile, src.len()) {
        return Err(vec![d]);
    }
    compile_program_observed_view(
        program,
        src,
        module_path,
        capabilities,
        profile,
        None,
        None,
        age_eq,
        elem_view,
    )
}

/// PLAN-982（B-CONFIG-I）：配置文档前门的物化程序入口——同一共享
/// `compile_program_observed`，但**不**走通用 profile 拒绝：那条拒绝是给通用
/// 调用者的（文档行必须由 config-document 前门先物化成普通顺序入口程序）。
pub(crate) fn compile_materialized_program_parts(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_observed(
        program,
        src,
        module_path,
        capabilities,
        profile,
        None,
        false,
    )
}

/// PLAN-828 D-01 observation: what a single-body emission actually
/// walked, reported by the PRODUCER (not reconstructed by a caller).
/// A PASS under the §5.8 F-01 gate REQUIRES this attestation — the old
/// whole-program entry produces none ("缺必需观测也应拒绝出PASS证据").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyEmitReceipt {
    /// REAL bodies planned and rendered (the changed function — 1).
    pub real_body_plans: usize,
    /// BODY-LESS declaration scaffolds emitted for the other functions
    /// (the interface-directory traversal §5.6 allows; both the old
    /// no body is planned, rendered or bound for them).
    pub scaffold_fns: usize,
}

/// PLAN-828 D-01: emit + bind ONE function against the RETAINED checked
/// environment ([`super::resolve::CheckedEnv`] with the re-checked body
/// already grafted at `fn_index`). The single-def document renders with
/// the SAME Emitter rules as the whole-module pipeline — callee/type
/// lookups consult the full environment — and binds to exactly the HIR
/// def the whole-module compile produces for that function.
pub fn emit_function_body(
    env: &super::resolve::CheckedEnv,
    fn_index: usize,
    src: &str,
    module_path: &str,
) -> Result<(SourceParts, BodyEmitReceipt), Vec<Diagnostic>> {
    if env.closed() {
        return Err(vec![Diagnostic::new(
            Stage::Text,
            "source.closed",
            "the checked environment is closed; emission is rejected",
            Span { start: 0, end: 0 },
        )]);
    }
    emit_scoped_document(env, &[fn_index], src, module_path, false)
}

/// PLAN-912 T-03: the closures OWNER batch — the edited owner body plus the
/// lambdas that genuinely re-resolved (a reused sibling is NOT in the batch:
/// it stays a body-less scaffold with zero plan/bind work). Same emitter and
/// binder as the single-body document; each selected body is planned once.
pub(crate) fn emit_closures_function_batch(
    env: &super::resolve::CheckedEnv,
    indices: &[usize],
    src: &str,
    module_path: &str,
) -> Result<(SourceParts, BodyEmitReceipt), Vec<Diagnostic>> {
    if env.closed()
        || env.profile != SourceProfile::Closures
        || indices.is_empty()
        || indices
            .iter()
            .enumerate()
            .any(|(i, n)| *n >= env.program.fns.len() || indices[..i].contains(n))
    {
        return Err(vec![Diagnostic::new(
            Stage::Text,
            "source.closures-batch",
            "closures batch requires an open closures environment and distinct valid functions",
            Span { start: 0, end: 0 },
        )]);
    }
    emit_scoped_document(env, indices, src, module_path, true)
}

/// Bounded cold collections batching over the same emitter and binder. Pure
/// body edits keep using `emit_function_body` and never enter this API.
/// Indices may be unordered; each selected body is planned exactly once.
pub fn emit_collections_function_batch(
    env: &super::resolve::CheckedEnv,
    indices: &[usize],
    src: &str,
    module_path: &str,
) -> Result<(SourceParts, BodyEmitReceipt), Vec<Diagnostic>> {
    if env.closed()
        || env.profile != SourceProfile::Collections
        || indices.is_empty()
        || indices.len() > 4
        || indices
            .iter()
            .enumerate()
            .any(|(i, n)| *n >= env.program.fns.len() || indices[..i].contains(n))
    {
        return Err(vec![Diagnostic::new(Stage::Text, "source.collections-batch",
            "collections batch requires an open collections environment and 1..4 distinct valid functions",
            Span { start: 0, end: 0 })]);
    }
    emit_scoped_document(env, indices, src, module_path, true)
}

fn emit_scoped_document(
    env: &super::resolve::CheckedEnv,
    indices: &[usize],
    src: &str,
    module_path: &str,
    batch: bool,
) -> Result<(SourceParts, BodyEmitReceipt), Vec<Diagnostic>> {
    emit_scoped_source(
        env,
        indices,
        src.len(),
        fnv1a_hex(src.as_bytes()),
        &|p| src.is_char_boundary(p),
        module_path,
        batch,
    )
}
fn emit_scoped_source(
    env: &super::resolve::CheckedEnv,
    indices: &[usize],
    source_len: usize,
    input_hash: String,
    boundary: &dyn Fn(usize) -> bool,
    module_path: &str,
    batch: bool,
) -> Result<(SourceParts, BodyEmitReceipt), Vec<Diagnostic>> {
    let profile = env.profile;
    let mut em = Emitter::new(&env.program, source_len, profile);
    if batch {
        em.batch_scope = Some(indices.to_vec());
    } else {
        em.scope = Some(indices[0]);
    }
    for &index in indices {
        em.plan_indexed(index);
    }
    let atom_text = em.render(module_path);
    let receipt = BodyEmitReceipt {
        real_body_plans: indices.len(),
        scaffold_fns: env.program.fns.len().saturating_sub(indices.len()),
    };
    let descriptor = profile_descriptor(profile);
    let mut bundle = match crate::descriptor::bind(descriptor, &atom_text) {
        Ok(b) => b,
        Err(ds) => {
            let detail: Vec<String> = ds.iter().map(|d| d.render("atom", &atom_text)).collect();
            return Err(vec![Diagnostic::new(
                Stage::Text,
                "source.internal",
                format!(
                    "internal adapter error: generated Atom text failed to bind\n{}",
                    detail.join("\n")
                ),
                Span { start: 0, end: 0 },
            )]);
        }
    };
    match em.reanchor_spans_checked(&mut bundle, source_len, boundary) {
        Ok(()) => {}
        Err(d) => return Err(vec![d]),
    }
    Ok((
        SourceParts {
            profile: profile.as_str(),
            input_hash,
            atom_text,
            bundle,
            planned_fns: em.plans.len(),
        },
        receipt,
    ))
}

/// PLAN-828 D-03 (T01-C05): one prepared single-function CANDIDATE. The
/// candidate — not the environment — owns the new body entry (moved out
/// during prepare, never a clone) together with its ownership facts: the
/// environment identity and publication generation it was prepared
/// against and the slot it belongs to. While a candidate lives, the
/// environment still serves the CURRENT published semantics; only
/// [`FnCandidate::commit`] ever installs, exactly once, after validating
/// closed/owner/base. Disposition never writes the wrong state:
/// [`FnCandidate::cancel`] (and a plain drop) take no environment
/// reference, so an uncommitted candidate cannot modify any current
/// semantics by construction.
pub struct FnCandidate {
    env_id: u64,
    base_generation: u64,
    fn_index: usize,
    slot_name: String,
    state: super::resolve::BodyState,
    parts: SourceParts,
    receipt: BodyEmitReceipt,
    foreign_context: Vec<ace_foreign_contract::manual::SourceDecl>,
    foreign_slots: Vec<String>,
}

impl FnCandidate {
    /// Validate one exclusive publication containing distinct body slots.
    /// Every candidate retains its original environment identity/generation;
    /// none is rebased or given a bypass after another body is installed.
    pub fn validate_batch(
        candidates: &[Self],
        env: &super::resolve::CheckedEnv,
    ) -> Result<(), Vec<Diagnostic>> {
        let mut slots = BTreeSet::new();
        for candidate in candidates {
            candidate.validate(env)?;
            if !slots.insert(candidate.fn_index) {
                return Err(vec![Diagnostic::new(
                    Stage::Bind,
                    "source.duplicate-candidate",
                    "one publication cannot install a body slot twice",
                    Span { start: 0, end: 0 },
                )]);
            }
        }
        Ok(())
    }

    /// All fallible checks precede any swap. Under the exclusive environment
    /// borrow, a successful batch advances publication once, without weakening
    /// the existing single-body owner/base guard.
    pub fn commit_batch(
        candidates: Vec<Self>,
        env: &mut super::resolve::CheckedEnv,
    ) -> Result<(), Vec<Diagnostic>> {
        Self::validate_batch(&candidates, env)?;
        if candidates.is_empty() {
            return Ok(());
        }
        for candidate in candidates {
            candidate.state.swap_into(env, candidate.fn_index);
        }
        env.generation += 1;
        Ok(())
    }
    /// The environment slot this candidate installs into on commit.
    pub fn fn_index(&self) -> usize {
        self.fn_index
    }

    /// The function name of the candidate's slot.
    pub fn slot_name(&self) -> &str {
        &self.slot_name
    }

    /// The environment identity this candidate was prepared against.
    pub fn owner_env_id(&self) -> u64 {
        self.env_id
    }

    /// The publication generation this candidate was prepared against; a
    /// commit onto a newer generation is a controlled stale rejection.
    pub fn base_generation(&self) -> u64 {
        self.base_generation
    }

    /// The candidate's own frozen artifacts (single-body document bound
    /// and re-anchored against the candidate source).
    pub fn parts(&self) -> &SourceParts {
        &self.parts
    }

    /// The producer attestation of the candidate's emission.
    pub fn receipt(&self) -> BodyEmitReceipt {
        self.receipt
    }

    /// Validate closed → owner → base → slot without publishing anything.
    /// A closed environment, a foreign
    /// environment (identity, not name+slot), an expired base (a newer
    /// commit was published since prepare) or a slot that no longer holds
    /// this function is a controlled rejection that modifies nothing.
    /// Commit repeats these same checks at its single publication point.
    pub fn validate(&self, env: &super::resolve::CheckedEnv) -> Result<(), Vec<Diagnostic>> {
        self.validate_base(env)?;
        if self.foreign_context != env.program.foreign
            || self.foreign_slots != env.program.foreign_slots
        {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.foreign-context",
                "candidate declaration context differs from the current context",
                Span { start: 0, end: 0 },
            )]);
        }
        Ok(())
    }

    fn validate_base(&self, env: &super::resolve::CheckedEnv) -> Result<(), Vec<Diagnostic>> {
        if env.closed {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.closed",
                "the checked environment is closed; committing a candidate is a rejection",
                Span { start: 0, end: 0 },
            )]);
        }
        if self.env_id != env.id {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.foreign",
                format!(
                    "candidate for `{}` was prepared against environment #{}; this is environment #{} — a matching function name and slot is not environment identity",
                    self.slot_name, self.env_id, env.id
                ),
                Span { start: 0, end: 0 },
            )]);
        }
        if self.base_generation != env.generation {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.stale",
                format!(
                    "candidate for `{}` was prepared against generation {} but the environment is at generation {} (a newer commit was published); an old candidate never overwrites a newer result",
                    self.slot_name, self.base_generation, env.generation
                ),
                Span { start: 0, end: 0 },
            )]);
        }
        if env.program.fns.get(self.fn_index).map(|f| f.name.as_str())
            != Some(self.slot_name.as_str())
        {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.incremental",
                format!(
                    "slot {} no longer holds `{}`; the candidate no longer applies",
                    self.fn_index, self.slot_name
                ),
                Span { start: 0, end: 0 },
            )]);
        }
        Ok(())
    }

    /// Publish after the same owner/base/slot checks. A native consumer may
    /// validate before its fallible link/run, retain exclusive environment
    /// access, and call commit only after its product transaction succeeds.
    pub fn commit(self, env: &mut super::resolve::CheckedEnv) -> Result<(), Vec<Diagnostic>> {
        self.validate(env)?;
        self.state.swap_into(env, self.fn_index);
        env.generation += 1;
        Ok(())
    }

    /// Cancel: discard the uncommitted candidate. Takes NO environment
    /// reference — cancellation cannot modify any current semantics, of
    /// any environment, by construction; dropping the candidate is
    /// equivalent.
    pub fn cancel(self) {}
}

impl super::resolve::ForeignContext {
    /// The same ordinary one-body producer, temporarily bound to the candidate
    /// declarations. The declaration graft is private to core; callers cannot
    /// publish an unrelated mutation through a borrowed candidate environment.
    pub fn prepare_document(
        &mut self,
        env: &mut super::resolve::CheckedEnv,
        item: &super::ast::FnItem,
        fn_index: usize,
        src: &str,
        module_path: &str,
        supply: &dyn super::resolve::TypeSupply,
    ) -> Result<FnCandidate, Vec<Diagnostic>> {
        self.with_env(env, |env| {
            prepare_candidate_document_with_supply(
                env,
                item,
                fn_index,
                src,
                module_path,
                Some(supply),
            )
        })?
    }
}

/// Validate every owner before installing any declaration or body. No producer,
/// allocation, I/O or fallible operation occurs after the validation loop.
pub fn commit_foreign_candidates(
    context: super::resolve::ForeignContext,
    env: &mut super::resolve::CheckedEnv,
    candidates: Vec<FnCandidate>,
) -> Result<(), Vec<Diagnostic>> {
    context.validate(env)?;
    let mut slots = std::collections::BTreeSet::new();
    for candidate in &candidates {
        candidate.validate_base(env)?;
        if candidate.foreign_context != context.declarations
            || candidate.foreign_slots != context.slots
            || !slots.insert(candidate.fn_index)
        {
            return Err(vec![Diagnostic::new(
                Stage::Bind,
                "source.foreign-context",
                "foreign batch contains a mismatched context or duplicate owner",
                Span { start: 0, end: 0 },
            )]);
        }
    }
    env.program.foreign = context.declarations;
    env.program.foreign_slots = context.slots;
    env.sigs = context.sigs;
    env.program.function_types = context.function_types;
    for candidate in candidates {
        candidate.state.swap_into(env, candidate.fn_index);
    }
    env.generation += 1;
    Ok(())
}

/// PLAN-828 T-02: the PRODUCTION candidate document transaction — recheck
/// + single-body emission, WITHOUT verification: the consuming session
/// decides between content-addressed reuse of a stored, already-verified
/// pair (no re-verify) and the full verify/lower/admit chain before
/// publishing. Identical D-03 invariants to
/// [`prepare_function_candidate`]: the bounded temporary graft is restored
/// BEFORE returning (current is never published at prepare time), the
/// candidate owns the new entry (moved) plus owner/base facts and its own
/// artifacts; commit installs once, cancel/drop touch nothing.
pub fn prepare_candidate_document(
    env: &mut super::resolve::CheckedEnv,
    item: &super::ast::FnItem,
    fn_index: usize,
    src: &str,
    module_path: &str,
) -> Result<FnCandidate, Vec<Diagnostic>> {
    prepare_candidate_document_with_supply(env, item, fn_index, src, module_path, None)
}

/// The ordinary single-body transaction with SQ-A facts as type authority.
pub fn prepare_candidate_document_with_supply(
    env: &mut super::resolve::CheckedEnv,
    item: &super::ast::FnItem,
    fn_index: usize,
    src: &str,
    module_path: &str,
    supply: Option<&dyn super::resolve::TypeSupply>,
) -> Result<FnCandidate, Vec<Diagnostic>> {
    // Bounded temporary graft (exclusive access): the re-check grafts the
    // candidate body and hands back the displaced CURRENT entry.
    let current = super::resolve::recheck_swap_with_supply(env, item, fn_index, supply)?;
    match emit_function_body(env, fn_index, src, module_path) {
        Ok((parts, receipt)) => {
            // Restore current and take the candidate BEFORE returning —
            // publication happens only at FnCandidate::commit.
            let state = current.swap_into(env, fn_index);
            Ok(FnCandidate {
                env_id: env.id,
                base_generation: env.generation,
                fn_index,
                slot_name: item.name.name.clone(),
                state,
                parts,
                receipt,
                foreign_context: env.program.foreign.clone(),
                foreign_slots: env.program.foreign_slots.clone(),
            })
        }
        Err(ds) => {
            current.swap_into(env, fn_index);
            Err(ds)
        }
    }
}

/// PLAN-828 D-03 (T01-C05): the minimal transactional single-function
/// prepare. Within one exclusive-access bounded transaction the candidate
/// body is temporarily grafted so the REAL single-body resolve/typecheck,
/// emission and function-level verification all run against it — then,
/// BEFORE returning, the current entry is restored and the CANDIDATE
/// carries the new entry (moved) plus its owner/base facts. The
/// environment therefore never publishes at prepare time: a successful
/// prepare leaves current semantics byte-identical; a failure at ANY
/// stage restores the current entry first. No environment clone — the
/// transaction's whole bounded state is the one moved entry plus the
/// candidate's artifacts.
pub fn prepare_function_candidate(
    env: &mut super::resolve::CheckedEnv,
    item: &super::ast::FnItem,
    fn_index: usize,
    src: &str,
    module_path: &str,
) -> Result<FnCandidate, Vec<Diagnostic>> {
    let candidate = prepare_candidate_document(env, item, fn_index, src, module_path)?;
    // the planned def: a free function is `d_{name}`; a METHOD of the
    // single-method document is `d_f{slot}_{name}` (PLAN-925 — the bare
    // name never finds it, and the slot index is not a def index)
    let def = if item.receiver == super::ast::Receiver::Free {
        format!("d_{}", item.name.name)
    } else {
        format!("d_f{}_{}", fn_index, item.name.name)
    };
    let def_idx = candidate.parts().bundle.modules[0]
        .defs
        .iter()
        .position(|d| d.id_text == def)
        .unwrap_or(fn_index);
    // The document prepare already restored current; a verify failure just
    // discards the candidate (drop is inert). PLAN-902: the text families
    // verify through the single-body TEXT credential (their own resource
    // plan; the retained-environment exclusivity seed merges at the
    // session layer, whose authoritative credential re-runs after this).
    let verified = match candidate.parts().bundle.domain {
        crate::hir::HirDomain::Text | crate::hir::HirDomain::TextRecord => {
            let seed = crate::text_resources::seed_param_exclusions(&candidate.parts().bundle);
            crate::verify::verify_text_function(&candidate.parts().bundle, def_idx, &seed)
        }
        _ => crate::verify::verify_function(candidate.parts().bundle.clone(), def_idx),
    };
    match verified {
        Ok(_) => Ok(candidate),
        Err(ds) => Err(ds),
    }
}

fn compile_program_observed(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    observer: Option<&mut dyn SourceObserver>,
    age_eq: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_observed_with_age(
        program,
        src,
        module_path,
        capabilities,
        profile,
        observer,
        None,
        age_eq,
    )
}

#[allow(clippy::too_many_arguments)]
fn compile_program_observed_view(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    observer: Option<&mut dyn SourceObserver>,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    age_eq: bool,
    elem_view: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_observed_inner(
        program,
        src,
        module_path,
        capabilities,
        profile,
        observer,
        foreign,
        age_eq,
        elem_view,
    )
}

#[allow(clippy::too_many_arguments)]
fn compile_program_observed_with_age(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    observer: Option<&mut dyn SourceObserver>,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    age_eq: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_program_observed_inner(
        program,
        src,
        module_path,
        capabilities,
        profile,
        observer,
        foreign,
        age_eq,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn compile_program_observed_inner(
    program: &super::ast::Program,
    src: &str,
    module_path: &str,
    capabilities: &[String],
    profile: SourceProfile,
    mut observer: Option<&mut dyn SourceObserver>,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    age_eq: bool,
    elem_view: bool,
) -> Result<SourceParts, Vec<Diagnostic>> {
    // PLAN-1007 C01: a scheduler module may call an admitted foreign
    // provider. Its scheduler surface (task/await desugar) is produced
    // here, exactly as `compile_scheduler_source` does without a provider.
    let (desugared, sched_surface) = if profile == SourceProfile::Scheduler && foreign.is_some() {
        match super::sched_desugar::desugar_program(program) {
            Ok((program, sched)) => (Some(program), Some(sched)),
            Err(ds) => return Err(ds),
        }
    } else {
        (None, None)
    };
    let program = desugared.as_ref().unwrap_or(program);
    // The explicit provider supplies checked foreign facts to the
    // aggregates, ordinary Auto and scheduler faces. Plain sources never
    // add it.
    let resolved_in = match (profile, foreign) {
        (SourceProfile::Scheduler, Some(env)) => super::resolve::resolve_with_sched_foreign_source(
            program,
            capabilities,
            env,
            profile,
            sched_surface
                .as_ref()
                .expect("a scheduler profile with a provider desugars first"),
        ),
        (SourceProfile::Aggregates | SourceProfile::Auto, Some(env)) => {
            super::resolve::resolve_with_foreign_source(
                program,
                capabilities,
                env,
                profile,
                profile.is_auto_language() && module_path.ends_with(".as"),
            )
        }
        (SourceProfile::Auto, _) if module_path.ends_with(".as") => {
            super::resolve::resolve_with_source_mode(program, capabilities, profile, true)
        }
        _ => super::resolve_with_view(program, capabilities, profile, elem_view),
    };
    let resolved = match resolved_in {
        Ok(r) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Resolve, &[]);
            }
            r
        }
        Err(ds) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Resolve, &ds);
            }
            return Err(ds);
        }
    };
    // PLAN-980 on-if 刀：AGE 变体的 str/Str 相等放行旗（其余面按 profile
    // 派生——AgeComponent/AgePackage 面 widget 源本身也放行）。
    let tc_age_eq = age_eq
        || matches!(
            profile,
            SourceProfile::AgeComponent | SourceProfile::AgePackage
        );
    let _ = match typecheck::typecheck_with_skip(
        &resolved,
        tc_age_eq,
        &std::collections::BTreeSet::new(),
    ) {
        Ok(v) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Typecheck, &[]);
            }
            v
        }
        Err(ds) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Typecheck, &ds);
            }
            return Err(ds);
        }
    };

    // PLAN-964 (L-22/FStr): the f-string front-door transform rewrites
    // the source (f-strings expand), so the AST spans live in the
    // TRANSFORMED coordinate system; the emitter's source ceiling must
    // match it or the re-anchor check rejects spans as escaping. The
    // transformed length is the resolved program's max item span end.
    let eff_len = if super::fstr::profile_admits_fstr(profile) {
        resolved
            .fns
            .iter()
            .map(|f| f.item_span.end)
            .max()
            .unwrap_or(src.len())
            .max(src.len())
    } else {
        src.len()
    };
    let mut em = Emitter::new(&resolved, eff_len, profile);
    em.plan_module();
    let atom_text = em.render(module_path);
    if let Some(o) = observer.as_deref_mut() {
        o.stage(SourceStage::Emit, &[]);
    }
    let descriptor = profile_descriptor(profile);
    let mut bundle = match crate::descriptor::bind(descriptor, &atom_text) {
        Ok(b) => b,
        Err(ds) => {
            let detail: Vec<String> = ds.iter().map(|d| d.render("atom", &atom_text)).collect();
            let diag = Diagnostic::new(
                Stage::Text,
                "source.internal",
                format!(
                    "internal adapter error: generated Atom text failed to bind\n{}",
                    detail.join("\n")
                ),
                Span { start: 0, end: 0 },
            );
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Bind, std::slice::from_ref(&diag));
            }
            return Err(vec![diag]);
        }
    };
    match em.reanchor_spans(&mut bundle, src) {
        Ok(()) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Bind, &[]);
            }
        }
        Err(d) => {
            if let Some(o) = observer.as_deref_mut() {
                o.stage(SourceStage::Bind, std::slice::from_ref(&d));
            }
            return Err(vec![d]);
        }
    }
    Ok(SourceParts {
        profile: profile.as_str(),
        input_hash: fnv1a_hex(src.as_bytes()),
        atom_text,
        bundle,
        planned_fns: em.plans.len(),
    })
}

/// PLAN-934 T-02: emit + bind + re-anchor a module from an ALREADY
/// resolved program whose expression/binding types were supplied by the
/// ordinary-source fact layer. This entry performs no resolve and no
/// typecheck: binding (names/scopes/signatures) and the fact admission
/// happened upstream, and the Emitter reads exactly the `VT`s the caller
/// installed. It is the "fact-driven Resolved/Emitter entry" the plan's
/// T-02 freezes; the legacy `compile_*` entry stays a bounded
/// compatibility/differential reference until T-04 cuts its synthesis.
pub fn emit_resolved_parts(
    program: &ResolvedProgram,
    src: &str,
    module_path: &str,
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    emit_whole_document(program, src, module_path, profile)
}

/// PLAN-912: emit + bind + re-anchor the WHOLE module from an already
/// resolved+typechecked program (the cold truth path of the closures
/// function frontend, which retains the resolved program instead of
/// discarding it). Same emitter/binder rules as [`compile_program_observed`];
/// no resolve or typecheck happens here.
pub(crate) fn emit_whole_document(
    program: &ResolvedProgram,
    src: &str,
    module_path: &str,
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    emit_document_source(
        program,
        src.len(),
        fnv1a_hex(src.as_bytes()),
        &|p| src.is_char_boundary(p),
        module_path,
        profile,
    )
}

/// PLAN-950: emit the already-resolved module graph using its disjoint
/// source coordinate map. No synthetic concatenated source is parsed or hashed.
pub fn emit_resolved_module_parts(
    program: &ResolvedProgram,
    sources: &super::modules::BoundModules,
    module_path: &str,
) -> Result<SourceParts, Vec<Diagnostic>> {
    emit_document_source(
        program,
        sources.source_len(),
        sources.input_hash.clone(),
        &|p| sources.is_char_boundary(p),
        module_path,
        SourceProfile::Scalar,
    )
}

/// PLAN-960: emit the already-resolved package module graph in the
/// TextRecord domain (packages surface = text + record + modules). Same
/// emitter/binder rules; no synthetic concatenated source is parsed.
pub fn emit_resolved_packages_parts(
    program: &ResolvedProgram,
    sources: &super::packages::BoundPackages,
    module_path: &str,
) -> Result<SourceParts, Vec<Diagnostic>> {
    emit_resolved_packages_parts_profile(program, sources, module_path, SourceProfile::TextRecord)
}

/// Resolve a bound package through the ordinary Auto signature and type pipeline.
pub fn resolve_auto_package(
    program: &super::ast::Program,
    capabilities: &[String],
) -> Result<ResolvedProgram, Vec<Diagnostic>> {
    let mut program = program.clone();
    complete_auto_signatures(&mut program)?;
    super::resolve_with(&program, capabilities, SourceProfile::Auto)
}

/// Complete legacy omitted signatures before ordinary package specialization.
pub fn complete_auto_signatures(program: &mut super::ast::Program) -> Result<(), Vec<Diagnostic>> {
    super::infer::complete_auto_package(program)
}

/// PLAN-946（T-02）：aggregates packages 线的部件发射——List/Variant 类型表
/// 条目按 962 域（`is_collections()`）发射，descriptor 同域；plain/ct 线仍走
/// TextRecord（`emit_resolved_packages_parts` 原面逐字节不变）。
pub fn emit_resolved_packages_parts_profile(
    program: &ResolvedProgram,
    sources: &super::packages::BoundPackages,
    module_path: &str,
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    emit_document_source(
        program,
        sources.source_len(),
        sources.input_hash.clone(),
        &|p| sources.is_char_boundary(p),
        module_path,
        profile,
    )
}

fn emit_document_source(
    program: &ResolvedProgram,
    source_len: usize,
    input_hash: String,
    boundary: &dyn Fn(usize) -> bool,
    module_path: &str,
    profile: SourceProfile,
) -> Result<SourceParts, Vec<Diagnostic>> {
    let mut em = Emitter::new(program, source_len, profile);
    em.plan_module();
    let atom_text = em.render(module_path);
    let descriptor = profile_descriptor(profile);
    let mut bundle = match crate::descriptor::bind(descriptor, &atom_text) {
        Ok(b) => b,
        Err(ds) => {
            let detail: Vec<String> = ds.iter().map(|d| d.render("atom", &atom_text)).collect();
            return Err(vec![Diagnostic::new(
                Stage::Text,
                "source.internal",
                format!(
                    "internal adapter error: generated Atom text failed to bind\n{}",
                    detail.join("\n")
                ),
                Span { start: 0, end: 0 },
            )]);
        }
    };
    em.reanchor_spans_checked(&mut bundle, source_len, boundary)
        .map_err(|d| vec![d])?;
    Ok(SourceParts {
        profile: profile.as_str(),
        input_hash,
        atom_text,
        bundle,
        planned_fns: em.plans.len(),
    })
}

/// Unverified core-profile compilation output (see [`compile_parts_with`]);
/// the 745-era mutation-matrix test seam.
pub fn compile_parts(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<SourceParts, Vec<Diagnostic>> {
    compile_parts_with(src, module_path, capabilities, SourceProfile::Core)
}

/// Unverified compilation output (see [`compile_parts`]).
pub struct SourceParts {
    pub profile: &'static str,
    /// FNV-1a 64-bit content hash of the input bytes.
    pub input_hash: String,
    /// The generated Atom text (deterministic internal encoding).
    pub atom_text: String,
    /// The bound, span-projected bundle; verify it before any use.
    pub bundle: crate::hir::Bundle,
    /// PLAN-828 F-01 observation: how many functions this emission
    /// planned and rendered — from the producer itself.
    pub planned_fns: usize,
}

fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:016x}", h)
}

/// Atom type id of a value type (PLAN-771: record types are
/// `t_rec_<name>`, nominal by declaration; PLAN-862: Unit has no Atom type
/// id because it is a RESULT-only type — reaching here with `VT::Unit`
/// would mean a value of unit type, which the entry-unit profile rejects).
fn ty_name(
    vt: VT,
    records: &[crate::source::resolve::ResolvedRecord],
    lists: &[VT],
    variants: &[crate::source::resolve::ResolvedVariant],
    objects: &[VT],
    extern_handles: &[crate::source::resolve::ResolvedExternHandle],
) -> String {
    ty_name_t(vt, records, lists, &[], variants, objects, extern_handles)
}

/// PLAN-962: the tuples-aware spelling of [`ty_name`] (the plain entry
/// passes an empty table — tuples never occur on the older faces).
fn ty_name_t(
    vt: VT,
    records: &[crate::source::resolve::ResolvedRecord],
    lists: &[VT],
    _tuples: &[Vec<VT>],
    variants: &[crate::source::resolve::ResolvedVariant],
    objects: &[VT],
    extern_handles: &[crate::source::resolve::ResolvedExternHandle],
) -> String {
    match vt {
        VT::I32 => "t_i32".to_string(),
        // PLAN-962 (L-15): a tuple's Atom identity is its materialized
        // anonymous positional record (rendered after the declared
        // records; fields "0".."n-1" in shape order).
        VT::Tuple(ti) => format!("t_rec___tuple_{ti}"),
        // PLAN-961: named numeric type entries (mirroring the schema's
        // `type(id, kind: i8)` rows).
        VT::I8 => "t_i8".to_string(),
        VT::U8 => "t_u8".to_string(),
        VT::U32 => "t_u32".to_string(),
        VT::I64 => "t_i64".to_string(),
        VT::U64 => "t_u64".to_string(),
        VT::F32 => "t_f32".to_string(),
        VT::F64 => "t_f64".to_string(),
        VT::Bool => "t_bool".to_string(),
        VT::Str => "t_str".to_string(),
        VT::StrOwned => "t_Str".to_string(),
        VT::Char => "t_char".to_string(),
        VT::Rec(i) => format!("t_rec_{}", records[i].name),
        // PLAN-864: list identity is its element type; variants are
        // nominal by name (the type-table entries render in plan_module).
        VT::List(i) => format!(
            "t_list_{}",
            ty_name(lists[i], records, lists, variants, objects, extern_handles)
                .trim_start_matches("t_")
        ),
        // PLAN-964: object identity is its element type (structural —
        // index into the interned objects table); nil is the nominal
        // `t_nil` row.
        VT::Array(i) => format!("t_array_{}", i),
        VT::Object(i) => format!("t_object_{}", i),
        VT::ExternHandle(i) => format!("t_handle_{}", extern_handles[i].name),
        VT::Nil => "t_nil".to_string(),
        VT::Dyn => "t_dyn".to_string(),
        VT::Variant(i) => variant_atom_id(i, variants),
        // PLAN-968: task handles / ask futures are opaque i32 ids.
        VT::Task(_) | VT::TaskRef(_) | VT::Future(_) | VT::Deferred(_) => "t_i32".to_string(),
        VT::Function(i) => format!("t_closure_sig_{}", i),
        // not reachable through a compiling entry-unit program (Unit is a
        // result type); the Atom id keeps the name meaningful for any
        // hand-built diagnostic path (T-03b wires the result-side emit).
        // PLAN-862: `unit` is a BUILTIN TypeUse word in the entry-unit
        // descriptor, so no named `t_unit` type entry exists — the bareword
        // resolves to `BuiltinType::Unit` at bind time.
        VT::Unit => "unit".to_string(),
    }
}

fn variant_atom_id(index: usize, variants: &[crate::source::resolve::ResolvedVariant]) -> String {
    let name = &variants[index].name;
    if variants[..index].iter().any(|v| v.name == *name) {
        format!("t_variant_{}_{}", name, index)
    } else {
        format!("t_variant_{}", name)
    }
}

fn internal_diag(msg: String) -> Diagnostic {
    Diagnostic::new(
        Stage::Text,
        "source.internal",
        msg,
        Span { start: 0, end: 0 },
    )
}

// ---------------------------------------------------------------------------
// Planning: assign ids and build the lowered body shapes
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Debug)]
enum EKind {
    Const(i32),
    /// PLAN-961: a typed numeric const — payload bits in the type's own
    /// width (floats as to_bits()).
    TypedConst {
        vt: VT,
        bits: u64,
    },
    /// PLAN-961: numeric shift `.shl(n)`/`.shr(n)` (same-type amount).
    NumShift {
        op: crate::hir::NumOpKind,
        recv: usize,
        amount: usize,
    },
    /// PLAN-961: numeric conversion `.as(T)`/`.to(T)` — target builtin.
    NumCast {
        recv: usize,
        to: crate::hir::BuiltinType,
    },
    /// PLAN-862: the unit value — a Unit body's return operand.
    Unit,
    /// PLAN-117（U05 029 真语料）：if 表达式操作数（computed 值等）——
    /// cond/then 为表达式索引，else_chain 为 (cond,then) 对源序，els 为末 else。
    IfExpr {
        cond: usize,
        then: usize,
        else_chain: Vec<(usize, usize)>,
        els: Option<usize>,
    },
    Read(usize),
    Bin(BinOp, usize, usize),
    /// Lazy boolean short-circuit (PLAN-767): `&&`/`||` surface Binary
    /// nodes lower to the HIR `Logical` kind — never to an eager binary.
    Logical(crate::hir::LogicOp, usize, usize),
    Unary(crate::hir::UnaryOp, usize),
    /// PLAN-960: module global read (`module.global.get:<sym>`); lowered to
    /// a call on a synthesized Intrinsic def carrying the declared type.
    GlobalGet(String),
    /// PLAN-960: module store write; operand is the new value.
    GlobalSet(String, usize),
    Call {
        callee_fn: Option<usize>,
        callee_intrinsic: Option<&'static str>,
        eval: Vec<usize>,
        bindings: Vec<(u32, u32)>,
        /// moved flags parallel to `bindings` (PLAN-770 `.move` markers)
        moved: Vec<bool>,
    },
    CallClosure {
        callee: usize,
        eval: Vec<usize>,
    },
    CreateClosure {
        /// PLAN-909: the owner-stable lambda NAME — not a module index.
        callee_fn: String,
        captures: Vec<(usize, crate::hir::CaptureMode)>,
    },
    /// String literal (PLAN-770); the VT records the contextual borrowing
    /// (Str) or promoting (StrOwned) choice.
    StrLit(String),
    /// PLAN-939 S06: a named callback target (source fn index) — consumed
    /// only by the foreign call's callback lane marshaling.
    CallbackRef(usize),
    /// Char literal (PLAN-770): one Unicode scalar.
    CharLit(u32),
    /// Builtin text/char method (PLAN-770); args are planned expr indices.
    Text {
        method: crate::source::resolve::BuiltinMethod,
        recv: usize,
        args: Vec<usize>,
        /// `Some(target)` only for `To` conversions.
        to: Option<super::resolve::VT>,
    },
    // -- record profile (PLAN-771) --
    /// Positional/named construction: `eval` is the SOURCE-order
    /// evaluation list; `bindings` map (field decl idx, arg idx).
    RecordCtor {
        rec: usize,
        eval: Vec<usize>,
        bindings: Vec<(u32, u32)>,
    },
    /// Field read through a flattened declaration-index path.
    /// PLAN-962 (L-15): a tuple literal — positional construction of the
    /// anonymous positional record `t_rec___tuple_<ti>`.
    TupleCtor {
        tuple: usize,
        eval: Vec<usize>,
    },
    FieldGet {
        base: usize,
        path: Vec<u32>,
    },
    /// Read-only borrow (view param / instance receiver argument).
    BorrowView {
        base: usize,
    },
    /// Exclusive borrow (`p.mut`).
    BorrowMut {
        local: usize,
    },
    /// Builtin deep clone `r.clone()` (PLAN-782): one allocation per
    /// non-empty Str field, copyable fields by value.
    RecordClone {
        rec: usize,
        base: usize,
    },
    OwnedClone {
        operand: usize,
    },
    // -- PLAN-864 collections surface --
    ListNew {
        list: usize,
    },
    ArrayNew {
        array: usize,
        elems: Vec<usize>,
    },
    ListLen {
        list: usize,
    },
    ListPush {
        list: usize,
        value: usize,
    },
    ListInsert {
        list: usize,
        index: usize,
        value: usize,
    },
    ListGet {
        list: usize,
        index: usize,
    },
    ListSet {
        list: usize,
        index: usize,
        value: usize,
    },
    ListRemove {
        list: usize,
        index: usize,
    },
    ListClear {
        list: usize,
    },
    ListSameRef {
        lhs: usize,
        rhs: usize,
    },
    // -- PLAN-964 object/nil/FStr surface --
    ObjectCtor {
        keys: Vec<crate::hir::ObjectKey>,
        eval: Vec<usize>,
    },
    ObjectGet {
        base: usize,
        key: usize,
    },
    ObjectSet {
        base: usize,
        key: usize,
        value: usize,
    },
    NilLit,
    DynCast {
        operand: usize,
        test_nil: bool,
    },
    TextDisplay {
        operand: usize,
    },
    /// FStr interpolation chain — parts in source order, each already
    /// planned (Text parts are StrLit nodes, Expr parts are TextDisplay
    /// nodes); concatenated left-associatively in source order.
    FStrChain {
        parts: Vec<usize>,
    },
    VariantCtor {
        variant: usize,
        disc: u32,
        payload: Option<usize>,
    },
    VariantGuardTest {
        root: usize,
        variant: usize,
        disc: u32,
    },
    VariantProject {
        root: usize,
        variant: usize,
        disc: u32,
    },
    /// First-class `.move` wrapper (PLAN-782 combination profile): the
    /// whole-root ownership transfer in let/assign/return/argument value
    /// positions.
    Move {
        inner: usize,
    },
}

struct ENode {
    kind: EKind,
    vt: VT,
    span: Span,
}

#[derive(Clone, Copy)]
enum SKind {
    EndView {
        local: usize,
    },
    Let {
        local: usize,
        value: usize,
    },
    Assign {
        place: usize,
        value: usize,
    },
    Return {
        value: usize,
    },
    If {
        cond: usize,
        then: usize,
        els: Option<usize>,
    },
    Loop {
        target: usize,
        body: usize,
        unwind: Option<(usize, usize)>,
    },
    Break {
        target: usize,
    },
    Continue {
        target: usize,
    },
    /// PLAN-864: a unit-effect statement (push/insert/set/clear) — the
    /// value is evaluated for effect only; no result slot exists.
    Eval {
        value: usize,
    },
    Fail {
        value: usize,
    },
}

struct SNode {
    kind: SKind,
    span: Span,
}

struct BNode {
    stmts: Vec<SNode>,
    span_override: Option<Span>,
    /// Statement index (inclusive) the block span covers; statements after
    /// the first terminator stay in the block for the dataflow walk but are
    /// dead, so they do not widen the block's diagnostic span.
    span_cut: Option<usize>,
    /// Fallback for blocks whose lowered statement list is empty.
    fallback: Span,
    span: Span,
}

struct PNode {
    local: usize,
    /// PLAN-771: field-path place — declaration indices per segment;
    /// empty = whole-local place.
    path: Vec<u32>,
    vt: VT,
    span: Span,
}

struct FnPlan {
    exprs: Vec<ENode>,
    blocks: Vec<BNode>,
    places: Vec<PNode>,
    /// Span of each registered loop id (while → condition, loop/phantom →
    /// the statement).
    loops: Vec<Span>,

    /// whether any text operation/literal was planned (drives the
    /// ac.runtime.text.v1 capability requirement)
    pub has_text_ops: bool,
}

/// Planning context: shares the program (immutable) and the intrinsic
/// first-use map (mutable) across functions without borrowing conflicts.
struct PlanCtx<'p> {
    program: &'p ResolvedProgram,
    intrinsic_first_use: &'p mut BTreeMap<&'static str, Span>,
    /// PLAN-960: module globals used by this document — symbol -> (is_set,
    /// declared VT, first-use span) — the emitter's def directory source.
    global_first_use: &'p mut BTreeMap<String, (bool, VT, Span)>,
}

impl PlanCtx<'_> {
    fn plan_fn(&mut self, f: &ResolvedFn) -> FnPlan {
        crate::body_work::record_plan(&f.work_key(&self.program.records));
        // r3 R3-04: a `move Str` parameter is a CLEANUP obligation (its
        // exit frees lower to ac_rt_own_free) even with zero text
        // operations in the body — such a function needs the runtime too.
        let has_move_str_param = f.locals.iter().any(|l| {
            l.is_param && l.mode == super::ast::ParamMode::Move && matches!(l.vt, VT::StrOwned)
        });
        // PLAN-982（983 组合入口，用户裁定）：**借用 `str`** 形参同属文本运行时
        // 义务——host-console 文本入口的实参是 arena 里的 `StrView`
        // （`execute_entry_text_platform`），根帧准入按
        // `ac.runtime.text.v1` 放行；无文本操作的函数体也必须携带该能力。
        let has_view_str_param = f
            .locals
            .iter()
            .any(|l| l.is_param && matches!(l.vt, VT::Str));
        let mut plan = FnPlan {
            has_text_ops: has_move_str_param || has_view_str_param,
            exprs: Vec::new(),
            blocks: Vec::new(),
            places: Vec::new(),
            loops: Vec::new(),
        };
        // Termination classification for every block, computed bottom-up
        // with an explicit stack (R6: block nesting is unlimited; the
        // previous recursive stmt_term/block_flow walked per level and
        // revisited shared spines, which was both a depth and an O(n²)
        // hazard).
        let terms = block_terms(&f.body);
        let entry = self.plan_block_machine(&mut plan, f, &f.body, &terms);
        debug_assert_eq!(entry, 0);
        // Finalize block spans: override, else the join of the source spans
        // of the statements lowered into the block (cut at the first
        // terminator — trailing statements are dead), else the source
        // block's own span.
        for b in plan.blocks.iter_mut() {
            b.span = match b.span_override {
                Some(s) => s,
                None => {
                    let up_to = b
                        .span_cut
                        .map_or(b.stmts.len(), |c| (c + 1).min(b.stmts.len()));
                    b.stmts[..up_to]
                        .iter()
                        .map(|s| s.span)
                        .reduce(|a, c| a.join(c))
                        .unwrap_or(b.fallback)
                }
            };
        }
        crate::body_work::record_produced("hir-plan", &f.work_key(&self.program.records));
        plan
    }

    /// Plan one function body with an explicit block-frame stack (R6: no
    /// recursion, unlimited nesting). Each frame owns the plan-side block
    /// it is filling (`cur`, switching to a dead block after a terminator);
    /// closing a frame assembles the if/while/loop statement into its
    /// parent's home block. Block-id allocation order matches the previous
    /// recursive walk exactly (then before else, body before the while
    /// test/stop blocks).
    fn plan_block_machine(
        &mut self,
        plan: &mut FnPlan,
        f: &ResolvedFn,
        root: &RBlock,
        terms: &BlockTerms,
    ) -> usize {
        struct PFrame<'a> {
            src: &'a RBlock,
            idx: usize,
            /// Plan-side block allocated for this source block — the arm a
            /// closing continuation assembles.
            bid: usize,
            /// Current fill target; switches to a dead block after a
            /// terminator.
            cur: usize,
            split_after: bool,
            /// Termination of the block-opening statement currently being
            /// planned (if/while/loop): its SNode lands only when the child
            /// frame closes, so the span_cut/split_after bookkeeping waits
            /// for that close (the recursive form got this for free — the
            /// recursion completed before the caller's term check ran).
            pending_term: Option<Term>,
            cont: PCont<'a>,
        }
        enum PCont<'a> {
            FnBody,
            /// The then-arm closed; `els` is the pending else source block.
            ThenArm {
                cond: usize,
                els: Option<&'a RBlock>,
                home: usize,
                span: Span,
            },
            ElseArm {
                cond: usize,
                then: usize,
                home: usize,
                span: Span,
            },
            WhileArm {
                cond: usize,
                home: usize,
                /// The while condition's span (k_stop/k_test anchors).
                cond_span: Span,
                /// The whole while statement's span (the loop SNode anchor).
                stmt_span: Span,
                target: usize,
            },
            LoopArm {
                home: usize,
                span: Span,
                target: usize,
                unwind: Option<(usize, usize)>,
            },
        }
        let entry = plan.blocks.len();
        plan.blocks.push(BNode {
            stmts: Vec::new(),
            span_override: None,
            span_cut: None,
            fallback: root.span,
            span: root.span,
        });
        let mut stack: Vec<PFrame> = vec![PFrame {
            src: root,
            idx: 0,
            bid: entry,
            cur: entry,
            split_after: false,
            pending_term: None,
            cont: PCont::FnBody,
        }];
        loop {
            let action = {
                let frame = stack.last_mut().expect("plan frame");
                let src: &RBlock = frame.src;
                let next = src.stmts.get(frame.idx);
                if next.is_some() {
                    frame.idx += 1;
                }
                next
            };
            let Some(s) = action else {
                let frame = stack.pop().expect("plan frame");
                let bid = frame.bid;
                // Whether this close lands the pending if/while/loop SNode
                // in its parent (the else-arm push defers it one more
                // frame).
                let mut landed = true;
                match frame.cont {
                    PCont::FnBody => {}
                    PCont::ThenArm {
                        cond,
                        els,
                        home,
                        span,
                    } => match els {
                        Some(eb) => {
                            let k_else = plan.blocks.len();
                            plan.blocks.push(BNode {
                                stmts: Vec::new(),
                                span_override: None,
                                span_cut: None,
                                fallback: eb.span,
                                span: eb.span,
                            });
                            stack.push(PFrame {
                                src: eb,
                                idx: 0,
                                bid: k_else,
                                cur: k_else,
                                split_after: false,
                                pending_term: None,
                                cont: PCont::ElseArm {
                                    cond,
                                    then: bid,
                                    home,
                                    span,
                                },
                            });
                            landed = false;
                        }
                        None => {
                            plan.blocks[home].stmts.push(SNode {
                                kind: SKind::If {
                                    cond,
                                    then: bid,
                                    els: None,
                                },
                                span,
                            });
                        }
                    },
                    PCont::ElseArm {
                        cond,
                        then,
                        home,
                        span,
                    } => {
                        plan.blocks[home].stmts.push(SNode {
                            kind: SKind::If {
                                cond,
                                then,
                                els: Some(bid),
                            },
                            span,
                        });
                    }
                    PCont::WhileArm {
                        cond,
                        home,
                        cond_span,
                        stmt_span,
                        target,
                    } => {
                        let k_body = bid;
                        let k_stop = plan.blocks.len();
                        plan.blocks.push(BNode {
                            stmts: vec![SNode {
                                kind: SKind::Break { target },
                                span: cond_span,
                            }],
                            span_override: Some(cond_span),
                            span_cut: None,
                            fallback: cond_span,
                            span: cond_span,
                        });
                        let k_test = plan.blocks.len();
                        plan.blocks.push(BNode {
                            stmts: vec![SNode {
                                kind: SKind::If {
                                    cond,
                                    then: k_body,
                                    els: Some(k_stop),
                                },
                                span: cond_span,
                            }],
                            span_override: Some(cond_span),
                            span_cut: None,
                            fallback: cond_span,
                            span: cond_span,
                        });
                        plan.blocks[home].stmts.push(SNode {
                            kind: SKind::Loop {
                                target,
                                body: k_test,
                                unwind: None,
                            },
                            span: stmt_span,
                        });
                    }
                    PCont::LoopArm {
                        home,
                        span,
                        target,
                        unwind,
                    } => {
                        plan.blocks[home].stmts.push(SNode {
                            kind: SKind::Loop {
                                target,
                                body: bid,
                                unwind,
                            },
                            span,
                        });
                    }
                }
                // Only the FnBody frame closes with no parent: the whole
                // function body is planned.
                if stack.is_empty() {
                    return entry;
                }
                // The pending if/while/loop statement's SNode just landed
                // in the parent's home block: apply its termination
                // bookkeeping now (span_cut counts the SNode, exactly like
                // the recursive form did after plan_stmt returned).
                if landed {
                    let parent = stack.last_mut().expect("plan frame");
                    let home = parent.cur;
                    if let Some(term) = parent.pending_term.take() {
                        if term != Term::No {
                            if plan.blocks[home].span_cut.is_none() {
                                let n = plan.blocks[home].stmts.len();
                                plan.blocks[home].span_cut = Some(n - 1);
                            }
                            parent.split_after = matches!(term, Term::Ret | Term::Div);
                        }
                    }
                }
                continue;
            };
            // Termination bookkeeping. Simple statements land their SNode
            // synchronously; block-opening statements (if/while/loop) land
            // it when the child frame closes, so their bookkeeping is
            // deferred (pending_term) to that close.
            let term = stmt_term_memo(s, terms);
            let opens_block = matches!(
                s,
                RStmt::If { .. } | RStmt::While { .. } | RStmt::Loop { .. }
            );
            // captured BEFORE the match: block statements push child frames
            // on top of this one
            let parent_idx = stack.len() - 1;
            let frame = stack.last_mut().expect("plan frame");
            if frame.split_after {
                // Dead code after a terminator (return, a valid
                // break/continue, or an if/loop whose every path left):
                // its own unreferenced block — faithful to its
                // unreachability, and the verifier rejects it with
                // `verify.block-structure` anchored AT the dead statement.
                // After a STRAY break/continue trailing statements stay in
                // the same block so the dataflow walk still runs and owns
                // the loop-target-scope rejection.
                frame.cur = plan.blocks.len();
                // The dead block's span stays pinned to its FIRST dead
                // statement: the sharpest anchor for the verifier's
                // unreachable-block rejection.
                plan.blocks.push(BNode {
                    stmts: Vec::new(),
                    span_override: Some(stmt_span(s)),
                    span_cut: None,
                    fallback: stmt_span(s),
                    span: stmt_span(s),
                });
                frame.split_after = false;
            }
            let home = frame.cur;
            match s {
                RStmt::Let { local, value, span } => {
                    let v = self.plan_expr(plan, f, value);
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Let {
                            local: local.0,
                            value: v,
                        },
                        span: *span,
                    });
                }
                RStmt::Assign {
                    local,
                    path,
                    value,
                    span,
                } => {
                    let v = self.plan_expr(plan, f, value);
                    // walk the field path to the final type; a path place
                    // writes through the root local's storage (PLAN-771)
                    let mut vt = f.locals[local.0].vt;
                    for (ri, fi) in path {
                        vt = self.program.records[*ri].fields[*fi].vt;
                    }
                    let place = plan.places.len();
                    plan.places.push(PNode {
                        local: local.0,
                        path: path.iter().map(|(_, fi)| *fi as u32).collect(),
                        vt,
                        span: *span,
                    });
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Assign { place, value: v },
                        span: *span,
                    });
                }
                RStmt::Return { value, span } => {
                    let v = self.plan_expr(plan, f, value);
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Return { value: v },
                        span: *span,
                    });
                }
                RStmt::EndView { local, span } => {
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::EndView { local: local.0 },
                        span: *span,
                    });
                }
                RStmt::Fail { value, span } => {
                    let v = self.plan_expr(plan, f, value);
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Fail { value: v },
                        span: *span,
                    });
                }
                RStmt::If {
                    cond,
                    then,
                    els,
                    span,
                } => {
                    let c = self.plan_expr(plan, f, cond);
                    let k_then = plan.blocks.len();
                    plan.blocks.push(BNode {
                        stmts: Vec::new(),
                        span_override: None,
                        span_cut: None,
                        fallback: then.span,
                        span: then.span,
                    });
                    stack.push(PFrame {
                        src: then,
                        idx: 0,
                        bid: k_then,
                        cur: k_then,
                        split_after: false,
                        pending_term: None,
                        cont: PCont::ThenArm {
                            cond: c,
                            els: els.as_ref(),
                            home,
                            span: *span,
                        },
                    });
                }
                RStmt::While {
                    cond,
                    body,
                    span,
                    target,
                } => {
                    // loop { if cond { body } else { break } }: the condition is
                    // owned by the if inside the loop, so it re-runs every
                    // iteration and after every continue.
                    ensure_loop(plan, target.0, cond.span);
                    let c = self.plan_expr(plan, f, cond);
                    let k_body = plan.blocks.len();
                    plan.blocks.push(BNode {
                        stmts: Vec::new(),
                        span_override: None,
                        span_cut: None,
                        fallback: body.span,
                        span: body.span,
                    });
                    stack.push(PFrame {
                        src: body,
                        idx: 0,
                        bid: k_body,
                        cur: k_body,
                        split_after: false,
                        pending_term: None,
                        cont: PCont::WhileArm {
                            cond: c,
                            home,
                            cond_span: cond.span,
                            stmt_span: *span,
                            target: target.0,
                        },
                    });
                }
                RStmt::Loop {
                    body,
                    span,
                    target,
                    unwind,
                } => {
                    ensure_loop(plan, target.0, *span);
                    let k_body = plan.blocks.len();
                    plan.blocks.push(BNode {
                        stmts: Vec::new(),
                        span_override: None,
                        span_cut: None,
                        fallback: body.span,
                        span: body.span,
                    });
                    stack.push(PFrame {
                        src: body,
                        idx: 0,
                        bid: k_body,
                        cur: k_body,
                        split_after: false,
                        pending_term: None,
                        cont: PCont::LoopArm {
                            home,
                            span: *span,
                            target: target.0,
                            unwind: unwind.map(|(kind, message)| (kind.0, message.0)),
                        },
                    });
                }
                // PLAN-862 T-03a: on the entry-unit surface an expression
                // statement exists only as the SCRIPT tail (gated off before
                // planning). PLAN-864: on the collections surface it is the
                // unit-effect statement — the value is planned and emitted
                // as an `eval` statement (unit result, no slot).
                // PLAN-965 (F-965-R1-01): a non-unit call statement in a
                // non-tail position is a CALL FOR EFFECT — it must still be
                // evaluated. Silently dropping it lost the callee's language
                // error (`try { boom() }` completed normally). Script bodies
                // keep the `source.entry-tail` rejection for discarded values;
                // declared functions evaluate and discard, as `ListRemove`
                // already did.
                RStmt::ExprStmt { value, span } => {
                    let v = self.plan_expr(plan, f, value);
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Eval { value: v },
                        span: *span,
                    });
                }
                RStmt::Break { target, span } => {
                    let t = self.phantom_target(plan, home, *target, *span);
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Break { target: t },
                        span: *span,
                    });
                }
                RStmt::Continue { target, span } => {
                    let t = self.phantom_target(plan, home, *target, *span);
                    plan.blocks[home].stmts.push(SNode {
                        kind: SKind::Continue { target: t },
                        span: *span,
                    });
                }
            }
            if term != Term::No {
                let frame = &mut stack[parent_idx];
                if opens_block {
                    frame.pending_term = Some(term);
                } else {
                    if plan.blocks[home].span_cut.is_none() {
                        let n = plan.blocks[home].stmts.len();
                        plan.blocks[home].span_cut = Some(n - 1);
                    }
                    frame.split_after = matches!(term, Term::Ret | Term::Div);
                }
            }
        }
    }

    /// Target id for a break/continue; stray ones get a phantom loop
    /// registered just before them in the same block so the existing
    /// verifier owns the rejection.
    fn phantom_target(
        &mut self,
        plan: &mut FnPlan,
        cur: usize,
        target: Option<super::resolve::LoopRef>,
        span: Span,
    ) -> usize {
        match target {
            Some(t) => t.0,
            None => {
                let ph = plan.loops.len();
                plan.loops.push(span);
                let k_empty = plan.blocks.len();
                plan.blocks.push(BNode {
                    stmts: Vec::new(),
                    span_override: Some(span),
                    span_cut: None,
                    fallback: span,
                    span: span,
                });
                plan.blocks[cur].stmts.push(SNode {
                    kind: SKind::Loop {
                        target: ph,
                        body: k_empty,
                        unwind: None,
                    },
                    span,
                });
                ph
            }
        }
    }

    fn plan_expr(&mut self, plan: &mut FnPlan, f: &ResolvedFn, e: &ResolvedExpr) -> usize {
        // Iterative planning (R3-QA-02): legal operator chains are
        // unbounded in depth, so no recursion. Leaves plan through
        // `plan_leaf`; binary nodes combine pre-allocated expr indices
        // after both operands are planned (lhs first — same ordering as
        // the previous recursive form).
        enum Task<'a> {
            Plan {
                node: &'a ResolvedExpr,
                slot: usize,
            },
            /// nested-call assembly: all argument slots planned, build the
            /// call node (R5: calls must not recurse through plan_leaf)
            CallOut {
                node: &'a ResolvedExpr,
                dest: usize,
                arg_slots: Vec<usize>,
            },
            CallClosureOut {
                node: &'a ResolvedExpr,
                dest: usize,
                callee_slot: usize,
                arg_slots: Vec<usize>,
            },
            /// PLAN-961: receiver (and shift-amount) slots filled; plan
            /// the numeric shift/conversion into `dest`.
            NumMethodOut {
                method: crate::source::resolve::BuiltinMethod,
                to: Option<VT>,
                vt: VT,
                span: Span,
                recv_slot: usize,
                amount_slot: usize,
                dest: usize,
            },
            /// receiver + argument slots planned; assemble the builtin
            /// text method node (PLAN-770; iterative so method chains of
            /// any depth cannot recurse).
            TextOut {
                method: crate::source::resolve::BuiltinMethod,
                to: Option<VT>,
                vt: VT,
                span: Span,
                recv_slot: usize,
                arg_slots: Vec<usize>,
                dest: usize,
            },
            Combine {
                op: BinOp,
                span: Span,
                vt: VT,
                lslot: usize,
                rslot: usize,
                dest: usize,
            },
            /// operand slot planned; build the unary node
            UnaryOut {
                op: UnaryOp,
                span: Span,
                oslot: usize,
                dest: usize,
            },
        }
        // slot -> planned expr table index
        let mut slot_idx: Vec<usize> = vec![usize::MAX];
        let mut stack: Vec<Task> = vec![Task::Plan { node: e, slot: 0 }];
        while let Some(task) = stack.pop() {
            match task {
                Task::Plan { node, slot } => {
                    if let RExprKind::CallClosure { callee, args } = &node.kind {
                        let callee_slot = slot_idx.len();
                        slot_idx.push(usize::MAX);
                        let mut arg_slots = Vec::with_capacity(args.len());
                        let mut subtasks = Vec::with_capacity(args.len() + 2);
                        subtasks.push(Task::Plan {
                            node: callee,
                            slot: callee_slot,
                        });
                        for arg in args {
                            let arg_slot = slot_idx.len();
                            slot_idx.push(usize::MAX);
                            arg_slots.push(arg_slot);
                            subtasks.push(Task::Plan {
                                node: &arg.value,
                                slot: arg_slot,
                            });
                        }
                        subtasks.push(Task::CallClosureOut {
                            node,
                            dest: slot,
                            callee_slot,
                            arg_slots,
                        });
                        for task in subtasks.into_iter().rev() {
                            stack.push(task);
                        }
                        continue;
                    }
                    if let RExprKind::CallFn { args, .. } = &node.kind {
                        if !args.is_empty() {
                            let mut arg_slots = Vec::with_capacity(args.len());
                            let mut subtasks: Vec<Task> = Vec::with_capacity(args.len() + 1);
                            for a in args {
                                let s = slot_idx.len();
                                slot_idx.push(usize::MAX);
                                arg_slots.push(s);
                                subtasks.push(Task::Plan {
                                    node: &a.value,
                                    slot: s,
                                });
                            }
                            subtasks.push(Task::CallOut {
                                node,
                                dest: slot,
                                arg_slots,
                            });
                            for t in subtasks.into_iter().rev() {
                                stack.push(t);
                            }
                            continue;
                        }
                    }
                    if let RExprKind::Binary { op, lhs, rhs } = &node.kind {
                        let lslot = slot_idx.len();
                        slot_idx.push(usize::MAX);
                        let rslot = slot_idx.len();
                        slot_idx.push(usize::MAX);
                        stack.push(Task::Combine {
                            op: *op,
                            span: node.span,
                            vt: node.vt,
                            lslot,
                            rslot,
                            dest: slot,
                        });
                        stack.push(Task::Plan {
                            node: rhs,
                            slot: rslot,
                        });
                        stack.push(Task::Plan {
                            node: lhs,
                            slot: lslot,
                        });
                    } else if let RExprKind::Method {
                        recv,
                        method,
                        to,
                        args,
                    } = &node.kind
                    {
                        let recv_slot = slot_idx.len();
                        slot_idx.push(usize::MAX);
                        let mut arg_slots = Vec::with_capacity(args.len());
                        let mut subtasks = Vec::with_capacity(args.len() + 1);
                        // PLAN-961: numeric shifts/casts plan their own
                        // task (no text runtime capability involved).
                        use crate::source::resolve::BuiltinMethod as BM;
                        if matches!(method, BM::Shl | BM::Shr | BM::NumTo) {
                            let recv_slot2 = slot_idx.len();
                            slot_idx.push(usize::MAX);
                            let mut amount_slot = usize::MAX;
                            if matches!(method, BM::Shl | BM::Shr) {
                                amount_slot = slot_idx.len();
                                slot_idx.push(usize::MAX);
                                if let Some(a) = args.first() {
                                    subtasks.push(Task::Plan {
                                        node: &a.value,
                                        slot: amount_slot,
                                    });
                                }
                            }
                            if !matches!(recv.kind, RExprKind::TypeWord(_)) {
                                subtasks.push(Task::Plan {
                                    node: recv,
                                    slot: recv_slot2,
                                });
                            }
                            // Children first: reversed iteration pops the
                            // assembly task LAST (slots filled by then).
                            subtasks.push(Task::NumMethodOut {
                                method: *method,
                                to: *to,
                                vt: node.vt,
                                span: node.span,
                                recv_slot: recv_slot2,
                                amount_slot,
                                dest: slot,
                            });
                            for t in subtasks.into_iter().rev() {
                                stack.push(t);
                            }
                            continue;
                        }
                        // `.to` carries its target in `to`: none of its
                        // arguments are values; other methods plan each
                        // argument (TypeWord markers never plan)
                        if *method != crate::source::resolve::BuiltinMethod::To {
                            for a in args {
                                if matches!(a.value.kind, RExprKind::TypeWord(_)) {
                                    continue;
                                }
                                let sl = slot_idx.len();
                                slot_idx.push(usize::MAX);
                                arg_slots.push(sl);
                                subtasks.push(Task::Plan {
                                    node: &a.value,
                                    slot: sl,
                                });
                            }
                        }
                        subtasks.push(Task::TextOut {
                            method: *method,
                            to: *to,
                            vt: node.vt,
                            span: node.span,
                            recv_slot,
                            arg_slots,
                            dest: slot,
                        });
                        let mut ordered = Vec::new();
                        // the type-level char.from_codepoint receiver is a
                        // marker, not a value (slot stays usize::MAX)
                        if !matches!(recv.kind, RExprKind::TypeWord(_)) {
                            ordered.push(Task::Plan {
                                node: recv,
                                slot: recv_slot,
                            });
                        }
                        ordered.extend(subtasks);
                        for t in ordered.into_iter().rev() {
                            stack.push(t);
                        }
                    } else if let RExprKind::Unary { op, operand } = &node.kind {
                        let oslot = slot_idx.len();
                        slot_idx.push(usize::MAX);
                        stack.push(Task::UnaryOut {
                            op: *op,
                            span: node.span,
                            oslot,
                            dest: slot,
                        });
                        stack.push(Task::Plan {
                            node: operand,
                            slot: oslot,
                        });
                    } else {
                        slot_idx[slot] = self.plan_leaf(plan, f, node);
                    }
                }
                Task::CallOut {
                    node,
                    dest,
                    arg_slots,
                } => {
                    let RExprKind::CallFn { fn_index, args } = &node.kind else {
                        unreachable!("CallOut on non-call node")
                    };
                    let callee = self.program.fns.get(*fn_index);
                    let foreign_sig = fn_index
                        .checked_sub(self.program.fns.len())
                        .and_then(|i| self.program.foreign_by_slot(i))
                        .and_then(|d| {
                            crate::foreign_resources::source_sig_readonly_full(
                                d,
                                &self.program.records,
                                &self.program.extern_handles,
                                &self.program.function_types,
                                Some(&self.program.lists),
                                Some(&self.program.variants),
                            )
                            .ok()
                        });
                    let mut eval = Vec::with_capacity(arg_slots.len());
                    for (idx, s) in arg_slots.iter().enumerate() {
                        let planned = slot_idx[*s];
                        // PLAN-771 borrow discipline for record args (the
                        // iterative path mirrors plan_arg); a `.move`
                        // wrapper argument is a whole-root transfer, never
                        // a view
                        let arg_vt = plan.exprs[planned].vt;
                        let is_borrow = matches!(plan.exprs[planned].kind, EKind::BorrowMut { .. });
                        let arg_moved = matches!(plan.exprs[planned].kind, EKind::Move { .. });
                        if let Some(fsig) = &foreign_sig {
                            let pos = args[idx]
                                .name
                                .as_ref()
                                .and_then(|n| {
                                    n.name
                                        .strip_prefix("arg")
                                        .and_then(|i| i.parse::<usize>().ok())
                                })
                                .unwrap_or(idx);
                            if fsig.params.get(pos) == Some(&VT::Str) && arg_vt == VT::StrOwned {
                                let span = plan.exprs[planned].span;
                                plan.has_text_ops = true;
                                plan.exprs.push(ENode {
                                    kind: EKind::Text {
                                        method: super::resolve::BuiltinMethod::To,
                                        recv: planned,
                                        args: Vec::new(),
                                        to: Some(VT::Str),
                                    },
                                    vt: VT::Str,
                                    span,
                                });
                                eval.push(plan.exprs.len() - 1);
                                continue;
                            }
                            if fsig.consume_params.get(pos) == Some(&true)
                                && !arg_moved
                                && matches!(plan.exprs[planned].kind, EKind::Read(_))
                            {
                                let span = plan.exprs[planned].span;
                                plan.exprs.push(ENode {
                                    kind: EKind::Move { inner: planned },
                                    vt: arg_vt,
                                    span,
                                });
                                eval.push(plan.exprs.len() - 1);
                                continue;
                            }
                        }
                        if matches!(arg_vt, VT::Rec(_)) && !is_borrow && !arg_moved {
                            let pos = callee.and_then(|c| match &args[idx].name {
                                None => {
                                    if idx < c.params.len() {
                                        Some(idx)
                                    } else {
                                        None
                                    }
                                }
                                Some(n) => c.param_names.iter().position(|p| *p == n.name),
                            });
                            let param_mut = pos
                                .and_then(|i| callee.and_then(|c| c.param_modes.get(i).copied()))
                                .unwrap_or(false);
                            if !param_mut {
                                let span = plan.exprs[planned].span;
                                plan.exprs.push(ENode {
                                    kind: EKind::BorrowView { base: planned },
                                    vt: arg_vt,
                                    span,
                                });
                                eval.push(plan.exprs.len() - 1);
                                continue;
                            }
                        }
                        eval.push(planned);
                    }
                    let mut bindings = Vec::new();
                    let mut moved = Vec::new();
                    if let Some(callee) = self.program.fns.get(*fn_index) {
                        for (idx, a) in args.iter().enumerate() {
                            if let Some(pos) = param_position(idx, a, callee) {
                                bindings.push((pos as u32, idx as u32));
                                moved.push(a.moved);
                            }
                        }
                    }
                    if let Some(declaration) = fn_index
                        .checked_sub(self.program.fns.len())
                        .and_then(|i| self.program.foreign_by_slot(i))
                    {
                        for (idx, a) in args.iter().enumerate() {
                            let pos = a
                                .name
                                .as_ref()
                                .and_then(|n| {
                                    n.name
                                        .strip_prefix("arg")
                                        .and_then(|i| i.parse::<usize>().ok())
                                })
                                .unwrap_or(idx);
                            if pos < declaration.arity() {
                                bindings.push((pos as u32, idx as u32));
                                moved.push(a.moved);
                            }
                        }
                    }
                    plan.exprs.push(ENode {
                        kind: EKind::Call {
                            callee_fn: Some(*fn_index),
                            callee_intrinsic: None,
                            eval,
                            bindings,
                            moved,
                        },
                        vt: node.vt,
                        span: node.span,
                    });
                    slot_idx[dest] = plan.exprs.len() - 1;
                }
                Task::CallClosureOut {
                    node,
                    dest,
                    callee_slot,
                    arg_slots,
                } => {
                    let callee = slot_idx[callee_slot];
                    let eval = arg_slots.iter().map(|slot| slot_idx[*slot]).collect();
                    plan.exprs.push(ENode {
                        kind: EKind::CallClosure { callee, eval },
                        vt: node.vt,
                        span: node.span,
                    });
                    slot_idx[dest] = plan.exprs.len() - 1;
                }
                Task::NumMethodOut {
                    method,
                    to,
                    vt,
                    span,
                    recv_slot,
                    amount_slot,
                    dest,
                } => {
                    use crate::source::resolve::BuiltinMethod as BM;
                    let r = slot_idx[recv_slot];
                    let kind = match method {
                        BM::Shl | BM::Shr => {
                            let a = if amount_slot == usize::MAX {
                                r
                            } else {
                                slot_idx[amount_slot]
                            };
                            EKind::NumShift {
                                op: if matches!(method, BM::Shl) {
                                    crate::hir::NumOpKind::Shl
                                } else {
                                    crate::hir::NumOpKind::Shr
                                },
                                recv: r,
                                amount: a,
                            }
                        }
                        BM::NumTo => {
                            let target = to
                                .and_then(crate::source::resolve::vt_numeric_hir)
                                .unwrap_or(crate::hir::BuiltinType::I64);
                            EKind::NumCast {
                                recv: r,
                                to: target,
                            }
                        }
                        other => unreachable!("NumMethodOut on {other:?}"),
                    };
                    plan.exprs.push(ENode { kind, vt, span });
                    slot_idx[dest] = plan.exprs.len() - 1;
                }
                Task::TextOut {
                    method,
                    to,
                    vt,
                    span,
                    recv_slot,
                    arg_slots,
                    dest,
                } => {
                    let r = slot_idx[recv_slot];
                    let mut eval = Vec::with_capacity(arg_slots.len());
                    for sl in &arg_slots {
                        eval.push(slot_idx[*sl]);
                    }
                    plan.has_text_ops = true;
                    plan.exprs.push(ENode {
                        kind: EKind::Text {
                            method,
                            recv: r,
                            args: eval,
                            to,
                        },
                        vt,
                        span,
                    });
                    slot_idx[dest] = plan.exprs.len() - 1;
                }
                Task::Combine {
                    op,
                    span,
                    vt,
                    lslot,
                    rslot,
                    dest,
                } => {
                    let l = slot_idx[lslot];
                    let r = slot_idx[rslot];
                    match op {
                        BinOp::And => {
                            plan.exprs.push(ENode {
                                kind: EKind::Logical(crate::hir::LogicOp::And, l, r),
                                vt: VT::Bool,
                                span,
                            });
                            slot_idx[dest] = plan.exprs.len() - 1;
                        }
                        BinOp::Or => {
                            plan.exprs.push(ENode {
                                kind: EKind::Logical(crate::hir::LogicOp::Or, l, r),
                                vt: VT::Bool,
                                span,
                            });
                            slot_idx[dest] = plan.exprs.len() - 1;
                        }
                        _ => {
                            // `vt` is the RESOLVED result type: it carries
                            // the text-concat fact (PLAN-770) while
                            // arithmetic keeps the operator's i32 result
                            // type. r2 QA-02: a binary over TEXT operands
                            // (concat or eq/ne) lowers to ac_rt_* calls —
                            // the module must declare the runtime capability
                            // even when no method-call node exists.
                            if matches!(plan.exprs[l].vt, VT::Str | VT::StrOwned)
                                || matches!(plan.exprs[r].vt, VT::Str | VT::StrOwned)
                            {
                                plan.has_text_ops = true;
                            }
                            plan.exprs.push(ENode {
                                kind: EKind::Bin(op, l, r),
                                vt,
                                span,
                            });
                            slot_idx[dest] = plan.exprs.len() - 1;
                        }
                    }
                }
                Task::UnaryOut {
                    op,
                    span,
                    oslot,
                    dest,
                } => {
                    let o = slot_idx[oslot];
                    // PLAN-961: typed negation — signed checked / float
                    // sign-flip (the literal fold already happened in the
                    // resolver; unsigned negation was rejected there).
                    if op == UnaryOp::Neg && crate::source::resolve::vt_is_numeric(plan.exprs[o].vt)
                    {
                        let ovt = plan.exprs[o].vt;
                        let ty = crate::source::resolve::vt_numeric_hir(ovt)
                            .expect("numeric vt maps to a builtin");
                        plan.exprs.push(ENode {
                            kind: EKind::Unary(crate::hir::UnaryOp::NegNumeric(ty), o),
                            vt: ovt,
                            span,
                        });
                        slot_idx[dest] = plan.exprs.len() - 1;
                        continue;
                    }
                    let (hop, vt) = match op {
                        UnaryOp::Neg => (crate::hir::UnaryOp::NegI32, VT::I32),
                        UnaryOp::Not => (crate::hir::UnaryOp::NotBool, VT::Bool),
                    };
                    plan.exprs.push(ENode {
                        kind: EKind::Unary(hop, o),
                        vt,
                        span,
                    });
                    slot_idx[dest] = plan.exprs.len() - 1;
                }
            }
        }
        slot_idx[0]
    }

    /// Plan a non-binary leaf (called only from the iterative walk).
    /// Plan one call argument: a record-typed argument to a view param is
    /// wrapped in a view borrow (ABI-D); `mut` record params receive the
    /// explicit `p.mut` borrow unchanged (a missing `.mut` stays a plain
    /// value and is rejected downstream); scalar args pass by value
    /// (PLAN-771 / 774 D-04).
    fn plan_arg(
        &mut self,
        plan: &mut FnPlan,
        f: &ResolvedFn,
        a: &ResolvedArg,
        idx: usize,
        callee: Option<&ResolvedFn>,
    ) -> usize {
        let is_record = matches!(a.value.vt, VT::Rec(_));
        let is_borrow_mut = matches!(a.value.kind, RExprKind::BorrowMut { .. });
        // a `.move` wrapper argument is a whole-root transfer, never a view
        // borrow (on the combination surface the wrapper IS the move
        // marker — CallBinding.moved is domain-forbidden there)
        if !is_record || is_borrow_mut || matches!(a.value.kind, RExprKind::Move { .. }) {
            return self.plan_expr(plan, f, &a.value);
        }
        let pos = callee.and_then(|c| match &a.name {
            None => {
                if idx < c.params.len() {
                    Some(idx)
                } else {
                    None
                }
            }
            Some(n) => c.param_names.iter().position(|p| *p == n.name),
        });
        let param_mut = pos
            .and_then(|i| callee.and_then(|c| c.param_modes.get(i).copied()))
            .unwrap_or(false);
        let slot = self.plan_expr(plan, f, &a.value);
        if param_mut {
            return slot; // missing `.mut` — plain value, rejected downstream
        }
        plan.exprs.push(ENode {
            kind: EKind::BorrowView { base: slot },
            vt: a.value.vt,
            span: a.value.span,
        });
        plan.exprs.len() - 1
    }

    fn plan_leaf(&mut self, plan: &mut FnPlan, f: &ResolvedFn, e: &ResolvedExpr) -> usize {
        match &e.kind {
            RExprKind::Binary { .. } | RExprKind::Unary { .. } => {
                unreachable!("binary/unary handled by plan_expr walk")
            }
            // PLAN-936（T-04）：未服务 CT 需求/meta 查询在 typecheck 走查处
            // 受控拒（source.cte.unserved），绝不进入发射。
            RExprKind::HashExpr { .. } | RExprKind::MetaQuery { .. } => {
                unreachable!("unserved CT demands are rejected by the typecheck walk")
            }
            // PLAN-117（U05 029 真语料）：if 表达式在叶位——递归规划各支
            //（条件/then/链/末 else），发射三目 if 节点。
            RExprKind::If {
                cond,
                then,
                else_chain,
                els,
            } => {
                let cond_i = self.plan_expr(plan, f, cond);
                let then_i = self.plan_expr(plan, f, then);
                let chain_its: Vec<(usize, usize)> = else_chain
                    .iter()
                    .map(|(c, t)| (self.plan_expr(plan, f, c), self.plan_expr(plan, f, t)))
                    .collect();
                let els_i = els.as_ref().map(|e| self.plan_expr(plan, f, e));
                plan.exprs.push(ENode {
                    kind: EKind::IfExpr {
                        cond: cond_i,
                        then: then_i,
                        else_chain: chain_its,
                        els: els_i,
                    },
                    vt: e.vt.clone(),
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::IntLit(v) => {
                plan.exprs.push(ENode {
                    kind: EKind::Const(*v),
                    vt: VT::I32,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            // PLAN-961: the typed numeric literal plans as a bit-exact
            // typed const.
            RExprKind::TypedLit { vt, bits } => {
                plan.exprs.push(ENode {
                    kind: EKind::TypedConst {
                        vt: *vt,
                        bits: *bits,
                    },
                    vt: *vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            // PLAN-939 S06: the named callback TARGET — planned as a leaf;
            // only the foreign call's marshaling consumes it (backends
            // emit the static trampoline; it is never a runtime value).
            RExprKind::CallbackRef { fn_index } => {
                plan.exprs.push(ENode {
                    kind: EKind::CallbackRef(*fn_index),
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CreateClosure { callee, captures } => {
                plan.exprs.push(ENode {
                    kind: EKind::CreateClosure {
                        callee_fn: callee.clone(),
                        captures: captures
                            .iter()
                            .map(|(local, mode)| (local.0, *mode))
                            .collect(),
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::BoolLit(v) => {
                // true = 0 < 1, false = 0 < 0 — a fresh subgraph per
                // occurrence, spans pointing at the literal token.
                plan.exprs.push(ENode {
                    kind: EKind::Const(0),
                    vt: VT::I32,
                    span: e.span,
                });
                let z = plan.exprs.len() - 1;
                plan.exprs.push(ENode {
                    kind: EKind::Const(i32::from(*v)),
                    vt: VT::I32,
                    span: e.span,
                });
                let o = plan.exprs.len() - 1;
                plan.exprs.push(ENode {
                    kind: EKind::Bin(BinOp::Lt, z, o),
                    vt: VT::Bool,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ReadLocal(l) => {
                plan.exprs.push(ENode {
                    kind: EKind::Read(l.0),
                    vt: f.locals[l.0].vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            // PLAN-862: the unit value (a Unit body's synthesized return
            // operand). Payload-free: one node, type `unit`.
            RExprKind::Unit => {
                plan.exprs.push(ENode {
                    kind: EKind::Unit,
                    vt: VT::Unit,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::StrLit(v) => {
                plan.has_text_ops = true;
                plan.exprs.push(ENode {
                    kind: EKind::StrLit(v.clone()),
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CharLit(v) => {
                plan.has_text_ops = true;
                plan.exprs.push(ENode {
                    kind: EKind::CharLit(*v),
                    vt: VT::Char,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::Method { .. } => {
                unreachable!("method nodes are planned by the iterative TextOut walk")
            }
            // RExprKind::Move planning lives with the other combination
            // kinds further down in this match (PLAN-782: on the text
            // surface the wrapper is still unwrapped by the call arms and
            // never reaches the plan; on the combination surface it is a
            // first-class value).
            RExprKind::TypeWord(_) => {
                // consumed by the Text planning arm; a stray marker was
                // rejected by the typecheck walk
                unreachable!("type-word markers are never planned as values")
            }
            RExprKind::CallFn { fn_index, args } => {
                let callee = self.program.fns.get(*fn_index);
                    let foreign_sig = fn_index
                    .checked_sub(self.program.fns.len())
                    .and_then(|i| self.program.foreign_by_slot(i))
                    .and_then(|d| {
                            crate::foreign_resources::source_sig_readonly_full(
                                d,
                                &self.program.records,
                                &self.program.extern_handles,
                                &self.program.function_types,
                                Some(&self.program.lists),
                                Some(&self.program.variants),
                            )
                        .ok()
                    });
                let mut eval = Vec::new();
                for (idx, a) in args.iter().enumerate() {
                    let planned = self.plan_arg(plan, f, a, idx, callee);
                    if let Some(fsig) = &foreign_sig {
                        let pos = a
                            .name
                            .as_ref()
                            .and_then(|n| {
                                n.name
                                    .strip_prefix("arg")
                                    .and_then(|i| i.parse::<usize>().ok())
                            })
                            .unwrap_or(idx);
                        if fsig.params.get(pos) == Some(&VT::Str)
                            && plan.exprs[planned].vt == VT::StrOwned
                        {
                            let span = plan.exprs[planned].span;
                            plan.has_text_ops = true;
                            plan.exprs.push(ENode {
                                kind: EKind::Text {
                                    method: super::resolve::BuiltinMethod::To,
                                    recv: planned,
                                    args: Vec::new(),
                                    to: Some(VT::Str),
                                },
                                vt: VT::Str,
                                span,
                            });
                            eval.push(plan.exprs.len() - 1);
                            continue;
                        }
                        if fsig.consume_params.get(pos) == Some(&true)
                            && !matches!(plan.exprs[planned].kind, EKind::Move { .. })
                            && matches!(plan.exprs[planned].kind, EKind::Read(_))
                        {
                            let span = plan.exprs[planned].span;
                            let arg_vt = plan.exprs[planned].vt;
                            plan.exprs.push(ENode {
                                kind: EKind::Move { inner: planned },
                                vt: arg_vt,
                                span,
                            });
                            eval.push(plan.exprs.len() - 1);
                            continue;
                        }
                    }
                    eval.push(planned);
                }
                let mut bindings = Vec::new();
                let mut moved = Vec::new();
                if let Some(callee) = self.program.fns.get(*fn_index) {
                    for (idx, a) in args.iter().enumerate() {
                        if let Some(pos) = param_position(idx, a, callee) {
                            bindings.push((pos as u32, idx as u32));
                            moved.push(a.moved);
                        }
                    }
                } else if let Some(declaration) = fn_index
                    .checked_sub(self.program.fns.len())
                    .and_then(|i| self.program.foreign_by_slot(i))
                {
                    for (idx, a) in args.iter().enumerate() {
                        let pos = a
                            .name
                            .as_ref()
                            .and_then(|n| {
                                n.name
                                    .strip_prefix("arg")
                                    .and_then(|i| i.parse::<usize>().ok())
                            })
                            .unwrap_or(idx);
                        if pos < declaration.arity() {
                            bindings.push((pos as u32, idx as u32));
                            moved.push(false);
                        }
                    }
                }
                plan.exprs.push(ENode {
                    kind: EKind::Call {
                        callee_fn: Some(*fn_index),
                        callee_intrinsic: None,
                        eval,
                        bindings,
                        moved,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CallClosure { .. } => {
                unreachable!("closure calls are planned by the iterative closure-call walk")
            }
            RExprKind::TupleLit { elems } => {
                // PLAN-962 (L-15): positional construction; eval order =
                // source order; bindings are positional (i -> i).
                let mut eval = Vec::new();
                for el in elems {
                    eval.push(self.plan_expr(plan, f, el));
                }
                // resolve guarantees the literal's VT is the interned
                // shape; a non-tuple VT here is an internal contract break
                // surfaced as a named diagnostic.
                let VT::Tuple(ti) = e.vt else {
                    plan.exprs.push(ENode {
                        kind: EKind::Const(0),
                        vt: VT::I32,
                        span: e.span,
                    });
                    return plan.exprs.len() - 1;
                };
                plan.exprs.push(ENode {
                    kind: EKind::TupleCtor { tuple: ti, eval },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::TupleGet { base, index } => {
                // PLAN-962 (L-15): positional read — the anonymous record's
                // field ids ARE the positions (fields "0".."n-1").
                let b = self.plan_expr(plan, f, base);
                plan.exprs.push(ENode {
                    kind: EKind::FieldGet {
                        base: b,
                        path: vec![*index as u32],
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CtorPos { rec, args } => {
                // positional: eval order = source order; binding i -> i
                let mut eval = Vec::new();
                for a in args {
                    eval.push(self.plan_expr(plan, f, &a.value));
                }
                let bindings = (0..eval.len() as u32)
                    .map(|i| (i, i))
                    .collect::<Vec<(u32, u32)>>();
                plan.exprs.push(ENode {
                    kind: EKind::RecordCtor {
                        rec: *rec,
                        eval,
                        bindings,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CtorNamed { rec, fields } => {
                // named: eval order = WRITTEN order; bindings map each
                // declaration field to its argument (never re-sorted by
                // field order; PLAN-771 §5.2)
                let mut eval = Vec::new();
                for (_, v) in fields {
                    eval.push(self.plan_expr(plan, f, v));
                }
                let mut bindings = Vec::new();
                for (ai, (name, _)) in fields.iter().enumerate() {
                    if let Some(fi) = self.program.records[*rec]
                        .fields
                        .iter()
                        .position(|fl| fl.name == *name)
                    {
                        bindings.push((fi as u32, ai as u32));
                    }
                }
                bindings.sort_by_key(|(fi, _)| *fi);
                plan.exprs.push(ENode {
                    kind: EKind::RecordCtor {
                        rec: *rec,
                        eval,
                        bindings,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::FieldGet { base, path } => {
                // flatten chained single-segment FieldGets into one path
                let mut segs: Vec<u32> = path.iter().map(|(_, fi)| *fi as u32).collect();
                let mut cur = base;
                loop {
                    let next = match &cur.kind {
                        RExprKind::FieldGet {
                            base: inner,
                            path: ip,
                        } => {
                            let mut more: Vec<u32> = ip.iter().map(|(_, fi)| *fi as u32).collect();
                            more.extend(segs);
                            segs = more;
                            inner
                        }
                        _ => break,
                    };
                    cur = next;
                }
                let base_slot = self.plan_expr(plan, f, cur);
                plan.exprs.push(ENode {
                    kind: EKind::FieldGet {
                        base: base_slot,
                        path: segs,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::OwnedClone { operand } => {
                let operand = self.plan_expr(plan, f, operand);
                plan.exprs.push(ENode {
                    kind: EKind::OwnedClone { operand },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::RecordClone { base } => {
                let VT::Rec(ri) = e.vt else {
                    // unreachable: resolve dispatch types clones as records
                    panic!("record clone planned with non-record type");
                };
                let bs = self.plan_expr(plan, f, base.as_ref());
                plan.has_text_ops = true; // clone lowers runtime calls for Str fields
                plan.exprs.push(ENode {
                    kind: EKind::RecordClone { rec: ri, base: bs },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::Move { inner } => {
                // combination profile: the wrapper survives as the value
                // (let/assign/return positions and — via resolve keeping
                // the wrapper — call argument values).
                let is = self.plan_expr(plan, f, inner.as_ref());
                plan.exprs.push(ENode {
                    kind: EKind::Move { inner: is },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            // -- PLAN-864 collections surface: leaf planning with child
            // recursion through the driver, mirroring the RecordClone arm.
            RExprKind::ListNew { list } => {
                plan.exprs.push(ENode {
                    kind: EKind::ListNew { list: *list },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ArrayNew { array, elems } => {
                let es: Vec<usize> = elems.iter().map(|el| self.plan_expr(plan, f, el)).collect();
                plan.exprs.push(ENode {
                    kind: EKind::ArrayNew {
                        array: *array,
                        elems: es,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ListLen { list } | RExprKind::ListClear { list } => {
                let l = self.plan_expr(plan, f, list);
                let kind = match &e.kind {
                    RExprKind::ListLen { .. } => EKind::ListLen { list: l },
                    _ => EKind::ListClear { list: l },
                };
                plan.exprs.push(ENode {
                    kind,
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ListSameRef { lhs, rhs } => {
                let l = self.plan_expr(plan, f, lhs);
                let r = self.plan_expr(plan, f, rhs);
                plan.exprs.push(ENode {
                    kind: EKind::ListSameRef { lhs: l, rhs: r },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ListPush { list, value } => {
                let l = self.plan_expr(plan, f, list);
                let v = self.plan_expr(plan, f, value);
                plan.exprs.push(ENode {
                    kind: EKind::ListPush { list: l, value: v },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ListGet { list, index } | RExprKind::ListRemove { list, index } => {
                let l = self.plan_expr(plan, f, list);
                let i = self.plan_expr(plan, f, index);
                let kind = match &e.kind {
                    RExprKind::ListGet { .. } => EKind::ListGet { list: l, index: i },
                    _ => EKind::ListRemove { list: l, index: i },
                };
                plan.exprs.push(ENode {
                    kind,
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ListInsert { list, index, value }
            | RExprKind::ListSet { list, index, value } => {
                let l = self.plan_expr(plan, f, list);
                let i = self.plan_expr(plan, f, index);
                let v = self.plan_expr(plan, f, value);
                let kind = match &e.kind {
                    RExprKind::ListInsert { .. } => EKind::ListInsert {
                        list: l,
                        index: i,
                        value: v,
                    },
                    _ => EKind::ListSet {
                        list: l,
                        index: i,
                        value: v,
                    },
                };
                plan.exprs.push(ENode {
                    kind,
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ListFieldGet { list, index, path }
            | RExprKind::ElemView { list, index, path } => {
                // PLAN-864: the HIR shape is `field_get` over a `list_get`
                // (the lowering fuses the pair into LIST_FIELD_GET or the
                // remove/view/read/reinsert sequence); a whole-element
                // view renders as the bare list_get whose terminal type
                // is Str. HIR verify owns the view-escape rules.
                let l = self.plan_expr(plan, f, list);
                let i = self.plan_expr(plan, f, index);
                let elem_vt = match list.vt {
                    VT::List(li) => self.program.lists.get(li).copied().unwrap_or(e.vt),
                    _ => e.vt,
                };
                plan.exprs.push(ENode {
                    kind: EKind::ListGet { list: l, index: i },
                    vt: elem_vt,
                    span: e.span,
                });
                let get_id = plan.exprs.len() - 1;
                if path.is_empty() {
                    return get_id;
                }
                let segs: Vec<u32> = path.iter().map(|(_, fi)| *fi as u32).collect();
                plan.exprs.push(ENode {
                    kind: EKind::FieldGet {
                        base: get_id,
                        path: segs,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            // -- PLAN-964 object/nil/FStr surface: leaf planning with child
            // recursion through the driver, mirroring the List arms.
            RExprKind::ObjectCtor { keys, args } => {
                let mut eval = Vec::with_capacity(args.len());
                for a in args {
                    eval.push(self.plan_expr(plan, f, a));
                }
                plan.exprs.push(ENode {
                    kind: EKind::ObjectCtor {
                        keys: keys.clone(),
                        eval,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ObjectGet { base, key } => {
                let b = self.plan_expr(plan, f, base);
                let k = self.plan_expr(plan, f, key);
                plan.exprs.push(ENode {
                    kind: EKind::ObjectGet { base: b, key: k },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::ObjectSet { base, key, value } => {
                let b = self.plan_expr(plan, f, base);
                let k = self.plan_expr(plan, f, key);
                let v = self.plan_expr(plan, f, value);
                plan.exprs.push(ENode {
                    kind: EKind::ObjectSet {
                        base: b,
                        key: k,
                        value: v,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::NilLit => {
                plan.exprs.push(ENode {
                    kind: EKind::NilLit,
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::DynCast { operand, test_nil } => {
                let operand = self.plan_expr(plan, f, operand);
                plan.exprs.push(ENode {
                    kind: EKind::DynCast {
                        operand,
                        test_nil: *test_nil,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::TextDisplay { operand } => {
                let o = self.plan_expr(plan, f, operand);
                plan.exprs.push(ENode {
                    kind: EKind::TextDisplay { operand: o },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::FStr { parts } => {
                let mut planned = Vec::with_capacity(parts.len());
                for p in parts {
                    // Text parts are already StrLit expression nodes
                    // (directly referenced); Expr parts are TextDisplay
                    // nodes — both planned through the same driver.
                    let (FStrPart::Text(e) | FStrPart::Expr(e)) = p;
                    planned.push(self.plan_expr(plan, f, e));
                }
                plan.exprs.push(ENode {
                    kind: EKind::FStrChain { parts: planned },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::VariantCtor {
                variant,
                disc,
                payload,
            } => {
                let pl = payload.as_ref().map(|p| self.plan_expr(plan, f, p));
                plan.exprs.push(ENode {
                    kind: EKind::VariantCtor {
                        variant: *variant,
                        disc: *disc,
                        payload: pl,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::VariantGuardTest {
                local,
                variant,
                disc,
            }
            | RExprKind::VariantProject {
                local,
                variant,
                disc,
            } => {
                let r = plan.exprs.len();
                plan.exprs.push(ENode {
                    kind: EKind::Read(local.0),
                    vt: f.locals[local.0].vt,
                    span: e.span,
                });
                let kind = match &e.kind {
                    RExprKind::VariantGuardTest { .. } => EKind::VariantGuardTest {
                        root: r,
                        variant: *variant,
                        disc: *disc,
                    },
                    _ => EKind::VariantProject {
                        root: r,
                        variant: *variant,
                        disc: *disc,
                    },
                };
                plan.exprs.push(ENode {
                    kind,
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CtorUnknown { name, .. } => {
                let _ = name;
                unreachable!("resolver: CtorUnknown never escapes resolution")
            }
            RExprKind::MethodCall {
                fn_index,
                recv,
                args,
            } => {
                let callee = self.program.fns.get(*fn_index);
                let mut eval = Vec::new();
                let mut bindings = Vec::new();
                // moved flags stay PARALLEL TO `bindings` (one flag per
                // emitted binding; the receiver binding is never a move)
                let mut moved: Vec<bool> = Vec::new();
                if let Some(r) = recv {
                    // instance: the receiver is evaluated EXACTLY ONCE,
                    // first, as a view borrow (param 0). PLAN-1083: a
                    // VARIANT receiver passes by value — composites are
                    // never view-borrowed on this surface (verify 864).
                    let rs = self.plan_expr(plan, f, r);
                    if matches!(r.vt, VT::Variant(_))
                        || matches!(r.kind, RExprKind::BorrowMut { .. })
                    {
                        eval.push(rs);
                    } else {
                        plan.exprs.push(ENode {
                            kind: EKind::BorrowView { base: rs },
                            vt: r.vt,
                            span: r.span,
                        });
                        eval.push(plan.exprs.len() - 1);
                    }
                    bindings.push((0u32, 0u32));
                    moved.push(false);
                }
                let recv_shift = if recv.is_some() { 1usize } else { 0 };
                for (idx, a) in args.iter().enumerate() {
                    eval.push(self.plan_arg(plan, f, a, idx, callee));
                }
                if let Some(c) = callee {
                    for (idx, a) in args.iter().enumerate() {
                        if let Some(pos) = param_position(idx, a, c) {
                            // PLAN-881: POSITIONAL arguments index the
                            // WRITTEN params (`param_position` returns the
                            // source index) and need the receiver shift;
                            // NAMED arguments look the receiver-INCLUSIVE
                            // param-name table up (a view method's names
                            // lead with `self`), so the shift is already
                            // in the position — applying it twice bound
                            // one-past-the-end params.
                            let param = match &a.name {
                                None => pos + recv_shift,
                                Some(_) => pos,
                            };
                            bindings.push((param as u32, (idx + recv_shift) as u32));
                            moved.push(a.moved);
                        }
                    }
                }
                plan.exprs.push(ENode {
                    kind: EKind::Call {
                        callee_fn: Some(*fn_index),
                        callee_intrinsic: None,
                        eval,
                        bindings,
                        moved,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::BorrowMut { local } => {
                plan.exprs.push(ENode {
                    kind: EKind::BorrowMut { local: local.0 },
                    vt: f.locals[local.0].vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CallGlobalGet { global, take } => {
                let prefix = if *take {
                    super::packages::GLOBAL_TAKE_PREFIX
                } else {
                    super::packages::GLOBAL_GET_PREFIX
                };
                let accessor = format!("{prefix}{global}");
                self.global_first_use
                    .entry(accessor.clone())
                    .or_insert((false, e.vt, e.span));
                plan.exprs.push(ENode {
                    kind: EKind::GlobalGet(accessor),
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CallGlobalSet {
                global,
                value,
                declared,
            } => {
                let mut v = self.plan_expr(plan, f, value);
                // PLAN-981：模块常量写回的合成 setter 把一个 **record** 值当参数
                // 传递，而 verify 要求记录实参以借用包装到达（`plan_arg` 只对已解析
                // fn 做这件事，setter 是合成的 intrinsic，不走那条路）。AGE 的
                // `let x = material2d.color(...)` 因此报 "record param requires a
                // borrow"。这里补上与 plan_arg 同一纪律的 view 包装：记录值走借用，
                // 标量仍按值（标量没有借用语义）。
                if matches!(value.vt, VT::Rec(_)) {
                    let span = plan.exprs[v].span;
                    plan.exprs.push(ENode {
                        kind: EKind::BorrowView { base: v },
                        vt: value.vt,
                        span,
                    });
                    v = plan.exprs.len() - 1;
                }
                // The global's declared type, never the assigned value's: an
                // empty `[]` literal is `List<dyn>` and would degrade a
                // `List<Todo>` cell to `List<dyn>` (D-1167-08).
                self.global_first_use
                    .entry(format!("module.global.set:{global}"))
                    .or_insert((true, *declared, e.span));
                plan.exprs.push(ENode {
                    kind: EKind::GlobalSet(global.clone(), v),
                    vt: VT::I32,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
            RExprKind::CallIntrinsic { symbol, args } => {
                let mut eval: Vec<usize> = Vec::new();
                for arg in args {
                    let mut i = self.plan_expr(plan, f, arg);
                    // PLAN-981（IF-981-GFX-AV-SEAM）：record 实参（`frame2d.at`
                    // 的 Image2D 端口）按与 plan_arg/CallGlobalSet 同一纪律以
                    // 借用包装到达——verify 要求记录参数走 view；标量按值。
                    if matches!(arg.vt, VT::Rec(_)) {
                        let span = plan.exprs[i].span;
                        plan.exprs.push(ENode {
                            kind: EKind::BorrowView { base: i },
                            vt: arg.vt,
                            span,
                        });
                        i = plan.exprs.len() - 1;
                    }
                    if arg.vt == VT::StrOwned {
                        plan.exprs.push(ENode {
                            kind: EKind::Text {
                                method: super::resolve::BuiltinMethod::To,
                                recv: i,
                                args: Vec::new(),
                                to: Some(VT::Str),
                            },
                            vt: VT::Str,
                            span: arg.span,
                        });
                        i = plan.exprs.len() - 1;
                    }
                    eval.push(i);
                }
                let bindings = (0..eval.len()).map(|i| (i as u32, i as u32)).collect();
                let moved = vec![false; eval.len()];
                self.intrinsic_first_use.entry(symbol).or_insert(e.span);
                plan.exprs.push(ENode {
                    kind: EKind::Call {
                        callee_fn: None,
                        callee_intrinsic: Some(symbol),
                        eval,
                        bindings,
                        moved,
                    },
                    vt: e.vt,
                    span: e.span,
                });
                plan.exprs.len() - 1
            }
        }
    }
}
/// How a statement's execution leaves its block, mirroring the verifier's
/// conservative Flow semantics (used only to decide where dead code starts
/// so the verifier can anchor its rejection at the illegal trailing
/// statement; the verifier itself stays the authority).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Term {
    /// Control falls through to the next statement.
    No,
    /// All paths leave via `return`.
    Ret,
    /// All paths leave via a valid `break`/`continue` (or a stray one —
    /// still Diverged for the verifier's flow lattice).
    Div,
    /// A stray `break`/`continue` with no enclosing loop: a terminator for
    /// the walk, but trailing statements must stay in the SAME block so the
    /// dataflow walk still runs and owns the loop-target-scope rejection.
    Stray,
}

#[derive(Default)]
struct BlockTerms {
    flows: BTreeMap<usize, Option<Term>>,
    // A conditional break can bypass a later return in the same loop.
    // Track its resolved target, not the innermost block containing it.
    breaks: BTreeSet<usize>,
}

fn stmt_term_memo(s: &RStmt, terms: &BlockTerms) -> Term {
    let flow_of = |b: &RBlock| -> Option<Term> {
        terms
            .flows
            .get(&(b as *const RBlock as usize))
            .copied()
            .unwrap_or(None)
    };
    match s {
        RStmt::Return { .. } | RStmt::Fail { .. } => Term::Ret,
        // PLAN-862: reachable only in the gated-off entry-unit emitter.
        RStmt::ExprStmt { .. } => Term::No,
        RStmt::Break { target, .. } | RStmt::Continue { target, .. } => match target {
            Some(_) => Term::Div,
            None => Term::Stray,
        },
        RStmt::If { then, els, .. } => match els {
            // (Returned, Returned) -> Returned; (Diverged, Diverged) ->
            // Diverged; anything mixed (or no else) continues conservatively,
            // exactly like verify's flow lattice. A Stray arm NEVER counts
            // as a valid terminator for the combination (R2-QA-03): folding
            // (Stray, Stray) into Diverged split trailing statements into
            // disconnected dead blocks, verify's structure gate failed
            // first and skipped the dataflow walk — hiding the real
            // loop-target-scope errors (D10). Stray arms keep trailing
            // statements in the same block so the walk runs and owns the
            // rejection; the pure (Div, Div) case (D08) still splits.
            Some(e) => {
                let (a, b) = (flow_of(then), flow_of(e));
                if a == Some(Term::Stray) || b == Some(Term::Stray) {
                    Term::Stray
                } else {
                    match (a, b) {
                        (Some(Term::Ret), Some(Term::Ret)) => Term::Ret,
                        (Some(Term::Div), Some(Term::Div)) => Term::Div,
                        _ => Term::No,
                    }
                }
            }
            None => Term::No,
        },
        RStmt::Loop {
            body, unwind, target, ..
        } => {
            if unwind.is_none() && !terms.breaks.contains(&target.0) && flow_of(body) == Some(Term::Ret) {
                Term::Ret
            } else {
                Term::No
            }
        }
        RStmt::While { .. } | RStmt::Let { .. } | RStmt::Assign { .. } | RStmt::EndView { .. } => {
            Term::No
        }
    }
}

/// A synthetic Unit return belongs only on a reachable fall-through path.
/// Use the same iterative classification as block planning, including nested
/// branches and returning loops. Never discard a user-written statement.
pub(super) fn ends_in_return(block: &RBlock) -> bool {
    match block.stmts.last() {
        Some(RStmt::Return { .. } | RStmt::Fail { .. }) => true,
        Some(last @ (RStmt::If { els: Some(_), .. } | RStmt::Loop { unwind: None, .. })) => {
            stmt_term_memo(last, &block_terms(block)) == Term::Ret
        }
        _ => false,
    }
}

#[cfg(test)]
mod unit_tail_tests {
    use super::*;

    #[test]
    fn nested_terminators_do_not_create_an_unreachable_synthetic_return() {
        let src = r#"
type Counter {
    n int
    mut fn set(x int) void {
        if x > 0 {
            if x > 1 { self.n = 3; return } else { return }
        } else { self.n = 4; return }
    }
}
fn main() int { var c = Counter { n: 1 }; c.set(3); return c.n }
"#;
        let caps = ["ac.source.language.av/v1".to_string()];
        compile_language_source(src, "main.at", &caps).expect("nested terminal arms");
    }

    #[test]
    fn explicit_dead_code_after_returning_arms_still_fails_at_the_user_statement() {
        let src = r#"
fn choose(x int) void {
    if x > 0 { return } else { return }
    let dead = 7
}
fn main() int { choose(1); return 1 }
"#;
        let caps = ["ac.source.language.av/v1".to_string()];
        let Err(errors) = compile_language_source(src, "main.at", &caps) else {
            panic!("explicit dead code must still fail");
        };
        assert!(errors.iter().any(|e| {
            e.code == "verify.block-structure" && e.span.slice(src).contains("dead")
        }), "{errors:?}");
    }
}

/// First-terminator classification of every block in the tree, keyed by
/// block address, computed bottom-up with an explicit stack (R6: unlimited
/// block nesting — the recursive per-level restatement was both a depth
/// hazard and quadratic on deep chains).
fn block_terms(root: &RBlock) -> BlockTerms {
    enum Task<'a> {
        Enter(&'a RBlock),
        Exit(&'a RBlock),
    }
    let key = |b: &RBlock| b as *const RBlock as usize;
    let mut memo = BlockTerms::default();
    let mut stack: Vec<Task> = vec![Task::Enter(root)];
    while let Some(task) = stack.pop() {
        match task {
            Task::Enter(b) => {
                if memo.flows.contains_key(&key(b)) {
                    continue;
                }
                stack.push(Task::Exit(b));
                for s in &b.stmts {
                    match s {
                        RStmt::If { then, els, .. } => {
                            stack.push(Task::Enter(then));
                            if let Some(e) = els {
                                stack.push(Task::Enter(e));
                            }
                        }
                        RStmt::Break { target: Some(id), .. } => {
                            memo.breaks.insert(id.0);
                        }
                        RStmt::While { body, .. } | RStmt::Loop { body, .. } => {
                            stack.push(Task::Enter(body));
                        }
                        _ => {}
                    }
                }
            }
            Task::Exit(b) => {
                let flow = b
                    .stmts
                    .iter()
                    .map(|s| stmt_term_memo(s, &memo))
                    .find(|t| *t != Term::No);
                memo.flows.insert(key(b), flow);
            }
        }
    }
    memo
}

fn ensure_loop(plan: &mut FnPlan, id: usize, span: Span) {
    while plan.loops.len() <= id {
        plan.loops.push(span);
    }
    plan.loops[id] = span;
}

fn stmt_span(s: &RStmt) -> Span {
    match s {
        RStmt::Let { span, .. }
        | RStmt::Assign { span, .. }
        | RStmt::Return { span, .. }
        | RStmt::EndView { span, .. }
        | RStmt::Fail { span, .. }
        | RStmt::If { span, .. }
        | RStmt::While { span, .. }
        | RStmt::Loop { span, .. }
        | RStmt::Break { span, .. }
        | RStmt::Continue { span, .. } => *span,
        // PLAN-862: the script tail's own span.
        RStmt::ExprStmt { span, .. } => *span,
    }
}

// ---------------------------------------------------------------------------
// Rendering: deterministic Atom text + fragment/entry span records
// ---------------------------------------------------------------------------

/// Entry spans recorded during rendering, aligned with the binder's table
/// order (the re-anchoring projection).
struct EmitSpans {
    types: Vec<Span>,
    defs: Vec<Span>,
    bodies: Vec<BodySpans>,
}

struct BodySpans {
    span: Span,
    locals: Vec<Span>,
    places: Vec<Span>,
    exprs: Vec<Span>,
    blocks: Vec<Span>,
}

struct Emitter<'p> {
    program: &'p ResolvedProgram,
    src_len: usize,
    profile: SourceProfile,
    plans: Vec<FnPlan>,
    intrinsic_first_use: BTreeMap<&'static str, Span>,
    /// PLAN-960: module global defs (symbol -> is_set/VT/first-use span).
    global_first_use: BTreeMap<String, (bool, VT, Span)>,
    /// Filled by [`Emitter::render`]: token-level fallback map.
    frags: Vec<(Span, Span)>,
    spans: Option<EmitSpans>,
    /// PLAN-828 D-01 single-function scope: when set, exactly this
    /// function's BODY is planned/rendered; every other function emits a
    /// BODY-LESS declaration scaffold. The types section stays the full
    /// interface directory.
    scope: Option<usize>,
    batch_scope: Option<Vec<usize>>,
}

impl<'p> Emitter<'p> {
    fn new(program: &'p ResolvedProgram, src_len: usize, profile: SourceProfile) -> Self {
        Emitter {
            global_first_use: BTreeMap::new(),
            program,
            src_len,
            profile,
            plans: Vec::new(),
            intrinsic_first_use: BTreeMap::new(),
            frags: Vec::new(),
            spans: None,
            scope: None,
            batch_scope: None,
        }
    }

    fn scoped(&self) -> bool {
        self.scope.is_some() || self.batch_scope.is_some()
    }
    fn selected(&self, index: usize) -> bool {
        self.batch_scope.as_ref().map_or_else(
            || self.scope.is_none() || self.scope == Some(index),
            |indices| indices.contains(&index),
        )
    }
    fn plan_slot(&self, index: usize) -> usize {
        if let Some(indices) = &self.batch_scope {
            indices
                .iter()
                .position(|n| *n == index)
                .expect("selected body")
        } else if self.scope.is_some() {
            0
        } else {
            index
        }
    }

    fn plan_module(&mut self) {
        // PLAN-912 §5.4 whole-axis observation: planning every body is a
        // module-axis attempt (the warm closures path must never reach here).
        crate::body_work::record_whole(crate::body_work::Stage::WholePlan);
        for f in &self.program.fns {
            let mut ctx = PlanCtx {
                program: self.program,
                intrinsic_first_use: &mut self.intrinsic_first_use,
                global_first_use: &mut self.global_first_use,
            };
            let plan = ctx.plan_fn(f);
            self.plans.push(plan);
        }
    }

    /// PLAN-828 D-01: plan the ONE real changed body plus SIGNATURE
    /// SCAFFOLDS (empty-body stubs) for every other function —
    /// cross-function references in the document bind against the
    /// scaffolds (the interface-directory traversal §5.6 allows), and no
    /// unchanged body is walked.
    /// PLAN-828 D-01: plan exactly ONE function's body (the changed
    /// one); every other function never enters planning at all.
    fn plan_indexed(&mut self, idx: usize) {
        let mut ctx = PlanCtx {
            program: self.program,
            intrinsic_first_use: &mut self.intrinsic_first_use,
            global_first_use: &mut self.global_first_use,
        };
        let plan = ctx.plan_fn(&self.program.fns[idx]);
        self.plans.push(plan);
    }

    fn ty_name(&self, vt: VT) -> String {
        ty_name(
            vt,
            &self.program.records,
            &self.program.lists,
            &self.program.variants,
            &self.program.objects,
            &self.program.extern_handles,
        )
    }

    /// PLAN-862: a TypeUse reference as emitted text. Named types are the
    /// quoted table ids (`"t_i32"`), the text builtins are barewords
    /// (`str`/`Str`/`char`) and the unit result is the bareword `unit`
    /// (there is no `t_unit` table entry: Unit is a builtin word).
    fn ty_use_ref(&self, vt: VT) -> String {
        match vt {
            VT::Unit => "unit".to_string(),
            // PLAN-1134（T-02）/ PLAN-1226（T-02）：AGE 两面的 `~T` 是**文档类型**——
            // 调用点必须 `.await`，而函数体与发射值仍是 payload。普通 Auto 语言的
            // `~T` 函数（即使模块内没有 `task` 声明）仍发射 scheduler future 句柄
            // `t_i32`，仅当 `self.program.age_future` 为真时才拆成 payload。
            VT::Deferred(i) if self.program.age_future => {
                let result = self.program.function_types[i].result;
                if result == VT::Unit {
                    "unit".to_string()
                } else {
                    format!("\"{}\"", self.ty_name(result))
                }
            }
            other => format!("\"{}\"", self.ty_name(other)),
        }
    }

    fn esc(s: &str) -> String {
        let mut out = String::new();
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                _ => out.push(c),
            }
        }
        out
    }

    fn render(&mut self, module_path: &str) -> String {
        let program_span = Span {
            start: 0,
            end: self.src_len,
        };
        let mut t = String::new();
        let mut frags = Vec::new();
        let mut spans = EmitSpans {
            types: Vec::new(),
            defs: Vec::new(),
            bodies: Vec::new(),
        };

        macro_rules! frag {
            ($text:expr, $src:expr) => {{
                let start = t.len();
                t.push_str($text);
                frags.push((
                    Span {
                        start,
                        end: t.len(),
                    },
                    $src,
                ));
            }};
        }
        macro_rules! nl {
            ($indent:expr) => {{
                t.push('\n');
                for _ in 0..$indent {
                    t.push(' ');
                }
            }};
        }

        let use_intrinsics: Vec<&'static str> = self.intrinsic_first_use.keys().copied().collect();

        // The generated document carries the profile's HIR identity triple;
        // the binder stamps the matching domain and the domain-gated verify
        // entry owns the rest (PLAN-767 §5.1).
        let (schema, profile_word) = match self.profile.hir_domain() {
            crate::hir::HirDomain::Core => ("auto.hir.core.draft", "core-i32-draft"),
            crate::hir::HirDomain::Scalar => ("auto.hir.scalar.draft", "scalar-i32-draft"),
            crate::hir::HirDomain::Text => ("auto.hir.text.draft", "text-i32-draft"),
            crate::hir::HirDomain::Record => ("auto.hir.record.draft", "record-i32-draft"),
            crate::hir::HirDomain::TextRecord => {
                ("auto.hir.text-record.draft", "text-record-i32-draft")
            }
            // PLAN-862: the entry-unit emitter is gated off before render.
            crate::hir::HirDomain::EntryUnit => ("auto.hir.entry-unit.draft", "entry-unit-draft"),
            crate::hir::HirDomain::HostConsole => {
                ("auto.hir.host-console.draft", "host-console-draft")
            }
            // PLAN-864: the collections emitter renders the collections
            // identity triple (List/Variant types + collection expressions).
            crate::hir::HirDomain::Collections => {
                ("auto.hir.collections.draft", "collections-draft")
            }
            crate::hir::HirDomain::Closures => ("auto.hir.closures.draft", "source-closures-draft"),
        };
        // PLAN-961: the numeric profile renders its own identity triple
        // (its Atom text binds against the numeric descriptor).
        // PLAN-972 (T-02): the aggregates profile renders its own identity
        // triple (numeric superset + text expression surface descriptor).
        // PLAN-1080: the ordinary Auto language face renders its own triple
        // (closures vocabulary + record methods descriptor).
        let (schema, profile_word) = if self.profile.is_auto_language() {
            ("auto.hir.auto-language.draft", "auto-language-draft")
        } else if self.profile.is_aggregates() {
            ("auto.hir.aggregates.draft", "source-aggregates-draft")
        } else if self.profile.is_numeric() {
            ("auto.hir.numeric.draft", "source-numeric-draft")
        } else {
            (schema, profile_word)
        };
        frag!(
            &format!(
                "hir(schema: \"{}\", revision: 1u32, profile: \"{}\")",
                schema, profile_word
            ),
            program_span
        );
        t.push(' ');
        frag!("{", program_span);
        nl!(4);

        let mut requires: Vec<&str> = Vec::new();
        if !self.program.foreign.is_empty() {
            requires.push(ace_foreign_contract::manual::SOURCE_CAP);
            for declaration in &self.program.foreign {
                for capability in &declaration.capabilities {
                    if !requires.contains(&capability.as_str()) {
                        requires.push(capability);
                    }
                }
            }
        }
        for sym in &use_intrinsics {
            let cap = super::console::signature(sym)
                .map(|(_, cap)| cap)
                .or_else(|| super::platform_io::signature(sym).map(|(_, _, cap)| cap))
                // PLAN-982：配置文档原语自带 `config.document/1` 能力键。
                .or_else(|| super::config_ops::capability_of(sym))
                // PLAN-108（T-03b M1）：组件面 Http 原语自带 `http.client/1` 能力键。
                .or_else(|| super::http_ops::capability_of(sym))
                // PLAN-117（B-05 S1b）：json 值原语自带 `json.value/1` 能力键。
                .or_else(|| super::json_ops::capability_of(sym))
                .or_else(|| (*sym == super::age_package::WIDGET_UUID_SYMBOL)
                    .then_some(super::age_package::WIDGET_UUID_CAPABILITY))
                .or_else(|| (*sym == super::age_package::MATH_ROUND_SYMBOL)
                    .then_some(super::age_package::MATH_VALUE_CAPABILITY))
                .or_else(|| super::widget_host_ops::capability_of(sym))
                // PLAN-1150：Shell 宿主内建自带 `shell.host/1` 能力键。
                .or_else(|| super::shell_ops::capability_of(sym))
                // PLAN-981：AGE 资源服务自带能力键。
                .or_else(|| super::age_resources::by_symbol(sym).map(|op| op.capability))
                .unwrap_or(TRACE_CAPABILITY);
            if !requires.contains(&cap) {
                requires.push(cap);
            }
            // PLAN-117（round-25 ⑤）：`Http.get_json` 组件面结果是 json 值
            //（Dyn）——其消费面（成员读/`??`/判空）按 `json.value/1` 门控，
            // 与 `http.client/1` 同授（029 真源 Init 形）。
            if super::http_ops::is_get_json_symbol(sym)
                && !requires.contains(&super::json_ops::JSON_CAPABILITY)
            {
                requires.push(super::json_ops::JSON_CAPABILITY);
            }
        }
        if self.profile.is_text() && self.plans.iter().any(|p| p.has_text_ops) {
            requires.push(RUNTIME_TEXT_CAPABILITY);
        }
        // PLAN-962: the aggregates profile stamps its admission capability
        // on every document — the MIR verifier keys the widened composite
        // element domain on it (frozen profiles stay strict).
        if self.profile.is_aggregates() {
            requires.push(super::AGGREGATES_ADMISSION_CAP);
        }
        if !requires.is_empty() {
            let req_span = if use_intrinsics.is_empty() {
                program_span
            } else {
                self.intrinsic_first_use[use_intrinsics[0]]
            };
            let items: Vec<String> = requires.iter().map(|r| format!("\"{}\"", r)).collect();
            frag!(&format!("requires: [{}]", items.join(", ")), req_span);
            nl!(4);
        }

        frag!("module m_src", program_span);
        t.push(' ');
        frag!("{", program_span);
        nl!(8);
        frag!(
            &format!("path: \"{}\"", Self::esc(module_path)),
            program_span
        );
        nl!(8);

        // -- types ----------------------------------------------------------
        // PLAN-981（D-981-AGE-F32-SURFACE）：text-record 面按**实际使用**补
        // `t_f32`（组件场景的 f32 状态与积分）。无 f32 的程序逐字节不变，既有
        // Atom 文本/身份不受扰动；age-package 面另行无条件声明（资源分量）。
        let uses_f32 = (self.profile == super::SourceProfile::TextRecord
            || self.profile.is_collections())
            && (self
                .plans
                .iter()
                .any(|p| p.exprs.iter().any(|e| e.vt == VT::F32))
                || self.program.fns.iter().any(|f| {
                    f.result == VT::F32
                        || f.params.iter().any(|v| *v == VT::F32)
                        || f.locals.iter().any(|l| l.vt == VT::F32)
                }));
        frag!("types", program_span);
        t.push(' ');
        frag!("{", program_span);
        nl!(12);
        frag!("type t_i32 i32 {}", program_span);
        spans.types.push(program_span);
        nl!(12);
        frag!("type t_bool bool {}", program_span);
        spans.types.push(program_span);
        nl!(12);
        // PLAN-961: the numeric profile declares its builtin type entries
        // (the ty_name refs resolve here; unused rows ride like t_i32).
        // PLAN-981（IF-981-ORIGINAL）：AGE 作者面同样需要 f32（`material2d.color`
        // 的分量、`position: (0.0, 0.0)`），故与 numeric 面共用这张类型表。
        let has_wide_foreign = self
            .program
            .foreign
            .iter()
            .any(|d| d.resource().is_some_and(|r| r.wide_scalars));
        if self.profile.is_numeric() {
            for (name, kind) in [
                ("t_i8", "i8"),
                ("t_u8", "u8"),
                ("t_u32", "u32"),
                ("t_i64", "i64"),
                ("t_u64", "u64"),
                ("t_f32", "f32"),
                ("t_f64", "f64"),
            ] {
                frag!(&format!("type {} {} {{}}", name, kind), program_span);
                spans.types.push(program_span);
                nl!(12);
            }
        } else if self.profile == SourceProfile::AgePackage {
            // PLAN-981：AGE 作者面只用 f32（资源分量/坐标），故只补这一行；
            // 其余数字 case 不进本面（text-record 描述符不认它们）。
            frag!("type t_f32 f32 {}", program_span);
            spans.types.push(program_span);
            nl!(12);
        } else if uses_f32 {
            frag!("type t_f32 f32 {}", program_span);
            spans.types.push(program_span);
            nl!(12);
        }
        // PLAN-131 T-18：`double`/`f64` 状态字段需要 `t_f64` 行；只在程序真的
        // 用到 f64 时补，无 f64 的程序逐字节不变（同 uses_f32 的纪律）。
        let uses_f64 = self
            .plans
            .iter()
            .any(|p| p.exprs.iter().any(|e| e.vt == VT::F64))
            || self.program.fns.iter().any(|f| {
                f.result == VT::F64
                    || f.params.iter().any(|v| *v == VT::F64)
                    || f.locals.iter().any(|l| l.vt == VT::F64)
            });
        if uses_f64 && !self.profile.is_numeric() {
            frag!("type t_f64 f64 {}", program_span);
            spans.types.push(program_span);
            nl!(12);
        }
        if has_wide_foreign && !self.profile.is_numeric() {
            for (name, kind) in [("t_u32", "u32"), ("t_i64", "i64"), ("t_u64", "u64")] {
                frag!(&format!("type {} {} {{}}", name, kind), program_span);
                spans.types.push(program_span);
                nl!(12);
            }
            if !uses_f32 && self.profile != SourceProfile::AgePackage {
                frag!("type t_f32 f32 {}", program_span);
                spans.types.push(program_span);
                nl!(12);
            }
            if !uses_f64 {
                frag!("type t_f64 f64 {}", program_span);
                spans.types.push(program_span);
                nl!(12);
            }
            if !self.profile.is_text()
                && !(self.profile.is_collections() || self.profile.is_aggregates())
            {
                frag!("type t_char char {}", program_span);
                spans.types.push(program_span);
                nl!(12);
            }
        }
        if self.profile.is_text() {
            frag!("type t_str str {}", program_span);
            spans.types.push(program_span);
            nl!(12);
            frag!("type t_Str Str {}", program_span);
            spans.types.push(program_span);
            nl!(12);
            frag!("type t_char char {}", program_span);
            spans.types.push(program_span);
            nl!(12);
        }
        // PLAN-864: the collections surface owns `Str` values (literals,
        // fields, elements) — the named entry the ty_name ref resolves to.
        if self.profile.is_collections() || self.profile.is_aggregates() {
            let admits_char =
                self.profile == SourceProfile::Closures || self.profile.is_aggregates();
            // Collections exposes Str owners. A literal used as a text
            // operand may still need the existing static view representation.
            if admits_char
                || self
                    .plans
                    .iter()
                    .any(|plan| plan.exprs.iter().any(|expr| expr.vt == VT::Str))
            {

                frag!("type t_str str {}", program_span);
                spans.types.push(program_span);
                nl!(12);
            }
            if admits_char {
                frag!("type t_char char {}", program_span);
                spans.types.push(program_span);
                nl!(12);
            }
            frag!("type t_Str Str {}", program_span);
            spans.types.push(program_span);
            nl!(12);
        }

        // PLAN-1307: typed opaque foreign handles (`extern_handle`).
        for eh in &self.program.extern_handles {
            let span = if self.scoped() {
                Span { start: 0, end: 0 }
            } else {
                eh.name_span
            };
            frag!(
                &format!(
                    "type t_handle_{} extern_handle {{ name: \"{}\" }}",
                    eh.name,
                    Self::esc(&eh.name)
                ),
                span
            );
            spans.types.push(span);
            nl!(12);
        }

        // PLAN-771: record types (declaration order; fields carry their
        // value types — builtin or record refs).
        let is_record_profile = self.profile.is_record();
        if is_record_profile {
            for rec in &self.program.records {
                // PLAN-904 T-03: in a SCOPED fragment document the retained
                // declaration is inert interface metadata for EVERY family —
                // its anchor belongs to the retained environment's source,
                // never the fragment being emitted (the Collections rule,
                // now shared with the record/text-record families). Whole-
                // module emission keeps the real declaration spans.
                let span = if self.scoped() {
                    Span { start: 0, end: 0 }
                } else {
                    rec.name_span
                };
                let fields: Vec<String> = rec
                    .fields
                    .iter()
                    .map(|fl| {
                        format!(
                            "{{ name: \"{}\", type: {} }}",
                            Self::esc(&fl.name),
                            ty_name(
                                fl.vt,
                                &self.program.records,
                                &self.program.lists,
                                &self.program.variants,
                                &self.program.objects,
                                &self.program.extern_handles,
                            )
                        )
                    })
                    .collect();
                frag!(
                    &format!(
                        "type t_rec_{} record {{ fields: [{}] }}",
                        rec.name,
                        fields.join(", ")
                    ),
                    span
                );
                spans.types.push(span);
                nl!(12);
            }
        }
        // PLAN-962 (L-15): anonymous positional tuple records (aggregates
        // surface) — one `type t_rec___tuple_<i> record` per interned
        // shape, fields "0".."n-1" in shape order.
        if self.profile.is_aggregates() {
            for (ti, shape) in self.program.tuples.iter().enumerate() {
                let fields: Vec<String> = shape
                    .iter()
                    .enumerate()
                    .map(|(fi, &fvt)| {
                        format!(
                            "{{ name: \"{}\", type: {} }}",
                            fi,
                            ty_name_t(
                                fvt,
                                &self.program.records,
                                &self.program.lists,
                                &self.program.tuples,
                                &self.program.variants,
                                &self.program.objects,
                                &self.program.extern_handles,
                            )
                        )
                    })
                    .collect();
                frag!(
                    &format!(
                        "type t_rec___tuple_{} record {{ fields: [{}] }}",
                        ti,
                        fields.join(", ")
                    ),
                    program_span
                );
                spans.types.push(program_span);
                nl!(12);
            }
        }
        // PLAN-864: List/Variant type-table entries (collections surface).
        if self.profile.is_collections() {
            for (_li, elem) in self.program.lists.iter().enumerate() {
                let ename = ty_name(
                    *elem,
                    &self.program.records,
                    &self.program.lists,
                    &self.program.variants,
                    &self.program.objects,
                    &self.program.extern_handles,
                );
                frag!(
                    &format!(
                        "type t_list_{} list {{ elem: {} }}",
                        ename.trim_start_matches("t_"),
                        ename
                    ),
                    program_span
                );
                spans.types.push(program_span);
                nl!(12);
            }
            for (ai, &(len, elem)) in self.program.arrays.iter().enumerate() {
                let ename = ty_name(
                    elem,
                    &self.program.records,
                    &self.program.lists,
                    &self.program.variants,
                    &self.program.objects,
                    &self.program.extern_handles,
                );
                frag!(
                    &format!("type t_array_{} array {{ len: {}; elem: {} }}", ai, len, ename),
                    program_span
                );
                spans.types.push(program_span);
                nl!(12);
            }
            for (vi, v) in self.program.variants.iter().enumerate() {
                // Interned body-local Option/Result entries can outlive the
                // source revision that created their name_span. In a scoped
                // document these declarations are inert interface metadata,
                // just like the other functions' signature scaffolds (the
                // PLAN-904 T-03 shared rule across the type-carrying
                // families).
                let span = if self.scoped() {
                    Span { start: 0, end: 0 }
                } else {
                    v.name_span
                };
                let arms: Vec<String> = v
                    .arms
                    .iter()
                    .map(|(n, p)| match p {
                        Some(pvt) => format!(
                            "{{ name: \"{}\", payload: {} }}",
                            Self::esc(n),
                            ty_name(
                                *pvt,
                                &self.program.records,
                                &self.program.lists,
                                &self.program.variants,
                                &self.program.objects,
                                &self.program.extern_handles,
                            )
                        ),
                        None => format!("{{ name: \"{}\" }}", Self::esc(n)),
                    })
                    .collect();
                frag!(
                    &format!(
                        "type {} variant {{ arms: [{}] }}",
                        variant_atom_id(vi, &self.program.variants),
                        arms.join(", ")
                    ),
                    span
                );
                spans.types.push(span);
                nl!(12);
            }
        }
        // PLAN-964: nil and object type-table entries (aggregates /
        // closures surface). Objects are structural by elem; nil is the
        // zero-width null row. The nil row is emitted ONLY when the
        // program actually uses a nil literal (an unused nil row would
        // force every aggregates/closures module — even object-free ones —
        // to carry the Nil type into the backends' slot surfaces).
        let uses_dyn = self
            .plans
            .iter()
            .any(|p| p.exprs.iter().any(|e| e.vt == VT::Dyn))
            // PLAN-117（round-26）：List/Object 的 **Dyn elem** 在类型表行里
            // 引用 `t_dyn`（t_list_dyn 的 elem: t_dyn）——声明了这样的容器就
            // 必须有 elem 行，否则悬空引用（view-data 初值 `[]` = List(Dyn)
            // 的事件道文档首证）。
            || self.program.lists.iter().any(|l| *l == VT::Dyn)
            || self.program.objects.iter().any(|o| *o == VT::Dyn);
        if uses_dyn {
            frag!("type t_dyn dyn {}", program_span);
            spans.types.push(program_span);
            nl!(12);
        }
        let uses_nil = self
            .plans
            .iter()
            .any(|p| p.exprs.iter().any(|e| matches!(e.kind, EKind::NilLit)));
        // PLAN-117（B-05 S1a）：nil/object 类型发射放行文本/集合（AGE 执行）
        // 面——json 值链（json.parse → Dyn → ObjectGet）的 t_nil/t_object_N
        // 声明；uses_nil/objects 空时零发射，既有面逐字节不变。
        if (self.profile.is_aggregates()
            || self.profile.is_closures()
            || self.profile.is_text()
            || self.profile.is_collections())
            && (uses_nil || !self.program.objects.is_empty())
        {
            if uses_nil {
                frag!("type t_nil nil {}", program_span);
                spans.types.push(program_span);
                nl!(12);
            }
            for (oi, elem) in self.program.objects.iter().enumerate() {
                let ename = ty_name(
                    *elem,
                    &self.program.records,
                    &self.program.lists,
                    &self.program.variants,
                    &self.program.objects,
                    &self.program.extern_handles,
                );
                frag!(
                    &format!("type t_object_{} object {{ elem: {} }}", oi, ename),
                    program_span
                );
                spans.types.push(program_span);
                nl!(12);
            }
        }
        // PLAN-828 T-02: in single-function scope, every span NOT belonging
        // to the scoped function is inert interface metadata — its anchor is
        // the RETAINED environment's own source, not the src passed to this
        // emission, so it may legitimately fall outside the (re-written)
        // current source. Such spans emit as zero (never consumed; same
        // rationale as the old zeroed stub items) so re-anchoring only ever
        // validates spans that really anchor the passed source.
        let meta_span = |fi: usize| -> Span {
            if self.scoped() && !self.selected(fi) {
                Span { start: 0, end: 0 }
            } else {
                self.program.fns[fi].item_span
            }
        };
        // PLAN-865: source function types have structural identity within
        // this module and lower to the existing HIR function type shape.
        // PLAN-939 S06: the TEXT-RECORD resource lane also interns closure
        // signatures (the foreign callback lane's (int,int)->int) — the
        // CallbackRef argument's type reference needs the table emitted.
        if self.profile.is_closures() || self.profile == SourceProfile::TextRecord {
            for (index, signature) in self.program.function_types.iter().enumerate() {
                let params: Vec<String> = signature
                    .params
                    .iter()
                    .map(|param| self.ty_use_ref(*param))
                    .collect();
                // PLAN-939 S06: the text-record descriptor admits the
                // `function` type case only — the callback lane's interned
                // closure signature rides that shape (the value it types is
                // a named callback target, never a first-class closure).
                let word = if self.profile.is_closures() {
                    "closure"
                } else {
                    "function"
                };
                frag!(
                    &format!(
                        "type t_closure_sig_{} {} {{ params: [{}]; result: {} }}",
                        index,
                        word,
                        params.join(", "),
                        self.ty_use_ref(signature.result)
                    ),
                    program_span
                );
                spans.types.push(program_span);
                nl!(12);
            }
        }
        for (fi, f) in self.program.fns.iter().enumerate() {
            let params: Vec<String> = f.params.iter().map(|p| self.ty_use_ref(*p)).collect();
            let tid = if f.receiver == crate::source::ast::Receiver::Free {
                format!("t_f_{}", f.name)
            } else {
                format!("t_f{}_{}", fi, f.name)
            };
            let span = meta_span(fi);
            frag!(
                &format!(
                    "type {} function {{ params: [{}]; result: {} }}",
                    tid,
                    params.join(", "),
                    self.ty_use_ref(f.result)
                ),
                span
            );
            spans.types.push(span);
            nl!(12);
        }
        for declaration in &self.program.foreign {
            // PLAN-939: the HIR function type of a foreign def is rendered
            // from the ONE resource-aware source signature (str views,
            // nominal records and the callback closure type reuse the
            // module's own type ids; scalar decls are the special case).
            // Subset callability: a resource declaration whose record view
            // names no type in THIS module is not callable here and gets
            // neither a type nor a def (resolve would reject any call).
            let sig = match crate::foreign_resources::source_sig_readonly_full(
                declaration,
                &self.program.records,
                &self.program.extern_handles,
                &self.program.function_types,
                if self.profile.is_collections() {
                    Some(&self.program.lists)
                } else {
                    None
                },
                if self.profile.is_collections() {
                    Some(&self.program.variants)
                } else {
                    None
                },
            ) {
                Ok(sig) => sig,
                Err((crate::foreign_resources::CODE_RECORD, _))
                | Err((crate::foreign_resources::CODE_PROFILE_SUBSET, _)) => continue,
                Err((code, message)) => {
                    panic!("foreign signature admitted by the signature pass: ({code}, {message})")
                }
            };
            let params: Vec<_> = sig
                .params
                .iter()
                .map(|vt| self.ty_use_ref(*vt))
                .collect();
            frag!(
                &format!(
                    "type t_foreign_{} function {{ params: [{}]; result: {} }}",
                    declaration.name,
                    params.join(", "),
                    self.ty_use_ref(sig.result)
                ),
                Span { start: 0, end: 0 }
            );
            spans.types.push(Span { start: 0, end: 0 });
            nl!(12);
        }
        for sym in &use_intrinsics {
            let span = self.intrinsic_first_use[*sym];
            let (param_str, result_str) = if let Some((ty, _)) = super::console::signature(sym) {
                (self.ty_use_ref(ty), "unit".to_string())
            } else if let Some((params, res, _)) = super::platform_io::signature(sym) {
                let ps: Vec<String> = params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(res))
            } else if let Some(op) = super::age_resources::by_symbol(sym) {
                // PLAN-981（IF-981-ORIGINAL）：AGE 资源服务的签名 = 参数表 + 端口
                // 返回类型（端口按名义记录 id 发射，与 resolver 登记同一身份）。
                let ps: Vec<String> = op.params.iter().map(|t| self.ty_use_ref(*t)).collect();
                let rs = format!("\"t_rec_{}\"", op.result_port);
                (ps.join(", "), rs)
            } else if let Some((params, res)) = super::web_imports::signature(sym) {
                // PLAN-1350：Web 调用签名 = 宿主声明里的精确参数 VT + 结果
                // 载荷 VT（与 resolve 侧 `try_resolve_web_call` 同一声明）。
                let ps: Vec<String> = params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(res))
            } else if let Some(op) = super::http_ops::by_symbol(sym) {
                // PLAN-108（T-03b M1）：Http 原语签名 = 目录里的精确参数 VT
                // + 结果 VT（与 resolve 侧同一声明行，不另写一份）。
                let ps: Vec<String> = op.params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(op.result))
            } else if *sym == super::age_package::WIDGET_UUID_SYMBOL {
                (String::new(), self.ty_use_ref(VT::StrOwned))
            } else if *sym == super::age_package::MATH_ROUND_SYMBOL {
                (self.ty_use_ref(VT::F64), self.ty_use_ref(VT::F64))
            } else if let Some(op) = super::widget_host_ops::by_symbol(sym) {
                let ps: Vec<String> = op.params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(op.result))
            } else if let Some(op) = super::shell_ops::by_symbol(sym) {
                // PLAN-1150：Shell 宿主内建签名 = 目录里的精确参数 VT +
                // 结果 VT（与 resolve 侧同一声明行，不另写一份）。
                let ps: Vec<String> = op.params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(op.result))
            } else if let Some(op) = super::json_ops::by_symbol(sym) {
                // PLAN-117（B-05 S1a）：json 值原语签名 = 目录里的精确参数 VT
                // + 结果 VT（与 resolve 侧同一声明行，不另写一份）。
                let ps: Vec<String> = op.params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(op.result))
            } else if let Some(op) = super::config_ops::by_symbol(sym) {
                // PLAN-982（B-CONFIG-I）：配置文档原语的签名 = 目录里的精确参数
                // VT + 结果 VT（与 resolve 侧选择的重载是同一行，不另写一份）。
                let ps: Vec<String> = op.params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (ps.join(", "), self.ty_use_ref(op.result))
            } else if let Some(op) = super::age_resources::gfx_by_symbol(sym) {
                // PLAN-981（IF-981-GFX-AV-SEAM）：AGE 图形服务的签名 = 参数表
                //（标量 VT 或端口引用）+ 结果（端口名义记录或标量 VT）——与
                // resolver 侧同一声明行，不另写一份。
                let ps: Vec<String> = op
                    .params
                    .iter()
                    .map(|gp| match gp {
                        super::age_resources::AgeGfxParam::Scalar(vt) => self.ty_use_ref(*vt),
                        super::age_resources::AgeGfxParam::Port(name) => {
                            format!("\"t_rec_{}\"", name)
                        }
                    })
                    .collect();
                let rs = match op.result {
                    super::age_resources::AgeGfxResult::Port(name) => {
                        format!("\"t_rec_{}\"", name)
                    }
                    super::age_resources::AgeGfxResult::Scalar(vt) => self.ty_use_ref(vt),
                };
                (ps.join(", "), rs)
            } else if let Some((params, res)) = text_scan_signature(sym) {
                let params: Vec<_> = params.iter().map(|t| self.ty_use_ref(*t)).collect();
                (params.join(", "), self.ty_use_ref(res))
            } else if *sym == "__py_f64_bits" {
                // PLAN-1026: (int, int) -> double reconstruction.
                (
                    format!("{}, {}", self.ty_use_ref(VT::I32), self.ty_use_ref(VT::I32)),
                    self.ty_use_ref(VT::F64),
                )
            } else if *sym == "__py_staged_text" {
                // PLAN-1026: (int) -> Str word readback.
                (self.ty_use_ref(VT::I32), self.ty_use_ref(VT::StrOwned))
            } else if *sym == super::py::PY_SIGN_BIT {
                // PLAN-1129: (double) -> 1 when the sign bit is set.
                (self.ty_use_ref(VT::F64), self.ty_use_ref(VT::I32))
            } else if let Some((params, res)) = sched_intrinsic_signature(self.program, sym) {
                let ps: Vec<String> = params.iter().map(|t| self.ty_use_ref(*t)).collect();
                let rs = match res {
                    Some(r) => self.ty_use_ref(r),
                    None => "unit".to_string(),
                };
                (ps.join(", "), rs)
            } else {
                (String::new(), "\"t_i32\"".to_string())
            };
            frag!(
                &format!(
                    "type {} function {{ params: [{}]; result: {} }}",
                    intrinsic_type_id(sym),
                    param_str,
                    result_str
                ),
                span
            );
            spans.types.push(span);
            nl!(12);
        }
        // PLAN-960: module global accessor types (get: fn() -> T; set:
        // fn(T) -> i32 — the write yields 0 so a `let` can bind it in every
        // domain, including ones without an effect-statement form).
        for (full, (is_set, vt, span)) in &self.global_first_use {
            let (params, result) = if *is_set {
                (self.ty_use_ref(*vt), self.ty_use_ref(VT::I32))
            } else {
                (String::new(), self.ty_use_ref(*vt))
            };
            frag!(
                &format!(
                    "type {} function {{ params: [{}]; result: {} }}",
                    global_type_id(full),
                    params,
                    result
                ),
                *span
            );
            spans.types.push(*span);
            nl!(12);
        }
        frag!("}", program_span);
        nl!(8);

        // -- declarations -----------------------------------------------------
        frag!("declarations", program_span);
        t.push(' ');
        frag!("{", program_span);
        nl!(12);
        for (fi, f) in self.program.fns.iter().enumerate() {
            // The declared `name` is the object-file symbol. Source
            // functions carry an `sf_` prefix so the native namespace stays
            // isolated from the backend's fixed imports/exports
            // (`ExitProcess`, `ac_start`): a source function may legally
            // carry either name (QA-02) without a symbol-table collision.
            // Identity stays in the def id, so resolution, recursion and
            // the CLI's entry-by-name lookup are unaffected. Methods
            // (record profile) carry index-qualified ids: a free function
            // and a method may share a source name (PLAN-771).
            // PLAN-828 D-01: in single-function scope every OTHER
            // function emits a BODY-LESS declaration scaffold — the def
            // exists for cross-function references without any body
            // document.
            let scaffold = self.scoped() && !self.selected(fi);
            if f.receiver == crate::source::ast::Receiver::Free {
                let body_field = if scaffold {
                    String::new()
                } else {
                    format!("; body: \"b_{}\"", f.name)
                };
                // T-02: a scaffold declaration's span is inert metadata
                // (see the types section note) — zero, never the retained
                // entry's stale source span.
                let span = if scaffold {
                    Span { start: 0, end: 0 }
                } else {
                    f.item_span
                };
                frag!(
                    &format!(
                        "function {} t_f_{} {{ name: \"{}\"{} }}",
                        free_fn_def_id(&f.name),
                        f.name,
                        free_fn_symbol(&f.name),
                        body_field
                    ),
                    span
                );
                spans.defs.push(span);
                nl!(12);
                continue;
            }
            let rec_name = f
                .owner_rec
                .map(|ri| self.program.records[ri].name.clone())
                // PLAN-1083: an enum instance method's owner unit.
                .or_else(|| {
                    f.owner_var
                        .and_then(|vi| self.program.variants.get(vi).map(|v| v.name.clone()))
                })
                .unwrap_or_default();
            let recv_word = match f.receiver {
                crate::source::ast::Receiver::Static => "static",
                crate::source::ast::Receiver::Mut => "mut",
                _ => "view",
            };
            // PLAN-881 (R3-F07 parity): a SCAFFOLD method declaration is
            // body-less — the single-method document keeps the owner/
            // receiver/mode facts without a body document (the binder
            // rejects a dangling body reference otherwise).
            let body_field = if scaffold {
                String::new()
            } else {
                format!("; body: \"b_f{}_{}\"", fi, f.name)
            };
            // PLAN-925: a SCAFFOLD method's span is inert metadata too
            // (the free-function rule above, T-02/904) — its retained
            // item_span belongs to the environment's source, never to the
            // method fragment being emitted (the warm METHOD edit path
            // projects spans onto the fragment).
            let m_span = if scaffold {
                Span { start: 0, end: 0 }
            } else {
                f.item_span
            };
            // PLAN-1083: an enum instance method's owner unit references
            // the VARIANT type (no record exists for the enum).
            let owner_ty_atom = if let Some(vi) = f.owner_var {
                format!("t_variant_{}", self.program.variants[vi].name)
            } else {
                format!("t_rec_{}", rec_name)
            };
            frag!(
                &format!(
                    "method d_f{}_{} t_f{}_{} {{ name: \"sm_{}_{}\"{}; record: {}; receiver: {} }}",
                    fi,
                    f.name,
                    fi,
                    f.name,
                    rec_name,
                    f.name,
                    body_field,
                    owner_ty_atom,
                    recv_word
                ),
                m_span
            );
            spans.defs.push(m_span);
            nl!(12);
        }
        for declaration in &self.program.foreign {
            if crate::foreign_resources::source_sig_readonly_full(
                declaration,
                &self.program.records,
                &self.program.extern_handles,
                &self.program.function_types,
                if self.profile.is_collections() {
                    Some(&self.program.lists)
                } else {
                    None
                },
                if self.profile.is_collections() {
                    Some(&self.program.variants)
                } else {
                    None
                },
            )
            .is_err()
            {
                // subset callability: uncallable in this module — no def
                continue;
            }
            let contract = serde_json::to_string(declaration).expect("serializable contract");
            frag!(
                &format!(
                    "foreign d_foreign_{} t_foreign_{} {{ contract: \"{}\" }}",
                    declaration.name,
                    declaration.name,
                    Self::esc(&contract)
                ),
                Span { start: 0, end: 0 }
            );
            spans.defs.push(Span { start: 0, end: 0 });
            nl!(12);
        }
        for sym in &use_intrinsics {
            let span = self.intrinsic_first_use[*sym];
            frag!(
                &format!(
                    "intrinsic {} {} {{ symbol: \"{}\"; effect: {} }}",
                    intrinsic_def_id(sym),
                    intrinsic_type_id(sym),
                    sym,
                    if text_scan_signature(sym).is_some() {
                        "pure"
                    } else {
                        "observable"
                    }
                ),
                span
            );
            spans.defs.push(span);
            nl!(12);
        }
        // PLAN-960: module global accessors — one Intrinsic def per (op,
        // symbol); their function types were rendered in the type table.
        for (full, (is_set, _vt, span)) in &self.global_first_use {
            frag!(
                &format!(
                    "intrinsic {} {} {{ symbol: \"{}\"; effect: {} }}",
                    global_def_id(full),
                    global_type_id(full),
                    full,
                    if *is_set || full.starts_with(super::packages::GLOBAL_TAKE_PREFIX) {
                        "observable"
                    } else {
                        "pure"
                    }
                ),
                *span
            );
            spans.defs.push(*span);
            nl!(12);
        }
        frag!("}", program_span);
        nl!(8);

        // -- bodies ------------------------------------------------------------
        frag!("bodies", program_span);
        t.push(' ');
        frag!("{", program_span);
        nl!(12);
        for (fi, f) in self
            .program
            .fns
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected(*i))
        {
            let plan = &self.plans[self.plan_slot(fi)];
            let mut bs = BodySpans {
                span: f.name_span,
                locals: Vec::new(),
                places: Vec::new(),
                exprs: Vec::new(),
                blocks: Vec::new(),
            };
            let (body_id, def_id) = if f.receiver == crate::source::ast::Receiver::Free {
                (format!("b_{}", f.name), format!("d_{}", f.name))
            } else {
                (
                    format!("b_f{}_{}", fi, f.name),
                    format!("d_f{}_{}", fi, f.name),
                )
            };
            frag!(&format!("body {} {{", body_id), f.name_span);
            nl!(16);
            frag!(&format!("owner: \"{}\"", def_id), f.name_span);
            nl!(16);
            frag!("entry: \"k0\"", f.name_span);
            nl!(16);

            // locals
            frag!("locals", f.name_span);
            t.push(' ');
            frag!("{", f.name_span);
            nl!(20);
            for (li, l) in f.locals.iter().enumerate() {
                // text (PLAN-770): emit the mode word when it deviates
                // from the default view; record (PLAN-771): the record
                // schema REQUIRES the mode on params. The combination
                // surface (782) additionally carries `move` (its schema
                // has the three-case enum; the plain record schema is
                // view/mut only and its front door never yields move).
                let mode_suffix = if l.is_param {
                    if self.profile.is_record() {
                        format!(
                            "; mode: {}",
                            match l.mode {
                                super::ast::ParamMode::Mut => "mut",
                                super::ast::ParamMode::Move
                                    if matches!(
                                        self.profile,
                                        super::SourceProfile::TextRecord
                                            | super::SourceProfile::AgePackage
                                            | super::SourceProfile::Auto
                                    ) =>
                                {
                                    "move"
                                }
                                _ => "view",
                            }
                        )
                    } else {
                        match l.mode {
                            super::ast::ParamMode::Mut => "; mode: mut".to_string(),
                            super::ast::ParamMode::Move => "; mode: move".to_string(),
                            super::ast::ParamMode::Default => String::new(),
                        }
                    }
                } else {
                    String::new()
                };
                let line = if l.is_param {
                    format!(
                        "local l{} {} {{ name: \"{}\"; role: param; index: {}u32{} }}",
                        li,
                        self.ty_name(l.vt),
                        Self::esc(&l.name),
                        l.param_index.unwrap_or(0),
                        mode_suffix
                    )
                } else if l.is_capture {
                    // PLAN-909: a writable capture (K06 private env cell or
                    // a shared `var` cell) carries `mutable: true` — the
                    // checked fact the verifier's immutable-write gate and
                    // the lowering's cell materialization both consume.
                    let mutable_suffix = if l.mutable { "; mutable: true" } else { "" };
                    format!(
                        "local l{} {} {{ name: \"{}\"; role: capture; index: {}u32{} }}",
                        li,
                        self.ty_name(l.vt),
                        Self::esc(&l.name),
                        l.capture_index.unwrap_or(0),
                        mutable_suffix
                    )
                } else {
                    format!(
                        "local l{} {} {{ name: \"{}\"; role: binding; mutable: {} }}",
                        li,
                        self.ty_name(l.vt),
                        Self::esc(&l.name),
                        l.mutable
                    )
                };
                frag!(&line, l.span);
                bs.locals.push(l.span);
                nl!(20);
            }
            frag!("}", f.name_span);
            nl!(16);

            // places
            if !plan.places.is_empty() {
                frag!("places", f.name_span);
                t.push(' ');
                frag!("{", f.name_span);
                nl!(20);
                for (pi, p) in plan.places.iter().enumerate() {
                    let (kind_word, path_field) = if p.path.is_empty() {
                        ("local", String::new())
                    } else {
                        let segs: Vec<String> =
                            p.path.iter().map(|f| format!("{}u32", f)).collect();
                        ("field_path", format!("; path: [{}]", segs.join(", ")))
                    };
                    frag!(
                        &format!(
                            "place p{} {} {{ local: l{}; type: {}; access: mutable{} }}",
                            pi,
                            kind_word,
                            p.local,
                            self.ty_name(p.vt),
                            path_field
                        ),
                        p.span
                    );
                    bs.places.push(p.span);
                    nl!(20);
                }
                frag!("}", f.name_span);
                nl!(16);
            }

            // expressions
            if !plan.exprs.is_empty() {
                frag!("expressions", f.name_span);
                t.push(' ');
                frag!("{", f.name_span);
                nl!(20);
                for (ei, e) in plan.exprs.iter().enumerate() {
                    let ty = self.ty_name(e.vt);
                    let line = match &e.kind {
                        EKind::Const(v) => {
                            format!("expr e{} constant {{ type: {}; value: {}i32 }}", ei, ty, v)
                        }
                        // PLAN-961: the typed const renders its suffixed
                        // payload word (the descriptor's numeric-const arm
                        // parses the suffix back — bit-exact round trip).
                        EKind::TypedConst { vt, bits } => {
                            let text = match vt {
                                // PLAN-1079: the i32 typed constant renders the
                                // same `{value}i32` word the plain Const arm
                                // uses. Without this arm the descriptor received
                                // `value: I32` (the `{:?}` fallback) and the
                                // Atom bind rejected the module with
                                // "constant value must be an integer value" —
                                // which made every un-suffixed affix-num
                                // spelling (`1_000_000`, `0b1010`) unusable.
                                VT::I32 => format!("{}i32", *bits as i32),
                                VT::I8 => format!("{}i8", *bits as u8 as i8),
                                VT::U8 => format!("{}u8", *bits as u8),
                                VT::U32 => format!("{}u32", *bits as u32),
                                VT::I64 => format!("{}i64", *bits as i64),
                                VT::U64 => format!("{}u64", *bits),
                                VT::F32 => format!("{}f32", *bits as u32),
                                VT::F64 => format!("{}f64", *bits),
                                // Unreachable: the resolver only types
                                // TypedLit with numeric VTs; render a
                                // plain word rather than guess a payload.
                                other => format!("{other:?}"),
                            };
                            format!("expr e{} constant {{ type: {}; value: {} }}", ei, ty, text)
                        }
                        // PLAN-961: shifts render as typed binaries; casts
                        // as the cast word (operand types verified).
                        EKind::NumShift { op, recv, amount } => {
                            let bty = crate::source::resolve::vt_numeric_hir(e.vt)
                                .unwrap_or(crate::hir::BuiltinType::I32);
                            let word = crate::hir::num_op_atom(*op, bty);
                            format!(
                                "expr e{} binary {{ type: {}; op: {}; lhs: e{}; rhs: e{} }}",
                                ei, ty, word, recv, amount
                            )
                        }
                        EKind::NumCast { recv, to } => {
                            format!(
                                "expr e{} cast {{ type: {}; to: {}; operand: e{} }}",
                                ei,
                                ty,
                                to.as_str(),
                                recv
                            )
                        }
                        // PLAN-862: the unit value carries only its type.
                        EKind::Unit => format!("expr e{} unit {{ type: {} }}", ei, ty),
                        // PLAN-117（U05 029 真语料）：if 表达式渲染 cond/then
                        // 索引（链与末 else 走读留诊断）。
                        EKind::IfExpr {
                            cond,
                            then,
                            else_chain,
                            els,
                        } => format!(
                            "expr e{} if {{ type: {}; cond: e{}; then: e{}; chain: {}; els: {} }}",
                            ei,
                            ty,
                            cond,
                            then,
                            else_chain.len(),
                            els.map_or_else(|| "none".to_string(), |e| format!("e{e}"))
                        ),
                        EKind::Read(l) => {
                            format!("expr e{} read_local {{ type: {}; local: l{} }}", ei, ty, l)
                        }
                        EKind::Bin(op, l, r) => {
                            // PLAN-961: numeric operands route the word to
                            // the typed `{op}_{ty}` form (comparisons take
                            // the ty from the OPERANDS; the node's own vt
                            // is bool there). Bit ops are always typed.
                            let lvt = plan.exprs[*l].vt;
                            let rvt = plan.exprs[*r].vt;
                            // i32 arithmetic/comparisons keep the frozen
                            // legacy words (`add_i32`..`ne`); the typed Num
                            // words serve every non-I32 numeric pair AND
                            // the i32 bit ops (which have no legacy word).
                            let is_bit = matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor);
                            let numeric_ty = if lvt == rvt
                                && crate::source::resolve::vt_is_numeric(lvt)
                                && (is_bit || !matches!(lvt, VT::I32))
                            {
                                crate::source::resolve::vt_numeric_hir(lvt)
                            } else {
                                None
                            };
                            if let Some(bty) = numeric_ty {
                                let kind = match op {
                                    BinOp::Add => crate::hir::NumOpKind::Add,
                                    BinOp::Sub => crate::hir::NumOpKind::Sub,
                                    BinOp::Mul => crate::hir::NumOpKind::Mul,
                                    BinOp::Div => crate::hir::NumOpKind::Div,
                                    BinOp::Rem => crate::hir::NumOpKind::Rem,
                                    BinOp::Lt => crate::hir::NumOpKind::Lt,
                                    BinOp::Le => crate::hir::NumOpKind::Le,
                                    BinOp::Gt => crate::hir::NumOpKind::Gt,
                                    BinOp::Ge => crate::hir::NumOpKind::Ge,
                                    BinOp::Eq => crate::hir::NumOpKind::Eq,
                                    BinOp::Ne => crate::hir::NumOpKind::Ne,
                                    BinOp::BitAnd => crate::hir::NumOpKind::And,
                                    BinOp::BitOr => crate::hir::NumOpKind::Or,
                                    BinOp::BitXor => crate::hir::NumOpKind::Xor,
                                    BinOp::And | BinOp::Or => {
                                        unreachable!("logical ops lower to Logical")
                                    }
                                    BinOp::NullCoalesce => {
                                        unreachable!("?? lowers to control flow in resolve")
                                    }
                                };
                                let word = crate::hir::num_op_atom(kind, bty);
                                let overflow = if matches!(
                                    kind,
                                    crate::hir::NumOpKind::Add
                                        | crate::hir::NumOpKind::Sub
                                        | crate::hir::NumOpKind::Mul
                                ) {
                                    "; overflow: trap"
                                } else {
                                    ""
                                };
                                format!(
                                    "expr e{} binary {{ type: {}; op: {}{}; lhs: e{}; rhs: e{} }}",
                                    ei, ty, word, overflow, l, r
                                )
                            } else if e.vt.is_text() {
                                format!(
                                    "expr e{} text_concat {{ type: {}; lhs: e{}; rhs: e{} }}",
                                    ei, ty, l, r
                                )
                            } else {
                                let (ops, overflow) = bin_op_atom(*op);
                                format!(
                                    "expr e{} binary {{ type: {}; op: {}{}; lhs: e{}; rhs: e{} }}",
                                    ei, ty, ops, overflow, l, r
                                )
                            }
                        }
                        EKind::Logical(op, l, r) => {
                            format!(
                                "expr e{} logical {{ type: {}; op: {}; lhs: e{}; rhs: e{} }}",
                                ei,
                                ty,
                                op.as_str(),
                                l,
                                r
                            )
                        }
                        EKind::Unary(op, o) => {
                            format!(
                                "expr e{} unary {{ type: {}; op: {}; operand: e{} }}",
                                ei,
                                ty,
                                op.atom_word(),
                                o
                            )
                        }
                        EKind::StrLit(v) => {
                            format!(
                                "expr e{} str_lit {{ type: {}; text: \"{}\" }}",
                                ei,
                                ty,
                                Self::esc(v)
                            )
                        }
                        EKind::CallbackRef(fn_index) => {
                            // PLAN-939 S06: the named callback target — a
                            // FREE source fn only (methods carry owner
                            // symbols the lane never marshals).
                            let cf = &self.program.fns[*fn_index];
                            debug_assert_eq!(
                                cf.receiver,
                                crate::source::ast::Receiver::Free,
                                "callback target `{}` must be a free function",
                                cf.name
                            );
                            format!(
                                "expr e{} callback_ref {{ type: {}; callee: d_{} }}",
                                ei, ty, cf.name
                            )
                        }
                        EKind::CharLit(v) => {
                            format!("expr e{} char_lit {{ type: char; scalar: {}u32 }}", ei, v)
                        }
                        EKind::Text {
                            method,
                            recv,
                            args,
                            to,
                        } => {
                            use crate::source::resolve::BuiltinMethod as BM;
                            let recv_s = format!("e{}", recv);
                            match method {
                                // PLAN-961: numeric builtins never render
                                // through the text arm.
                                BM::Shl | BM::Shr | BM::NumTo => {
                                    unreachable!("numeric methods render via their own EKind")
                                }
                                BM::Len => format!(
                                    "expr e{} text_len {{ type: {}; operand: {} }}",
                                    ei, ty, recv_s
                                ),
                                BM::LenBytes => format!(
                                    "expr e{} text_len_bytes {{ type: {}; operand: {} }}",
                                    ei, ty, recv_s
                                ),
                                BM::CharAt => format!(
                                    "expr e{} text_char_at {{ type: {}; operand: {}; index: e{} }}",
                                    ei, ty, recv_s, args[0]
                                ),
                                BM::Slice => format!(
                                    "expr e{} text_slice {{ type: {}; operand: {}; start: e{}; end: e{} }}",
                                    ei, ty, recv_s, args[0], args[1]
                                ),
                                BM::Clone => format!(
                                    "expr e{} text_clone {{ type: {}; operand: {} }}",
                                    ei, ty, recv_s
                                ),
                                BM::ClosureClone => format!(
                                    "expr e{} closure_clone {{ type: {}; operand: {} }}",
                                    ei, ty, recv_s
                                ),
                                BM::To => {
                                    if matches!(to, Some(super::resolve::VT::StrOwned)) {
                                        // PLAN-975 B1: a Char receiver
                                        // materializes a fresh owned
                                        // 1-scalar Str — never a borrow.
                                        if plan.exprs[*recv].vt
                                            == super::resolve::VT::Char
                                        {
                                            format!(
                                                "expr e{} text_from_char {{ type: {}; operand: {} }}",
                                                ei, ty, recv_s
                                            )
                                        } else {
                                            format!(
                                                "expr e{} text_to_owned {{ type: {}; operand: {} }}",
                                                ei, ty, recv_s
                                            )
                                        }
                                    } else {
                                        format!(
                                            "expr e{} text_to_borrowed {{ type: {}; operand: {} }}",
                                            ei, ty, recv_s
                                        )
                                    }
                                }
                                BM::ToCodepoint => format!(
                                    "expr e{} char_to_codepoint {{ type: {}; operand: {} }}",
                                    ei, ty, recv_s
                                ),
                                BM::FromCodepoint => format!(
                                    "expr e{} char_from_codepoint {{ type: char; operand: e{} }}",
                                    ei, args[0]
                                ),
                            }
                        }
                        EKind::GlobalGet(accessor) => {
                            format!(
                                "expr e{} call {{ type: {}; callee: {}; eval_args: []; bindings: [] }}",
                                ei,
                                ty,
                                global_def_id(accessor)
                            )
                        }
                        EKind::GlobalSet(global, v) => {
                            format!(
                                "expr e{} call {{ type: {}; callee: {}; eval_args: [e{}]; bindings: [{{ param: 0u32, arg: 0u32 }}] }}",
                                ei,
                                ty,
                                global_def_id(&format!("module.global.set:{global}")),
                                v
                            )
                        }
                        EKind::Call {
                            callee_fn,
                            callee_intrinsic,
                            eval,
                            bindings,
                            moved,
                        } => {
                            let callee = match (callee_fn, callee_intrinsic) {
                                (Some(i), _) => {
                                    if let Some(decl) = i
                                        .checked_sub(self.program.fns.len())
                                        .and_then(|i| self.program.foreign_by_slot(i))
                                    {
                                        format!("d_foreign_{}", decl.name)
                                    } else {
                                        let cf = &self.program.fns[*i];
                                        if cf.receiver == crate::source::ast::Receiver::Free {
                                            format!("d_{}", cf.name)
                                        } else {
                                            format!("d_f{}_{}", i, cf.name)
                                        }
                                    }
                                }
                                (None, Some(s)) => intrinsic_def_id(s).to_string(),
                                _ => "d_unknown".to_string(),
                            };
                            let eval_s: Vec<String> =
                                eval.iter().map(|x| format!("e{}", x)).collect();
                            let bind_s: Vec<String> = bindings
                                .iter()
                                .zip(moved.iter())
                                .map(|((p, a), m)| {
                                    let wraps_move = matches!(
                                        plan.exprs[eval[*a as usize]].kind,
                                        EKind::Move { .. }
                                    );
                                    if *m && !wraps_move {
                                        format!("{{ param: {}u32, arg: {}u32, moved: true }}", p, a)
                                    } else {
                                        format!("{{ param: {}u32, arg: {}u32 }}", p, a)
                                    }
                                })
                                .collect();
                            format!(
                                "expr e{} call {{ type: {}; callee: {}; eval_args: [{}]; bindings: [{}] }}",
                                ei,
                                ty,
                                callee,
                                eval_s.join(", "),
                                bind_s.join(", ")
                            )
                        }
                        EKind::CallClosure { callee, eval } => {
                            let eval_s: Vec<String> =
                                eval.iter().map(|x| format!("e{}", x)).collect();
                            format!(
                                "expr e{} call_closure {{ type: {}; base: e{}; eval_args: [{}] }}",
                                ei,
                                ty,
                                callee,
                                eval_s.join(", ")
                            )
                        }
                        EKind::CreateClosure {
                            callee_fn,
                            captures,
                        } => {
                            // PLAN-909: owner-stable name — the emitted
                            // callee text is identical for a cached owner
                            // regardless of other owners' lambda counts.
                            let callee = format!("d_{}", callee_fn);
                            let capture_text = captures
                                .iter()
                                .map(|(local, mode)| {
                                    let mode = match mode {
                                        crate::hir::CaptureMode::Move => "move",
                                        crate::hir::CaptureMode::Borrow => "borrow",
                                        crate::hir::CaptureMode::Shared => "shared",
                                    };
                                    format!("{{ local: l{}, mode: {} }}", local, mode)
                                })
                                .collect::<Vec<_>>()
                                .join(", ");
                            format!(
                                "expr e{} create_closure {{ type: {}; callee: {}; captures: [{}] }}",
                                ei, ty, callee, capture_text
                            )
                        }
                        EKind::TupleCtor { tuple, eval } => {
                            // PLAN-962 (L-15): record_ctor over the
                            // anonymous positional record.
                            let eval_s: Vec<String> =
                                eval.iter().map(|x| format!("e{}", x)).collect();
                            let bind_s: Vec<String> = (0..eval.len() as u32)
                                .map(|i| format!("{{ field: {i}u32, arg: {i}u32 }}"))
                                .collect();
                            format!(
                                "expr e{} record_ctor {{ type: {}; record: t_rec___tuple_{}; field_args: [{}]; ctor_bindings: [{}] }}",
                                ei,
                                ty_name_t(
                                    VT::Tuple(*tuple),
                                    &self.program.records,
                                    &self.program.lists,
                                    &self.program.tuples,
                                    &self.program.variants,
                                    &self.program.objects,
                                    &self.program.extern_handles,
                                ),
                                tuple,
                                eval_s.join(", "),
                                bind_s.join(", ")
                            )
                        }
                        EKind::RecordCtor {
                            rec,
                            eval,
                            bindings,
                        } => {
                            let rec_name = &self.program.records[*rec].name;
                            let eval_s: Vec<String> =
                                eval.iter().map(|x| format!("e{}", x)).collect();
                            let bind_s: Vec<String> = bindings
                                .iter()
                                .map(|(f, a)| format!("{{ field: {}u32, arg: {}u32 }}", f, a))
                                .collect();
                            format!(
                                "expr e{} record_ctor {{ type: {}; record: t_rec_{}; field_args: [{}]; ctor_bindings: [{}] }}",
                                ei,
                                ty,
                                rec_name,
                                eval_s.join(", "),
                                bind_s.join(", ")
                            )
                        }
                        EKind::FieldGet { base, path } => {
                            let segs: Vec<String> =
                                path.iter().map(|f| format!("{}u32", f)).collect();
                            format!(
                                "expr e{} field_get {{ type: {}; base: e{}; path: [{}] }}",
                                ei,
                                ty,
                                base,
                                segs.join(", ")
                            )
                        }
                        EKind::BorrowView { base } => {
                            format!(
                                "expr e{} borrow_view {{ type: {}; base: e{} }}",
                                ei, ty, base
                            )
                        }
                        EKind::BorrowMut { local } => {
                            format!(
                                "expr e{} borrow_mut {{ type: {}; local: l{} }}",
                                ei, ty, local
                            )
                        }
                        EKind::OwnedClone { operand } => {
                            format!("expr e{} owned_clone {{ type: {}; operand: e{} }}", ei, ty, operand)
                        }
                        EKind::RecordClone { rec, base } => {
                            // type ids are nominal (`t_rec_<name>`), not the
                            // record index
                            let rec_name = &self.program.records[*rec].name;
                            format!(
                                "expr e{} record_clone {{ type: {}; record: t_rec_{}; base: e{} }}",
                                ei, ty, rec_name, base
                            )
                        }
                        EKind::Move { inner } => {
                            format!("expr e{} move {{ type: {}; operand: e{} }}", ei, ty, inner)
                        }
                        // -- PLAN-864 collections surface --
                        EKind::ListNew { list } => {
                            let lname = self.ty_name(VT::List(*list));
                            format!(
                                "expr e{} list_new {{ type: {}; record: {} }}",
                                ei, ty, lname
                            )
                        }
                        EKind::ArrayNew { array, elems } => {
                            let aname = self.ty_name(VT::Array(*array));
                            let es: Vec<String> = elems.iter().map(|e| format!("e{}", e)).collect();
                            format!(
                                "expr e{} array_new {{ type: {}; record: {}; elems: [{}] }}",
                                ei,
                                ty,
                                aname,
                                es.join(", ")
                            )
                        }
                        EKind::ListLen { list } => {
                            format!("expr e{} list_len {{ type: {}; list: e{} }}", ei, ty, list)
                        }
                        EKind::ListClear { list } => {
                            format!(
                                "expr e{} list_clear {{ type: {}; list: e{} }}",
                                ei, ty, list
                            )
                        }
                        EKind::ListSameRef { lhs, rhs } => {
                            format!(
                                "expr e{} list_same_ref {{ type: {}; lhs: e{}; rhs: e{} }}",
                                ei, ty, lhs, rhs
                            )
                        }
                        EKind::ListPush { list, value } => {
                            format!(
                                "expr e{} list_push {{ type: {}; list: e{}; value: e{} }}",
                                ei, ty, list, value
                            )
                        }
                        EKind::ListInsert { list, index, value }
                        | EKind::ListSet { list, index, value } => {
                            let word = match &e.kind {
                                EKind::ListInsert { .. } => "list_insert",
                                _ => "list_set",
                            };
                            format!(
                                "expr e{} {} {{ type: {}; list: e{}; index: e{}; value: e{} }}",
                                ei, word, ty, list, index, value
                            )
                        }
                        EKind::ListGet { list, index } => {
                            format!(
                                "expr e{} list_get {{ type: {}; list: e{}; index: e{} }}",
                                ei, ty, list, index
                            )
                        }
                        EKind::ListRemove { list, index } => {
                            format!(
                                "expr e{} list_remove {{ type: {}; list: e{}; index: e{} }}",
                                ei, ty, list, index
                            )
                        }
                        // -- PLAN-964 object/nil/FStr surface --
                        EKind::ObjectCtor { keys, eval } => {
                            // `ty` is the OBJECT type ("t_object_<oi>");
                            // the binder re-resolves it as a TypeRef and
                            // reads the elem inside the object row.
                            let keys_s: Vec<String> = keys
                                .iter()
                                .map(|k| k.to_atom(|text| format!("\"{}\"", Self::esc(text))))
                                .collect();
                            let eval_s: Vec<String> =
                                eval.iter().map(|x| format!("e{}", x)).collect();
                            format!(
                                "expr e{} object_ctor {{ type: {}; keys: [{}]; eval: [{}] }}",
                                ei,
                                ty,
                                keys_s.join(", "),
                                eval_s.join(", ")
                            )
                        }
                        EKind::ObjectGet { base, key } => {
                            // `ty` is the ELEMENT type ("t_i32" etc.);
                            // the binder reads it as the object's elem.
                            format!(
                                "expr e{} object_get {{ type: {}; base: e{}; key: e{} }}",
                                ei, ty, base, key
                            )
                        }
                        EKind::ObjectSet { base, key, value } => {
                            format!(
                                "expr e{} object_set {{ type: {}; base: e{}; key: e{}; value: e{} }}",
                                ei, ty, base, key, value
                            )
                        }
                        EKind::NilLit => {
                            format!("expr e{} nil_lit {{ type: t_nil }}", ei)
                        }
                        EKind::DynCast { operand, test_nil } => {
                            let op = if *test_nil { "dyn_is_nil" } else { "dyn_cast" };
                            format!(
                                "expr e{} {} {{ type: {}; operand: e{} }}",
                                ei, op, ty, operand
                            )
                        }
                        EKind::TextDisplay { operand } => {
                            format!(
                                "expr e{} text_display {{ type: t_Str; operand: e{} }}",
                                ei, operand
                            )
                        }
                        EKind::FStrChain { parts } => {
                            let parts_s: Vec<String> =
                                parts.iter().map(|x| format!("e{}", x)).collect();
                            format!(
                                "expr e{} fstr {{ type: t_Str; parts: [{}] }}",
                                ei,
                                parts_s.join(", ")
                            )
                        }
                        EKind::VariantCtor {
                            variant,
                            disc,
                            payload,
                        } => {
                            let vname = self.ty_name(VT::Variant(*variant));
                            match payload {
                                Some(pl) => format!(
                                    "expr e{} variant_ctor {{ type: {}; record: {}; disc: {}u32; payload: e{} }}",
                                    ei, ty, vname, disc, pl
                                ),
                                None => format!(
                                    "expr e{} variant_ctor {{ type: {}; record: {}; disc: {}u32 }}",
                                    ei, ty, vname, disc
                                ),
                            }
                        }
                        EKind::VariantGuardTest { root, disc, .. } => {
                            format!(
                                "expr e{} variant_guard_test {{ type: {}; operand: e{}; disc: {}u32 }}",
                                ei, ty, root, disc
                            )
                        }
                        EKind::VariantProject { root, disc, .. } => {
                            format!(
                                "expr e{} variant_project {{ type: {}; operand: e{}; disc: {}u32 }}",
                                ei, ty, root, disc
                            )
                        }
                    };
                    frag!(&line, e.span);
                    bs.exprs.push(e.span);
                    nl!(20);
                }
                frag!("}", f.name_span);
                nl!(16);
            }

            // blocks
            frag!("blocks", f.name_span);
            t.push(' ');
            frag!("{", f.name_span);
            nl!(20);
            for (bi, b) in plan.blocks.iter().enumerate() {
                frag!(&format!("block k{} {{", bi), b.span);
                nl!(24);
                for s in &b.stmts {
                    let line = match &s.kind {
                        SKind::Let { local, value } => {
                            format!("let(local: l{}, value: e{}) {{}}", local, value)
                        }
                        SKind::Assign { place, value } => {
                            format!("assign(place: p{}, value: e{}) {{}}", place, value)
                        }
                        SKind::Return { value } => format!("return(value: e{}) {{}}", value),
                        SKind::If { cond, then, els } => match els {
                            Some(e) => {
                                format!("if(cond: e{}, then: k{}, else: k{}) {{}}", cond, then, e)
                            }
                            None => format!("if(cond: e{}, then: k{}) {{}}", cond, then),
                        },
                        SKind::Loop {
                            target,
                            body,
                            unwind,
                        } => {
                            let handler = unwind
                                .map(|(kind, message)| {
                                    format!(", error_kind: l{kind}, error_message: l{message}")
                                })
                                .unwrap_or_default();
                            format!("loop(id: q{target}, body: k{body}{handler}) {{}}")
                        }
                        SKind::Break { target } => format!("break(target: q{}) {{}}", target),
                        SKind::Continue { target } => {
                            format!("continue(target: q{}) {{}}", target)
                        }
                        SKind::Eval { value } => {
                            format!("eval(value: e{}) {{}}", value)
                        }
                        SKind::EndView { local } => format!("drop(local: l{}) {{}}", local),
                        SKind::Fail { value } => {
                            format!("fail(value: e{}) {{}}", value)
                        }
                    };
                    frag!(&line, s.span);
                    nl!(24);
                }
                frag!("}", b.span);
                bs.blocks.push(b.span);
                nl!(20);
            }
            frag!("}", f.name_span);
            nl!(16);

            frag!("}", f.name_span);
            nl!(12);
            spans.bodies.push(bs);
        }
        frag!("}", program_span);
        nl!(8);
        frag!("}", program_span);
        nl!(4);
        frag!("}", program_span);
        t.push('\n');

        self.frags = frags;
        self.spans = Some(spans);
        t
    }

    /// Re-anchor every binder-produced span to its intended source span
    /// (entry order), with the token fragment map as fallback, then assert
    /// the §5.3 post-conditions (in-bounds, UTF-8 boundaries, no generated
    /// positions left).
    fn reanchor_spans(&self, bundle: &mut crate::hir::Bundle, src: &str) -> Result<(), Diagnostic> {
        // PLAN-964 (L-22/FStr): the f-string transform rewrites the source,
        // so the binder spans live in TRANSFORMED coordinates; the ceiling
        // for the re-anchor check is the emitter's effective length, not
        // the original source length.
        let ceiling = self.src_len.max(src.len());
        self.reanchor_spans_checked(bundle, ceiling, &|p| {
            p <= ceiling && (p > src.len() || src.is_char_boundary(p))
        })
    }

    fn reanchor_spans_checked(
        &self,
        bundle: &mut crate::hir::Bundle,
        source_len: usize,
        boundary: &dyn Fn(usize) -> bool,
    ) -> Result<(), Diagnostic> {
        let Some(spans) = &self.spans else {
            return Err(internal_diag("render output missing".to_string()));
        };
        let frag_project = |s: Span| -> Option<Span> {
            let mut acc: Option<Span> = None;
            for (g, o) in &self.frags {
                if g.end <= s.start {
                    continue;
                }
                if g.start >= s.end {
                    break;
                }
                acc = Some(acc.map_or(*o, |p: Span| p.join(*o)));
            }
            acc
        };
        let check = |s: Span| -> Result<Span, Diagnostic> {
            // PLAN-964 (L-22/FStr): f-string-internal positions live in the
            // TRANSFORMED coordinate system; the transform expands the
            // source, so interior spans can exceed the original length.
            // They are approximate (an M2-A documented boundary): clamp
            // them into the original source so the pipeline never rejects.
            // PLAN-117（round-35）：prep 注入块使投影 span 在多字节源上
            // 偏移到非字符边界——对齐到前一个边界（与 FSTR 的 clamp 同
            // 精度等级：拒绝逃逸 span，容忍 1-2 字节的投影不精确）。
            let snap = |mut i: usize| -> usize {
                while i > 0 && !boundary(i) {
                    i -= 1;
                }
                i
            };
            let s = Span {
                start: snap(s.start.min(source_len)),
                end: snap(s.end.min(source_len)),
            };
            if s.start > source_len || s.end > source_len {
                return Err(internal_diag(format!(
                    "span {:?} escapes the source after projection",
                    s
                )));
            }
            if !boundary(s.start) || !boundary(s.end) {

                return Err(internal_diag(format!(
                    "span {:?} is not on UTF-8 boundaries after projection",
                    s
                )));
            }
            Ok(s)
        };

        let mismatch = |what: &str, expect: usize, got: usize| -> Option<Diagnostic> {
            if expect != got {
                Some(internal_diag(format!(
                    "generated table size mismatch for {}: {} emitted, {} bound",
                    what, expect, got
                )))
            } else {
                None
            }
        };

        // Single module per this profile's emission.
        let m = match bundle.modules.get_mut(0) {
            Some(m) => m,
            None => {
                return Err(internal_diag("binder produced no module".to_string()));
            }
        };
        if let Some(d) = mismatch("types", spans.types.len(), m.types.len())
            .or_else(|| mismatch("defs", spans.defs.len(), m.defs.len()))
            .or_else(|| mismatch("bodies", spans.bodies.len(), m.bodies.len()))
        {
            return Err(d);
        }

        m.span = check(frag_project(m.span).unwrap_or(m.span))?;
        for (i, ty) in m.types.iter_mut().enumerate() {
            ty.span = check(spans.types[i])?;
        }
        for (i, d) in m.defs.iter_mut().enumerate() {
            d.span = check(spans.defs[i])?;
        }
        for (j, (b, eb)) in m.bodies.iter_mut().zip(spans.bodies.iter()).enumerate() {
            let _ = j;
            // PLAN-964 (L-22/FStr): the binder flattens an emitted fstr
            // part list into a left-nested TextConcat chain, appending the
            // intermediate nodes AFTER the emitted rows (decl-count offset
            // drain). The extra exprs reuse the fstr part's span — the
            // strict count check is relaxed for that trailing excess only.
            let expr_excess = b.exprs.len().saturating_sub(eb.exprs.len());
            if let Some(d) = mismatch("locals", eb.locals.len(), b.locals.len())
                .or_else(|| mismatch("places", eb.places.len(), b.places.len()))
                .or_else(|| {
                    if expr_excess > 0 {
                        None
                    } else {
                        mismatch("exprs", eb.exprs.len(), b.exprs.len())
                    }
                })
                .or_else(|| mismatch("blocks", eb.blocks.len(), b.blocks.len()))
            {
                return Err(d);
            }
            b.span = check(eb.span)?;
            for (i, l) in b.locals.iter_mut().enumerate() {
                l.span = check(eb.locals[i])?;
            }
            for (i, p) in b.places.iter_mut().enumerate() {
                p.span = check(eb.places[i])?;
            }
            for (i, e) in b.exprs.iter_mut().enumerate() {
                let span = eb.exprs.get(i).copied().unwrap_or_else(|| {
                    eb.exprs
                        .last()
                        .copied()
                        .unwrap_or(Span { start: 0, end: 0 })
                });
                e.span = check(span)?;
            }
            for (i, bl) in b.blocks.iter_mut().enumerate() {
                bl.span = check(eb.blocks[i])?;
            }
        }
        Ok(())
    }
}

fn intrinsic_type_id(sym: &str) -> String {
    format!("t_i_{}", intrinsic_id_suffix(sym))
}

/// Atom-text encoding of a surface binary operator: the descriptor word
/// plus the `overflow: trap` attribute for the arithmetic whose overflow
/// is policy-governed (div/rem traps are inherent; comparisons cannot
/// overflow).
fn bin_op_atom(op: BinOp) -> (&'static str, &'static str) {
    match op {
        BinOp::Add => ("add_i32", "; overflow: trap"),
        BinOp::Sub => ("sub_i32", "; overflow: trap"),
        BinOp::Mul => ("mul_i32", "; overflow: trap"),
        BinOp::Div => ("div_i32", ""),
        BinOp::Rem => ("rem_i32", ""),
        BinOp::Lt => ("lt_i32", ""),
        BinOp::Le => ("le_i32", ""),
        BinOp::Gt => ("gt_i32", ""),
        BinOp::Ge => ("ge_i32", ""),
        BinOp::Eq => ("eq", ""),
        BinOp::Ne => ("ne", ""),
        BinOp::And | BinOp::Or => unreachable!("logical ops lower to EKind::Logical"),
        // PLAN-961: bit ops render through the typed Num word (see the
        // Bin render arm); this i32 legacy table never sees them.
        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
            unreachable!("bit ops render via the typed Num word")
        }
        BinOp::NullCoalesce => unreachable!("?? lowers to control flow in resolve"),
    }
}

/// Capability every text-profile module that lowers runtime calls must
/// declare and the caller must explicitly provide (PLAN-770 §2). The
/// frozen string lives with the verifier front door (text_resources.rs)
/// so verify and the source adapter cannot drift apart (r2 QA-02).
pub use crate::text_resources::RUNTIME_TEXT_CAPABILITY;

/// PLAN-968: the scheduler intrinsic signature table — one fixed
/// (params, result) per per-task/per-callee symbol (`None` result = the
/// unit result spelling). Handle/future params and results are the opaque
/// `t_i32` ids (`VT::Task`/`VT::Future` map there).
pub(crate) fn sched_intrinsic_signature(
    program: &ResolvedProgram,
    sym: &str,
) -> Option<(Vec<VT>, Option<VT>)> {
    let rest = sym.strip_prefix("__sched_")?;
    let tasks = &program.sched_tasks;
    if let Some(index) = rest
        .strip_prefix("future_")
        .and_then(|i| i.parse::<usize>().ok())
    {
        return Some((vec![VT::Function(index)], Some(VT::I32)));
    }
    if let Some(index) = rest
        .strip_prefix("await_deferred_")
        .and_then(|i| i.parse::<usize>().ok())
    {
        return Some((
            vec![VT::I32],
            Some(program.function_types.get(index)?.result),
        ));
    }
    if let Some(t) = rest
        .strip_prefix("spawn_")
        .or_else(|| rest.strip_prefix("singleton_"))
    {
        let t = tasks.iter().find(|x| x.name == t)?;
        let mut params = vec![VT::Str, VT::I32];
        // Text fields initialize from str literals (the borrowed view
        // face) — the runtime clones the value either way.
        params.extend(t.fields_vt.iter().map(|v| match v {
            VT::StrOwned => VT::Str,
            other => *other,
        }));
        return Some((params, Some(VT::I32)));
    }
    if let Some(t) = rest.strip_prefix("send_") {
        let t = tasks.iter().find(|x| x.name == t)?;
        let message = if t.msg == VT::StrOwned {
            VT::Str
        } else {
            t.msg
        };
        return Some((vec![VT::I32, message], Some(VT::I32)));
    }
    if let Some(t) = rest.strip_prefix("ask_") {
        let t = tasks.iter().find(|x| x.name == t)?;
        let message = if t.msg == VT::StrOwned {
            VT::Str
        } else {
            t.msg
        };
        return Some((vec![VT::I32, message], Some(VT::I32)));
    }
    if let Some(t) = rest.strip_prefix("await_") {
        let t = tasks.iter().find(|x| x.name == t)?;
        return Some((vec![VT::I32], Some(t.reply)));
    }
    if let Some(t) = rest.strip_prefix("reply_") {
        let t = tasks.iter().find(|x| x.name == t)?;
        let reply = if t.reply == VT::StrOwned {
            VT::Str
        } else {
            t.reply
        };
        return Some((vec![reply], Some(VT::I32)));
    }
    if let Some(t) = rest.strip_prefix("recv_") {
        let t = tasks.iter().find(|x| x.name == t)?;
        return Some((Vec::new(), Some(t.msg)));
    }
    if rest.starts_with("port_") {
        return Some((Vec::new(), Some(VT::I32)));
    }
    if rest.starts_with("stopping_") {
        return Some((Vec::new(), Some(VT::Bool)));
    }
    if let Some(rest2) = rest.strip_prefix("go_") {
        // PLAN-968: the symbol is go_<fn-index>_<name>; the sig carries
        // the callee's params after the name string argument.
        let f_idx: usize = rest2
            .parse()
            .ok()
            .or_else(|| rest2.split('_').next().and_then(|n| n.parse().ok()))?;
        let f = program.fns.get(f_idx)?;
        let mut params = vec![VT::Str];
        params.extend(f.params.iter().copied());
        return Some((params, Some(VT::I32)));
    }
    match rest {
        "stop" | "sleep" | "detach" => Some((vec![VT::I32], Some(VT::I32))),
        _ => None,
    }
}

fn intrinsic_def_id(sym: &str) -> String {
    format!("i_{}", intrinsic_id_suffix(sym))
}

/// Compile the explicit PLAN-863 console source domain. Grants are checked at AV admission.
pub fn compile_host_console_source(
    src: &str,
    module_path: &str,
    capabilities: &[String],
) -> Result<CompiledSource, Vec<Diagnostic>> {
    let parts = compile_parts_with(src, module_path, capabilities, SourceProfile::HostConsole)?;
    let checked = crate::verify::verify_host_console(parts.bundle)?;
    Ok(CompiledSource {
        profile: super::HOST_CONSOLE_SOURCE_PROFILE,
        input_hash: parts.input_hash,
        atom_text: parts.atom_text,
        checked,
    })
}

/// PLAN-960: module-global accessor ids — the full symbol (op + global
/// identity) sanitized to identifier bytes; unique per (op, symbol).
fn global_id_suffix(sym: &str) -> String {
    sym.replace(['.', ':'], "_")
}
fn global_def_id(sym: &str) -> String {
    format!("d_{}", global_id_suffix(sym))
}
fn global_type_id(sym: &str) -> String {
    format!("t_{}", global_id_suffix(sym))
}
fn intrinsic_id_suffix(sym: &str) -> String {
    if sym.starts_with("auto.console.")
        || sym.starts_with("auto.platform.")
        // PLAN-982（B-CONFIG-I）：配置文档原语符号形如
        // `auto.config.document.put.str.v1`——只取末段会让所有重载塌成 `v1`
        // （同模块两处不同重载 = 重复 id），故与 console/platform 同纪律用全名；
        // 名字里的 `-`（`arg-named`/`obj-put`/`list-push`）也要归一成 `_`，
        // 否则 Atom 词法把 `-named` 当负号（实测红）。
        || sym.starts_with("auto.config.")
        // PLAN-981：AGE 资源服务的符号形如 `age.material2d.color.v1`——只取末段
        // 会让 `color`/`quad`/`circle` 全塌成 `v1`，同一模块两处调用即重复 id。
        // 服务符号用全名（与 console/platform 同纪律）。
        || sym.starts_with("age.")
        // PLAN-117（B-05 S1a）+ PLAN-108 隐患修复：`auto.http.get-json.v1` 与
        // `auto.json.parse.v1` 的末段同为 `v1`——同模块混用 Http 与 json 原语
        //（029 真语料）即 id 相撞；http 多动词同模块（get+post）同理。两族
        // 符号都用全名。
        || sym.starts_with("auto.http.")
        || sym.starts_with("auto.json.")
        // PLAN-120（T-14）：控件内建的符号形如 `auto.widget.editor.text.v1`——
        // 只取末段会让同模块的两处不同内建塌成 `v1`（重复 type id），与
        // console/platform/config/http/json 同纪律用全名。
        || sym.starts_with("auto.widget.")
        // PLAN-1150：Shell 宿主内建同律（`auto.shell.system.v1` 与
        // `auto.shell.query.v1` 的末段同为 `v1`）。
        || sym.starts_with("auto.shell.")
        // PLAN-1350：Web 调用符号形如 `auto.web.call.v1/<16 hex>`——两个绑定
        // 只差末段身份，用全名（`/` 归一成 `_`）。
        || super::web_imports::is_web_symbol(sym)
    {
        sym.replace(['.', '-', '/'], "_")
    } else {
        sym.rsplit('.').next().unwrap_or("x").to_string()
    }
}

/// PLAN-950 single-body module transaction over the existing candidate and
/// source-map-aware emitter. Facts remain the candidate's type authority.
pub fn prepare_module_candidate(
    env: &mut super::resolve::CheckedEnv,
    item: &super::ast::FnItem,
    index: usize,
    sources: &super::modules::BoundModules,
    supply: &dyn super::resolve::TypeSupply,
) -> Result<FnCandidate, Vec<Diagnostic>> {
    let old: Vec<_> = env
        .program
        .fns
        .iter()
        .map(|f| (f.name_span, f.item_span))
        .collect();
    super::resolve::reanchor_env_declarations(env, &sources.program)?;
    let result = (|| {
        let current = super::resolve::recheck_swap_with_supply(env, item, index, Some(supply))?;
        let emitted = emit_scoped_source(
            env,
            &[index],
            sources.source_len(),
            sources.input_hash.clone(),
            &|p| sources.is_char_boundary(p),
            "modules",
            false,
        );
        let candidate_state = current.swap_into(env, index);
        let (parts, receipt) = emitted?;
        let candidate = FnCandidate {
            env_id: env.id,
            base_generation: env.generation,
            fn_index: index,
            slot_name: item.name.name.clone(),
            state: candidate_state,
            parts,
            receipt,
            foreign_context: env.program.foreign.clone(),
            foreign_slots: env.program.foreign_slots.clone(),
        };
        let def = format!("d_{}", item.name.name);
        let def_index = candidate.parts.bundle.modules[0]
            .defs
            .iter()
            .position(|f| f.id_text == def)
            .ok_or_else(|| vec![internal_diag("module candidate def absent".into())])?;
        crate::verify::verify_function_ref(&candidate.parts.bundle, def_index)?;
        Ok(candidate)
    })();
    for (f, (name, item)) in env.program.fns.iter_mut().zip(old) {
        f.name_span = name;
        f.item_span = item;
    }
    result
}
