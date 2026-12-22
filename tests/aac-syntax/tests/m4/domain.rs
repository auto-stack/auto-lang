//! PLAN-1425: M4 ordinary calls vs AGE/Config domain semantic boundaries.
//!
//! Covers:
//! - V-01: ordinary `fn add(delta int) int` and `Add(int)` component event
//!   with valid `7`, bool mismatch (`source.type-mismatch`), and arity mismatch
//!   (`source.age.component-event`), preserving author spans and zero effects
//!   before refusal. Also runs `aac/semantics/domains/domains.at` on real AV.
//! - V-02: same-name different-package binding, generic constraints,
//!   synchronous mutable borrow & illegal escape parity, and event handler
//!   lexical scope / `parameter_decl()` binding in `binding.at` + `typecheck.at`.
//! - V-03: declarative exact-rule domain role validation & classification
//!   (`cfg-`, AGE, UI, prefixless custom roles), zero prefix guessing,
//!   isolation from unrelated ordinary statements, and fail-closed rejection
//!   of missing / duplicate / unknown / case-conflicting / invalid configs.

use std::collections::BTreeMap;
use std::rc::Rc;

use ace_aac_syntax_conformance::{BUDGET, DIGEST_SOURCE, PAGED_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::atom_text::{Diagnostic, Span};
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::age_component::{ComponentScenario, InitialValue, ScenarioOp};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_syntax_grammar::compile_profile;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText};
use ace_syntax_runtime::program::{
    Budget as SyntaxBudget, GrammarProgram, RULE_KIND_BASE, TOKEN_KIND_BASE,
};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const AUTO_CONFIG_OVERLAY: &str = include_str!("../../../../grammars/overlays/auto-config.at");
const SEMANTIC_TREE: &str = include_str!("../../../../aac/semantics/semantic_tree.at");
const BINDING_AT: &str = include_str!("../../../../aac/semantics/binding.at");
const TYPECHECK_AT: &str = include_str!("../../../../aac/semantics/typecheck.at");
const TYPES_AT: &str = include_str!("../../../../aac/semantics/types.at");
const CHOICES_AT: &str = include_str!("../../../../aac/semantics/choices.at");
const FOREIGN_CONTRACT_AT: &str = include_str!("../../../../aac/semantics/foreign_contract.at");
const FOREIGN_JSON_AT: &str = include_str!("../../../../aac/semantics/foreign_json.at");
const NOMINAL_LAYOUT_AT: &str = include_str!("../../../../aac/semantics/nominal_layout.at");
const NUMERIC_LITERAL_AT: &str = include_str!("../../../../aac/semantics/numeric_literal.at");
const PATTERNS_AT: &str = include_str!("../../../../aac/semantics/patterns.at");
const SPECS_AT: &str = include_str!("../../../../aac/semantics/specs.at");
const DOMAINS_AT: &str = include_str!("../../../../aac/semantics/domains/domains.at");
const PLATFORM_DATA_PLACEHOLDER: &str =
    "pub fn platform_name_index(name Str) int { return -1 }\npub fn platform_args_word(idx int) int { return -1 }\n";
