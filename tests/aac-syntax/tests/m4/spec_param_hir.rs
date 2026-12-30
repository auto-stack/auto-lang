//! PLAN-1446: fast in-process verification of `aac/hir/core_records.at`'s
//! closed-world spec witness enum shape registration over real parsed AST rows.

use std::rc::Rc;

use ace_aac_syntax_conformance::{BUDGET, DIGEST_SOURCE, PAGED_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_syntax_grammar::compile_profile;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText};
use ace_syntax_runtime::program::{
    Budget as SyntaxBudget, GrammarProgram, RULE_KIND_BASE, TOKEN_KIND_BASE,
};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const SEMANTIC_TREE: &str = include_str!("../../../../aac/semantics/semantic_tree.at");
const BINDING_AT: &str = include_str!("../../../../aac/semantics/binding.at");
const TYPES_AT: &str = include_str!("../../../../aac/semantics/types.at");
const SPECS_AT: &str = include_str!("../../../../aac/semantics/specs.at");
const NUMERIC_LITERAL_AT: &str = include_str!("../../../../aac/semantics/numeric_literal.at");
const CORE_OPS_AT: &str = include_str!("../../../../aac/hir/core_ops.at");
const CORE_RECORDS_AT: &str = include_str!("../../../../aac/hir/core_records.at");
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

struct SliceTokenText<'a>(&'a [u8]);

impl CtxTokenText for SliceTokenText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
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

fn build_exact_pg_shim(
    grammar: &GrammarProgram,
    source: &str,
) -> (String, String, Vec<(String, i32)>) {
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
    assert!(parsed.tree.diags.is_empty(), "diags: {:?}", parsed.tree.diags);

    let mut rule_names: Vec<String> = Vec::new();
    let mut intern_rule = |name: &str| -> i32 {
        if let Some(i) = rule_names.iter().position(|r| r == name) {
            i as i32
        } else {
            rule_names.push(name.to_string());
            (rule_names.len() - 1) as i32
        }
    };
    let mut field_names: Vec<String> = Vec::new();
    let mut intern_field = |name: &str| -> i32 {
        if let Some(i) = field_names.iter().position(|f| f == name) {
            i as i32
        } else {
            field_names.push(name.to_string());
            (field_names.len() - 1) as i32
        }
    };
    let mut rows: Vec<[i32; 10]> = Vec::new();
    let mut summary: Vec<(String, i32)> = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn visit(
        grammar: &GrammarProgram,
        tree: &ace_syntax_runtime::cst::CstTree,
        node: u32,
        field: u32,
        parent: i32,
        rows: &mut Vec<[i32; 10]>,
        summary: &mut Vec<(String, i32)>,
        intern_rule: &mut impl FnMut(&str) -> i32,
        intern_field: &mut impl FnMut(&str) -> i32,
    ) {
        let info = tree.node(node);
        if info.flags & ace_syntax_runtime::cst::FLAG_TRIVIA != 0 {
            return;
        }
        let kind_name = if info.kind == u32::MAX - 1 {
            "error"
        } else if info.kind == u32::MAX - 2 {
            "missing"
        } else if info.kind == u32::MAX - 3 {
            "call"
        } else if info.kind == u32::MAX - 4 {
            "postfix"
        } else if info.kind >= RULE_KIND_BASE {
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
        rows.push([parent, field_id, r_id, info.flags as i32, st as i32, en as i32, 0, 0, -1, -1]);
        summary.push((kind_name.to_string(), row_idx));
        let mut children = Vec::new();
        tree.for_each_child(node, |c, f| children.push((c, f)));
        for (c, f) in children {
            visit(grammar, tree, c, f, row_idx, rows, summary, intern_rule, intern_field);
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
    shim.push_str(&format!("pub fn n_rules(pg List<int>) int {{ return {} }}\n", rule_names.len()));
    shim.push_str("pub fn rule_kind(i int) int { return i }\n");
    shim.push_str("pub fn rule_name(pg List<int>, i int) Str {\n");
    for (i, r) in rule_names.iter().enumerate() {
        shim.push_str(&format!("    if (i == {i}) {{ return {} }}\n", auto_str_lit(r)));
    }
    shim.push_str("    return \"\"\n}\n");
    shim.push_str("pub fn ast_kind_name(pg List<int>, k int) Str { return rule_name(pg, k) }\n");
    shim.push_str("pub fn ast_kind_name_len(pg List<int>, k int) int { return rule_name(pg, k).len() }\n");
    shim.push_str("pub fn ast_kind_is(pg List<int>, k int, name Str) bool { return rule_name(pg, k) == name }\n");
    shim.push_str("pub fn field_name(pg List<int>, f int) Str {\n");
    for (i, f) in field_names.iter().enumerate() {
        shim.push_str(&format!("    if (f == {i}) {{ return {} }}\n", auto_str_lit(f)));
    }
    shim.push_str("    return \"\"\n}\n");
    shim.push_str("pub fn field_name_len(pg List<int>, f int) int { return field_name(pg, f).len() }\n");
    shim.push_str("pub fn field_name_is(pg List<int>, f int, name Str) bool { return field_name(pg, f) == name }\n");

    let mut loader = String::new();
    loader.push_str("fn push_str_bytes(out List<List<int>>, s Str) int {\n");
    loader.push_str("    var i = 0\n    for (i < s.len()) {\n");
    loader.push_str("        paged_push(out, s.char_at(i).to_codepoint())\n        i = i + 1\n    }\n    return 0\n}\n");
    loader.push_str("fn load_rows(ast List<List<int>>) int {\n");
    for r in &rows {
        loader.push_str(&format!(
            "    paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {}); paged_push(ast, {})\n",
            r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9]
        ));
    }
    loader.push_str("    return 0\n}\n");
    loader.push_str(&format!("fn load_src(src List<List<int>>) int {{ return push_str_bytes(src, {}) }}\n", auto_str_lit(source)));
    (shim, loader, summary)
}

fn run_av_str(files: Vec<(String, String)>) -> String {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&files);
    let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> =
        std::collections::BTreeMap::new();
    for inp in raw_std_inputs {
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
    for (_, src) in &files {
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
    let mut inputs: Vec<PackageModuleInput> = by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect();
    for (name, source) in &files {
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
    .expect("compile AV modules");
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
    .expect("lower checked package");
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).expect("split units");
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified = ace_av_core::verify_mir(&unit).expect("verify_mir");
        let abc = ace_av_core::encode_abc(verified.module()).expect("encode_abc");
        let decoded = ace_av_core::decode_abc(&abc.to_flat()).expect("decode_abc");
        let loaded =
            ace_av_core::verify_abc(decoded, &verified.module().owner).expect("verify_abc");
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1).expect("admit_unit"),
        ));
    }
    let snap =
        ace_av_core::program_snapshot::ProgramSnapshot::link(codes, entry, 1).expect("link");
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
        .expect("execute_program_platform");
        (o, t)
    };
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).expect("utf8"),
        other => panic!("expected Str outcome, got {other:?}"),
    }
}

