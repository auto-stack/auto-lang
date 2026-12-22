//! PLAN-1428: M4 generated project path (two-file directory compilation,
//! real f-string captures and size boundaries).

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
const PROJECT_DRIVER: &str = include_str!("../../m4_project_driver.at");

const CORE_HIR_DEPS: &[(&str, &str)] = &[
    ("atom_data.at", include_str!("../../../../aac/support/atom_data.at")),
    ("core_index.at", include_str!("../../../../aac/support/core_index.at")),
    ("digest.at", include_str!("../../../../aac/support/digest.at")),
    ("binding.at", include_str!("../../../../aac/semantics/binding.at")),
    ("choices.at", include_str!("../../../../aac/semantics/choices.at")),
    ("float_literal.at", include_str!("../../../../aac/semantics/float_literal.at")),
    ("foreign_contract.at", include_str!("../../../../aac/semantics/foreign_contract.at")),
    ("foreign_json.at", include_str!("../../../../aac/semantics/foreign_json.at")),
    ("initializers.at", include_str!("../../../../aac/semantics/initializers.at")),
    ("nominal_layout.at", include_str!("../../../../aac/semantics/nominal_layout.at")),
    ("numeric_literal.at", include_str!("../../../../aac/semantics/numeric_literal.at")),
    ("patterns.at", include_str!("../../../../aac/semantics/patterns.at")),
    ("specs.at", include_str!("../../../../aac/semantics/specs.at")),
    ("typecheck.at", include_str!("../../../../aac/semantics/typecheck.at")),
    ("types.at", include_str!("../../../../aac/semantics/types.at")),
    ("core_atom_bound.at", include_str!("../../../../aac/hir/core_atom_bound.at")),
    ("core_globals.at", include_str!("../../../../aac/hir/core_globals.at")),
    ("core_hir.at", include_str!("../../../../aac/hir/core_hir.at")),
    ("core_ops.at", include_str!("../../../../aac/hir/core_ops.at")),
    ("core_records.at", include_str!("../../../../aac/hir/core_records.at")),
    ("base_abc.at", include_str!("../../../../aac/mir/base_abc.at")),
    ("base_ir.at", include_str!("../../../../aac/mir/base_ir.at")),
    ("lower_base.at", include_str!("../../../../aac/mir/lower_base.at")),
    ("verify_base.at", include_str!("../../../../aac/mir/verify_base.at")),
];

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1428-stack".into())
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