const SEMANTIC_FRONTEND_SHIM: &str = "\
use app.source_ast.ast_end
use app.source_ast.ast_field
use app.source_ast.ast_flags
use app.source_ast.ast_kind
use app.source_ast.ast_kind_is
use app.source_ast.ast_kind_name
use app.source_ast.ast_kind_name_len
use app.source_ast.ast_origin
use app.source_ast.ast_parent
use app.source_ast.ast_source
use app.source_ast.ast_start
use app.source_ast.ast_stride
use app.syntax_program.field_name
use app.syntax_program.field_name_is
use app.syntax_program.field_name_len
pub fn frontend_id() Str { return \"rust-exact-shim\" }
pub fn frontend_contract_version() int { return 2 }
pub fn frontend_flag_generated() int { return 8 }
pub fn frontend_ast_stride() int { return ast_stride() }
pub fn frontend_ast_parent() int { return ast_parent() }
pub fn frontend_ast_field() int { return ast_field() }
pub fn frontend_ast_kind() int { return ast_kind() }
pub fn frontend_ast_flags() int { return ast_flags() }
pub fn frontend_ast_start() int { return ast_start() }
pub fn frontend_ast_end() int { return ast_end() }
pub fn frontend_ast_source() int { return ast_source() }
pub fn frontend_ast_origin() int { return ast_origin() }
pub fn frontend_ast_kind_name(pg List<int>, k int) Str { return ast_kind_name(pg, k) }
pub fn frontend_ast_kind_name_len(pg List<int>, k int) int { return ast_kind_name_len(pg, k) }
pub fn frontend_ast_kind_is(pg List<int>, k int, name Str) bool { return ast_kind_is(pg, k, name) }
pub fn frontend_field_name(pg List<int>, f int) Str { return field_name(pg, f) }
pub fn frontend_field_name_len(pg List<int>, f int) int { return field_name_len(pg, f) }
pub fn frontend_field_name_is(pg List<int>, f int, name Str) bool { return field_name_is(pg, f, name) }
pub fn frontend_str_to_bytes(s Str) List<int> { return List<int>.new() }
pub fn frontend_rule_kind_base() int { return 2097152 }
pub fn frontend_n_rules(pg List<int>) int { return app.syntax_program.n_rules(pg) }
pub fn frontend_rule_kind(r int) int { return app.syntax_program.rule_kind(r) }
pub fn frontend_rule_name(pg List<int>, r int) Str { return app.syntax_program.rule_name(pg, r) }
pub fn frontend_n_domain_roles() int { return 0 }
pub fn frontend_domain_role_name(role_id int) Str { return \"\" }
pub fn frontend_domain_role_id(rule_index int) int { return -1 }
pub fn frontend_domain_role_of_rule(rule_index int) Str { return \"\" }
pub fn frontend_domain_map_hash() Str { return \"\" }
pub fn frontend_extract_domain_role_rows(ast List<List<int>>, out List<List<int>>) int { return 0 }
pub fn frontend_parse_semantic_source(pg List<int>, mode int, src List<List<int>>, id int, origin int, rows List<List<int>>, diagnostic List<List<int>>, firsts List<List<int>>, nullable List<List<int>>) int { return 0 }
";

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1425-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect_std_refs = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let clean = id.trim();
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect_std_refs(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect_std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

fn exec_auto_av(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let entry = "d_main";
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        entry,
        1,
        &init_names,
    )
    .map_err(|e| format!("lower {tag}: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split {tag}: {e}"))?;
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified =
            ace_av_core::verify_mir(&unit).map_err(|e| format!("verify_mir {tag}: {e:?}"))?;
        let abc = ace_av_core::encode_abc(verified.module())
            .map_err(|e| format!("encode_abc {tag}: {e:?}"))?;
        let decoded = ace_av_core::decode_abc(&abc.to_flat())
            .map_err(|e| format!("decode_abc {tag}: {e:?}"))?;
        let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify_abc {tag}: {e:?}"))?;
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("admit_unit {tag}: {e:?}"))?,
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, entry, 1)
        .map_err(|e| format!("link {tag}: {e:?}"))?;
    let limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (out, _trace) = {
        let mut backend = ace_av_core::platform_io::CapturePlatformIo::default();
        let granted: Vec<String> = [
            "platform.clock",
            "platform.mem",
            "platform.io.write",
            "platform.io.stdout",
            "platform.io.stderr",
            "platform.io.stdin",
            "platform.file",
            "platform.file.path",
            "platform.env",
            "platform.entropy",
            "platform.process",
            "platform.process.argv",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let (o, t, _) = ace_av_core::av::execute_program_platform(
            &snap,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &granted,
            None,
            &mut backend,
        )
        .map_err(|e| format!("platform {tag}: {}: {}", e.code, e.message))?;
        (o, t)
    };
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

/// Minimal Auto module set that compiles `domains.at` + `binding.at` +
/// `semantic_tree.at` without pulling in `core_hir.at` or file I/O.
fn domain_av_modules(main_src: &str) -> Vec<(String, String)> {
    vec![
        ("digest.at".into(), DIGEST_SOURCE.into()),
        ("paged.at".into(), PAGED_SOURCE.into()),
        ("platform_data.at".into(), PLATFORM_DATA_PLACEHOLDER.into()),
        ("semantic_frontend.at".into(), SEMANTIC_FRONTEND_SHIM.into()),
        ("semantic_tree.at".into(), SEMANTIC_TREE.into()),
        ("binding.at".into(), BINDING_AT.into()),
        ("domains.at".into(), DOMAINS_AT.into()),
        ("main.at".into(), main_src.into()),
    ]
}

fn typecheck_av_modules(main_src: &str) -> Vec<(String, String)> {
    let mut files = domain_av_modules(main_src);
    files.pop(); // main.at goes last
    files.extend([
        ("types.at".into(), TYPES_AT.into()),
        ("choices.at".into(), CHOICES_AT.into()),
        ("foreign_json.at".into(), FOREIGN_JSON_AT.into()),
        ("foreign_contract.at".into(), FOREIGN_CONTRACT_AT.into()),
        ("nominal_layout.at".into(), NOMINAL_LAYOUT_AT.into()),
        ("numeric_literal.at".into(), NUMERIC_LITERAL_AT.into()),
        ("patterns.at".into(), PATTERNS_AT.into()),
        ("specs.at".into(), SPECS_AT.into()),
        ("typecheck.at".into(), TYPECHECK_AT.into()),
        ("main.at".into(), main_src.into()),
    ]);
    files
}

fn auto_str_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Produce a minimal Auto `domains_direct` harness that calls the REAL
/// functions from `aac/semantics/domains/domains.at` via exact AST rows
/// parsed by `ace_syntax_runtime` from the repository grammar.
///
/// NOTE: `semantic_tree.kind`/`role` read `syntax_program` table IDs encoded in
/// `pg`. To keep this module fast and independent of re-encoding the 200 KB
/// `age-component` grammar blob inside AV, we supply a thin `pg_shim` module
/// implementing `app.syntax_program.*` and `app.source_ast.*` matching the
/// exact interned table produced above from `ace_syntax_grammar::compile_profile`.
struct SliceTokenText<'a>(&'a [u8]);

impl CtxTokenText for SliceTokenText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

fn build_exact_pg_shim(
    grammar: &GrammarProgram,
    source: &str,
) -> (String, String, Vec<(String, i32, i32, i32, i32)>) {
    let scanner = CompiledScanner::compile(grammar).expect("compile scanner");
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), source);
    let ctx = SliceTokenText(source.as_bytes());
    let parsed = parse_snapshot_with_ctx(
        grammar,
        &scanner,
        &snap,
        &SyntaxBudget::default(),
        Some(&ctx),
    )
    .expect("parse source");
    assert!(
        parsed.tree.diags.is_empty(),
        "expected clean parse, got diags: {:?}",
        parsed.tree.diags
    );

    let mut rule_names: Vec<String> = Vec::new();
    let mut rule_map: BTreeMap<String, i32> = BTreeMap::new();
    let mut field_names: Vec<String> = Vec::new();
    let mut field_map: BTreeMap<String, i32> = BTreeMap::new();
    let mut intern_rule = |name: &str| -> i32 {
        if let Some(&id) = rule_map.get(name) {
            return id;
        }
        let id = rule_names.len() as i32;
        rule_names.push(name.to_string());
        rule_map.insert(name.to_string(), id);
        id
    };
    let mut intern_field = |name: &str| -> i32 {
        if let Some(&id) = field_map.get(name) {
            return id;
        }
        let id = field_names.len() as i32;
        field_names.push(name.to_string());
        field_map.insert(name.to_string(), id);
        id
    };

    // Match `source_ast.at` ast_stride() = 10 layout:
    // [parent, field, kind, flags, start, end, source_id, origin, expected, decl]
    let mut rows: Vec<[i32; 10]> = Vec::new();
    let mut summary: Vec<(String, i32, i32, i32, i32)> = Vec::new();
    fn visit(
        grammar: &GrammarProgram,
        tree: &ace_syntax_runtime::cst::CstTree,
        node: u32,
        field: u32,
        parent: i32,
        rows: &mut Vec<[i32; 10]>,
        summary: &mut Vec<(String, i32, i32, i32, i32)>,
        intern_rule: &mut impl FnMut(&str) -> i32,
        intern_field: &mut impl FnMut(&str) -> i32,
    ) {
        let info = tree.node(node);
        let kind_name = if info.kind >= RULE_KIND_BASE {
            grammar.rule_name(info.kind - RULE_KIND_BASE)
        } else if info.kind >= TOKEN_KIND_BASE {
            grammar.token_name(info.kind - TOKEN_KIND_BASE)
        } else {
            "meta"
        };
        let field_id = if field == ace_syntax_runtime::cst::NO_FIELD {
            -1
        } else {
            intern_field(grammar.field_names[field as usize].as_str())
        };
        let r_id = intern_rule(kind_name);
        let (st, en) = tree.abs_range(node);
        let row_idx = rows.len() as i32;
        rows.push([
            parent,
            field_id,
            r_id,
            info.flags as i32,
            st as i32,
            en as i32,
            0,
            0,
            -1,
            -1,
        ]);
        summary.push((kind_name.to_string(), row_idx, parent, st as i32, en as i32));
        let children: Vec<(u32, u32)> = {
            let mut out = Vec::new();
            tree.for_each_child(node, |c, f| out.push((c, f)));
            out
        };
        for (c, f) in children {
            visit(
                grammar,
                tree,
                c,
                f,
                row_idx,
                rows,
                summary,
                intern_rule,
                intern_field,
            );
        }
    }
    visit(
        grammar,
        &parsed.tree,
        parsed.tree.root,
        ace_syntax_runtime::cst::NO_FIELD,
        -1,
        &mut rows,
        &mut summary,
        &mut intern_rule,
        &mut intern_field,
    );

    let mut shim = String::new();
    shim.push_str(&format!(
        "pub fn n_rules(pg List<int>) int {{ return {} }}\n",
        rule_names.len()
    ));
    shim.push_str("pub fn rule_kind(i int) int { return i }\n");
    shim.push_str("pub fn rule_name(pg List<int>, i int) Str {\n");
    for (i, r) in rule_names.iter().enumerate() {
        shim.push_str(&format!(
            "    if (i == {i}) {{ return {} }}\n",
            auto_str_lit(r)
        ));
    }
    shim.push_str("    return \"\"\n}\n");
    shim.push_str("pub fn ast_kind_name(pg List<int>, k int) Str { return rule_name(pg, k) }\n");
    shim.push_str(
        "pub fn ast_kind_name_len(pg List<int>, k int) int { return rule_name(pg, k).len() }\n",
    );
    shim.push_str("pub fn ast_kind_is(pg List<int>, k int, name Str) bool { return rule_name(pg, k) == name }\n");
    shim.push_str("pub fn field_name(pg List<int>, f int) Str {\n");
    for (i, f) in field_names.iter().enumerate() {
        shim.push_str(&format!(
            "    if (f == {i}) {{ return {} }}\n",
            auto_str_lit(f)
        ));
    }
    shim.push_str("    return \"\"\n}\n");
    shim.push_str(
        "pub fn field_name_len(pg List<int>, f int) int { return field_name(pg, f).len() }\n",
    );
    shim.push_str("pub fn field_name_is(pg List<int>, f int, name Str) bool { return field_name(pg, f) == name }\n");

    let mut loader = String::new();
    loader.push_str("fn push_str_bytes(out List<List<int>>, s Str) int {\n");
    loader.push_str("    var i = 0\n");
    loader.push_str("    for (i < s.len()) {\n");
    loader.push_str("        paged_push(out, s.char_at(i).to_codepoint())\n");
    loader.push_str("        i = i + 1\n");
    loader.push_str("    }\n");
    loader.push_str("    return 0\n");
    loader.push_str("}\n");
    loader.push_str("fn load_rows(ast List<List<int>>) int {\n");
    for r in &rows {
        loader.push_str(&format!(
            "    paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {})\n",
            r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9]
        ));
    }
    loader.push_str("    return 0\n");
    loader.push_str("}\n");
    loader.push_str(&format!(
        "fn load_src(src List<List<int>>) int {{ return push_str_bytes(src, {}) }}\n",
        auto_str_lit(source)
    ));
    (shim, loader, summary)
}

fn compile_age_node(
    src: &str,
    ops: Vec<ScenarioOp>,
    instances: usize,
) -> Result<usize, Vec<Diagnostic>> {
    let inputs = [PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: src.into(),
        provider: None,
    }];
    compile_age_package_with_scenario(
        &inputs,
        "app::main",
        LegacyWidgetAlias::Reject,
        &[PACKAGES_CAPABILITY.to_string()],
        &ComponentScenario { instances, ops },
    )
    .map(|_| 1usize)
}

