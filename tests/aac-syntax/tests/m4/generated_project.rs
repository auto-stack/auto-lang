//! PLAN-1428: M4 generated project path — two-file directory compilation,
//! real f-string captures and size/UTF-8 boundaries.
//!
//! AV cases keep their closure reachable from the entry so each case stays
//! within the per-case budget; full two-file ABC execution and large-file
//! parsing run through the explicitly prepared native driver
//! (`prepare-m4-project`), matching the 1424 precedent.

use std::collections::BTreeMap;

use ace_aac_syntax_conformance::{
    m4_profiles::{assemble_profile_files, fixture_profile_files},
    scratch, BUDGET,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::LinuxPlatformIo;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const SOURCE_CATALOG: &str = include_str!("../../../../aac/source/source_catalog.at");
const SOURCE_POSITION: &str = include_str!("../../../../aac/source/source_position.at");
const SEMANTIC_TREE: &str = include_str!("../../../../aac/semantics/semantic_tree.at");

pub(crate) const CORE_HIR_DEPS: &[(&str, &str)] = &[
    (
        "atom_data.at",
        include_str!("../../../../aac/support/atom_data.at"),
    ),
    (
        "core_index.at",
        include_str!("../../../../aac/support/core_index.at"),
    ),
    (
        "digest.at",
        include_str!("../../../../aac/support/digest.at"),
    ),
    (
        "binding.at",
        include_str!("../../../../aac/semantics/binding.at"),
    ),
    (
        "choices.at",
        include_str!("../../../../aac/semantics/choices.at"),
    ),
    (
        "float_literal.at",
        include_str!("../../../../aac/semantics/float_literal.at"),
    ),
    (
        "foreign_contract.at",
        include_str!("../../../../aac/semantics/foreign_contract.at"),
    ),
    (
        "foreign_json.at",
        include_str!("../../../../aac/semantics/foreign_json.at"),
    ),
    (
        "initializers.at",
        include_str!("../../../../aac/semantics/initializers.at"),
    ),
    (
        "nominal_layout.at",
        include_str!("../../../../aac/semantics/nominal_layout.at"),
    ),
    (
        "numeric_literal.at",
        include_str!("../../../../aac/semantics/numeric_literal.at"),
    ),
    (
        "patterns.at",
        include_str!("../../../../aac/semantics/patterns.at"),
    ),
    (
        "specs.at",
        include_str!("../../../../aac/semantics/specs.at"),
    ),
    (
        "typecheck.at",
        include_str!("../../../../aac/semantics/typecheck.at"),
    ),
    (
        "types.at",
        include_str!("../../../../aac/semantics/types.at"),
    ),
    (
        "core_atom_bound.at",
        include_str!("../../../../aac/hir/core_atom_bound.at"),
    ),
    (
        "core_globals.at",
        include_str!("../../../../aac/hir/core_globals.at"),
    ),
    (
        "core_hir.at",
        include_str!("../../../../aac/hir/core_hir.at"),
    ),
    (
        "core_ops.at",
        include_str!("../../../../aac/hir/core_ops.at"),
    ),
    (
        "core_records.at",
        include_str!("../../../../aac/hir/core_records.at"),
    ),
    (
        "base_abc.at",
        include_str!("../../../../aac/mir/base_abc.at"),
    ),
    ("base_ir.at", include_str!("../../../../aac/mir/base_ir.at")),
    (
        "lower_base.at",
        include_str!("../../../../aac/mir/lower_base.at"),
    ),
    (
        "verify_base.at",
        include_str!("../../../../aac/mir/verify_base.at"),
    ),
];

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1428-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

pub(crate) fn retain_reachable_std_inputs(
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

/// Drop app modules the entry does not transitively `use` (closure trimming
/// keeps the debug AV compile inside the per-case budget without changing
/// any oracle).
pub(crate) fn retain_reachable_app_files(files: Vec<(String, String)>) -> Vec<(String, String)> {
    let by_id: BTreeMap<String, (String, String)> = files
        .into_iter()
        .map(|(name, src)| {
            (
                name.strip_suffix(".at").unwrap_or(&name).to_string(),
                (name, src),
            )
        })
        .collect();
    let refs = |src: &str| -> Vec<String> {
        let mut out = Vec::new();
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use app.") {
                if let Some(id) = rest.split('.').next() {
                    let id = id.trim();
                    if !id.is_empty() {
                        out.push(id.to_string());
                    }
                }
            }
        }
        out
    };
    let mut queue = vec!["main".to_string()];
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some((_, src)) = by_id.get(&id) {
            queue.extend(refs(src));
        }
    }
    by_id
        .into_values()
        .filter(|(name, _)| keep.contains(name.strip_suffix(".at").unwrap_or(name)))
        .collect()
}

fn generated_auto_modules() -> Vec<(String, String)> {
    let files = fixture_profile_files("auto").expect("auto fixture bundle");
    let (_bundle, mut closure) = assemble_profile_files("auto", &files).expect("assemble auto");
    closure.push((
        "source_position.at".to_string(),
        SOURCE_POSITION.to_string(),
    ));
    closure
}

pub(crate) fn generated_profile_modules() -> Vec<(String, String)> {
    let files = fixture_profile_files("aac").expect("aac fixture bundle");
    let (_bundle, mut closure) = assemble_profile_files("aac", &files).expect("assemble aac");
    closure.push((
        "paged_file.at".to_string(),
        ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string(),
    ));
    closure.push(("source_catalog.at".to_string(), SOURCE_CATALOG.to_string()));
    closure.push((
        "source_position.at".to_string(),
        SOURCE_POSITION.to_string(),
    ));
    closure.push(("semantic_tree.at".to_string(), SEMANTIC_TREE.to_string()));
    closure
}

/// PLAN-1431: the same project closure for an explicitly named profile
/// (e.g. `age-component`); the binder/type-checker modules ride along because
/// the diagnostics module imports them.
pub(crate) fn project_closure_for(profile: &str) -> Vec<(String, String)> {
    use ace_aac_syntax_conformance::m4_profiles::{assemble_profile_files, fixture_profile_files};
    let files = fixture_profile_files(profile).expect("profile fixture bundle");
    let (_bundle, mut mods) = assemble_profile_files(profile, &files).expect("assemble profile");
    mods.push((
        "paged_file.at".to_string(),
        ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string(),
    ));
    mods.push(("source_catalog.at".to_string(), SOURCE_CATALOG.to_string()));
    mods.push(("source_position.at".to_string(), SOURCE_POSITION.to_string()));
    mods.push(("semantic_tree.at".to_string(), SEMANTIC_TREE.to_string()));
    for (name, src) in CORE_HIR_DEPS {
        mods.push(((*name).to_string(), (*src).to_string()));
    }
    mods.push((
        "platform_data.at".to_string(),
        ace_aac_syntax_conformance::platform_signatures_source(),
    ));
    mods.push((
        "hir_schema_data.at".to_string(),
        ace_aac_syntax_conformance::hir_schema_source(),
    ));
    mods
}