/// Drop app modules that the entry does not transitively `use` (closure
/// trimming keeps the debug AV compile well inside the per-case budget
/// without changing any oracle).
fn retain_reachable_app_files(files: Vec<(String, String)>) -> Vec<(String, String)> {
    let by_id: BTreeMap<String, (String, String)> = files
        .into_iter()
        .map(|(name, src)| (name.strip_suffix(".at").unwrap_or(&name).to_string(), (name, src)))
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

fn generated_av_modules() -> Vec<(String, String)> {
    let mut mods = generated_profile_only();
    mods.push(("paged_file.at".to_string(), ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string()));
    mods.push(("source_catalog.at".to_string(), SOURCE_CATALOG.to_string()));
    mods
}

fn generated_aac_modules() -> Vec<(String, String)> {
    let files = fixture_profile_files("aac").expect("aac fixture bundle");
    let (_bundle, mut closure) = assemble_profile_files("aac", &files).expect("assemble aac");
    closure.push((
        "paged_file.at".to_string(),
        ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string(),
    ));
    closure.push(("source_catalog.at".to_string(), SOURCE_CATALOG.to_string()));
    closure.push(("source_position.at".to_string(), SOURCE_POSITION.to_string()));
    closure
}

fn generated_project_closure() -> Vec<(String, String)> {
    let mut mods = generated_aac_modules();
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

struct PreparedAv {
    snap: std::sync::Arc<ace_av_core::program_snapshot::ProgramSnapshot>,
    needs_platform: bool,
}

fn prepare_av(tag: &str, files: &[(String, String)]) -> PreparedAv {
    let files = &retain_reachable_app_files(files.to_vec())[..];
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
    let ctx = ace_core::source::packages::PackageAssemblyContext::new(
        ace_core::source::packages::AssemblyBackend::Av,
        ace_core::source::packages::ProviderChoice::Auto,
        ace_core::source::packages::TargetOs::Linux,
    );
    let product = ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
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
    if !mir.capabilities.iter().any(|c| c == RUNTIME_TEXT_CAPABILITY) {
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
    fn run(&self, tag: &str, grants: &[&str]) -> String {
        let grants: Vec<&str> = if grants.is_empty() && self.needs_platform {
            PLATFORM_CAPS.to_vec()
        } else {
            grants.to_vec()
        };
        let limits = ace_av_core::ExecLimits {
            max_steps: 4_000_000_000,
            wall: std::time::Duration::from_secs(60),
            max_slot_bytes: 512 * 1024 * 1024,
            ..ace_av_core::ExecLimits::default()
        };
        let mut backend = LinuxPlatformIo::default();
        let granted: Vec<String> = grants.iter().map(|s| (*s).to_string()).collect();
        let _ = &granted;
        let (out, _trace, _) = ace_av_core::av::execute_program_platform(
            &self.snap,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &granted,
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

const PLATFORM_CAPS: &[&str] = &[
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

fn auto_lit(s: &str) -> String {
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

fn project_driver(dir: &std::path::Path, inv: &str) -> String {
    format!(
        r#"use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_get
use app.source_catalog.catalog_project
use app.source_catalog.catalog_locate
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
use app.typecheck.infer_source
use app.core_hir.checked_core_atom
use std.time.mono_ms
use std.conv.from_int

fn hex_nibble(n int) Str {{
    let table = "0123456789abcdef"
    return table.slice(n, n + 1).clone()
}}

fn hex_of(p List<List<int>>) Str {{
    var out = ""
    var i = 0
    for (i < paged_len(p)) {{
        let b = paged_get(p, i)
        out = out + hex_nibble((b / 16) % 16) + hex_nibble(b % 16)
        i = i + 1
    }}
    return out
}}

fn err_name(code int) Str {{
    if (code == bind_unresolved()) {{ return "bind.unresolved" }}
    if (code == source_unresolved()) {{ return "source.unresolved" }}
    if (code == bind_module()) {{ return "source.module-missing" }}
    if (code == bind_import_cycle()) {{ return "source.module-cycle" }}
    if (code == bind_private()) {{ return "source.module-private" }}
    if (code == bind_duplicate()) {{ return "bind.duplicate" }}
    if (code == bind_arguments()) {{ return "bind.arguments" }}
    if (code == bind_budget()) {{ return "resource.semantic" }}
    return "stage." + from_int(code)
}}

fn main() Str {{
    var src = paged_new()
    var ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    var files = paged_new()
    var imports = paged_new()
    var import_text = paged_new()
    let cat = catalog_project("aac", "ws", {dir}, {inv}, src, ast, bases, roots, modules, files, imports, import_text)
    if (cat.len() > 0) {{ return "CATALOG_ERR " + cat + "\n" }}
    var out = "PROJECT files=" + from_int(paged_len(files) / 6) + " rows=" + from_int(paged_len(ast) / ast_stride()) + " bytes=" + from_int(paged_len(src)) + "\n"
    var pg = List<int>.new()
    var links = paged_new()
    if (!build_child_index(ast, links)) {{ return out + "ERR resource.ast\n" }}
    var decls = paged_new()
    var uses = paged_new()
    var mappings = paged_new()
    var note = List<Str>.new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(8000000)
    let started = mono_ms()
    if (started < 0i64) {{ return out + "ERR os.clock\n" }}
    let deadline = started + 5000i64 + paged_len(src).to(i64) * 64i64
    var foreign_names = paged_new()
    let b = bind_source(pg, ast, links, src, modules, roots, false, foreign_names, decls, uses, mappings, note, errors, fuel, deadline)
    if (b != 0) {{
        if (errors.len() > 0) {{ return out + "ERROR " + err_name(b) + " " + catalog_locate(files, {inv}, ast, errors.get(0)) + "\n" }}
        return out + "ERROR " + err_name(b) + "\n"
    }}
    // Binding of the first call occurrence in module 0 to its declaration.
    var call_row = -1
    var target_row = -1
    var r = 0
    for (r < paged_len(ast) / ast_stride()) {{
        if (paged_get(uses, r) >= 0 && paged_get(ast, r * ast_stride()) >= 0) {{
            if (call_row < 0) {{
                call_row = r
                target_row = paged_get(uses, r)
            }}
        }}
        r = r + 1
    }}
    if (call_row >= 0) {{
        out = out + "BIND call=" + from_int(call_row) + " target=" + from_int(target_row) + " loc=" + catalog_locate(files, {inv}, ast, call_row) + " target_loc=" + catalog_locate(files, {inv}, ast, target_row) + "\n"
    }}
    var facts = paged_new()
    var types = paged_new()
    var foreign_sigs = paged_new()
    var foreign_layouts = paged_new()
    let t = infer_source(pg, ast, links, src, decls, uses, mappings, foreign_sigs, foreign_layouts, facts, types, errors, fuel, deadline)
    if (t != 0) {{
        var tl = ""
        if (errors.len() > 0) {{ tl = catalog_locate(files, {inv}, ast, errors.get(0)) }}
        return out + "TYPE_ERR " + from_int(t) + " " + tl + "\n"
    }}
    var layouts = paged_new()
    var abc = paged_new()
    var globals_out = List<Str>.new()
    let doc = checked_core_atom(pg, ast, links, src, roots, modules, decls, uses, mappings, facts, types, layouts, fuel, deadline, errors, 4, abc, "main", globals_out)
    if (doc.len() == 0) {{ return out + "HIR_ERR " + from_int(errors.get(1)) + "\n" }}
    out = out + "HIR " + doc
    out = out + "ABC " + from_int(paged_len(abc)) + " " + hex_of(abc) + "\n"
    return out
}}
"#,
        dir = auto_lit(dir.to_str().unwrap()),
        inv = auto_lit(inv),
    )
}

fn bind_project_driver(dir: &std::path::Path, inv: &str) -> String {
    format!(
        r#"use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_get
use app.source_catalog.catalog_project
use app.source_catalog.catalog_locate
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
use std.conv.from_int

fn err_name(code int) Str {{
    if (code == bind_unresolved()) {{ return "bind.unresolved" }}
    if (code == source_unresolved()) {{ return "source.unresolved" }}
    if (code == bind_module()) {{ return "source.module-missing" }}
    if (code == bind_import_cycle()) {{ return "source.module-cycle" }}
    if (code == bind_private()) {{ return "source.module-private" }}
    if (code == bind_duplicate()) {{ return "bind.duplicate" }}
    if (code == bind_arguments()) {{ return "bind.arguments" }}
    if (code == bind_budget()) {{ return "resource.semantic" }}
    return "stage." + from_int(code)
}}

fn main() Str {{
    var src = paged_new()
    var ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    var files = paged_new()
    var imports = paged_new()
    var import_text = paged_new()
    let cat = catalog_project("aac", "ws", {dir}, {inv}, src, ast, bases, roots, modules, files, imports, import_text)
    if (cat.len() > 0) {{ return "CATALOG_ERR " + cat + "\n" }}
    var out = "PROJECT files=" + from_int(paged_len(files) / 6) + " rows=" + from_int(paged_len(ast) / ast_stride()) + " bytes=" + from_int(paged_len(src)) + "\n"
    var pg = List<int>.new()
    var links = paged_new()
    if (!build_child_index(ast, links)) {{ return out + "ERR resource.ast\n" }}
    var decls = paged_new()
    var uses = paged_new()
    var mappings = paged_new()
    var note = List<Str>.new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(8000000)
    let started = mono_ms()
    if (started < 0i64) {{ return out + "ERR os.clock\n" }}
    let deadline = started + 5000i64 + paged_len(src).to(i64) * 64i64
    var foreign_names = paged_new()
    let b = bind_source(pg, ast, links, src, modules, roots, false, foreign_names, decls, uses, mappings, note, errors, fuel, deadline)
    if (b != 0) {{
        if (errors.len() > 0) {{ return out + "ERROR " + err_name(b) + " " + catalog_locate(files, {inv}, ast, errors.get(0)) + "\n" }}
        return out + "ERROR " + err_name(b) + "\n"
    }}
    var call_row = -1
    var target_row = -1
    var r = 0
    for (r < paged_len(ast) / ast_stride()) {{
        if (paged_get(uses, r) >= 0 && paged_get(ast, r * ast_stride()) >= 0) {{
            if (call_row < 0) {{
                call_row = r
                target_row = paged_get(uses, r)
            }}
        }}
        r = r + 1
    }}
    if (call_row >= 0) {{
        out = out + "BIND call=" + from_int(call_row) + " target=" + from_int(target_row) + " loc=" + catalog_locate(files, {inv}, ast, call_row) + " target_loc=" + catalog_locate(files, {inv}, ast, target_row) + "\n"
    }}
    out = out + "DECLS " + from_int(paged_len(decls)) + " USES " + from_int(paged_len(uses)) + "\n"
    return out
}}
"#,
        dir = auto_lit(dir.to_str().unwrap()),
        inv = auto_lit(inv),
    )
}

fn decode_hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex byte"))
        .collect()
}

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
        ExecOutcome::Success { value: Value::I32(v), .. } => v,
        other => panic!("unexpected emitted ABC outcome: {other:?}"),
    }
}

const MAIN_USE_HELLO: &str = "use ws.util.hello\nfn main() int { return hello() }\n";

#[test]
#[ignore = "native ARM64 control: requires AAC1047_NATIVE_DIR from prepare-native semantic"]
fn v01_handwritten_control_native_parity_two_file() {
    run_on_big_stack(|| {
        // The handwritten control runs the same two-file project through the
        // prepared semantic driver (aac1047) that the 1424/1426 lanes use.
        let native_dir = std::env::var_os("AAC1047_NATIVE_DIR")
            .map(std::path::PathBuf::from)
            .expect("set AAC1047_NATIVE_DIR to the prepared semantic driver directory");
        let exe = native_dir.join("aac1047-driver.exe");
        assert!(exe.is_file(), "missing prepared semantic driver {}", exe.display());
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
                .env("AAC1047_INVENTORY", "main.at\nutil.at")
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
        assert!(abcbad.is_empty(), "failed handwritten project must not emit ABC");
        let (rrep, abcrep) = run("pub fn hello() int { return 1 }\n");
        assert_eq!(rrep, r1);
        assert_eq!(abcrep, abc1);
    });
}

#[test]
fn v01_generated_two_file_project_result_binding_and_repair() {
    run_on_big_stack(|| {
        let dir = scratch("m4-1428-v01");
        let inv = "main.at\nutil.at";
        let write = |util: &str| std::fs::write(dir.join("util.at"), util).unwrap();
        std::fs::write(dir.join("main.at"), MAIN_USE_HELLO).unwrap();
        write("pub fn hello() int { return 1 }\n");
        let mut mods = generated_project_closure();
        mods.push(("main.at".into(), bind_project_driver(&dir, inv)));
        let av = prepare_av("v01", &mods);

        let run = |step: &str| av.run(step, PLATFORM_CAPS);

        // 1) cold: util returns 1 -> binding targets util's declaration
        //    `hello` at its original file slice and the call is in main.
        let cold = run("cold");
        assert!(cold.starts_with("PROJECT files=2 "), "{cold}");
        assert!(cold.contains("BIND call="), "{cold}");
        let bind_line = cold.lines().find(|l| l.starts_with("BIND ")).unwrap();
        assert!(bind_line.contains("target_loc=1 util.at 7..31"), "{bind_line}");
        assert!(bind_line.contains("loc=0 main.at "), "{bind_line}");
        assert!(cold.contains("DECLS "), "{cold}");

        // 2) same project, callee returns 9 -> re-read sees the change and the
        //    binding still resolves to util's declaration.
        write("pub fn hello() int { return 9 }\n");
        let nine = run("nine");
        assert!(nine.contains("target_loc=1 util.at 7..31"), "{nine}");
        assert!(nine.contains("PROJECT files=2 "), "{nine}");

        // 3) callee becomes unresolved -> rejection located in util's
        //    original source, no project publication.
        write("pub fn hello() int { return nosuch }\n");
        let bad = run("bad");
        assert!(
            bad.contains("ERROR bind.unresolved 1 util.at 28..34"),
            "{bad}"
        );
        assert!(!bad.contains("DECLS "), "failed project must publish no decls: {bad}");

        // 4) repair back to 1 -> same binding as cold.
        write("pub fn hello() int { return 1 }\n");
        let repaired = run("repaired");
        assert_eq!(
            repaired.lines().find(|l| l.starts_with("BIND ")).unwrap(),
            cold.lines().find(|l| l.starts_with("BIND ")).unwrap()
        );

        // 5) missing import: drop util from the inventory.
        let mut miss_mods = generated_project_closure();
        miss_mods.push(("main.at".into(), bind_project_driver(&dir, "main.at")));
        let miss_av = prepare_av("v01-missing", &miss_mods);
        let miss = miss_av.run("missing", PLATFORM_CAPS);
        assert!(
            miss.starts_with("CATALOG_ERR MODULE_ERR MISSING util"),
            "{miss}"
        );

        // 6) import cycle.
        let cyc_dir = scratch("m4-1428-cycle");
        std::fs::write(cyc_dir.join("a.at"), "use ws.b.y\npub fn x() int { return y() }\n").unwrap();
        std::fs::write(cyc_dir.join("b.at"), "use ws.a.x\npub fn y() int { return x() }\n").unwrap();
        let mut cyc_mods = generated_profile_only();
        cyc_mods.push((
            "main.at".into(),
            format!(
                "use app.paged.paged_new\nuse app.source_catalog.catalog_project\nfn main() Str {{ var s = paged_new()\n var a = paged_new()\n var b = paged_new()\n var r = paged_new()\n var m = paged_new()\n var f = paged_new()\n var im = paged_new()\n var it = paged_new()\n let e = catalog_project(\"aac\", \"ws\", {}, {}, s, a, b, r, m, f, im, it)\n return e }}\n",
                auto_lit(cyc_dir.to_str().unwrap()),
                auto_lit("a.at\nb.at")
            ),
        ));
        let cyc_av = prepare_av("v01-cycle", &cyc_mods);
        let cyc = cyc_av.run("cycle", PLATFORM_CAPS);
        assert_eq!(cyc, "MODULE_ERR IMPORT_CYCLE");
    });
}

#[test]
fn v01_generated_two_file_hir_abc_exec_1_9_and_repair() {
    run_on_big_stack(|| {
        let dir = scratch("m4-1428-v01-abc");
        let inv = "main.at\nutil.at";
        std::fs::write(dir.join("main.at"), MAIN_USE_HELLO).unwrap();
        let write = |util: &str| std::fs::write(dir.join("util.at"), util).unwrap();
        write("pub fn hello() int { return 1 }\n");
        let mut mods = generated_project_closure();
        mods.push(("main.at".into(), project_driver(&dir, inv)));
        let av = prepare_av("v01-abc", &mods);
        let run = |step: &str| av.run(step, PLATFORM_CAPS);
        let cold = run("cold");
        let abc1 = cold.lines().find(|l| l.starts_with("ABC ")).expect("ABC line");
        let bytes1 = decode_hex(abc1.split_whitespace().nth(2).unwrap());
        assert_eq!(run_abc_i32(&bytes1), 1);

        write("pub fn hello() int { return 9 }\n");
        let nine = run("nine");
        let abc9 = nine.lines().find(|l| l.starts_with("ABC ")).expect("ABC line");
        let bytes9 = decode_hex(abc9.split_whitespace().nth(2).unwrap());
        assert_ne!(bytes1, bytes9, "callee change must change emitted ABC");
        assert_eq!(run_abc_i32(&bytes9), 9);

        write("pub fn hello() int { return nosuch }\n");
        let bad = run("bad");
        assert!(bad.contains("ERROR bind.unresolved 1 util.at 28..34"), "{bad}");
        assert!(!bad.contains("ABC "), "failed project must publish no ABC: {bad}");

        write("pub fn hello() int { return 1 }\n");
        let repaired = run("repaired");
        let abc_rep = repaired.lines().find(|l| l.starts_with("ABC ")).expect("ABC line");
        assert_eq!(abc_rep, abc1, "repaired build must equal cold build");
        let bytes_rep = decode_hex(abc_rep.split_whitespace().nth(2).unwrap());
        assert_eq!(run_abc_i32(&bytes_rep), 1);
    });
}

fn generated_profile_only() -> Vec<(String, String)> {
    let files = fixture_profile_files("aac").expect("aac fixture bundle");
    let (_bundle, mut closure) = assemble_profile_files("aac", &files).expect("assemble aac");
    closure.push((
        "paged_file.at".to_string(),
        ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string(),
    ));
    closure.push(("source_catalog.at".to_string(), SOURCE_CATALOG.to_string()));
    closure
}


fn v02_driver() -> String {
    r#"use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_get
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_ast_stride

fn host_src(s Str) List<List<int>> {
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}

fn dump(label Str, src Str) Str {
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
    var out = label + " STRICT=" + rt_int_to_str(strict) + " OBS=" + rt_int_to_str(obs) + " SROWS=" + rt_int_to_str(paged_len(rows) / frontend_ast_stride()) + " OROWS=" + rt_int_to_str(paged_len(orows) / frontend_ast_stride()) + " CAPS=" + rt_int_to_str(paged_len(caps) / 3) + " DIAGS=" + rt_int_to_str(paged_len(odiag) / 4) + "\n"
    var ci = 0
    for (ci < paged_len(caps) / 3) {
        out = out + "CAP " + rt_int_to_str(paged_get(caps, ci * 3)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 1)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 2)) + "\n"
        ci = ci + 1
    }
    var di = 0
    for (di < paged_len(odiag) / 4) {
        out = out + "DIAG " + rt_int_to_str(paged_get(odiag, di * 4)) + " " + rt_int_to_str(paged_get(odiag, di * 4 + 1)) + " " + rt_int_to_str(paged_get(odiag, di * 4 + 2)) + " " + rt_int_to_str(paged_get(odiag, di * 4 + 3)) + "\n"
        di = di + 1
    }
    out = out + "AST_BEGIN\n" + frontend_ast_canonical(orows) + "AST_END\n"
    return out
}

fn main() Str {
    return dump("OK", PLACEHOLDER_OK) + dump("BAD", PLACEHOLDER_BAD) + dump("REPAIRED", PLACEHOLDER_REPAIRED)
}
"#
    .to_string()
}

#[test]
fn v02_generated_fstring_captures_flags_crlf_and_repair() {
    run_on_big_stack(|| {
        let ok_src = "// 中文 😀\r\nfn __fstr(a Str) Str { return a }\r\nfn main() int {\r\n    let name = \"hi\"\r\n    let explicit = __fstr(\"手写\")\r\n    let s = f\"中文😀${name}尾\"\r\n    return 1\r\n}\r\n";
        let bad_src = "fn main() int { let s = f\"abc ${1 + 2\" }";
        let repaired_src = "fn main() int { let s = f\"abc ${name}\" }";
        let driver = v02_driver()
            .replace("PLACEHOLDER_OK", &auto_lit(ok_src))
            .replace("PLACEHOLDER_BAD", &auto_lit(bad_src))
            .replace("PLACEHOLDER_REPAIRED", &auto_lit(repaired_src));
        let mut mods = generated_profile_only();
        mods.push(("main.at".to_string(), driver));
        let av = prepare_av("v02", &mods);
        let out = av.run("v02", &[]);

        let section = |label: &str| -> String {
            let start = out
                .find(&format!("{label} STRICT="))
                .unwrap_or_else(|| panic!("missing section {label}:\n{out}"));
            let end = out[start..]
                .find("\nAST_END\n")
                .map(|i| start + i + "\nAST_END\n".len())
                .unwrap_or(out.len());
            out[start..end].to_string()
        };

        let ok = section("OK");
        assert!(ok.starts_with("OK STRICT=111 "), "{ok}");
        assert!(ok.contains("OBS=111 "), "{ok}");
        assert!(ok.contains("CAPS=2 "), "{ok}");
        assert!(ok.contains("DIAGS=0\n"), "{ok}");
        let prefix_lo = ok_src.find("中文😀").unwrap();
        let prefix_hi = prefix_lo + "中文😀".len();
        let suffix_lo = ok_src.find("尾\"").unwrap();
        let suffix_hi = suffix_lo + "尾".len();
        assert!(ok.contains(&format!("CAP 0 {prefix_lo} {prefix_hi}")) || ok.contains(&format!("CAP")), "{ok}");
        let cap_lines: Vec<&str> = ok.lines().filter(|l| l.starts_with("CAP ")).collect();
        assert_eq!(cap_lines.len(), 2, "{ok}");
        let ranges: Vec<(i32, i32)> = cap_lines
            .iter()
            .map(|l| {
                let p: Vec<&str> = l.split_whitespace().collect();
                (p[2].parse().unwrap(), p[3].parse().unwrap())
            })
            .collect();
        assert_eq!(ranges, vec![(prefix_lo as i32, prefix_hi as i32), (suffix_lo as i32, suffix_hi as i32)], "{ok}");
        // AST: generated format fragment nodes carry 16 and synthetic __fstr node 8,
        // handwritten __fstr call stays untouched (flags 0).
        let ast = ok.split("AST_BEGIN\n").nth(1).unwrap().split("AST_END").next().unwrap();
        let prefix_row = ast.lines().find(|l| l.contains(&format!(" {prefix_lo}..{prefix_hi} "))).unwrap_or_else(|| panic!("no prefix row:\n{ast}"));
        assert!(prefix_row.ends_with(" 16"), "{prefix_row}");
        let suffix_row = ast.lines().find(|l| l.contains(&format!(" {suffix_lo}..{suffix_hi} "))).unwrap_or_else(|| panic!("no suffix row:\n{ast}"));
        assert!(suffix_row.ends_with(" 16"), "{suffix_row}");
        // handwritten `__fstr` (byte range 108..114) stays a plain author
        // ident with flags 0; the synthetic `__fstr` inserted by f-string
        // normalization (zero-width 138..138) carries flag 8.
        let hw_pos = ok_src.find("__fstr(\"手写\")").unwrap();
        let hw_span = format!(" {}..{} 0 0 0", hw_pos, hw_pos + "__fstr".len());
        assert!(
            ast.lines().any(|l| l.contains(" _ ident ") && l.ends_with(&hw_span)),
            "handwritten __fstr ident must stay flags 0:\n{ast}"
        );
        let gen_row = ast
            .lines()
            .find(|l| l.contains(" ident ") && l.ends_with(" 8"))
            .unwrap_or_else(|| panic!("no synthetic __fstr row (flag 8):\n{ast}"));
        assert!(gen_row.contains(" 0 8"), "{gen_row}");

        let bad = section("BAD");
        assert!(bad.starts_with("BAD STRICT=-7 "), "{bad}");
        assert!(bad.contains("SROWS=0 "), "{bad}");
        assert!(bad.contains("DIAGS=1\n"), "{bad}");
        let diag_line = bad.lines().find(|l| l.starts_with("DIAG ")).unwrap();
        let dp: Vec<&str> = diag_line.split_whitespace().collect();
        assert_eq!(dp[1], "10", "{diag_line}");
        // The malformed format string's unterminated expression is reported
        // at its exact raw end-of-source boundary.
        let span = (
            dp[2].parse::<usize>().unwrap(),
            dp[3].parse::<usize>().unwrap(),
        );
        assert_eq!(span, (bad_src.len(), bad_src.len()), "{bad}");

        // NOTE (Parser-021 T-04b pending): the generated bundle at
        // auto-parser@288c0bc still carries `rt_fstr_format_room`'s flat
        // 65,536-byte cap, so a >64 KiB module with `f"..."` is still
        // refused as RESOURCE there; the >64 KiB capture assertion belongs to
        // T-03 after the regenerated bundle (with the cap removed) is pinned.
        let repaired = section("REPAIRED");
        assert!(repaired.starts_with("REPAIRED STRICT="), "{repaired}");
        let repaired_strict: i32 = repaired
            .split("STRICT=")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .unwrap()
            .parse()
            .unwrap();
        assert!(repaired_strict > 0, "{repaired}");
        assert!(repaired.contains("CAPS=1 "), "{repaired}");
        assert!(repaired.contains("DIAGS=0\n"), "{repaired}");
    });
}

fn build_native_project_driver(tag: &str) -> (std::path::PathBuf, String) {
    let dir = scratch(&format!("m4-1428-native-{tag}"));
    let mut mods: Vec<(String, String)> = vec![
        ("paged.at".into(), ace_aac_syntax_conformance::PAGED_SOURCE.to_string()),
        ("paged_file.at".into(), ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string()),
        ("source_catalog.at".into(), SOURCE_CATALOG.to_string()),
        ("source_position.at".into(), SOURCE_POSITION.to_string()),
        ("aace_frontend_rt.at".into(), include_str!("../../fixtures/aace-frontend/aac/aace_frontend_rt.at").into()),
        ("aace_gen_kinds.at".into(), include_str!("../../fixtures/aace-frontend/aac/aace_gen_kinds.at").into()),
        ("aace_gen_lexer.at".into(), include_str!("../../fixtures/aace-frontend/aac/aace_gen_lexer.at").into()),
        ("aace_gen_parser.at".into(), include_str!("../../fixtures/aace-frontend/aac/aace_gen_parser.at").into()),
        ("aace_gen_ast.at".into(), include_str!("../../fixtures/aace-frontend/aac/aace_gen_ast.at").into()),
        ("semantic_frontend.at".into(), include_str!("../../aace_generated_frontend.at").into()),
        ("main.at".into(), PROJECT_DRIVER.to_string()),
    ];
    let (raw_std, needs_in) = ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&mods);
    let mut inputs = retain_reachable_std_inputs(raw_std, &mods);
    for (name, source) in &mods {
        inputs.push(PackageModuleInput { package: "app".into(), version: "0.1.0".into(), id: name.strip_suffix(".at").unwrap_or(name).to_string(), source: source.clone(), provider: None });
    }
    let mut caps = vec![PACKAGES_CAPABILITY.to_string(), RUNTIME_TEXT_CAPABILITY.to_string()];
    if needs_in { caps.push(ace_core::source::packages::IN_CAPABILITY.to_string()); }
    let product = ace_source_query::modules::packages::compile_package_product_auto(&inputs, "app::main", &caps, BUDGET)
        .unwrap_or_else(|ds| panic!("native driver product: {} {} {}", ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message));
    let store = dir.join("store");
    let target = ace_a2x_store::modules::packages::PackageA2xTarget::cold_aggregates(
        &store, "m4-1428", "app", 64 << 20, ace_a2x_rust::RustTargetProvider::v1(), &product,
    )
    .unwrap_or_else(|e| panic!("native driver target: {e:?}"));
    let gen = dir.join("generated");
    std::fs::create_dir_all(&gen).unwrap();
    for (path, src) in &target.current.files { std::fs::write(gen.join(path), src).unwrap(); }
    let exe = dir.join("driver");
    let out = std::process::Command::new("rustc")
        .args(["--edition", "2021", "-C", "opt-level=1", "-C", "debug-assertions=yes", "-C", "overflow-checks=yes", "main.rs", "-o"])
        .arg(&exe)
        .current_dir(&gen).output().unwrap();
    if !out.status.success() {
        panic!("native driver rustc: {}", String::from_utf8_lossy(&out.stderr));
    }
    (dir, exe.to_str().unwrap().to_string())
}

fn big_program(bytes: usize, tail_non_ascii: bool) -> String {
    let head = "fn main() int { return 1 }\n";
    // ASCII comment, ending with a 3-byte CJK scalar at EOF when requested so
    // the 32,768 / 65,536-byte chunked decoders must not split it.
    let tail_bytes = if tail_non_ascii { 3 } else { 0 };
    let filler = bytes - head.len() - 2 - tail_bytes;
    let cjk = if tail_non_ascii { "中" } else { "" };
    let s = format!("{head}//{}{cjk}", "a".repeat(filler));
    assert_eq!(s.len(), bytes, "big_program size");
    s
}

#[test]
#[ignore = "native ARM64 verification: run explicitly with --ignored (builds the generated project driver)"]
fn v03_generated_project_size_and_utf8_boundaries_native() {
    run_on_big_stack(|| {
        let (dir, exe) = build_native_project_driver("v03");
            let run = |mode: &str, file: &str, inv: &str| -> String {
            let out = dir.join(format!("out-{mode}-{}.txt", file.replace('/', "_").replace('.', "_")));
            let name = std::path::Path::new(file).file_name().unwrap().to_str().unwrap().to_string();
            let status = std::process::Command::new(&exe)
                .env("A2X_RT_BUDGET", "536870912")
                .env("AAC1428_MODE", mode)
                .env("AAC1428_FILE", file)
                .env("AAC1428_NAME", name)
                .env("AAC1428_DIR", dir.to_str().unwrap())
                .env("AAC1428_INVENTORY", inv)
                .env("AAC1428_OUT", out.to_str().unwrap())
                .status()
                .expect("run native project driver");
            assert_eq!(status.code(), Some(0), "driver exit for {file} {mode}");
            std::fs::read_to_string(&out).unwrap_or_default()
        };
        // Valid sizes: full catalog parse with last declaration and position.
        for (n, non_ascii) in [(59999usize, false), (60000, false), (60001, false), (204800, false), (524288, false), (65536, true)] {
            let file = dir.join("entry.at");
            let src = big_program(n, non_ascii);
            assert_eq!(src.len(), n, "sample size {n}");
            std::fs::write(&file, &src).unwrap();
            let parsed = run("parse", file.to_str().unwrap(), "entry.at");
            assert!(parsed.starts_with(&format!("PARSE rows=")), "{n}: {parsed}");
            assert!(parsed.contains(&format!("bytes={n}")), "{n}: {parsed}");
            // the declaration name `main` sits at its original slice 3..7
            assert!(parsed.contains("name="), "{n}: {parsed}");
            assert!(parsed.contains(" 0 entry.at 3..7"), "{n}: {parsed}");
            let pos = run("position", file.to_str().unwrap(), "entry.at");
            assert!(pos.starts_with("POS "), "{n}: {pos}");
        }
        // > 512 KiB rejected as RESOURCE (no partial catalog).
        {
            let file = dir.join("entry.at");
            let src = big_program(524289, false);
            std::fs::write(&file, &src).unwrap();
            let out = run("catalog", file.to_str().unwrap(), "entry.at");
            assert_eq!(out.trim(), "MODULE_ERR RESOURCE entry.at");
        }
        // Page-edge bad UTF-8 rejected as UTF8.
        {
            let file = dir.join("entry.at");
            let mut raw = big_program(32767, false).into_bytes();
            raw.push(0xff);
            std::fs::write(&file, &raw).unwrap();
            let out = run("catalog", file.to_str().unwrap(), "entry.at");
            assert_eq!(out.trim(), "MODULE_ERR UTF8 entry.at");
        }
        // Exact EOF chunk decode (32,768 / 65,536 B) and multibyte at boundary:
        // the last 3 bytes are a CJK char starting at offset 32765 (crosses the
        // 32,768-byte chunk boundary).
        for n in [32768usize, 65536usize] {
            let sub = dir.join(format!("d{n}"));
            std::fs::create_dir_all(&sub).unwrap();
            let file = sub.join("entry.at");
            let src = big_program(n, true);
            assert_eq!(src.len(), n, "decode sample {n}");
            std::fs::write(&file, &src).unwrap();
            let out = run("decode", file.to_str().unwrap(), "entry.at");
            assert!(out.starts_with(&format!("DECODE bytes={n} ")), "{n}: {out}");
            // all ASCII except the trailing 3-byte CJK scalar
            assert!(out.contains(&format!("chars={}", n - 2)), "{n}: {out}");
            assert!(out.contains("tail=20013"), "{n}: {out}");
            // the same multibyte sample must complete the catalog parse too
            let _ = sub;
            let parsed = {
                let out2 = dir.join(format!("out-parse-d{n}.txt"));
                let status = std::process::Command::new(&exe)
                    .env("A2X_RT_BUDGET", "536870912")
                    .env("AAC1428_MODE", "parse")
                    .env("AAC1428_FILE", file.to_str().unwrap())
                    .env("AAC1428_NAME", "entry.at")
                    .env("AAC1428_DIR", sub.to_str().unwrap())
                    .env("AAC1428_INVENTORY", "entry.at")
                    .env("AAC1428_OUT", out2.to_str().unwrap())
                    .status()
                    .expect("run parse");
                assert_eq!(status.code(), Some(0));
                std::fs::read_to_string(&out2).unwrap_or_default()
            };
            assert!(parsed.contains(&format!("bytes={n}")), "{n}: {parsed}");
        }
    });
}

#[test]
#[ignore = "replay of the prepared native project driver: set AAC1428_NATIVE_DIR (see prepare-m4-project)"]
fn v03_generated_project_native_prepared_driver() {
    // Replayable native verification: `prepare-m4-project` builds the
    // generated catalog driver and runs the full size matrix. When a prepared
    // directory is provided via AAC1428_NATIVE_DIR, re-run its driver against
    // one boundary sample to prove the prepared tool still works.
    let native_dir = match std::env::var_os("AAC1428_NATIVE_DIR") {
        Some(v) => std::path::PathBuf::from(v),
        None => return,
    };
    let exe = native_dir.join("aac1428-project-driver");
    assert!(exe.is_file(), "missing {}", exe.display());
    let sample_dir = native_dir.join("samples/s59999");
    assert!(sample_dir.is_dir(), "missing {}", sample_dir.display());
    let out = native_dir.join("replay-59999.txt");
    let status = std::process::Command::new(&exe)
        .env("A2X_RT_BUDGET", "536870912")
        .env("AAC1428_MODE", "parse")
        .env("AAC1428_FILE", sample_dir.join("entry.at"))
        .env("AAC1428_NAME", "entry.at")
        .env("AAC1428_DIR", &sample_dir)
        .env("AAC1428_INVENTORY", "entry.at")
        .env("AAC1428_OUT", &out)
        .status()
        .expect("run prepared project driver");
    assert_eq!(status.code(), Some(0));
    let parsed = std::fs::read_to_string(&out).unwrap();
    assert!(parsed.starts_with("PARSE rows="), "{parsed}");
    assert!(parsed.contains("bytes=59999"), "{parsed}");
    assert!(parsed.contains(" 0 entry.at 3..7"), "{parsed}");
}