fn anchor_of(src: &str, needle: &str) -> Span {
    let start = src.find(needle).expect("fixture contains anchor");
    Span {
        start,
        end: start + needle.len(),
    }
}

const SOURCE_AST_SHIM: &str = "\
pub fn ast_stride() int { return 10 }
pub fn ast_parent() int { return 0 }
pub fn ast_field() int { return 1 }
pub fn ast_kind() int { return 2 }
pub fn ast_flags() int { return 3 }
pub fn ast_start() int { return 4 }
pub fn ast_end() int { return 5 }
pub fn ast_source() int { return 6 }
pub fn ast_origin() int { return 7 }
pub fn ast_expected() int { return 8 }
pub fn ast_decl() int { return 9 }
pub fn project_ast(pg List<int>, src List<List<int>>, nodes List<List<int>>, decls List<List<int>>, source_id int, strict int, out List<List<int>>) int { return 0 }
pub fn ast_kind_name(pg List<int>, k int) Str { return app.syntax_program.ast_kind_name(pg, k) }
pub fn ast_kind_name_len(pg List<int>, k int) int { return app.syntax_program.ast_kind_name_len(pg, k) }
pub fn ast_kind_is(pg List<int>, k int, name Str) bool { return app.syntax_program.ast_kind_is(pg, k, name) }
pub fn field_name(pg List<int>, f int) Str { return app.syntax_program.field_name(pg, f) }
pub fn field_name_len(pg List<int>, f int) int { return app.syntax_program.field_name_len(pg, f) }
pub fn field_name_is(pg List<int>, f int, name Str) bool { return app.syntax_program.field_name_is(pg, f, name) }
";

fn check_language_fn(src: &str) -> Result<(), Vec<Diagnostic>> {
    ace_core::source::adapter::compile_language_source(
        src,
        "app::main",
        &[
            "ac.source.language.av/v1".to_string(),
            RUNTIME_TEXT_CAPABILITY.to_string(),
        ],
    )
    .map(|_| ())
}

fn check_ordinary_fn(src: &str) -> Result<(), Vec<Diagnostic>> {
    let inputs = [PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: src.into(),
        provider: None,
    }];
    ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &[PACKAGES_CAPABILITY.to_string()],
        BUDGET,
    )
    .map(|_| ())
    .map_err(|ds| ds.into_iter().map(|d| d.diagnostic).collect())
}

// ---------------------------------------------------------------------------
// V-01: Ordinary function vs `Add(int)` component event (7, bool, 0 args, 2 args)
// ---------------------------------------------------------------------------

#[test]
fn v01_ordinary_fn_and_add_event_oracle_parity() {
    run_on_big_stack(|| {
        let ord_ok = "fn add(delta int) int { return delta }\nfn main() int { return add(7) }\n";
        check_ordinary_fn(ord_ok).expect("ordinary add(7) compiles");

        let ord_bool =
            "fn add(delta int) int { return delta }\nfn main() int { return add(true) }\n";
        let ord_bool_err = check_ordinary_fn(ord_bool).expect_err("ordinary add(true) must fail");
        assert_eq!(
            ord_bool_err[0].code, "source.type-mismatch",
            "{ord_bool_err:?}"
        );
        let true_span = anchor_of(ord_bool, "true");
        assert_eq!(
            ord_bool_err[0].span.start, true_span.start,
            "{ord_bool_err:?}"
        );

        let ord_zero = "fn add(delta int) int { return delta }\nfn main() int { return add() }\n";
        let ord_zero_err = check_ordinary_fn(ord_zero).expect_err("ordinary add() must fail");
        assert_eq!(ord_zero_err[0].code, "source.argument", "{ord_zero_err:?}");

        let ord_two =
            "fn add(delta int) int { return delta }\nfn main() int { return add(1, 2) }\n";
        let ord_two_err = check_ordinary_fn(ord_two).expect_err("ordinary add(1, 2) must fail");
        assert_eq!(ord_two_err[0].code, "source.argument", "{ord_two_err:?}");

        let event_src = "node M {\n    msg Msg {\n        Add(int)\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"t\" {}\n    }\n}\n";
        let anchor = anchor_of(event_src, "Add(int)");

        // Valid integer payload 7 -> admitted cleanly (compilation succeeds;
        // AgePackageCompilation does not expose a runtime effect counter —
        // see plan981_event_b for full pre-effect refusal assertions).
        let ok_admitted = compile_age_node(
            event_src,
            vec![ScenarioOp::send_args_from_values(
                0,
                "Add",
                &[InitialValue::Int(7)],
                anchor,
            )],
            1,
        );
        assert!(ok_admitted.is_ok(), "Add(7) dispatches: {ok_admitted:?}");

        // Bool payload -> shared source.type-mismatch at original author span,
        // refused before any scenario compilation/effect execution.
        let bool_err = compile_age_node(
            event_src,
            vec![ScenarioOp::send_args_from_values(
                0,
                "Add",
                &[InitialValue::Bool(true)],
                anchor,
            )],
            1,
        )
        .expect_err("Add(true) must fail");
        assert_eq!(bool_err[0].code, "source.type-mismatch", "{bool_err:?}");
        assert!(
            bool_err[0].message.contains("bool") && bool_err[0].message.contains("i32"),
            "{bool_err:?}"
        );
        assert_eq!(bool_err[0].span.start, anchor.start, "{bool_err:?}");

        // Missing payload (0 args) -> source.age.component-event, 0 effects.
        let zero_err = compile_age_node(
            event_src,
            vec![ScenarioOp::Send {
                instance: 0,
                msg: "Add".into(),
            }],
            1,
        )
        .expect_err("empty Send to Add(int) must fail");
        assert_eq!(
            zero_err[0].code, "source.age.component-event",
            "{zero_err:?}"
        );
        assert_eq!(zero_err[0].span.start, anchor.start, "{zero_err:?}");

        // Extra payload (2 args) -> source.age.component-event, 0 effects.
        let two_err = compile_age_node(
            event_src,
            vec![ScenarioOp::send_args_from_values(
                0,
                "Add",
                &[InitialValue::Int(1), InitialValue::Int(2)],
                anchor,
            )],
            1,
        )
        .expect_err("2-arg dispatch to Add(int) must fail");
        assert_eq!(two_err[0].code, "source.age.component-event", "{two_err:?}");
        assert_eq!(two_err[0].span.start, anchor.start, "{two_err:?}");
    });
}

#[test]
fn v01_multiline_msg_variants_all_read_and_duplicate_detected() {
    run_on_big_stack(|| {
        // Newline-separated msg variants live in separate `age-msg-variants`
        // sibling blocks; the repair must read all of them (no dropped rows)
        // and still report a duplicate when two blocks declare the same name.
        let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "age-component")
            .expect("compile age-component profile");
        let src = "node Counter {\n    msg Msg {\n        Add(int)\n        Sub(int)\n        Add(int)\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"c\" {}\n    }\n}\n";
        let (shim, loader, summary) = build_exact_pg_shim(&grammar, src);
        let _ = summary;
        let main_src = format!(
            "use app.paged.paged_new\n\
use app.paged.paged_push\n\
use app.semantic_tree.build_child_index\n\
use app.domains.domain_event_report\n\
use std.time.mono_ms\n\
{loader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    let mods = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    paged_push(mods, 5)\n\
    push_str_bytes(mods, \"app.m\")\n\
    let links = paged_new()\n\
    if (!build_child_index(ast, links)) {{ return \"ERR links\" }}\n\
    var fuel = List<int>.new()\n\
    fuel.push(500000)\n\
    let dl = mono_ms() + 10000i64\n\
    return domain_event_report(pg, ast, links, src, mods, fuel, dl)\n\
}}\n"
        );
        let mut files = domain_av_modules(&main_src);
        files.retain(|(n, _)| n != "syntax_program.at" && n != "source_ast.at");
        files.push((
            "syntax_program.at".into(),
            format!("{shim}\npub fn rule_count(pg List<int>) int {{ return n_rules(pg) }}\n"),
        ));
        files.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let out =
            exec_auto_av("v01_multiline_msg_variants", &files).expect("AV multiline msg variants");
        assert!(out.contains("DOMAIN-MSG 2 19 Add 1 int "), "{out}");
        assert!(
            out.contains("DOMAIN-MSG 2 28 Sub 1 int "),
            "second newline-separated msg variant must be read:\n{out}"
        );
        assert!(
            out.contains("DOMAIN-DIAG source.age.msg-duplicate "),
            "duplicate across newline-separated variant blocks must be reported:\n{out}"
        );
    });
}