pub(crate) fn generated_project_closure() -> Vec<(String, String)> {
    let mut mods = generated_profile_modules();
    for (name, src) in CORE_HIR_DEPS {
        mods.push(((*name).to_string(), (*src).to_string()));
    }
    mods.push((
        "platform_data.at".to_string(),
        ace_aac_syntax_conformance::platform_signatures_source(),
    ));
    mods.push((
        "hir_schema_data.at".to_string(),
        ace_aac_syntax_conformance::hir_schema_source(),
    ));
    mods
}

pub(crate) struct PreparedAv {
    pub(crate) snap: std::sync::Arc<ace_av_core::program_snapshot::ProgramSnapshot>,
    pub(crate) needs_platform: bool,
}

pub(crate) fn prepare_av(tag: &str, files: &[(String, String)]) -> PreparedAv {
    let files = retain_reachable_app_files(files.to_vec());
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&files);
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, &files);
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
    let ctx = ace_core::source::packages::PackageAssemblyContext::new(
        ace_core::source::packages::AssemblyBackend::Av,
        ace_core::source::packages::ProviderChoice::Auto,
        ace_core::source::packages::TargetOs::Linux,
    );
    let product =
        ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
            &inputs,
            "app::main",
            &caps,
            BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .unwrap_or_else(|ds| {
            panic!(
                "{tag} compile: {} {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        });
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
    .unwrap_or_else(|e| panic!("{tag} lower: {e:?}"));
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).unwrap_or_else(|e| panic!("{tag} split: {e}"));
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified =
            ace_av_core::verify_mir(&unit).unwrap_or_else(|e| panic!("{tag} verify_mir: {e:?}"));
        let abc = ace_av_core::encode_abc(verified.module())
            .unwrap_or_else(|e| panic!("{tag} encode_abc: {e:?}"));
        let decoded = ace_av_core::decode_abc(&abc.to_flat())
            .unwrap_or_else(|e| panic!("{tag} decode_abc: {e:?}"));
        let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .unwrap_or_else(|e| panic!("{tag} verify_abc: {e:?}"));
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .unwrap_or_else(|e| panic!("{tag} admit_unit: {e:?}")),
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, entry, 1)
        .unwrap_or_else(|e| panic!("{tag} link: {e}"));
    PreparedAv {
        snap: std::sync::Arc::new(snap),
        needs_platform: needs_in,
    }
}

impl PreparedAv {
    pub(crate) fn run(&self, tag: &str) -> String {
        self.run_env(tag, &[])
    }

    pub(crate) fn run_env(&self, tag: &str, env: &[(&str, &str)]) -> String {
        let grants: Vec<String> = if self.needs_platform {
            PLATFORM_CAPS.iter().map(|s| (*s).to_string()).collect()
        } else {
            Vec::new()
        };
        let limits = ace_av_core::ExecLimits {
            max_steps: 4_000_000_000,
            wall: std::time::Duration::from_secs(60),
            max_slot_bytes: 512 * 1024 * 1024,
            ..ace_av_core::ExecLimits::default()
        };
        let mut backend = LinuxPlatformIo::default();
        for (k, v) in env {
            backend
                .env_overrides
                .insert(k.as_bytes().to_vec(), Some(v.as_bytes().to_vec()));
        }
        let (out, _trace, _) = ace_av_core::av::execute_program_platform(
            &self.snap,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &grants,
            None,
            &mut backend,
        )
        .unwrap_or_else(|e| panic!("{tag} platform: {}: {}", e.code, e.message));
        let bytes = match out {
            ExecOutcome::Success {
                value: Value::Str(h),
                ..
            } => h.bytes().to_vec(),
            other => panic!("{tag}: unexpected AV outcome {other:?}"),
        };
        String::from_utf8(bytes).unwrap_or_else(|e| panic!("{tag} utf8: {e}"))
    }
}

pub(crate) const PLATFORM_CAPS: &[&str] = &[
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
];