#[test]
fn core_records_registers_witness_enums_and_skips_zero_witness_specs() {
    let handle = std::thread::Builder::new()
        .name("m4-1446-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let source = "\
spec Base {
    fn tag() int
}
spec Sub : Base {
    fn extra() int
}
spec EmptySpec {
    fn tag() int
}
type GoodA as Sub {
    n int
    fn tag() int { return self.n }
    fn extra() int { return self.n }
}
type GoodB as Base {
    n int
    fn tag() int { return self.n * 2 }
}
type Bad {
    n int
    fn tag() int { return self.n }
}
";
            let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "aac").expect("compile aac profile");
            let (shim, loader, summary) = build_exact_pg_shim(&grammar, source);
            let spec_rows: Vec<i32> = summary
                .iter()
                .filter(|(k, _)| k == "spec-item")
                .map(|(_, r)| *r)
                .collect();
            let type_rows: Vec<i32> = summary
                .iter()
                .filter(|(k, _)| k == "type-item")
                .map(|(_, r)| *r)
                .collect();
            assert_eq!(spec_rows.len(), 3);
            assert_eq!(type_rows.len(), 3);
            let (base_row, sub_row, empty_row) = (spec_rows[0], spec_rows[1], spec_rows[2]);
            let (a_row, b_row, bad_row) = (type_rows[0], type_rows[1], type_rows[2]);

            let main_src = format!(
                "\
use app.paged.paged_new
use app.paged.paged_push
use app.paged.paged_set
use app.binding.type_decl
use app.semantic_tree.build_child_index
use app.semantic_tree.row_count
use app.types.nominal_kind
use app.types.init_types
use app.types.intern_type
use app.core_records.core_value_type
use app.core_records.enum_arm_count
use app.core_records.register_spec_witness_shapes
use app.core_records.spec_witness_arm_index
use std.conv.from_int
use std.time.mono_ms
{loader}
fn main() Str {{
    var pg = List<int>.new()
    var ast = paged_new()
    var src = paged_new()
    load_rows(ast)
    load_src(src)
    var links = paged_new()
    build_child_index(ast, links)
    let count = row_count(ast)
    var decls = paged_new()
    var facts = paged_new()
    var i = 0
    for (i < count) {{
        var d = 0
        for (d < 3) {{ paged_push(decls, -1); d = d + 1 }}
        paged_push(facts, 0)
        i = i + 1
    }}
    var types = paged_new()
    init_types(types)
    var fuel = List<int>.new()
    fuel.push(1000000)
    let dl = mono_ms() + 10000i64
    let base_lane = intern_type(types, nominal_kind(), {base_row}, 0, fuel, dl)
    let sub_lane = intern_type(types, nominal_kind(), {sub_row}, 0, fuel, dl)
    let empty_lane = intern_type(types, nominal_kind(), {empty_row}, 0, fuel, dl)
    let a_lane = intern_type(types, nominal_kind(), {a_row}, 0, fuel, dl)
    let b_lane = intern_type(types, nominal_kind(), {b_row}, 0, fuel, dl)
    let bad_lane = intern_type(types, nominal_kind(), {bad_row}, 0, fuel, dl)
    paged_set(facts, {base_row}, base_lane)
    paged_set(facts, {sub_row}, sub_lane)
    paged_set(facts, {empty_row}, empty_lane)
    paged_set(facts, {a_row}, a_lane)
    paged_set(facts, {b_row}, b_lane)
    paged_set(facts, {bad_row}, bad_lane)
    paged_set(decls, {a_row} * 3, type_decl())
    paged_set(decls, {b_row} * 3, type_decl())
    paged_set(decls, {bad_row} * 3, type_decl())
    var records = paged_new()
    paged_push(records, a_lane); paged_push(records, 0); paged_push(records, {a_row})
    paged_push(records, b_lane); paged_push(records, 0); paged_push(records, {b_row})
    paged_push(records, bad_lane); paged_push(records, 0); paged_push(records, {bad_row})
    let rc = register_spec_witness_shapes(pg, ast, links, src, decls, facts, types, records, fuel, dl)
    var base_ok = 0
    if (core_value_type(records, base_lane)) {{ base_ok = 1 }}
    var empty_ok = 0
    if (core_value_type(records, empty_lane)) {{ empty_ok = 1 }}
    return from_int(rc) + \"|\" + from_int(enum_arm_count(records, base_lane)) + \"|\" + from_int(spec_witness_arm_index(records, base_lane, a_lane)) + \"|\" + from_int(spec_witness_arm_index(records, base_lane, b_lane)) + \"|\" + from_int(spec_witness_arm_index(records, base_lane, bad_lane)) + \"|\" + from_int(enum_arm_count(records, sub_lane)) + \"|\" + from_int(spec_witness_arm_index(records, sub_lane, a_lane)) + \"|\" + from_int(spec_witness_arm_index(records, sub_lane, b_lane)) + \"|\" + from_int(enum_arm_count(records, empty_lane)) + \"|\" + from_int(base_ok) + \"|\" + from_int(empty_ok)
}}
"
            );
            let files = vec![
                ("digest.at".into(), DIGEST_SOURCE.into()),
                ("paged.at".into(), PAGED_SOURCE.into()),
                ("platform_data.at".into(), PLATFORM_DATA_PLACEHOLDER.into()),
                ("syntax_program.at".into(), shim),
                ("source_ast.at".into(), SOURCE_AST_SHIM.into()),
                ("semantic_frontend.at".into(), SEMANTIC_FRONTEND_SHIM.into()),
                ("semantic_tree.at".into(), SEMANTIC_TREE.into()),
                ("binding.at".into(), BINDING_AT.into()),
                ("types.at".into(), TYPES_AT.into()),
                ("specs.at".into(), SPECS_AT.into()),
                ("numeric_literal.at".into(), NUMERIC_LITERAL_AT.into()),
                ("core_ops.at".into(), CORE_OPS_AT.into()),
                ("core_records.at".into(), CORE_RECORDS_AT.into()),
                ("main.at".into(), main_src),
            ];
            let got = run_av_str(files);
            assert_eq!(got, "0|2|0|1|-1|1|0|-1|-1|1|0");
        })
        .expect("spawn stack thread");
    handle.join().expect("thread panicked");
}