#[test]
fn v01_auto_domains_event_audit_and_dispatch_gate() {
    run_on_big_stack(|| {
        let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "age-component")
            .expect("compile age-component profile");
        let src = "node Counter {\n    msg Msg {\n        Add(int),\n        Add(int),\n        Receive(Opaque)\n    }\n    on {\n        .Add(a, b) -> {\n            .count += a\n        }\n        .Add(t, t) -> {\n            .missing = t\n        }\n        .Rogue(x) -> {\n            .count = x\n        }\n        .Add(v str) -> {\n            .count += 1\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"c\" {}\n    }\n}\n";
        let (shim, loader, summary) = build_exact_pg_shim(&grammar, src);
        let node_row = summary
            .iter()
            .find(|(k, ..)| k == "age-node-c-item")
            .map(|(_, r, ..)| *r)
            .expect("find age-node-c-item row");
        // Separate non-duplicate node for testing valid arity & unsupported lane.
        let clean_src = "node Clean {\n    msg Msg {\n        Add(int),\n        Receive(Opaque)\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"c\" {}\n    }\n}\n";
        let first_add_start = src.find("Add(int)").expect("first Add(int)");
        let first_add_span = format!("{first_add_start}..{}", first_add_start + "Add(int)".len());
        let dup_add_start = src[first_add_start + 1..]
            .find("Add(int)")
            .expect("second Add(int)")
            + first_add_start
            + 1;
        let dup_add_span = format!("{dup_add_start}..{}", dup_add_start + "Add(int)".len());
        let opaque_start = src.find("Receive(Opaque)").expect("Receive(Opaque)");
        let opaque_span = format!("{opaque_start}..{}", opaque_start + "Receive(Opaque)".len());
        let rogue_start = src.find("Rogue").expect("Rogue");
        let rogue_span = format!("{rogue_start}..{}", rogue_start + "Rogue".len());
        let missing_start = src.find("missing").expect("missing");
        let missing_span = format!("{missing_start}..{}", missing_start + "missing".len());
        let bad_ann_start = src.find("v str").expect("v str") + 2;
        let bad_ann_span = format!("{bad_ann_start}..{}", bad_ann_start + 3);
        let main_src = format!(
            "use app.paged.paged_new\n\
use app.paged.paged_push\n\
use app.semantic_tree.build_child_index\n\
use app.domains.domain_event_report\n\
use app.domains.domain_check_dispatch\n\
use std.conv.from_int\n\
use std.time.mono_ms\n\
{loader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    let mods = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    paged_push(mods, 8)\n\
    push_str_bytes(mods, \"app.main\")\n\
    let links = paged_new()\n\
    if (!build_child_index(ast, links)) {{ return \"ERR links\" }}\n\
    var fuel = List<int>.new()\n\
    fuel.push(500000)\n\
    let dl = mono_ms() + 10000i64\n\
    var out = domain_event_report(pg, ast, links, src, mods, fuel, dl)\n\
    var eff = List<int>.new()\n\
    eff.push(99)\n\
    var d_dup = List<Str>.new()\n\
    let r_dup = domain_check_dispatch(pg, ast, links, src, {node_row}, \"Add\", 1, 10, 15, eff, d_dup, fuel, dl)\n\
    out = out + \"DISP_DUP rc=\" + from_int(r_dup) + \" eff=\" + from_int(eff.get(0)) + \" code=\" + d_dup.get(0) + \" span=\" + d_dup.get(1) + \"\\n\"\n\
    eff.set(0, 99)\n\
    var d_op = List<Str>.new()\n\
    let r_op = domain_check_dispatch(pg, ast, links, src, {node_row}, \"Receive\", 1, 10, 15, eff, d_op, fuel, dl)\n\
    out = out + \"DISP_OP rc=\" + from_int(r_op) + \" eff=\" + from_int(eff.get(0)) + \" code=\" + d_op.get(0) + \" span=\" + d_op.get(1) + \"\\n\"\n\
    return out\n\
}}\n"
        );
        let mut files = domain_av_modules(&main_src);
        // Replace syntax_program + source_ast lookup helpers with exact shim.
        files.retain(|(n, _)| n != "syntax_program.at" && n != "source_ast.at");
        files.push((
            "syntax_program.at".into(),
            format!("{shim}\npub fn rule_count(pg List<int>) int {{ return n_rules(pg) }}\n"),
        ));
        files.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let out =
            exec_auto_av("v01_auto_domains_event_audit", &files).expect("AV domain event audit");
        assert!(out.contains("DOMAIN-NODE app.main Counter "), "{out}");
        assert!(out.contains("DOMAIN-MSG "), "{out}");
        assert!(out.contains("DOMAIN-FIELD "), "{out}");
        assert!(out.contains("DOMAIN-HANDLER "), "{out}");
        assert!(
            out.contains(&format!(
                "DOMAIN-DIAG source.age.msg-duplicate {dup_add_span} Add\n"
            )),
            "expected exact dup Add span:\n{out}"
        );
        assert!(
            out.contains(&format!(
                "DOMAIN-DIAG source.age.msg-unknown {rogue_span} Rogue\n"
            )),
            "expected exact Rogue span:\n{out}"
        );
        assert!(
            out.contains(&format!(
                "DOMAIN-DIAG source.age.component-event {missing_span} missing\n"
            )),
            "expected exact missing field span:\n{out}"
        );
        assert!(
            out.contains(&format!(
                "DOMAIN-DIAG source.age.handler-parameter-type {bad_ann_span} v\n"
            )),
            "expected exact bad param annotation span:\n{out}"
        );
        assert!(
            out.contains(&format!(
                "DISP_DUP rc=-4 eff=0 code=source.age.msg-duplicate span={dup_add_span}\n"
            )),
            "expected F-02 duplicate-msg dispatch refusal:\n{out}"
        );
        assert!(
            out.contains(&format!(
                "DISP_OP rc=-2 eff=0 code=source.age.component-unsupported span={opaque_span}\n"
            )),
            "expected exact unsupported payload span:\n{out}"
        );
        let _ = first_add_span;

        // Clean (non-duplicate) node: verify arity refusal spans (0 and 2 args) and valid 1-arg admit.
        let (cshim, cloader, csummary) = build_exact_pg_shim(&grammar, clean_src);
        let cnode_row = csummary
            .iter()
            .find(|(k, ..)| k == "age-node-c-item")
            .map(|(_, r, ..)| *r)
            .expect("find clean age-node-c-item row");
        let c_add_start = clean_src.find("Add(int)").expect("clean Add(int)");
        let c_add_span = format!("{c_add_start}..{}", c_add_start + "Add(int)".len());
        let c_main = format!(
            "use app.paged.paged_new\n\
use app.paged.paged_push\n\
use app.semantic_tree.build_child_index\n\
use app.domains.domain_check_dispatch\n\
use std.conv.from_int\n\
use std.time.mono_ms\n\
{cloader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    let links = paged_new()\n\
    if (!build_child_index(ast, links)) {{ return \"ERR links\" }}\n\
    var fuel = List<int>.new()\n\
    fuel.push(500000)\n\
    let dl = mono_ms() + 10000i64\n\
    var eff = List<int>.new()\n\
    eff.push(99)\n\
    var d0 = List<Str>.new()\n\
    let r0 = domain_check_dispatch(pg, ast, links, src, {cnode_row}, \"Add\", 0, 10, 15, eff, d0, fuel, dl)\n\
    var out = \"DISP0 rc=\" + from_int(r0) + \" eff=\" + from_int(eff.get(0)) + \" code=\" + d0.get(0) + \" span=\" + d0.get(1) + \"\\n\"\n\
    eff.set(0, 99)\n\
    var d2 = List<Str>.new()\n\
    let r2 = domain_check_dispatch(pg, ast, links, src, {cnode_row}, \"Add\", 2, 10, 15, eff, d2, fuel, dl)\n\
    out = out + \"DISP2 rc=\" + from_int(r2) + \" eff=\" + from_int(eff.get(0)) + \" code=\" + d2.get(0) + \" span=\" + d2.get(1) + \"\\n\"\n\
    eff.set(0, 0)\n\
    var d1 = List<Str>.new()\n\
    let r1 = domain_check_dispatch(pg, ast, links, src, {cnode_row}, \"Add\", 1, 10, 15, eff, d1, fuel, dl)\n\
    out = out + \"DISP1 rc=\" + from_int(r1) + \" eff=\" + from_int(eff.get(0)) + \"\\n\"\n\
    return out\n\
}}\n"
        );
        let mut cfiles = domain_av_modules(&c_main);
        cfiles.push(("syntax_program.at".into(), cshim));
        cfiles.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let cout =
            exec_auto_av("v01_clean_dispatch_gate", &cfiles).expect("AV clean dispatch gate");
        assert!(
            cout.contains(&format!(
                "DISP0 rc=-1 eff=0 code=source.age.component-event span={c_add_span}\n"
            )),
            "{cout}"
        );
        assert!(
            cout.contains(&format!(
                "DISP2 rc=-1 eff=0 code=source.age.component-event span={c_add_span}\n"
            )),
            "{cout}"
        );
        assert!(cout.contains("DISP1 rc=0 eff=0\n"), "{cout}");
    });
}