pub(crate) fn auto_lit(s: &str) -> String {
    let mut out = String::from("\"");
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

/// Execute the emitted base-MIR/ABC closure (`AAC1055_ABC`) on the AV engine
/// and read its I32 result.
fn run_abc_i32(abc: &[u8]) -> i32 {
    let decoded = ace_av_core::decode_abc(abc).expect("decode emitted abc");
    let owner = ace_av_core::mir::OwnerScope {
        schema: "auto.mir.av-data/1".into(),
        module: decoded.module.owner.module.clone(),
    };
    let loaded = ace_av_core::verify_abc(decoded, &owner).expect("verify emitted abc");
    let (out, _) = ace_av_core::av::execute_entry(
        &loaded,
        &ace_av_core::ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        &[],
    );
    match out {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        other => panic!("unexpected emitted ABC outcome: {other:?}"),
    }
}

const MAIN_USE_HELLO: &str = "use ws.util.hello\nfn main() int { return hello() }\n";

/// Bind-only project driver: runs embedded two-file scenarios (directory path
/// and inventory literal per scenario) through the real generated catalog and
/// `bind_source`, reporting the first call occurrence -> declaration binding
/// with each side's original file and byte range.
fn bind_project_driver() -> String {
    r#"use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_get
use app.source_catalog.catalog_project
use app.source_catalog.catalog_locate
use app.source_catalog.catalog_file_identity
use app.source_catalog.byte_text_range
use app.semantic_frontend.frontend_ast_stride as ast_stride
use app.semantic_tree.build_child_index
use app.binding.bind_source
use app.binding.bind_unresolved
use app.binding.bind_module
use app.binding.bind_import_cycle
use app.binding.bind_private
use app.binding.bind_duplicate
use app.binding.source_unresolved
use app.binding.bind_budget
use app.binding.bind_arguments
use std.time.mono_ms
use std.env.get
use std.text.split
use std.conv.from_int

fn err_name(code int) Str {
    if (code == bind_unresolved()) { return "bind.unresolved" }
    if (code == source_unresolved()) { return "source.unresolved" }
    if (code == bind_module()) { return "source.module-missing" }
    if (code == bind_import_cycle()) { return "source.module-cycle" }
    if (code == bind_private()) { return "source.module-private" }
    if (code == bind_duplicate()) { return "bind.duplicate" }
    if (code == bind_arguments()) { return "bind.arguments" }
    if (code == bind_budget()) { return "resource.semantic" }
    return "stage." + from_int(code)
}

fn join_inv(raw Str) Str {
    var inv = ""
    let parts = split(raw.clone(), ",")
    for (parts.len() > 0) {
        if (inv.len() > 0) { inv = inv + "\n" }
        inv = inv + parts.remove(0)
    }
    return inv
}

fn run_one(dir Str, inv Str) Str {
    var src = paged_new()
    var ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    var files = paged_new()
    var imports = paged_new()
    var import_text = paged_new()
    let cat = catalog_project("aac", "ws", dir, inv.clone(), src, ast, bases, roots, modules, files, imports, import_text)
    if (cat.len() > 0) { return "CATALOG_ERR " + cat }
    var out = "PROJECT files=" + from_int(paged_len(files) / 6) + " rows=" + from_int(paged_len(ast) / ast_stride()) + " bytes=" + from_int(paged_len(src)) + " imports=" + from_int(paged_len(imports) / 8) + " itext=" + from_int(paged_len(import_text)) + "\n"
    var pg = List<int>.new()
    var links = paged_new()
    if (!build_child_index(ast, links)) { return out + "ERR resource.ast" }
    var decls = paged_new()
    var uses = paged_new()
    var mappings = paged_new()
    var note = List<Str>.new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(8000000)
    let started = mono_ms()
    if (started < 0i64) { return out + "ERR os.clock" }
    let deadline = started + 5000i64 + paged_len(src).to(i64) * 64i64
    var foreign_names = paged_new()
    let b = bind_source(pg, ast, links, src, modules, roots, false, foreign_names, decls, uses, mappings, note, errors, fuel, deadline)
    if (b != 0) {
        if (errors.len() > 0) { return out + "ERROR " + err_name(b) + " " + catalog_locate(files, inv.clone(), ast, errors.get(0)) }
        return out + "ERROR " + err_name(b)
    }
    var call_row = -1
    var target_row = -1
    var r = 0
    for (r < paged_len(ast) / ast_stride()) {
        if (paged_get(uses, r) >= 0 && paged_get(ast, r * ast_stride()) >= 0) {
            if (call_row < 0) {
                call_row = r
                target_row = paged_get(uses, r)
            }
        }
        r = r + 1
    }
    if (call_row >= 0) {
        out = out + "BIND call=" + from_int(call_row) + " target=" + from_int(target_row) + " loc=" + catalog_locate(files, inv.clone(), ast, call_row) + " target_loc=" + catalog_locate(files, inv.clone(), ast, target_row) + "\n"
    }
    var sum = 0
    var si = 0
    for (si < paged_len(src)) {
        sum = sum + paged_get(src, si) * (si % 7 + 1)
        si = si + 1
    }
    out = out + "DECLS " + from_int(paged_len(decls)) + " USES " + from_int(paged_len(uses)) + " SRCSUM " + from_int(sum) + "\n"
    out = out + catalog_file_identity(files, inv.clone(), "ws")
    out = out + "LOCATE_BAD=" + catalog_locate(files, inv.clone(), ast, 999999) + "\n"
    // Import-edge text channel: owner/row/guard/target plus the path and
    // target-module slices recovered from the shared text byte store.
    if (paged_len(imports) >= 8) {
        let p_off = paged_get(imports, 4)
        let p_len = paged_get(imports, 5)
        let t_off = paged_get(imports, 6)
        let t_len = paged_get(imports, 7)
        let path = byte_text_range(import_text, p_off, p_off + p_len)
        let tgt = byte_text_range(import_text, t_off, t_off + t_len)
        out = out + "IMPORT owner=" + from_int(paged_get(imports, 0)) + " guard=" + from_int(paged_get(imports, 2)) + " path=" + path + " target=" + tgt + " target_id=" + from_int(paged_get(imports, 3))
    }
    return out
}

fn main() Str {
    let raw = get("AAC1428_SCENARIOS")
    let rows = split(raw, ";")
    var out = ""
    for (rows.len() > 0) {
        let row = rows.remove(0)
        let f = split(row.clone(), "|")
        if (f.len() >= 3) {
            out = out + "===" + f.get(0).clone() + "===\n" + run_one(f.get(1).clone(), join_inv(f.get(2).clone())) + "\n"
        }
    }
    return out
}
"#.to_string()
}

/// Catalog-only driver for edge cases (missing import / cycle): runs
/// `catalog_project` over directories named in AAC1428_SCENARIOS
/// (`label|dir|inv1,inv2;...`) and reports the error line.
fn catalog_driver() -> String {
    r#"use app.paged.paged_new
use app.source_catalog.catalog_project
use std.env.get
use std.text.split

fn join_inv(raw Str) Str {
    var inv = ""
    let parts = split(raw.clone(), ",")
    for (parts.len() > 0) {
        if (inv.len() > 0) { inv = inv + "\n" }
        inv = inv + parts.remove(0)
    }
    return inv
}

fn main() Str {
    let raw = get("AAC1428_SCENARIOS")
    let rows = split(raw, ";")
    var out = ""
    for (rows.len() > 0) {
        let row = rows.remove(0)
        let f = split(row.clone(), "|")
        if (f.len() >= 3) {
            var s = paged_new()
            var a = paged_new()
            var b = paged_new()
            var r = paged_new()
            var m = paged_new()
            var fl = paged_new()
            var im = paged_new()
            var it = paged_new()
            out = out + "===" + f.get(0).clone() + "===\n" + catalog_project("aac", "ws", f.get(1).clone(), join_inv(f.get(2).clone()), s, a, b, r, m, fl, im, it) + "\n"
        }
    }
    return out
}
"#.to_string()
}

/// Format-capture driver for the generated auto-profile adapter: runs the
/// real strict admission and tolerant observation on each embedded sample and
/// renders the AST + raw diagnostics + captures.
fn capture_driver(samples: &str) -> String {
    format!(
        r#"use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_get
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_ast_stride
use app.source_position.position_report

fn host_src(s Str) List<List<int>> {{
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}}

fn dump(label Str, src Str) Str {{
    var host = host_src(src)
    var rows = paged_new()
    var diag = paged_new()
    let strict = frontend_parse_semantic_source(List<int>.new(), 0, host, 0, 0, rows, diag, paged_new(), paged_new())
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var orows = paged_new()
    var odiag = paged_new()
    var caps = paged_new()
    let obs = frontend_observe_semantic_source(List<int>.new(), 0, host, 0, 0, meta, trees, edges, decls, orows, odiag, caps)
    var out = label + " STRICT=" + rt_int_to_str(strict) + " SROWS=" + rt_int_to_str(paged_len(rows) / frontend_ast_stride()) + " OBS=" + rt_int_to_str(obs) + " OROWS=" + rt_int_to_str(paged_len(orows) / frontend_ast_stride()) + " CAPS=" + rt_int_to_str(paged_len(caps) / 3) + " DIAGS=" + rt_int_to_str(paged_len(odiag) / 4) + "\n"
    var ci = 0
    for (ci < paged_len(caps) / 3) {{
        out = out + "CAP " + rt_int_to_str(paged_get(caps, ci * 3)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 1)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 2)) + "\n"
        ci = ci + 1
    }}
    var pi = 0
    for (pi < paged_len(caps) / 3) {{
        let lo = paged_get(caps, pi * 3 + 1)
        let hi = paged_get(caps, pi * 3 + 2)
        out = out + "POS " + rt_int_to_str(pi) + " " + position_report(host, paged_len(host), lo, 1) + "|" + position_report(host, paged_len(host), hi, 1) + "\n"
        pi = pi + 1
    }}
    out = out + "DIAGS_BEGIN\n" + frontend_render_diagnostics(odiag) + "DIAGS_END\n"
    out = out + "AST_BEGIN\n" + frontend_ast_canonical(orows) + "AST_END\n"
    return out
}}

fn main() Str {{
    var out = ""
{samples}
    return out
}}
"#,
        samples = samples
    )
}