// ---------------------------------------------------------------------------
// V-02: Same-name different-package, generic constraint, borrow & escape parity
// ---------------------------------------------------------------------------

#[test]
fn v02_same_name_diff_pkg_generic_and_borrow_escape_parity() {
    run_on_big_stack(|| {
        // 1. Same-name different-package: two packages both expose `util.val()`.
        let inputs = [
            PackageModuleInput {
                package: "pkg_a".into(),
                version: "1.0.0".into(),
                id: "util".into(),
                source: "pub fn val() int { return 11 }\n".into(),
                provider: None,
            },
            PackageModuleInput {
                package: "pkg_b".into(),
                version: "1.0.0".into(),
                id: "util".into(),
                source: "pub fn val() int { return 31 }\n".into(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: "main".into(),
                source: "use pkg_a.util.val as val_a\nuse pkg_b.util.val as val_b\nfn main() int { return val_a() + val_b() }\n".into(),
                provider: None,
            },
        ];
        let product = ace_source_query::modules::packages::compile_package_product_auto(
            &inputs,
            "app::main",
            &[PACKAGES_CAPABILITY.to_string()],
            BUDGET,
        )
        .expect("same-name diff-pkg modules resolve distinctly");
        let mir = ace_lowering::lower_checked_ac_auto_package_with_init(
            &product.compiled.checked,
            "d_main",
            1,
            &[],
        )
        .expect("lower diff-pkg");
        let units = ace_av::cache::split_units(&mir).expect("split diff-pkg");
        let mut codes = Vec::with_capacity(units.len());
        for unit in units {
            let verified = ace_av_core::verify_mir(&unit).expect("verify diff-pkg MIR");
            let abc = ace_av_core::encode_abc(verified.module()).expect("encode diff-pkg ABC");
            let decoded = ace_av_core::decode_abc(&abc.to_flat()).expect("decode diff-pkg ABC");
            let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
                .expect("verify diff-pkg ABC");
            codes.push(std::sync::Arc::new(
                ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                    .expect("admit diff-pkg"),
            ));
        }
        let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, "d_main", 1)
            .expect("link diff-pkg");
        let (out, _) = ace_av_core::execute_program(
            &snap,
            &ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
        );
        assert!(
            matches!(
                out,
                ExecOutcome::Success {
                    value: Value::I32(42),
                    ..
                }
            ),
            "expected pkg_a(11) + pkg_b(31) == 42, got {out:?}"
        );

        // 2. Spec constraint: satisfied vs violated (illegal instantiation refused).
        let gen_ok = "spec Tag {\n    fn tag() int\n}\ntype Good as Tag {\n    n int\n    fn tag() int { return n }\n}\nfn read_tag(x Tag) int { return x.tag() }\nfn main() int { let g = Good(n: 7); return read_tag(g) }\n";
        check_language_fn(gen_ok).expect("spec witness satisfies constraint");

        let gen_bad = "spec Tag {\n    fn tag() int\n}\ntype Bad as Tag {\n    n int\n}\nfn main() int {\n    let b = Bad(n: 7)\n    return b.n\n}\n";
        let gen_err = check_language_fn(gen_bad).expect_err("missing spec witness must fail");
        assert!(
            gen_err.iter().any(|d| d.code == "source.unsupported"
                && d.message.contains("Bad")
                && d.message.contains("does not implement")
                && d.message.contains("tag")
                && d.message.contains("Tag")),
            "expected named spec-conformance error for Bad/Tag/tag, got {gen_err:?}"
        );
        let tag_method_span = gen_bad.find("tag").expect("missing method tag");
        assert_eq!(
            gen_err[0].span.start, tag_method_span,
            "expected span on missing spec method `tag`, got {gen_err:?}"
        );

        // 3. Synchronous mutable borrow: valid reborrow passes; double mut borrow fails.
        let borrow_ok = "type P { n int }\nfn bump(mut p P) { p.n = p.n + 2 }\nfn main() int { var p = P(40); bump(p.mut); return p.n }\n";
        check_language_fn(borrow_ok).expect("valid mutable reborrow compiles");

        let borrow_dup = "type P { n int }\nfn swap(mut a P, mut b P) { a.n = b.n }\nfn main() int { var p = P(40); swap(p.mut, p.mut); return p.n }\n";
        let dup_err = check_language_fn(borrow_dup).expect_err("double mut borrow must fail");
        assert!(
            dup_err.iter().any(|d| d.code.contains("mut")
                || d.code.contains("borrow")
                || d.code.contains("conflict")),
            "expected mut-conflict error, got {dup_err:?}"
        );

        // 4. Illegal borrow escape (canonical av.parity.1086 case):
        // returning a view of a local owned value must be rejected by the shared
        // verifier (`mir.borrow-escape`) before any Checked/AV publication.
        let escape_bad = "fn leak() str { let s = \"abcd\".clone(); let v = s.view; return v }\nfn main() int { return leak().len() }\n";
        let compiled_esc = ace_core::source::adapter::compile_language_source(
            escape_bad,
            "app::main",
            &[
                "ac.source.language.av/v1".to_string(),
                RUNTIME_TEXT_CAPABILITY.to_string(),
            ],
        )
        .expect("borrow-escape source parses/checks up to lowering/verify");
        let mir_esc = ace_lowering::lower_checked_ac_auto_package_with_init(
            &compiled_esc.checked,
            "d_main",
            1,
            &[],
        );
        let err_msg = match mir_esc {
            Err(e) => format!("{e:?}"),
            Ok(mir) => match ace_av_core::verify_mir(&mir) {
                Err(e) => format!("{e:?}"),
                Ok(_) => {
                    // Check per-unit verify_mir (matching the real AV pipeline).
                    let units = ace_av::cache::split_units(&mir).expect("split escape MIR");
                    let mut hit = None;
                    for u in units {
                        if let Err(e) = ace_av_core::verify_mir(&u) {
                            hit = Some(format!("{e:?}"));
                            break;
                        }
                    }
                    hit.expect("borrow escape must be rejected by verify_mir")
                }
            },
        };
        assert!(
            err_msg.to_lowercase().contains("borrow")
                || err_msg.to_lowercase().contains("escape")
                || err_msg.contains("rooted at this frame"),
            "expected mir.borrow-escape, got {err_msg}"
        );
    });
}

#[test]
fn v02_event_handler_scope_and_param_binding_in_auto() {
    run_on_big_stack(|| {
        let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "age-component")
            .expect("compile age-component profile");
        let ok_src = "node S {\n    msg Msg {\n        Set(int)\n    }\n    on {\n        .Set(count) -> {\n            .count = count\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
        let dup_src = "node S {\n    msg Msg {\n        Set(int, int)\n    }\n    on {\n        .Set(t, t) -> {\n            .count = t\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";

        let run_bind = |tag: &str, src: &str| -> String {
            let (shim, loader, _) = build_exact_pg_shim(&grammar, src);
            let main_src = format!(
                "use app.paged.paged_new\n\
use app.paged.paged_get\n\
use app.paged.paged_push\n\
use app.semantic_tree.build_child_index\n\
use app.semantic_tree.kind\n\
use app.semantic_tree.row_count\n\
use app.binding.bind_source\n\
use app.binding.decl_category\n\
use app.binding.parameter_decl\n\
use std.conv.from_int\n\
use std.time.mono_ms\n\
{loader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    let mods = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    paged_push(mods, 8)\n\
    push_str_bytes(mods, \"app.main\")\n\
    let links = paged_new()\n\
    if (!build_child_index(ast, links)) {{ return \"ERR links\" }}\n\
    var roots = paged_new()\n\
    paged_push(roots, 0)\n\
    var external = paged_new()\n\
    var decls = paged_new()\n\
    var uses = paged_new()\n\
    var mappings = paged_new()\n\
    var note = List<Str>.new()\n\
    var errors = List<int>.new()\n\
    var fuel = List<int>.new()\n\
    fuel.push(500000)\n\
    let rc = bind_source(pg, ast, links, src, mods, roots, false, external, decls, uses, mappings, note, errors, fuel, mono_ms() + 10000i64)\n\
    var param_decls = 0\n\
    var r = 0\n\
    for (r < row_count(ast)) {{\n\
        if (kind(pg, ast, r) == \"age-handler-param-name\" && decl_category(decls, r) == parameter_decl()) {{\n\
            param_decls = param_decls + 1\n\
        }}\n\
        r = r + 1\n\
    }}\n\
    return \"RC=\" + from_int(rc) + \" PARAMS=\" + from_int(param_decls)\n\
}}\n"
            );
            let mut files = domain_av_modules(&main_src);
            files.push(("syntax_program.at".into(), shim));
            files.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
            exec_auto_av(tag, &files).expect("AV binding run")
        };

        let ok_out = run_bind("v02_bind_handler_ok", ok_src);
        assert_eq!(
            ok_out, "RC=0 PARAMS=1",
            "expected handler param bound as parameter_decl(): {ok_out}"
        );

        let dup_out = run_bind("v02_bind_handler_dup", dup_src);
        assert!(
            dup_out.starts_with("RC=-10 "),
            "expected duplicate handler param rejected with bind_duplicate (-10), got: {dup_out}"
        );

        // F-05: handler param `leaked_p` declared in `.Set(leaked_p)` must NOT
        // leak into sibling handler `.Other()`.
        let leak_src = "node S {\n    msg Msg {\n        Set(int),\n        Other\n    }\n    on {\n        .Set(leaked_p) -> {\n            .count = leaked_p\n        }\n        .Other -> {\n            .count = leaked_p\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
        let leak_out = run_bind("v02_bind_handler_no_leak", leak_src);
        assert!(
            leak_out.starts_with("RC=-11 "),
            "expected leaked param in sibling handler rejected with bind_unresolved (-11), got: {leak_out}"
        );
    });
}