fn section<'a>(out: &'a str, name: &str) -> &'a str {
    let marker = format!("==={name}===\n");
    let start = out
        .find(&marker)
        .unwrap_or_else(|| panic!("missing section {name}:\n{out}"))
        + marker.len();
    let rest = &out[start..];
    let end = rest.find("\n===").map(|i| start + i).unwrap_or(out.len());
    &out[start..end]
}

#[test]
fn v01_generated_two_file_catalog_binding_cold_and_nine() {
    run_on_big_stack(|| {
        let base = scratch("m4-1428-v01-cn");
        let write_two = |d: &std::path::Path, util: &str| {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("main.at"), MAIN_USE_HELLO).unwrap();
            std::fs::write(d.join("util.at"), util).unwrap();
        };
        let d_cold = base.join("cold");
        write_two(&d_cold, "pub fn hello() int { return 1 }\n");
        let d_nine = base.join("nine");
        write_two(&d_nine, "pub fn hello() int { return 9 }\n");
        let scenarios = format!(
            "cold|{}|main.at,util.at;nine|{}|main.at,util.at",
            d_cold.to_str().unwrap(),
            d_nine.to_str().unwrap()
        );
        let mut mods = generated_project_closure();
        mods.push(("main.at".into(), bind_project_driver()));
        let av = prepare_av("v01-cn", &mods);
        let out = av.run_env("v01-cn", &[("AAC1428_SCENARIOS", &scenarios)]);
        let cold = section(&out, "cold");
        assert!(cold.starts_with("PROJECT files=2 "), "{cold}");
        // Import edge preserved: one `use ws.util.hello` path row plus the
        // raw path (13 B) and resolved target module (4 B) in the text store.
        assert!(cold.contains(" imports=1 itext=17\n"), "{cold}");
        assert!(
            cold.contains("IMPORT owner=0 guard=-1 path=ws.util.hello target=util target_id=1"),
            "{cold}"
        );
        // Module identity, project byte bases and AST row bases preserved.
        assert!(
            cold.contains("FILE 0 main.at public ws.main 0..51 0..36"),
            "{cold}"
        );
        assert!(
            cold.contains("FILE 1 util.at public ws.util 51..83 36..59"),
            "{cold}"
        );
        assert!(cold.contains("LOCATE_BAD=LOCATE_ERR"), "{cold}");
        assert!(cold.contains("target_loc=1 util.at 7..31"), "{cold}");
        assert!(cold.contains("loc=0 main.at "), "{cold}");
        assert!(cold.contains("DECLS "), "{cold}");
        let nine = section(&out, "nine");
        assert!(nine.contains("PROJECT files=2 "), "{nine}");
        assert!(nine.contains("target_loc=1 util.at 7..31"), "{nine}");
    });
}

#[test]
fn v01_generated_two_file_binding_failure_and_repair() {
    run_on_big_stack(|| {
        // Contract §5.3 live sequence on ONE project directory:
        // valid(1) -> modified-bad (rejected in util's original slice, no
        // publication) -> repaired(1) re-read equals the valid read.
        let base = scratch("m4-1428-v01-br");
        let d_live = base.join("live");
        std::fs::create_dir_all(&d_live).unwrap();
        std::fs::write(d_live.join("main.at"), MAIN_USE_HELLO).unwrap();
        std::fs::write(d_live.join("util.at"), "pub fn hello() int { return 1 }\n").unwrap();
        let mut mods = generated_project_closure();
        mods.push(("main.at".into(), bind_project_driver()));
        let av = prepare_av("v01-br", &mods);
        let sc_valid = format!("valid|{}|main.at,util.at", d_live.to_str().unwrap());
        let out1 = av.run_env("v01-br", &[("AAC1428_SCENARIOS", &sc_valid)]);
        let valid = section(&out1, "valid").to_string();
        assert!(valid.starts_with("PROJECT files=2 "), "{valid}");
        assert!(
            valid.contains("target_loc=1 util.at 7..31"),
            "valid live read: {valid}"
        );
        assert!(valid.contains("loc=0 main.at "), "{valid}");
        assert!(valid.contains("DECLS "), "{valid}");

        std::fs::write(
            d_live.join("util.at"),
            "pub fn hello() int { return nosuch }\n",
        )
        .unwrap();
        let sc_bad = format!("livebad|{}|main.at,util.at", d_live.to_str().unwrap());
        let out2 = av.run_env("v01-br", &[("AAC1428_SCENARIOS", &sc_bad)]);
        let livebad = section(&out2, "livebad");
        assert!(
            livebad.contains("ERROR bind.unresolved 1 util.at 28..34"),
            "live bad must fail in util: {livebad}"
        );
        assert!(
            !livebad.contains("DECLS "),
            "failed live read must not publish decls: {livebad}"
        );

        std::fs::write(d_live.join("util.at"), "pub fn hello() int { return 1 }\n").unwrap();
        let sc_rep = format!("liverep|{}|main.at,util.at", d_live.to_str().unwrap());
        let out3 = av.run_env("v01-br", &[("AAC1428_SCENARIOS", &sc_rep)]);
        let liverep = section(&out3, "liverep");
        assert!(
            liverep.contains("target_loc=1 util.at 7..31"),
            "repaired re-read: {liverep}"
        );
        assert_eq!(liverep, valid, "repaired re-read must equal valid read");
    });
}