#[test]
fn v02_typecheck_handler_frame_and_propagation_contract() {
    run_on_big_stack(|| {
        let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "age-component")
            .expect("compile age-component profile");

        // 1. Real `age-handler-param-name` through `bind_source` + `infer_source`:
        // must NOT falsely trigger `inference_error()` (-114); until msg payload
        // typing seeds facts[row], it fails closed with `type_unknown()` (-20).
        let ok_src = "node S {\n    msg Msg {\n        Set(int)\n    }\n    on {\n        .Set(count) -> {\n            .count = count\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
        let (shim, loader, _) = build_exact_pg_shim(&grammar, ok_src);
        let main_param = format!(
            "use app.paged.paged_new\n\
use app.paged.paged_push\n\
use app.semantic_tree.build_child_index\n\
use app.binding.bind_source\n\
use app.typecheck.infer_source\n\
use std.conv.from_int\n\
use std.time.mono_ms\n\
{loader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    let mods = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    paged_push(mods, 8)\n\
    push_str_bytes(mods, \"app.main\")\n\
    let links = paged_new()\n\
    if (!build_child_index(ast, links)) {{ return \"ERR links\" }}\n\
    var roots = paged_new()\n\
    paged_push(roots, 0)\n\
    var external = paged_new()\n\
    var foreign_layouts = paged_new()\n\
    var decls = paged_new()\n\
    var uses = paged_new()\n\
    var mappings = paged_new()\n\
    var facts = paged_new()\n\
    var types = paged_new()\n\
    var note = List<Str>.new()\n\
    var errors = List<int>.new()\n\
    var fuel = List<int>.new()\n\
    fuel.push(500000)\n\
    let dl = mono_ms() + 10000i64\n\
    let brc = bind_source(pg, ast, links, src, mods, roots, false, external, decls, uses, mappings, note, errors, fuel, dl)\n\
    var tc_errors = List<int>.new()\n\
    let trc = infer_source(pg, ast, links, src, decls, uses, mappings, external, foreign_layouts, facts, types, tc_errors, fuel, dl)\n\
    return \"BRC=\" + from_int(brc) + \" TRC=\" + from_int(trc)\n\
}}\n"
        );
        let mut pfiles = typecheck_av_modules(&main_param);
        pfiles.push(("syntax_program.at".into(), shim));
        pfiles.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let pout =
            exec_auto_av("v02_tc_handler_param", &pfiles).expect("AV typecheck handler param");
        assert_eq!(
            pout, "BRC=0 TRC=-20",
            "expected bind ok and fail-closed type_unknown (-20, not inference_error -114): {pout}"
        );

        // 2. Bare `.?` inside an `age-on-widget-handler` MUST still be rejected
        // with `propagate_incompatible()` (-115) (F-01: handler is NOT an
        // enclosing function for propagation or return typing).
        let prop_shim = "\
pub fn n_rules(pg List<int>) int { return 4 }
pub fn rule_kind(i int) int { return i }
pub fn rule_name(pg List<int>, i int) Str {
    if (i == 0) { return \"program\" }
    if (i == 1) { return \"age-on-widget-handler\" }
    if (i == 2) { return \"postfix-step\" }
    if (i == 3) { return \"dotquestion\" }
    return \"\"
}
pub fn ast_kind_name(pg List<int>, k int) Str { return rule_name(pg, k) }
pub fn ast_kind_name_len(pg List<int>, k int) int { return rule_name(pg, k).len() }
pub fn ast_kind_is(pg List<int>, k int, name Str) bool { return rule_name(pg, k) == name }
pub fn field_name(pg List<int>, f int) Str { return \"\" }
pub fn field_name_len(pg List<int>, f int) int { return 0 }
pub fn field_name_is(pg List<int>, f int, name Str) bool { return false }
";
        let main_prop = "\
use app.paged.paged_new
use app.paged.paged_push
use app.semantic_tree.build_child_index
use app.typecheck.infer_source
use std.conv.from_int
use std.time.mono_ms
fn push_row(ast List<List<int>>, p int, k int) int {
    paged_push(ast, p); paged_push(ast, -1); paged_push(ast, k); paged_push(ast, 0)
    paged_push(ast, 0); paged_push(ast, 1); paged_push(ast, 0); paged_push(ast, 0)
    paged_push(ast, -1); paged_push(ast, -1)
    return 0
}
fn main() Str {
    let pg = List<int>.new()
    let ast = paged_new()
    let src = paged_new()
    push_row(ast, -1, 0)
    push_row(ast, 0, 1)
    push_row(ast, 1, 2)
    push_row(ast, 2, 3)
    paged_push(src, 46); paged_push(src, 63)
    let links = paged_new()
    if (!build_child_index(ast, links)) { return \"ERR links\" }
    var decls = paged_new()
    var uses = paged_new()
    var i = 0
    for (i < 4) {
        paged_push(decls, 0); paged_push(decls, -1); paged_push(decls, -1)
        paged_push(uses, -1)
        i = i + 1
    }
    var mappings = paged_new()
    var external = paged_new()
    var foreign_layouts = paged_new()
    var facts = paged_new()
    var types = paged_new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(100000)
    let trc = infer_source(pg, ast, links, src, decls, uses, mappings, external, foreign_layouts, facts, types, errors, fuel, mono_ms() + 10000i64)
    return \"TRC=\" + from_int(trc)
}
";
        let mut prop_files = typecheck_av_modules(main_prop);
        prop_files.push(("syntax_program.at".into(), prop_shim.into()));
        prop_files.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let prop_out =
            exec_auto_av("v02_tc_handler_bare_prop", &prop_files).expect("AV handler bare .?");
        assert_eq!(
            prop_out, "TRC=-115",
            "expected bare .? inside age-on-widget-handler rejected with propagate_incompatible (-115): {prop_out}"
        );
    });
}

/// Unit test of `corpus.rs::compare_frontends` using synthetic observations
/// (verifies altered spans and swapped diagnostic codes fail closed, and
/// unverified generated/host legs remain disclosed).
#[test]
fn v03_error_copy_detection_via_corpus_comparator() {
    use super::corpus::{
        compare_frontends, CheckKey, DiagnosticEntry, ExecutionIdentity, ExecutionStatus,
        FrontendExecutor, FrontendObservation, ParseStage,
    };

    let key = CheckKey {
        case_id: "m4.1425.domain.add-event".into(),
        check_id: "domain.event.bool-vs-arity".into(),
        source_file: "domain_event_fixture.at".into(),
        sibling_files: vec![],
        syntax: "age-component".into(),
        source_sha256: "1".repeat(64),
        oracle_sha256: "2".repeat(64),
    };
    let mk = |exec: FrontendExecutor, code: &str, start: usize, end: usize| FrontendObservation {
        key: key.clone(),
        identity: ExecutionIdentity {
            frontend: exec,
            entrypoint: "m4::domain".into(),
            build_version: "aace-dev@2ff93402e".into(),
            platform: ExecutionIdentity::current_platform(),
            profile: "age-component".into(),
            grammar_sha256: "0".repeat(64),
            status: ExecutionStatus::Executed,
        },
        stage: ParseStage::ParseError,
        canonical_cst: String::new(),
        diagnostics: vec![DiagnosticEntry {
            start,
            end,
            message: code.into(),
        }],
        lossless: false,
    };

    let rust_ref = [mk(
        FrontendExecutor::RustReference,
        "source.age.component-event",
        28,
        36,
    )];
    let hw_ok = [mk(
        FrontendExecutor::HandwrittenAutoAv,
        "source.age.component-event",
        28,
        36,
    )];
    let report_ok = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &rust_ref,
        &hw_ok,
        None,
        false,
    );
    assert!(
        report_ok.is_pair_clean(),
        "expected clean pair: {report_ok:?}"
    );
    assert!(
        !report_ok.is_full_m4_pass(),
        "unverified generated/host leg must stay disclosed, not full pass"
    );

    let hw_bad_span = [mk(
        FrontendExecutor::HandwrittenAutoAv,
        "source.age.component-event",
        29,
        36,
    )];
    let report_bad_span = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &rust_ref,
        &hw_bad_span,
        None,
        false,
    );
    assert!(
        !report_bad_span.is_pair_clean(),
        "altered span must fail comparator"
    );

    let hw_bad_code = [mk(
        FrontendExecutor::HandwrittenAutoAv,
        "source.type-mismatch",
        28,
        36,
    )];
    let report_bad_code = compare_frontends(
        FrontendExecutor::RustReference,
        FrontendExecutor::HandwrittenAutoAv,
        &rust_ref,
        &hw_bad_code,
        None,
        false,
    );
    assert!(
        !report_bad_code.is_pair_clean(),
        "swapped diagnostic code must fail comparator"
    );
}

// ---------------------------------------------------------------------------
// V-03: Declarative domain roles (`cfg-`, AGE, UI, prefixless custom) & isolation
// ---------------------------------------------------------------------------

#[test]
fn v03_declarative_domain_role_table_and_isolation() {
    run_on_big_stack(|| {
        let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "age-component")
            .expect("compile age-component profile");
        let cfg_grammar = ace_syntax_grammar::compile_profile_overlay(
            AUTO_SOURCE_GRAMMAR,
            Some("config-document"),
            &[AUTO_CONFIG_OVERLAY],
        )
        .expect("compile config-document with auto-config overlay");
        let cfg_src = "host: \"localhost\"\nport: 8080\n";
        let (cfg_shim, cfg_loader, cfg_summary) = build_exact_pg_shim(&cfg_grammar, cfg_src);
        assert!(
            cfg_summary.iter().any(|(k, ..)| k == "cfg-pair"),
            "expected real cfg-pair row from auto-config overlay"
        );
        let cfg_main = format!(
            "use app.paged.paged_new\n\
use app.paged.paged_push\n\
use app.domains.domain_classify_by_roles\n\
use std.time.mono_ms\n\
{cfg_loader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    var fuel = List<int>.new(); fuel.push(100000)\n\
    let dl = mono_ms() + 10000i64\n\
    var allowed = List<Str>.new()\n\
    allowed.push(\"cfg-entry\"); allowed.push(\"cfg-setting\"); allowed.push(\"age-node\")\n\
    var rules = List<Str>.new()\n\
    rules.push(\"cfg-pair\"); rules.push(\"age-node-c-item\")\n\
    var roles_v1 = List<Str>.new()\n\
    roles_v1.push(\"cfg-entry\"); roles_v1.push(\"age-node\")\n\
    var roles_v2 = List<Str>.new()\n\
    roles_v2.push(\"cfg-setting\"); roles_v2.push(\"age-node\")\n\
    var sources = List<Str>.new()\n\
    sources.push(\"config-map\"); sources.push(\"age-map\")\n\
    var empty_r = List<Str>.new(); var empty_ro = List<Str>.new(); var empty_s = List<Str>.new()\n\
    return \"C1\\n\" + domain_classify_by_roles(pg, ast, rules, roles_v1, allowed, sources, fuel, dl) + \"C2\\n\" + domain_classify_by_roles(pg, ast, rules, roles_v2, allowed, sources, fuel, dl) + \"CE=[\" + domain_classify_by_roles(pg, ast, empty_r, empty_ro, allowed, empty_s, fuel, dl) + \"]\\n\"\n\
}}\n"
        );
        let mut cfg_files = domain_av_modules(&cfg_main);
        cfg_files.push(("syntax_program.at".into(), cfg_shim));
        cfg_files.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let cfg_out = exec_auto_av("v03_real_cfg_overlay_roles", &cfg_files)
            .expect("AV real config-document overlay role toggle");
        let (c1, rest) = cfg_out.split_once("C2\n").expect("C1/C2 marker");
        let (c2, ce) = rest.split_once("CE=[").expect("CE marker");
        assert!(c1.contains("cfg-pair cfg-entry config-map "), "{cfg_out}");
        assert!(!c1.contains("cfg-setting"), "{cfg_out}");
        assert!(c2.contains("cfg-pair cfg-setting config-map "), "{cfg_out}");
        assert!(!c2.contains("cfg-entry"), "{cfg_out}");
        assert_eq!(
            ce.trim(),
            "]",
            "empty role map must not guess cfg- prefix:\n{cfg_out}"
        );

        // Parse a real node + ordinary function so both domain and ordinary rows live
        // in the same AST. A custom grammar supplies the prefixless `widget_box` and
        // `ui-box` rule names so the mapping toggle actually hits parsed rows (T-02b ④).
        let custom_grammar = r#"grammar(name: "custom-ui", revision: 1, newline: false) {
    tokens {
        ws(trivia: true) { charset: " \t\r\n" }
        kw-box { literal: "box" }
        kw-lbl { literal: "lbl" }
        kw-fn { literal: "fn" }
        lbrace { literal: "{" }
        rbrace { literal: "}" }
        ident { charset: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_", cont: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_" }
    }
    rules {
        program { many { item() {} } }
        item {
            alt { ui-box() {} }
            alt { widget_box() {} }
            alt { fn-item() {} }
        }
        ui-box { kw-box() {} ident(field: "name") lbrace() {} rbrace() {} }
        widget_box { kw-lbl() {} ident(field: "name") lbrace() {} rbrace() {} }
        fn-item { kw-fn() {} ident(field: "name") lbrace() {} rbrace() {} }
    }
}"#;
        let custom_prog =
            ace_syntax_grammar::compile(custom_grammar).expect("compile custom-ui grammar");
        let src = "box Card {}\nlbl Panel {}\nfn keep_me {}\n";
        let (shim, loader, summary) = build_exact_pg_shim(&custom_prog, src);
        assert!(
            summary.iter().any(|(k, ..)| k == "ui-box"),
            "real ui-box row expected in AST"
        );
        assert!(
            summary.iter().any(|(k, ..)| k == "widget_box"),
            "real widget_box row expected in AST"
        );
        assert!(
            summary.iter().any(|(k, ..)| k == "fn-item"),
            "real fn-item row expected in AST"
        );
        let _ = grammar;

        let main_src = format!(
            "use app.paged.paged_new\n\
use app.paged.paged_push\n\
use app.domains.domain_validate_roles\n\
use app.domains.domain_classify_by_roles\n\
use std.conv.from_int\n\
use std.time.mono_ms\n\
{loader}\n\
fn main() Str {{\n\
    let pg = List<int>.new()\n\
    let ast = paged_new()\n\
    let src = paged_new()\n\
    load_rows(ast)\n\
    load_src(src)\n\
    var fuel = List<int>.new(); fuel.push(100000)\n\
    let dl = mono_ms() + 10000i64\n\
    var allowed = List<Str>.new()\n\
    allowed.push(\"cfg-entry\"); allowed.push(\"cfg-setting\"); allowed.push(\"age-node\"); allowed.push(\"ui-panel\"); allowed.push(\"panel-v1\"); allowed.push(\"panel-v2\")\n\
    // 1. Valid multi-source table (cfg-, AGE, UI, prefixless custom).\n\
    var r1 = List<Str>.new()\n\
    r1.push(\"cfg-pair\"); r1.push(\"age-node-c-item\"); r1.push(\"ui-box\"); r1.push(\"widget_box\")\n\
    var ro1 = List<Str>.new()\n\
    ro1.push(\"cfg-entry\"); ro1.push(\"age-node\"); ro1.push(\"ui-panel\"); ro1.push(\"panel-v1\")\n\
    var s1 = List<Str>.new()\n\
    s1.push(\"config-map\"); s1.push(\"age-map\"); s1.push(\"ui-map\"); s1.push(\"custom-map\")\n\
    var out = \"V1\\n\" + domain_classify_by_roles(pg, ast, r1, ro1, allowed, s1, fuel, dl)\n\
    // 2. Toggle role of custom/cfg rule -> age-node stays identical, ordinary fn-item untouched.\n\
    var ro2 = List<Str>.new()\n\
    ro2.push(\"cfg-setting\"); ro2.push(\"age-node\"); ro2.push(\"ui-panel\"); ro2.push(\"panel-v2\")\n\
    out = out + \"V2\\n\" + domain_classify_by_roles(pg, ast, r1, ro2, allowed, s1, fuel, dl)\n\
    // 2b. Toggle back -> identical to V1.\n\
    out = out + \"V1B\\n\" + domain_classify_by_roles(pg, ast, r1, ro1, allowed, s1, fuel, dl)\n\
    // 3. Empty role map must produce ZERO rows (proves no prefix guessing!).\n\
    var re = List<Str>.new(); var roe = List<Str>.new(); var se = List<Str>.new()\n\
    out = out + \"EMPTY=[\" + domain_classify_by_roles(pg, ast, re, roe, allowed, se, fuel, dl) + \"]\\n\"\n\
    // 4. Invalid configs fail closed with exact error codes.\n\
    var rm = List<Str>.new(); rm.push(\"cfg-pair\")\n\
    var rom = List<Str>.new(); rom.push(\"\")\n\
    var em = List<Str>.new()\n\
    let rc_miss = domain_validate_roles(rm, rom, allowed, em)\n\
    out = out + \"MISS=\" + from_int(rc_miss) + \":\" + em.get(0) + \"\\n\"\n\
    var ru = List<Str>.new(); ru.push(\"widget_box\")\n\
    var rou = List<Str>.new(); rou.push(\"bogus\")\n\
    var eu = List<Str>.new()\n\
    let rc_unk = domain_validate_roles(ru, rou, allowed, eu)\n\
    out = out + \"UNK=\" + from_int(rc_unk) + \":\" + eu.get(0) + \"\\n\"\n\
    var rd = List<Str>.new(); rd.push(\"widget_box\"); rd.push(\"widget_box\")\n\
    var rod = List<Str>.new(); rod.push(\"panel-v1\"); rod.push(\"panel-v2\")\n\
    var ed = List<Str>.new()\n\
    let rc_dup = domain_validate_roles(rd, rod, allowed, ed)\n\
    out = out + \"DUP=\" + from_int(rc_dup) + \":\" + ed.get(0) + \"\\n\"\n\
    var rc = List<Str>.new(); rc.push(\"widget_box\"); rc.push(\"other_box\")\n\
    var roc = List<Str>.new(); roc.push(\"panel-v1\"); roc.push(\"Panel-V1\")\n\
    var ec = List<Str>.new()\n\
    let rc_cc = domain_validate_roles(rc, roc, allowed, ec)\n\
    out = out + \"CASE=\" + from_int(rc_cc) + \":\" + ec.get(0) + \"\\n\"\n\
    var ri = List<Str>.new(); ri.push(\"widget_box\")\n\
    var roi = List<Str>.new(); roi.push(\"bad role!\")\n\
    var ei = List<Str>.new()\n\
    let rc_id = domain_validate_roles(ri, roi, allowed, ei)\n\
    out = out + \"ID=\" + from_int(rc_id) + \":\" + ei.get(0) + \"\\n\"\n\
    // 4b. Whitespace/newline in rule/source labels fails closed.\n\
    var rw = List<Str>.new(); rw.push(\"widget box\")\n\
    var row2 = List<Str>.new(); row2.push(\"panel-v1\")\n\
    var ew = List<Str>.new()\n\
    let rc_ws = domain_validate_roles(rw, row2, allowed, ew)\n\
    out = out + \"WS=\" + from_int(rc_ws) + \":\" + ew.get(0) + \"\\n\"\n\
    // 5. Invalid table passed to classify fails closed with zero partial ROLE-ROW.\n\
    var s_dup = List<Str>.new(); s_dup.push(\"custom-map\"); s_dup.push(\"custom-map\")\n\
    out = out + \"FAIL_CLOSED=\" + domain_classify_by_roles(pg, ast, rd, rod, allowed, s_dup, fuel, dl)\n\
    return out\n\
}}\n"
        );
        let mut files = domain_av_modules(&main_src);
        files.retain(|(n, _)| n != "syntax_program.at" && n != "source_ast.at");
        files.push(("syntax_program.at".into(), shim));
        files.push(("source_ast.at".into(), SOURCE_AST_SHIM.into()));
        let out = exec_auto_av("v03_declarative_domain_roles", &files)
            .expect("AV domain role validation");
        // V-02 (T-02b ④): actual toggling differs and toggling back restores.
        let after_v1 = out.strip_prefix("V1\n").expect("V1 marker");
        let (v1, rest) = after_v1.split_once("V2\n").expect("V2 marker");
        let (v2, rest2) = rest.split_once("V1B\n").expect("V1B marker");
        let (v1b, tail) = rest2.split_once("EMPTY=[").expect("EMPTY marker");
        assert!(
            v1.contains("ui-box ui-panel ui-map"),
            "V1 must classify real ui-box row:\n{out}"
        );
        assert!(
            v1.contains("widget_box panel-v1 custom-map"),
            "V1 must classify real widget_box row:\n{out}"
        );
        assert!(
            !v1.contains("fn-item"),
            "ordinary fn-item must not be classified:\n{out}"
        );
        assert_ne!(
            v1, v2,
            "A != B required (real widget_box row role must differ):\n{out}"
        );
        assert!(
            v2.contains("widget_box panel-v2 custom-map"),
            "V2 must read the toggled widget_box role:\n{out}"
        );
        assert!(
            v2.contains("ui-box ui-panel ui-map"),
            "unchanged ui-box role must stay:\n{out}"
        );
        assert_eq!(v1, v1b, "A == A_back required:\n{out}");
        assert!(tail.contains("WS=-2:domain.role.invalid-id"), "{out}");
        assert!(
            !out.contains("fn-item"),
            "ordinary fn-item must never be classified as domain row:\n{out}"
        );
        assert!(
            !out.contains("return-stmt"),
            "ordinary return-stmt must never be classified as domain row:\n{out}"
        );
        assert!(out.contains("EMPTY=[]\n"), "{out}");
        assert!(out.contains("MISS=-1:domain.role.missing\n"), "{out}");
        assert!(out.contains("UNK=-3:domain.role.unknown-role\n"), "{out}");
        assert!(out.contains("DUP=-4:domain.role.duplicate-rule\n"), "{out}");
        assert!(out.contains("CASE=-5:domain.role.case-conflict\n"), "{out}");
        assert!(out.contains("ID=-2:domain.role.invalid-id\n"), "{out}");
        assert!(
            out.contains("FAIL_CLOSED=ERROR domain.role.duplicate-rule"),
            "{out}"
        );
        let fail_tail = out.split("FAIL_CLOSED=").nth(1).unwrap_or("");
        assert!(
            !fail_tail.contains("ROLE-ROW"),
            "fail-closed must emit zero partial rows:\n{out}"
        );
    });
}