#[test]
fn v01_generated_two_file_missing_import_and_cycle() {
    run_on_big_stack(|| {
        let base = scratch("m4-1428-v01-edges");
        let d_miss = base.join("missing");
        std::fs::create_dir_all(&d_miss).unwrap();
        std::fs::write(d_miss.join("main.at"), MAIN_USE_HELLO).unwrap();
        std::fs::write(d_miss.join("util.at"), "pub fn hello() int { return 1 }\n").unwrap();
        let d_cyc = base.join("cycle");
        std::fs::create_dir_all(&d_cyc).unwrap();
        std::fs::write(
            d_cyc.join("a.at"),
            "use ws.b.y\npub fn x() int { return y() }\n",
        )
        .unwrap();
        std::fs::write(
            d_cyc.join("b.at"),
            "use ws.a.x\npub fn y() int { return x() }\n",
        )
        .unwrap();
        let scenarios = format!(
            "missing|{}|main.at;cycle|{}|a.at,b.at",
            d_miss.to_str().unwrap(),
            d_cyc.to_str().unwrap()
        );
        let mut mods = generated_profile_modules();
        mods.push(("main.at".into(), catalog_driver()));
        let av = prepare_av("v01-edges", &mods);
        let out = av.run_env("v01-edges", &[("AAC1428_SCENARIOS", &scenarios)]);
        let missing = section(&out, "missing");
        assert_eq!(missing.trim(), "MODULE_ERR MISSING util", "{missing}");
        let cycle = section(&out, "cycle");
        assert_eq!(cycle.trim(), "MODULE_ERR IMPORT_CYCLE");
    });
}

#[test]
fn v01_generated_two_file_same_name_resolves_by_module() {
    run_on_big_stack(|| {
        // Cross-file same name (`f`) disambiguated by the module path in the
        // import: binding points at the imported module's declaration only.
        let base = scratch("m4-1428-v01-same");
        let write = |name: &str, main_use: &str| -> std::path::PathBuf {
            let d = base.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("main.at"),
                format!("use ws.{main_use}.f\nfn main() int {{ return f() }}\n"),
            )
            .unwrap();
            std::fs::write(d.join("a.at"), "pub fn f() int { return 1 }\n").unwrap();
            std::fs::write(d.join("b.at"), "pub fn f() int { return 2 }\n").unwrap();
            d
        };
        let d_a = write("to-a", "a");
        let d_b = write("to-b", "b");
        let scenarios = format!(
            "a|{}|main.at,a.at,b.at;b|{}|main.at,a.at,b.at",
            d_a.to_str().unwrap(),
            d_b.to_str().unwrap()
        );
        let mut mods = generated_project_closure();
        mods.push(("main.at".into(), bind_project_driver()));
        let av = prepare_av("v01-same", &mods);
        let out = av.run_env("v01-same", &[("AAC1428_SCENARIOS", &scenarios)]);
        let a = section(&out, "a");
        assert!(a.starts_with("PROJECT files=3 "), "{a}");
        // Module `a` is source id 1 (main=0, a=1, b=2).
        assert!(a.contains("target_loc=1 a.at 7.."), "{a}");
        let b = section(&out, "b");
        assert!(b.starts_with("PROJECT files=3 "), "{b}");
        assert!(b.contains("target_loc=2 b.at 7.."), "{b}");
        // Only the imported module's declaration binds; the other module's
        // same-name declaration is still catalogued but never the target.
        assert!(!a.contains("target_loc=2 "), "{a}");
        assert!(!b.contains("target_loc=1 "), "{b}");
    });
}

#[test]
fn v02_generated_fstring_captures_flags_crlf() {
    run_on_big_stack(|| {
        let ok_src = "// 中文 😀\r\nfn __fstr(a Str) Str { return a }\r\nfn main() int {\r\n    let name = \"hi\"\r\n    let explicit = __fstr(\"手写\")\r\n    let s = f\"中文😀${name}尾\"\r\n    return 1\r\n}\r\n";
        let samples = format!("    out = out + dump(\"OK\", {})\n", auto_lit(ok_src));
        let mut mods = generated_auto_modules();
        mods.push(("main.at".into(), capture_driver(&samples)));
        let av = prepare_av("v02-ok", &mods);
        let out = av.run("v02-ok");
        assert!(out.starts_with("OK STRICT=111 "), "{out}");
        assert!(out.contains("SROWS=111 "), "{out}");
        assert!(out.contains("OBS=111 "), "{out}");
        assert!(out.contains("OROWS=111 "), "{out}");
        assert!(out.contains("CAPS=2 "), "{out}");
        assert!(out.contains("DIAGS=0\n"), "{out}");

        let prefix_lo = ok_src.find("中文😀").unwrap();
        let prefix_hi = prefix_lo + "中文😀".len();
        let suffix_lo = ok_src.find("尾\"").unwrap();
        let suffix_hi = suffix_lo + "尾".len();
        let cap_lines: Vec<&str> = out.lines().filter(|l| l.starts_with("CAP ")).collect();
        assert_eq!(cap_lines.len(), 2, "{out}");
        let ranges: Vec<(i32, i32)> = cap_lines
            .iter()
            .map(|l| {
                let p: Vec<&str> = l.split_whitespace().collect();
                (p[2].parse().unwrap(), p[3].parse().unwrap())
            })
            .collect();
        assert_eq!(
            ranges,
            vec![
                (prefix_lo as i32, prefix_hi as i32),
                (suffix_lo as i32, suffix_hi as i32)
            ],
            "{out}"
        );

        // Independent UTF-16/UTF-8 position oracle for the captured raw slices.
        // `position_report` prints `line col8 col16 back8 back16`; UTF-16
        // column = UTF-8 byte offset within the line + 1, minus one extra
        // unit for each non-BMP scalar (astral chars are 4 UTF-8 bytes but
        // 2 UTF-16 units and count as 2 units total: offset bytes -> units).
        let line_col16 = |off: usize| -> (usize, usize) {
            let before = &ok_src[..off];
            let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
            let line = before.matches('\n').count() + 1;
            let mut units = 0usize;
            for ch in ok_src[line_start..off].chars() {
                units += ch.len_utf16();
            }
            (line, units + 1)
        };
        let pos_lines: Vec<&str> = out.lines().filter(|l| l.starts_with("POS ")).collect();
        assert_eq!(pos_lines.len(), 2, "{out}");
        for (i, (lo, hi)) in [(prefix_lo, prefix_hi), (suffix_lo, suffix_hi)]
            .iter()
            .enumerate()
        {
            let (line_lo, col16_lo) = line_col16(*lo);
            let (line_hi, col16_hi) = line_col16(*hi);
            let rest = pos_lines[i].strip_prefix("POS ").unwrap();
            let (_, reports) = rest.split_once(' ').unwrap();
            let (lo_part, hi_part) = reports.split_once('|').unwrap();
            let lo_f: Vec<&str> = lo_part.split_whitespace().collect();
            let hi_f: Vec<&str> = hi_part.split_whitespace().collect();
            assert_eq!(lo_f[0].parse::<usize>().unwrap(), line_lo, "{pos_lines:?}");
            assert_eq!(lo_f[2].parse::<usize>().unwrap(), col16_lo, "{pos_lines:?}");
            assert_eq!(hi_f[0].parse::<usize>().unwrap(), line_hi, "{pos_lines:?}");
            assert_eq!(hi_f[2].parse::<usize>().unwrap(), col16_hi, "{pos_lines:?}");
        }
        let ast = out
            .split("AST_BEGIN\n")
            .nth(1)
            .unwrap()
            .split("AST_END")
            .next()
            .unwrap();
        let prefix_row = ast
            .lines()
            .find(|l| l.contains(&format!(" {prefix_lo}..{prefix_hi} ")))
            .unwrap_or_else(|| panic!("no prefix row:\n{ast}"));
        assert!(prefix_row.ends_with(" 16"), "{prefix_row}");
        let suffix_row = ast
            .lines()
            .find(|l| l.contains(&format!(" {suffix_lo}..{suffix_hi} ")))
            .unwrap_or_else(|| panic!("no suffix row:\n{ast}"));
        assert!(suffix_row.ends_with(" 16"), "{suffix_row}");
        // handwritten `__fstr` stays a plain author ident (flags 0)
        let hw_pos = ok_src.find("__fstr(\"手写\")").unwrap();
        let hw_span = format!(" {}..{} 0 0 0", hw_pos, hw_pos + "__fstr".len());
        assert!(
            ast.lines()
                .any(|l| l.contains(" _ ident ") && l.ends_with(&hw_span)),
            "handwritten __fstr ident must stay flags 0:\n{ast}"
        );
        // synthetic `__fstr` inserted by normalization carries flag 8
        let gen_row = ast
            .lines()
            .find(|l| l.contains(" ident ") && l.ends_with(" 8"))
            .unwrap_or_else(|| panic!("no synthetic __fstr row (flag 8):\n{ast}"));
        assert!(gen_row.contains(" 0 8"), "{gen_row}");
    });
}

#[test]
fn v02_generated_fstring_aac_profile_capture() {
    run_on_big_stack(|| {
        // The project profile is `aac` (generated `format_mode()` = 3, vs
        // `auto` = 1). A real f-string in an `aac` module must capture the
        // same authored fragment ranges and flags, and strict admission must
        // accept after the adapter ordering fix.
        let ok_src = "fn main() int {\n    let name = \"hi\"\n    let s = f\"中文😀${name}尾\"\n    return 1\n}\n";
        let samples = format!("    out = out + dump(\"AAC\", {})\n", auto_lit(ok_src));
        let mut mods = generated_profile_modules();
        mods.push(("main.at".into(), capture_driver(&samples)));
        let av = prepare_av("v02-aac", &mods);
        let out = av.run("v02-aac");
        assert!(out.contains("CAPS=2 "), "{out}");
        assert!(out.contains("DIAGS=0\n"), "{out}");
        let prefix_lo = ok_src.find("中文😀").unwrap();
        let prefix_hi = prefix_lo + "中文😀".len();
        let suffix_lo = ok_src.find("尾\"").unwrap();
        let suffix_hi = suffix_lo + "尾".len();
        let cap_lines: Vec<&str> = out.lines().filter(|l| l.starts_with("CAP ")).collect();
        let ranges: Vec<(i32, i32)> = cap_lines
            .iter()
            .map(|l| {
                let p: Vec<&str> = l.split_whitespace().collect();
                (p[2].parse().unwrap(), p[3].parse().unwrap())
            })
            .collect();
        assert_eq!(
            ranges,
            vec![
                (prefix_lo as i32, prefix_hi as i32),
                (suffix_lo as i32, suffix_hi as i32)
            ],
            "{out}"
        );
        let ast = out
            .split("AST_BEGIN\n")
            .nth(1)
            .unwrap()
            .split("AST_END")
            .next()
            .unwrap();
        let suffix_row = ast
            .lines()
            .find(|l| l.contains(&format!(" {suffix_lo}..{suffix_hi} ")))
            .unwrap_or_else(|| panic!("no suffix row:\n{ast}"));
        assert!(suffix_row.ends_with(" 16"), "{suffix_row}");
        let gen_row = ast
            .lines()
            .find(|l| l.contains(" ident ") && l.ends_with(" 8"))
            .unwrap_or_else(|| panic!("no synthetic __fstr row (flag 8):\n{ast}"));
        assert!(gen_row.contains(" 0 8"), "{gen_row}");
    });
}

#[test]
fn v02_generated_fstring_error_repair() {
    run_on_big_stack(|| {
        let bad_src = "fn main() int { let s = f\"abc ${1 + 2\" }";
        let repaired_src = "fn main() int { let s = f\"abc ${name}\" }";
        let samples = format!(
            "    out = out + dump(\"BAD\", {})\n    out = out + dump(\"REPAIRED\", {})\n",
            auto_lit(bad_src),
            auto_lit(repaired_src)
        );
        let mut mods = generated_auto_modules();
        mods.push(("main.at".into(), capture_driver(&samples)));
        let av = prepare_av("v02-repair", &mods);
        let out = av.run("v02-repair");
        let bad_end = out.find("\nREPAIRED ").unwrap();
        let bad = &out[..bad_end];
        assert!(bad.starts_with("BAD STRICT=-7 "), "{bad}");
        assert!(bad.contains("SROWS=0 "), "{bad}");
        assert!(bad.contains("OBS=17 "), "{bad}");
        assert!(bad.contains("CAPS=0 "), "{bad}");
        let diags = bad
            .split("DIAGS_BEGIN\n")
            .nth(1)
            .and_then(|s| s.split("DIAGS_END").next())
            .unwrap_or("");
        assert!(
            diags.contains("malformed format string"),
            "expected format diagnostic:\n{bad}"
        );
        let diag_line = diags
            .lines()
            .find(|l| l.contains("malformed format string"))
            .unwrap();
        let (span_text, _) = diag_line.split_once(' ').unwrap();
        let (lo, hi) = span_text.split_once("..").unwrap();
        // The unmatched closing quote is reported at its exact raw byte slice.
        let quote_pos = bad_src.rfind('"').unwrap();
        assert_eq!(
            (lo.parse::<usize>().unwrap(), hi.parse::<usize>().unwrap()),
            (quote_pos, quote_pos + 1),
            "{diag_line}"
        );
        assert_eq!(bad_src.get(quote_pos..quote_pos + 1), Some("\""));

        let repaired = &out[bad_end + 1..];
        assert!(repaired.starts_with("REPAIRED STRICT="), "{repaired}");
        let strict: i32 = repaired
            .split("STRICT=")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .unwrap()
            .parse()
            .unwrap();
        assert!(strict > 0, "{repaired}");
        assert!(repaired.contains("CAPS=1 "), "{repaired}");
        assert!(repaired.contains("DIAGS=0\n"), "{repaired}");
    });
}

// ---------------------------------------------------------------------------
// Native ARM64 verification lane (`prepare-m4-project`): full two-file
// compile to Checked HIR/ABC + execution, plus the V-03 size/UTF-8 matrix.
// These tests replay an explicitly prepared directory and never build.
// ---------------------------------------------------------------------------

#[test]
#[ignore = "replay of the prepared native project driver: run prepare-m4-project and set AAC1428_NATIVE_DIR"]
fn v03_generated_project_native_prepared_driver() {
    let native_dir = std::env::var_os("AAC1428_NATIVE_DIR")
        .map(std::path::PathBuf::from)
        .expect("set AAC1428_NATIVE_DIR to the prepared project-driver directory");
    let exe = native_dir.join("aac1428-project-driver");
    assert!(exe.is_file(), "missing {}", exe.display());
    let run = |mode: &str, dir: &std::path::Path, look: &[&str]| -> String {
        let out = native_dir.join(format!(
            "replay-{mode}-{}.txt",
            dir.file_name().unwrap().to_string_lossy()
        ));
        let status = std::process::Command::new(&exe)
            .env("A2X_RT_BUDGET", "536870912")
            .env("AAC1428_MODE", mode)
            .env("AAC1428_FILE", dir.join("entry.at"))
            .env("AAC1428_NAME", "entry.at")
            .env("AAC1428_DIR", dir)
            .env("AAC1428_INVENTORY", "entry.at")
            .env("AAC1428_OUT", &out)
            .status()
            .expect("run prepared project driver");
        assert_eq!(status.code(), Some(0), "driver exit for {mode}");
        let text = std::fs::read_to_string(&out).unwrap();
        for needle in look {
            assert!(text.contains(needle), "{mode}: {text}");
        }
        text
    };
    for (size_tag, bytes) in [
        ("s59999", 59999usize),
        ("s60000", 60000),
        ("s60001", 60001),
        ("s204800", 204800),
        ("s524288", 524288),
    ] {
        let d = native_dir.join("samples").join(size_tag);
        let text = run("parse", &d, &["PARSE rows="]);
        // The trailing declaration sits at EOF: item range = N-27..N-1 and
        // its name ident `main` = N-24..N-20 (file-relative). Proves the
        // whole valid file was catalogued and positioned to its end.
        let decl_lo = bytes - 27;
        let decl_hi = bytes - 1;
        assert!(
            text.contains(&format!(" 0 entry.at {}..{}", decl_lo + 3, decl_lo + 7)),
            "{size_tag}: {text}"
        );
        assert!(
            text.contains(&format!("decl=2 0 entry.at {}..{}", decl_lo, decl_hi)),
            "{size_tag}: {text}"
        );
    }
    let over = run(
        "catalog",
        &native_dir.join("samples/s524289"),
        &["MODULE_ERR RESOURCE entry.at"],
    );
    assert_eq!(over.trim(), "MODULE_ERR RESOURCE entry.at");
    let utf = run(
        "catalog",
        &native_dir.join("samples/badutf8"),
        &["MODULE_ERR UTF8 entry.at"],
    );
    assert_eq!(utf.trim(), "MODULE_ERR UTF8 entry.at");
    for size in ["d32768", "d65536"] {
        let d = native_dir.join("samples").join(size);
        let text = run("decode", &d, &["DECODE bytes=", "tail=20013"]);
        assert!(text.contains("chars="), "{size}: {text}");
        let text = run("span", &d, &["SPAN bytes=", "tail=20013"]);
        assert!(text.contains("chars="), "{size}: {text}");
    }
    // Real format captures on the native generated driver: the small sample
    // yields real captures; the >64 KiB sample depends on the pinned bundle
    // (flat 65,536 cap until Parser-021 T-04b is re-locked).
    let small = run("fstr", &native_dir.join("samples/fstr190"), &["FSTR rc="]);
    assert!(small.contains("caps=2 diags=0"), "fstr190: {small}");
    let cross = run("fstr", &native_dir.join("samples/fstr33000"), &["FSTR rc="]);
    assert!(cross.contains("caps=2 diags=0"), "fstr33000: {cross}");
    // Both captures lie past the 32,768 B host page and match the authored
    // CJK prefix/suffix bytes.
    assert!(
        cross.contains("cap0=33054..33064 cap1=33071..33074"),
        "fstr33000 offsets: {cross}"
    );
    assert!(
        small.contains("caps=2 diags=0 cap0=50..60 cap1=67..70"),
        "fstr190: {small}"
    );
    let capped = include_str!("../../fixtures/aace-frontend/aac/aace_frontend_rt.at")
        .contains("bytes <= 65536 - paged_len(out)")
        || include_str!("../../fixtures/aace-frontend/aac/aace_frontend_rt.at")
            .contains("paged_len(marks) > 65532");
    for sample in ["fstr66000", "fstr512k"] {
        let big = run(
            "fstr",
            &native_dir.join("samples").join(sample),
            &["FSTR rc="],
        );
        if capped {
            assert!(
                big.contains("rc=-3"),
                "capped bundle must refuse >64K ({sample}): {big}"
            );
        } else {
            assert!(
                !big.contains("rc=-3") && big.contains("caps=2 diags=0"),
                "re-locked bundle must capture >64K ({sample}): {big}"
            );
        }
    }
}

#[test]
fn v01_generated_two_file_edit_reopen_matches_cold_rebuild() {
    // T-04: edit + reopen of the generated project equals a cold build.
    // Three directories with the exact file contents of the three reads
    // (original, edited, fresh copy of the edited state) are bound in one
    // driver invocation; the live write-between-reads sequence is covered
    // by `v01_generated_two_file_binding_failure_and_repair`.
    run_on_big_stack(|| {
        let base = scratch("m4-1428-edit");
        let mk = |name: &str, util: &str| -> std::path::PathBuf {
            let d = base.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("main.at"), MAIN_USE_HELLO).unwrap();
            std::fs::write(d.join("util.at"), util).unwrap();
            d
        };
        let d_cold = mk("cold", "pub fn hello() int { return 1 }\n");
        let d_edited = mk("edited", "pub fn hello() int { return 9 }\n");
        let d_cold2 = mk("cold2", "pub fn hello() int { return 9 }\n");
        let mut mods = generated_project_closure();
        mods.push(("main.at".into(), bind_project_driver()));
        let av = prepare_av("v01-edit", &mods);
        let scenarios = format!(
            "cold|{}|main.at,util.at;edited|{}|main.at,util.at;cold2|{}|main.at,util.at",
            d_cold.to_str().unwrap(),
            d_edited.to_str().unwrap(),
            d_cold2.to_str().unwrap()
        );
        let out = av.run_env("v01-edit", &[("AAC1428_SCENARIOS", &scenarios)]);
        let cold = section(&out, "cold").to_string();
        let edited = section(&out, "edited").to_string();
        let cold2 = section(&out, "cold2").to_string();
        assert!(cold.contains("target_loc=1 util.at 7..31"), "{cold}");
        assert!(edited.contains("target_loc=1 util.at 7..31"), "{edited}");
        assert_ne!(cold, edited, "edit must change the observed project");
        assert_eq!(
            cold.lines().find(|l| l.starts_with("BIND ")),
            edited.lines().find(|l| l.starts_with("BIND "))
        );
        assert_eq!(
            edited.trim_end(),
            cold2.trim_end(),
            "edit+reopen must equal cold build"
        );
    });
}

#[test]
#[ignore = "native ARM64 control: requires AAC1047_NATIVE_DIR from prepare-native semantic"]
fn v01_handwritten_control_native_parity_two_file() {
    run_on_big_stack(|| {
        // The handwritten control runs the same two-file project through the
        // prepared semantic driver (aac1047, handwritten semantic_modules +
        // catalog/semantic_tree/binding/core_hir) that 1424/1426 use.
        // Generated-lane parity on the same scenarios is checked by
        // `prepare-m4-project full` (r18-full/r20-full).
        let native_dir = std::env::var_os("AAC1047_NATIVE_DIR")
            .map(std::path::PathBuf::from)
            .expect("set AAC1047_NATIVE_DIR to the prepared semantic driver directory");
        let exe = native_dir.join("aac1047-driver.exe");
        assert!(
            exe.is_file(),
            "missing prepared semantic driver {}",
            exe.display()
        );
        let dir = scratch("m4-1428-hw-v01");
        std::fs::write(dir.join("main.at"), MAIN_USE_HELLO).unwrap();
        std::fs::write(dir.join("util.at"), "pub fn hello() int { return 1 }\n").unwrap();
        let out_path = dir.join("out.txt");
        let abc_path = dir.join("out.abc");
        let run = |util: &str| -> (String, Vec<u8>) {
            std::fs::write(dir.join("util.at"), util).unwrap();
            let _ = std::fs::remove_file(&abc_path);
            let status = std::process::Command::new(&exe)
                .env("AAC1047_HIR", "mir")
                .env("AAC1047_PROJECT", &dir)
                .env("AAC1047_PACKAGE", "ws")
                .env("AAC1047_INVENTORY", "main\nutil")
                .env("AAC1047_OUTPUT", &out_path)
                .env("AAC1047_STEPS", "8000000")
                .env("AAC1055_ABC", &abc_path)
                .status()
                .expect("run semantic driver");
            assert_eq!(status.code(), Some(0));
            let report = std::fs::read_to_string(&out_path).unwrap_or_default();
            let abc = std::fs::read(&abc_path).unwrap_or_default();
            (report, abc)
        };
        let (r1, abc1) = run("pub fn hello() int { return 1 }\n");
        assert!(r1.starts_with("MIR aac.base-mir/1 "), "{r1}");
        assert_eq!(run_abc_i32(&abc1), 1);
        let (r9, abc9) = run("pub fn hello() int { return 9 }\n");
        assert!(r9.starts_with("MIR aac.base-mir/1 "), "{r9}");
        assert_eq!(run_abc_i32(&abc9), 9);
        let (rbad, abcbad) = run("pub fn hello() int { return nosuch }\n");
        assert!(rbad.contains("ERROR bind.unresolved 1 "), "{rbad}");
        assert!(
            abcbad.is_empty(),
            "failed handwritten project must not emit ABC"
        );
        let (rrep, abcrep) = run("pub fn hello() int { return 1 }\n");
        assert_eq!(rrep, r1);
        assert_eq!(abcrep, abc1);
    });
}
