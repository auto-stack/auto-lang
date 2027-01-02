//! PLAN-1505 (M7 C2): Full AACE 4-Component Closure Self-Transpilation &
//! Zero-Auto-Seed Offline Rust Source Recovery Preparation Tool.
//!
//! Explicitly prepares and verifies:
//!   1. Native Spark ARM64 static ELF64 `aa2r` (0 PT_INTERP, 0 PT_DYNAMIC, 0 forbidden Rust
//!      transpiler symbols) + native static ELF64 `aav` + native reference `aac`.
//!   2. Pure Checked HIR (`aa2r.checked-hir/1`) data serializations (ZERO Rust codegen) for
//!      ALL FOUR pure-Auto AACE component closures:
//!        - `aa2r` (`aa2r/` 5 `.at` files)
//!        - `aav` (`aav/` 7 `.at` files)
//!        - `auto-parser-auto` (`../auto-parser/bootstrap/auto-parser-auto/` 10 `.at` files + CLI wrapper)
//!        - `aac` (locked generated 5-module frontend + `aace_generated_frontend.at` + `aac/` compiler core + `semantic_driver.at`)
//!   3. Invokes ONLY native static ELF64 `aa2r` to emit all 4 crates into a single standalone
//!      offline Cargo workspace `<OUT_DIR>/snapshot-workspace/` (ZERO external dependencies,
//!      ZERO handwritten RACE code, ZERO manual edits to any generated `.rs` file).
//!   4. Copies `snapshot-workspace/` to a completely isolated relocated directory
//!      `<OUT_DIR>/relocated-zero-seed/` and builds with ZERO Auto binaries in PATH and
//!      `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`.
//!   5. Runs 4-Way Recovered Self-Verification using ONLY the 4 recovered binaries:
//!        - `autoparser_recovered`: direct-reads `grammars/auto-source.at` -> emits 5 frontend
//!          modules byte-for-byte SHA-256 identical to `tests/aac-syntax/fixtures/aace-frontend/aac/*.at`!
//!        - `aa2r_recovered`: re-transpiles ALL 4 closure HIRs into `gen2/` -> 100% file-for-file
//!          byte-for-byte SHA-256 identity against gen1 `snapshot-workspace/`!
//!        - `aav_recovered`: executes checked ABC (arithmetic/control/records/recursion/closures/exceptions),
//!          AGE multi-instance checked-event dispatch, and AAC CTE (`cte.foreign-forbidden`,
//!          `EXTERNAL_CALLS=0`) -> 100% parity with native static ELF64 `aav`!
//!        - `aac_recovered`: runs `frontend-id` (`generated-auto-av` / `auto-source/aac`) and
//!          compiles real Auto programs (`14`, `257`, `43`, `17` + semantic refusal negative) through
//!          `semantic_tree.at -> binding -> typecheck -> HIR -> MIR -> ABC` -> 100% parity with native `aac`!
//!   6. Writes source-bound `<OUT_DIR>/aa2r-recovery-snapshot.manifest.json` consumed by the fast
//!      zero-implicit-build daily tests in `crates/a2x-rust/tests/m7_aa2r_full_closure_recovery.rs`.
//!
//! Usage:
//!   cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- [OUT_DIR]
//!   prepare_m7_aa2r_closure --hirs-only OUT_DIR  (portable input preparation, no native builds)
//!   prepare_m7_aa2r_closure_native --aav-ui-hir OUT_DIR  (only the optional AAV UI entry)
//!   prepare_m7_aa2r_closure_native --ui-frontend-hir OUT_DIR  (standalone parser, no VM)

use ace_a2x_rust::lower_coll::lower_language_program;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, SemanticView};
use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::{stdlib_u64_parse_source, RUNTIME_TEXT_CAPABILITY};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
    IN_CAPABILITY, PACKAGES_CAPABILITY,
};
use ace_core::verify::CheckedModule;
use ace_native::gen1_codegen::Config as Gen1Config;
use ace_native::linux_lang::{
    build_stdlib_ac_linux_for_target, build_stdlib_ac_linux_for_target_configured, DirectAcTrace,
    LinuxAcBuildOutcome,
};
use ace_native::mn_target::TargetDesc;
use ace_native::platform_io_linux::audit_elf_for_target;
use ace_source_query::modules::packages::{
    assemble_auto_package_stdlib_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, compile_package_product_auto_prepared_with_context,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::env;
use std::fmt::Write as _;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const AA2R_SOURCES: &[(&str, &str)] = &[
    ("hir_input.at", "aa2r/core/hir_input.at"),
    ("ffi_age_emit.at", "aa2r/core/ffi_age_emit.at"),
    ("rust_emit.at", "aa2r/core/rust_emit.at"),
    ("project_emit.at", "aa2r/core/project_emit.at"),
    ("main.at", "aa2r/driver/aa2r_main.at"),
];

const AAV_SOURCES: &[(&str, &str)] = &[
    ("abc_decode.at", "aav/core/abc_decode.at"),
    ("value.at", "aav/core/value.at"),
    ("num.at", "aav/core/num.at"),
    ("exec.at", "aav/core/exec.at"),
    ("age_session.at", "aav/host/age_session.at"),
    ("cte_exec.at", "aav/host/cte_exec.at"),
    ("main.at", "aav/driver/aav_main.at"),
];

const AUTOPARSER_FILES: &[&str] = &[
    "gx_tpl_rt.at",
    "gx_tpl_lex.at",
    "gx_tpl_par.at",
    "gx_tpl_ast.at",
    "gx_crypto.at",
    "gx_atom.at",
    "gx_emit_tables.at",
    "gx_emit_modules.at",
    "gx_compile.at",
    "grammar_frontend_gen.at",
];

const AACE_FRONTEND_FILES: &[&str] = &[
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

const AAC_COMPILER_MODULES: &[(&str, &str)] = &[
    ("paged.at", "aac/support/paged.at"),
    (
        "semantic_frontend.at",
        "tests/aac-syntax/aace_generated_frontend.at",
    ),
    ("semantic_tree.at", "aac/semantics/semantic_tree.at"),
    ("digest.at", "aac/support/digest.at"),
    ("paged_file.at", "aac/support/paged_file.at"),
    ("source_position.at", "aac/source/source_position.at"),
    ("source_catalog.at", "aac/source/source_catalog.at"),
    ("atom_data.at", "aac/support/atom_data.at"),
    ("binding.at", "aac/semantics/binding.at"),
    ("core_index.at", "aac/support/core_index.at"),
    ("initializers.at", "aac/semantics/initializers.at"),
    ("declarations.at", "aac/semantics/declarations.at"),
    ("specs.at", "aac/semantics/specs.at"),
    ("ct_bounds.at", "aac/semantics/ct_bounds.at"),
    ("ct_expand.at", "aac/semantics/ct_expand.at"),
    ("foreign_contract.at", "aac/semantics/foreign_contract.at"),
    ("foreign_json.at", "aac/semantics/foreign_json.at"),
    ("types.at", "aac/semantics/types.at"),
    ("numeric_literal.at", "aac/semantics/numeric_literal.at"),
    ("float_literal.at", "aac/semantics/float_literal.at"),
    ("typecheck.at", "aac/semantics/typecheck.at"),
    ("core_hir.at", "aac/hir/core_hir.at"),
    ("core_ops.at", "aac/hir/core_ops.at"),
    ("base_ir.at", "aac/mir/base_ir.at"),
    ("lower_base.at", "aac/mir/lower_base.at"),
    ("base_abc.at", "aac/mir/base_abc.at"),
    ("verify_base.at", "aac/mir/verify_base.at"),
    ("factory.at", "aac/host/cte-entry/factory.at"),
    ("core_globals.at", "aac/hir/core_globals.at"),
    ("core_records.at", "aac/hir/core_records.at"),
    ("patterns.at", "aac/semantics/patterns.at"),
    ("nominal_layout.at", "aac/semantics/nominal_layout.at"),
    ("facts_report.at", "aac/semantics/facts_report.at"),
    ("choices.at", "aac/semantics/choices.at"),
    (
        "instances_core.at",
        "aac/semantics/instances/instances_core.at",
    ),
    (
        "instances_solve.at",
        "aac/semantics/instances/instances_solve.at",
    ),
    (
        "instances_expand.at",
        "aac/semantics/instances/instances_expand.at",
    ),
    (
        "instances_types.at",
        "aac/semantics/instances/instances_types.at",
    ),
    (
        "instances_methods.at",
        "aac/semantics/instances/instances_methods.at",
    ),
    (
        "checked_facts.at",
        "aac/semantics/instances/checked_facts.at",
    ),
    ("query.at", "aac/driver/query.at"),
    ("store.at", "aac/store/store.at"),
    ("frontend_cache.at", "aac/store/frontend_cache.at"),
    ("parse_page_cache.at", "aac/store/parse_page_cache.at"),
    ("meta.at", "aac/semantics/meta/meta.at"),
    ("cte.at", "aac/semantics/cte/cte.at"),
    ("control.at", "aac/semantics/control/control.at"),
    ("resources.at", "aac/semantics/resources/resources.at"),
    ("domains.at", "aac/semantics/domains/domains.at"),
    ("domain_rows.at", "aac/semantics/domains/domain_rows.at"),
    ("checked_event.at", "aac/hir/checked_event.at"),
    ("desugar_gen.at", "aac/semantics/desugar_gen.at"),
    ("desugar_sched.at", "aac/semantics/desugar_sched.at"),
    ("desugar_source.at", "aac/semantics/desugar_source.at"),
    ("core_atom_bound.at", "aac/hir/core_atom_bound.at"),
    ("main.at", "tests/aac-syntax/semantic_driver.at"),
];

const AA2R_CAPS: &[&str] = &[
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

const AAV_CAPS: &[&str] = &[
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.write",
    "platform.mem",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.process",
    "platform.process.argv",
];

const AUTOPARSER_CLI_MAIN: &str = r#"// Pure Auto CLI wrapper for `auto-parser-auto` (PLAN-1505 / M7 C2).
// Usage: autoparser_recovered <inspect|emit|sha256|blake3> <request-file> [out-file]

use app.grammar_frontend_gen.generate_aace_frontend_from_sources
use app.grammar_frontend_gen.gx_blake3_str
use app.grammar_frontend_gen.gx_sha256_str
use app.grammar_frontend_gen.inspect_grammar_and_overlays
use std.bytes.decode_utf8
use std.file.read_bytes
use std.file.write_text

fn read_full_argv() List<Str> {
    var out = List<Str>.new()
    let reg = mem_alloc(65536)
    if (reg < 0) { return out }
    let n = proc_cmdline_fill_bytes(reg, 65536, 0)
    if (n <= 0 || n >= 65536) {
        let _free = mem_free(reg)
        return out
    }
    var pos = 0
    for (pos < n) {
        var bs = List<int>.new()
        for (pos < n) {
            let b = mem_read_u8(reg, pos)
            pos = pos + 1
            if (b == 0) { break }
            bs.push(b)
        }
        let dec = decode_utf8(bs)
        is dec {
            Some(s) -> { out.push(s.move) }
            None -> {
                let _bad = mem_free(reg)
                return List<Str>.new()
            }
        }
    }
    let _done = mem_free(reg)
    return out
}

fn read_utf8_file(path Str) Str {
    let raw = read_bytes(path)
    is raw {
        Some(bs) -> {
            let dec = decode_utf8(bs)
            is dec {
                Some(s) -> { return s }
                None -> { return "" }
            }
        }
        None -> { return "" }
    }
}

fn main() int {
    let argv = read_full_argv()
    if (argv.len() < 3) {
        return 2
    }
    let _prog = argv.remove(0)
    let mode = argv.remove(0)
    let in_path = argv.remove(0)
    var out_path = ""
    if (argv.len() > 0) {
        out_path = argv.remove(0)
    }
    let req = read_utf8_file(in_path)
    var res = ""
    if (mode == "inspect") {
        res = inspect_grammar_and_overlays(req)
    } else {
        if (mode == "emit") {
            res = generate_aace_frontend_from_sources(req)
        } else {
            if (mode == "sha256") {
                res = gx_sha256_str(req)
            } else {
                if (mode == "blake3") {
                    res = gx_blake3_str(req)
                } else {
                    return 2
                }
            }
        }
    }
    if (out_path.len() > 0) {
        if (write_text(out_path, res) != 0) {
            return 1
        }
        return 0
    }
    print(res)
    return 0
}
"#;

const AAC_SAMPLE_CASES: &[(&str, &str, i32)] = &[
    (
        "case_14",
        "fn add(a int, b int) int {\n    return a + b\n}\n\nfn main() int {\n    return add(5, 9)\n}\n",
        14,
    ),
    (
        "case_257",
        "fn sq(x int) int {\n    return x * x\n}\n\nfn main() int {\n    return sq(16) + 1\n}\n",
        257,
    ),
    (
        "case_43",
        "fn sum_to(n int) int {\n    var acc = 0\n    var i = 1\n    for (i <= n) {\n        acc = acc + i\n        i = i + 1\n    }\n    return acc\n}\n\nfn main() int {\n    return sum_to(9) - 2\n}\n",
        43,
    ),
    (
        "case_17",
        "fn fib(n int) int {\n    if (n <= 1) { return n }\n    return fib(n - 1) + fib(n - 2)\n}\n\nfn main() int {\n    return fib(7) + 4\n}\n",
        17,
    ),
];

const AAC_NEGATIVE_SAMPLE: &str =
    "fn main() int {\n    let x int = true\n    return x + undefined_sym\n}\n";

fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .ancestors()
        .nth(2)
        .expect("workspace root two levels above crates/av")
        .to_path_buf()
}

fn auto_parser_auto_dir() -> PathBuf {
    if let Some(p) = env::var_os("AUTO_PARSER_AUTO_DIR") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_dir(),
            "AUTO_PARSER_AUTO_DIR does not exist: {}",
            pb.display()
        );
        return pb;
    }
    let root = repo_root();
    let candidates = [
        PathBuf::from("/home/zpm/autostack/auto-parser/bootstrap/auto-parser-auto"),
        root.parent()
            .expect("parent of auto-lang")
            .join("auto-parser/bootstrap/auto-parser-auto"),
    ];
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .expect("could not locate read-only auto-parser/bootstrap/auto-parser-auto")
}

fn ensure_linux_elf_linker() -> PathBuf {
    if let Some(p) = env::var_os("ACE_LINUX_ELF_LINKER") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_absolute() && pb.is_file(),
            "ACE_LINUX_ELF_LINKER must be an existing absolute file: {}",
            pb.display()
        );
        return pb;
    }
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .expect("run rustc --print sysroot");
    assert!(out.status.success(), "rustc --print sysroot failed");
    let sysroot = String::from_utf8(out.stdout)
        .expect("utf8 sysroot")
        .trim()
        .to_string();
    let candidates = [
        PathBuf::from(&sysroot).join("lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"),
        PathBuf::from(&sysroot).join("lib/rustlib/aarch64-unknown-linux-gnu/bin/rust-lld"),
    ];
    let found = candidates
        .into_iter()
        .find(|p| p.is_file())
        .expect("could not locate ld.lld under rustc sysroot; set ACE_LINUX_ELF_LINKER");
    env::set_var("ACE_LINUX_ELF_LINKER", &found);
    found
}

fn prepare_collections_lib(repo: &Path) -> PathBuf {
    let lib = env::var_os("ACE_AAC_COLLECTIONS_LIB")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            repo.join("target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a")
        });
    assert!(
        lib.is_absolute() && lib.is_file(),
        "set ACE_AAC_COLLECTIONS_LIB to a prepared absolute archive: {}",
        lib.display()
    );
    lib
}

fn verify_static_elf64_aarch64(elf_path: &Path, check_no_forbidden_syms: bool) -> (usize, String) {
    let elf_bytes = fs::read(elf_path).expect("read produced ELF");
    assert!(
        elf_bytes.len() >= 64
            && &elf_bytes[..4] == b"\x7fELF"
            && elf_bytes[4] == 2
            && elf_bytes[5] == 1
            && elf_bytes[18..20] == 183u16.to_le_bytes(),
        "produced binary is not ELF64 little-endian AArch64: {}",
        elf_path.display()
    );
    let entry =
        audit_elf_for_target(TargetDesc::LINUX_AARCH64, &elf_bytes, 4096).unwrap_or_else(|e| {
            panic!(
                "ELF audit failed on {}: {}",
                elf_path.display(),
                e.message()
            )
        });
    assert!(entry != 0, "expected non-zero ELF64 AArch64 entry point");

    // Verify 0 PT_INTERP and 0 PT_DYNAMIC in program headers directly.
    let e_phoff = u64::from_le_bytes(elf_bytes[32..40].try_into().unwrap()) as usize;
    let e_phentsize = u16::from_le_bytes([elf_bytes[54], elf_bytes[55]]) as usize;
    let e_phnum = u16::from_le_bytes([elf_bytes[56], elf_bytes[57]]) as usize;
    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = u32::from_le_bytes(elf_bytes[off..off + 4].try_into().unwrap());
        assert_ne!(p_type, 3, "ELF contains PT_INTERP: {}", elf_path.display());
        assert_ne!(p_type, 2, "ELF contains PT_DYNAMIC: {}", elf_path.display());
    }

    if check_no_forbidden_syms {
        let out = Command::new("readelf")
            .env("LC_ALL", "C")
            .args(["-Ws"])
            .arg(elf_path)
            .output()
            .expect("run readelf -Ws");
        assert!(out.status.success(), "readelf -Ws failed");
        let syms = String::from_utf8_lossy(&out.stdout);
        for forbidden in [
            "ace_a2x",
            "a2x_rust",
            "ace_core",
            "ace_av",
            "auto_lang",
            "auto_val",
            "lower_language",
            "assemble_language",
        ] {
            assert!(
                !syms.contains(forbidden),
                "forbidden Rust transpiler symbol `{forbidden}` found in {}",
                elf_path.display()
            );
        }
    }
    (elf_bytes.len(), sha256_hex(&elf_bytes))
}

// ---------------------------------------------------------------------------
// Pure Checked HIR Data Serializer (`CheckedModule` -> `aa2r.checked-hir/1`)
// Zero Rust codegen — purely structural HIR data encoding.
// ---------------------------------------------------------------------------

fn escape_hir_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out
}

fn strip_mangled_pkg_mod(raw: &str) -> Option<(String, String, String)> {
    let s = raw.strip_prefix('p')?;
    let u1 = s.find('_')?;
    let len1: usize = s[..u1].parse().ok()?;
    let after1 = s.get(u1 + 1..)?;
    if after1.len() < len1 {
        return None;
    }
    let pkg_name = &after1[..len1];
    let rest1 = &after1[len1..];
    let s2 = rest1.strip_prefix('m')?;
    let u2 = s2.find('_')?;
    let len2: usize = s2[..u2].parse().ok()?;
    let after2 = s2.get(u2 + 1..)?;
    if after2.len() <= len2 {
        return None;
    }
    let mod_name = &after2[..len2];
    let tail = after2[len2..].strip_prefix('_')?;
    if mod_name.is_empty() || tail.is_empty() {
        return None;
    }
    Some((pkg_name.to_string(), mod_name.to_string(), tail.to_string()))
}

fn split_pkg_mod_and_name(
    raw: &str,
    mod_ids: &mut BTreeMap<String, usize>,
    mod_names: &mut Vec<String>,
) -> (usize, String) {
    let mut cleaned = raw;
    for prefix in ["t_", "sf_", "record_", "variant_", "rec_", "var_"] {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            cleaned = rest;
        }
    }
    if let Some((pkg, mname, item)) = strip_mangled_pkg_mod(cleaned) {
        if pkg == "app" && mname == "main" {
            return (0, item);
        }
        let full_mod = if pkg == "app" {
            mname
        } else {
            format!("{pkg}_{mname}")
        };
        let mid = if let Some(&existing) = mod_ids.get(&full_mod) {
            existing
        } else {
            let idx = mod_names.len();
            mod_names.push(full_mod.clone());
            mod_ids.insert(full_mod, idx);
            idx
        };
        return (mid, item);
    }
    (0, cleaned.to_string())
}

fn builtin_kind_str(b: BuiltinType) -> &'static str {
    match b {
        BuiltinType::I8 => "i8",
        BuiltinType::U8 => "u8",
        BuiltinType::I32 => "i32",
        BuiltinType::U32 => "u32",
        BuiltinType::I64 => "i64",
        BuiltinType::U64 => "u64",
        BuiltinType::F32 => "f32",
        BuiltinType::F64 => "f64",
        BuiltinType::Bool => "bool",
        BuiltinType::Char => "char",
        BuiltinType::Unit => "unit",
        BuiltinType::StrSlice => "str",
        BuiltinType::StrOwned => "Str",
    }
}

fn serialize_checked_hir_cli(checked: &CheckedModule, pkg_name: &str) -> String {
    let m = &checked.bundle().modules[0];
    let mut mod_names = vec!["main".to_string()];
    let mut mod_ids: BTreeMap<String, usize> = BTreeMap::new();
    mod_ids.insert("main".to_string(), 0);

    let mut type_mods = Vec::with_capacity(m.types.len());
    let mut type_clean_names = Vec::with_capacity(m.types.len());
    for td in &m.types {
        match &td.kind {
            TypeKind::Record(_) | TypeKind::Variant { .. } => {
                let (mid, cname) =
                    split_pkg_mod_and_name(&td.id_text, &mut mod_ids, &mut mod_names);
                type_mods.push(mid);
                type_clean_names.push(cname);
            }
            _ => {
                type_mods.push(0);
                type_clean_names.push(td.id_text.clone());
            }
        }
    }

    // Reachable closure: 100% of `app::*` + all transitively referenced `std::*` & intrinsics.
    let mut reachable_def = vec![false; m.defs.len()];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut entry_old_id: Option<usize> = None;
    for (did, d) in m.defs.iter().enumerate() {
        if let DefKind::Function { name, .. } = &d.kind {
            let mut cleaned = name.as_str();
            for prefix in ["t_", "sf_", "record_", "variant_", "rec_", "var_"] {
                if let Some(rest) = cleaned.strip_prefix(prefix) {
                    cleaned = rest;
                }
            }
            if let Some((pkg, mname, item)) = strip_mangled_pkg_mod(cleaned) {
                if pkg == "app" {
                    if mname == "main" && item == "main" {
                        entry_old_id = Some(did);
                    }
                    reachable_def[did] = true;
                    queue.push_back(did);
                }
            } else if cleaned == "main" {
                entry_old_id = Some(did);
                reachable_def[did] = true;
                queue.push_back(did);
            }
        }
    }
    while let Some(did) = queue.pop_front() {
        if let Some(bid) = m.defs[did].kind.fn_body() {
            for ex in &m.bodies[bid.0 as usize].exprs {
                match &ex.kind {
                    ExprKind::Call { callee, .. } | ExprKind::CreateClosure { callee, .. } => {
                        let cid = callee.0 as usize;
                        if !reachable_def[cid] {
                            reachable_def[cid] = true;
                            queue.push_back(cid);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    let mut def_remap: Vec<Option<usize>> = vec![None; m.defs.len()];
    let mut kept_defs: Vec<usize> = Vec::new();
    let mut body_remap: Vec<Option<usize>> = vec![None; m.bodies.len()];
    let mut kept_bodies: Vec<usize> = Vec::new();
    for (did, &keep) in reachable_def.iter().enumerate() {
        if keep {
            let new_did = kept_defs.len();
            def_remap[did] = Some(new_did);
            kept_defs.push(did);
            if let Some(bid) = m.defs[did].kind.fn_body() {
                let old_bid = bid.0 as usize;
                let new_bid = kept_bodies.len();
                body_remap[old_bid] = Some(new_bid);
                kept_bodies.push(old_bid);
            }
        }
    }

    let mut def_mods = Vec::with_capacity(kept_defs.len());
    let mut def_clean_names = Vec::with_capacity(kept_defs.len());
    for &old_did in &kept_defs {
        let d = &m.defs[old_did];
        match &d.kind {
            DefKind::Function { name, .. } => {
                let (mid, cname) = split_pkg_mod_and_name(name, &mut mod_ids, &mut mod_names);
                def_mods.push(mid);
                def_clean_names.push(cname);
            }
            DefKind::Method { name, record, .. } => {
                let mid = type_mods[record.0 as usize];
                let rname = &type_clean_names[record.0 as usize];
                def_mods.push(mid);
                def_clean_names.push(format!("{rname}_{name}"));
            }
            DefKind::Intrinsic { symbol, .. } => {
                def_mods.push(0);
                def_clean_names.push(symbol.clone());
            }
            DefKind::Foreign { declaration, .. } => {
                def_mods.push(0);
                def_clean_names.push(declaration.name.clone());
            }
        }
    }
    let entry_def_id = def_remap[entry_old_id.expect("CheckedModule must contain app::main")]
        .expect("entry def must be reachable");

    let mut extra_builtins: Vec<BuiltinType> = Vec::new();
    let mut builtin_map: BTreeMap<&'static str, usize> = BTreeMap::new();
    let base_type_count = m.types.len();

    {
        let mut register_ty = |tu: TypeUse| {
            if let TypeUse::Builtin(b) = tu {
                let k = builtin_kind_str(b);
                if !builtin_map.contains_key(k) {
                    let idx = base_type_count + extra_builtins.len();
                    extra_builtins.push(b);
                    builtin_map.insert(k, idx);
                }
            }
        };
        for td in &m.types {
            match &td.kind {
                TypeKind::List { elem } | TypeKind::Array { elem, .. } => register_ty(*elem),
                TypeKind::Record(shape) => {
                    for f in &shape.fields {
                        register_ty(f.ty);
                    }
                }
                TypeKind::Variant { arms } => {
                    for a in arms {
                        if let Some(p) = a.payload {
                            register_ty(p);
                        }
                    }
                }
                TypeKind::Function(sig) | TypeKind::Closure(sig) => {
                    for p in &sig.params {
                        register_ty(*p);
                    }
                    register_ty(sig.result);
                }
                _ => {}
            }
        }
        for &old_bid in &kept_bodies {
            let body = &m.bodies[old_bid];
            for loc in &body.locals {
                register_ty(loc.ty);
            }
            for pl in &body.places {
                register_ty(pl.ty);
            }
            for ex in &body.exprs {
                register_ty(ex.ty);
            }
        }
    }

    let resolve_ty = |tu: TypeUse| -> usize {
        match tu {
            TypeUse::Ref(tid) => tid.0 as usize,
            TypeUse::Builtin(b) => *builtin_map
                .get(builtin_kind_str(b))
                .expect("builtin registered in pass 1"),
        }
    };

    let is_bool_ty = |tu: TypeUse| -> bool {
        match tu {
            TypeUse::Builtin(BuiltinType::Bool) => true,
            TypeUse::Ref(tid) => matches!(m.types[tid.0 as usize].kind, TypeKind::Bool),
            _ => false,
        }
    };

    let total_types = base_type_count + extra_builtins.len();
    let mut out = String::with_capacity(1024 * 1024);
    let _ = writeln!(out, "AA2R_HIR\t1");
    let _ = writeln!(out, "SCHEMA\tauto.hir.checked/1");
    let _ = writeln!(out, "STATUS\tchecked");
    let _ = writeln!(out, "PACKAGE\t{pkg_name}");
    let _ = writeln!(out, "ENTRY\t{entry_def_id}");
    let _ = writeln!(out, "ENTRY_MODE\texit_code");

    for (mid, mname) in mod_names.iter().enumerate() {
        let _ = writeln!(out, "MODULE\t{mid}\t{mname}");
    }

    for (tid, td) in m.types.iter().enumerate() {
        match &td.kind {
            TypeKind::I8 => {
                let _ = writeln!(out, "TYPE\t{tid}\ti8");
            }
            TypeKind::U8 => {
                let _ = writeln!(out, "TYPE\t{tid}\tu8");
            }
            TypeKind::I32 => {
                let _ = writeln!(out, "TYPE\t{tid}\ti32");
            }
            TypeKind::U32 => {
                let _ = writeln!(out, "TYPE\t{tid}\tu32");
            }
            TypeKind::I64 => {
                let _ = writeln!(out, "TYPE\t{tid}\ti64");
            }
            TypeKind::U64 => {
                let _ = writeln!(out, "TYPE\t{tid}\tu64");
            }
            TypeKind::F32 => {
                let _ = writeln!(out, "TYPE\t{tid}\tf32");
            }
            TypeKind::F64 => {
                let _ = writeln!(out, "TYPE\t{tid}\tf64");
            }
            TypeKind::Bool => {
                let _ = writeln!(out, "TYPE\t{tid}\tbool");
            }
            TypeKind::Char => {
                let _ = writeln!(out, "TYPE\t{tid}\tchar");
            }
            TypeKind::Str => {
                let _ = writeln!(out, "TYPE\t{tid}\tstr");
            }
            TypeKind::StrOwned => {
                let _ = writeln!(out, "TYPE\t{tid}\tStr");
            }
            TypeKind::Nil => {
                let _ = writeln!(out, "TYPE\t{tid}\tnil");
            }
            TypeKind::List { elem } => {
                let etid = resolve_ty(*elem);
                let _ = writeln!(out, "TYPE\t{tid}\tlist\t{etid}");
            }
            TypeKind::Array { len, elem } => {
                let etid = resolve_ty(*elem);
                let _ = writeln!(out, "TYPE\t{tid}\tarray\t{len}\t{etid}");
            }
            TypeKind::Record(shape) => {
                let mid = type_mods[tid];
                let rname = &type_clean_names[tid];
                let _ = writeln!(
                    out,
                    "TYPE\t{tid}\trecord\t{mid}\t{rname}\t{}",
                    shape.fields.len()
                );
                for (fi, f) in shape.fields.iter().enumerate() {
                    let ftid = resolve_ty(f.ty);
                    let _ = writeln!(out, "FIELD\t{fi}\t{}\t{ftid}", f.name);
                }
            }
            TypeKind::Variant { arms } => {
                let mid = type_mods[tid];
                let vname = &type_clean_names[tid];
                let vkind = if arms.len() == 2
                    && ((arms[0].name == "None" && arms[1].name == "Some")
                        || (arms[0].name == "Some" && arms[1].name == "None"))
                {
                    "option"
                } else if arms.len() == 2
                    && ((arms[0].name == "Ok" && arms[1].name == "Err")
                        || (arms[0].name == "Err" && arms[1].name == "Ok"))
                {
                    "result"
                } else {
                    "enum"
                };
                let _ = writeln!(
                    out,
                    "TYPE\t{tid}\tvariant\t{mid}\t{vname}\t{vkind}\t{}",
                    arms.len()
                );
                for (ai, arm) in arms.iter().enumerate() {
                    let ptid = arm.payload.map(&resolve_ty).map(|x| x as i64).unwrap_or(-1);
                    let _ = writeln!(out, "ARM\t{ai}\t{}\t{ptid}", arm.name);
                }
            }
            TypeKind::Function(sig) => {
                let rtid = resolve_ty(sig.result);
                let _ = writeln!(out, "TYPE\t{tid}\tfn\t{}\t{rtid}", sig.params.len());
            }
            TypeKind::Closure(sig) => {
                let rtid = resolve_ty(sig.result);
                let pcsv = if sig.params.is_empty() {
                    "-".to_string()
                } else {
                    sig.params
                        .iter()
                        .map(|p| resolve_ty(*p).to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                let _ = writeln!(
                    out,
                    "TYPE\t{tid}\tclosure\t{}\t{rtid}\t{pcsv}",
                    sig.params.len()
                );
            }
            TypeKind::ExternHandle { name } => {
                let _ = writeln!(out, "TYPE\t{tid}\textern_handle\t0\t{name}");
            }
            other => panic!("unsupported TypeKind in {pkg_name}: {other:?}"),
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        let _ = writeln!(out, "TYPE\t{tid}\t{}", builtin_kind_str(*b));
    }

    for (new_did, &old_did) in kept_defs.iter().enumerate() {
        let d = &m.defs[old_did];
        let mid = def_mods[new_did];
        let dname = &def_clean_names[new_did];
        let fn_tid = d.kind.fn_type().expect("def has fn type").0 as usize;
        let ret_tid = match &m.types[fn_tid].kind {
            TypeKind::Function(sig) => resolve_ty(sig.result),
            other => panic!("def fn_type not Function: {other:?}"),
        };
        match &d.kind {
            DefKind::Function { body, .. } | DefKind::Method { body, .. } => {
                let new_bid = body_remap[body.0 as usize].expect("kept body");
                let _ = writeln!(
                    out,
                    "DEF\t{new_did}\tfn\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t{new_bid}"
                );
            }
            DefKind::Intrinsic { .. } => {
                let _ = writeln!(
                    out,
                    "DEF\t{new_did}\tintrinsic\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1"
                );
            }
            DefKind::Foreign { .. } => {
                let _ = writeln!(
                    out,
                    "DEF\t{new_did}\tforeign\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1"
                );
            }
        }
    }

    for (new_bid, &old_bid) in kept_bodies.iter().enumerate() {
        let body = &m.bodies[old_bid];
        let new_owner = def_remap[body.owner.0 as usize].expect("body owner reachable");
        let _ = writeln!(
            out,
            "BODY\t{new_bid}\t{new_owner}\t{}\t{}\t{}\t{}\t{}\t{}",
            body.entry.0,
            body.locals.len(),
            body.places.len(),
            body.exprs.len(),
            body.blocks.len(),
            body.loops.len(),
        );
        for (lid, loc) in body.locals.iter().enumerate() {
            let ltid = resolve_ty(loc.ty);
            let role = match loc.role {
                LocalRole::Param => "param",
                LocalRole::Binding => "binding",
                LocalRole::Capture => "capture",
            };
            let pidx: i64 = loc.index.map(|x| x as i64).unwrap_or(-1);
            let mut flags = if loc.mutable { 1 } else { 0 };
            if loc.role == LocalRole::Param && loc.param_mode == ParamMode::MutBorrow {
                flags |= 2;
            }
            let lname = if loc.name.is_empty() {
                format!("__tmp_{lid}")
            } else {
                loc.name.clone()
            };
            let _ = writeln!(
                out,
                "LOCAL\t{lid}\t{ltid}\t{role}\t{pidx}\t{flags}\t{lname}"
            );
        }
        for (pid, pl) in body.places.iter().enumerate() {
            let ptid = resolve_ty(pl.ty);
            let pmut = match pl.access {
                hir::Access::Mutable => 1,
                hir::Access::ReadOnly => 0,
            };
            let path_s = match &pl.kind {
                PlaceKind::Local => "-".to_string(),
                PlaceKind::FieldPath(fields) => fields
                    .iter()
                    .map(|f| f.0.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            };
            let _ = writeln!(
                out,
                "PLACE\t{pid}\t{}\t{ptid}\t{pmut}\t{path_s}",
                pl.local.0
            );
        }
        for (eid, ex) in body.exprs.iter().enumerate() {
            let etid = resolve_ty(ex.ty);
            let (op, a1, a2, a3, pay): (&str, i64, i64, i64, String) = match &ex.kind {
                ExprKind::Constant { value } => {
                    if is_bool_ty(ex.ty) {
                        ("const_bool", i64::from(*value), 0, 0, "-".into())
                    } else {
                        ("const_i32", i64::from(*value), 0, 0, "-".into())
                    }
                }
                ExprKind::Unit => ("const_unit", 0, 0, 0, "-".into()),
                ExprKind::NilLit => ("nil_lit", 0, 0, 0, "-".into()),
                ExprKind::NumericConst { ty, bits } => {
                    let lit = match ty {
                        BuiltinType::I8 => format!("{}i8", *bits as i8),
                        BuiltinType::U8 => format!("{}u8", *bits as u8),
                        BuiltinType::I32 => {
                            let v = *bits as i32;
                            if v == i32::MIN {
                                "i32::MIN".into()
                            } else {
                                format!("{v}i32")
                            }
                        }
                        BuiltinType::U32 => format!("{}u32", *bits as u32),
                        BuiltinType::I64 => {
                            let v = *bits as i64;
                            if v == i64::MIN {
                                "i64::MIN".into()
                            } else {
                                format!("{v}i64")
                            }
                        }
                        BuiltinType::U64 => format!("{bits}u64"),
                        BuiltinType::F32 => format!("f32::from_bits(0x{:08x}u32)", *bits as u32),
                        BuiltinType::F64 => format!("f64::from_bits(0x{:016x}u64)", *bits),
                        other => panic!("unexpected NumericConst ty: {other:?}"),
                    };
                    ("const_num", 0, 0, 0, lit)
                }
                ExprKind::CharLit { scalar } => {
                    ("const_char", i64::from(*scalar), 0, 0, "-".into())
                }
                ExprKind::StrLit { value } => ("str_lit", 0, 0, 0, escape_hir_str(value)),
                ExprKind::ReadLocal { local } => {
                    ("read_local", i64::from(local.0), 0, 0, "-".into())
                }
                ExprKind::Binary { op, lhs, rhs, .. } => {
                    let op_s = match op {
                        BinOp::Num { op, ty } => hir::num_op_atom(*op, *ty),
                        other => other.as_str().to_string(),
                    };
                    let ovf = if op.has_overflow_field() { 1 } else { 0 };
                    ("binary", i64::from(lhs.0), i64::from(rhs.0), ovf, op_s)
                }
                ExprKind::Unary { op, operand } => {
                    ("unary", i64::from(operand.0), 0, 0, op.atom_word())
                }
                ExprKind::Logical { op, lhs, rhs } => (
                    "logical",
                    i64::from(lhs.0),
                    i64::from(rhs.0),
                    0,
                    op.as_str().to_string(),
                ),
                ExprKind::Cast { operand, to } => (
                    "cast",
                    i64::from(operand.0),
                    0,
                    0,
                    builtin_kind_str(*to).to_string(),
                ),
                ExprKind::Call {
                    callee,
                    eval_args,
                    bindings,
                } => {
                    let payload = if eval_args.is_empty() {
                        "-".to_string()
                    } else {
                        let ea = eval_args
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",");
                        let bi = if bindings.is_empty() {
                            (0..eval_args.len())
                                .map(|i| format!("{i}:{i}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        } else {
                            bindings
                                .iter()
                                .map(|b| format!("{}:{}", b.param, b.arg))
                                .collect::<Vec<_>>()
                                .join(",")
                        };
                        format!("{ea}|{bi}")
                    };
                    (
                        "call",
                        def_remap[callee.0 as usize].expect("callee reachable") as i64,
                        eval_args.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::CreateClosure { callee, captures } => {
                    let payload = if captures.is_empty() {
                        "-".to_string()
                    } else {
                        captures
                            .iter()
                            .map(|c| c.local.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    (
                        "create_closure",
                        def_remap[callee.0 as usize].expect("closure callee reachable") as i64,
                        captures.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::CallClosure { callee, eval_args } => {
                    let payload = if eval_args.is_empty() {
                        "-".to_string()
                    } else {
                        eval_args
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    (
                        "call_closure",
                        i64::from(callee.0),
                        eval_args.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::ClosureClone { operand } => {
                    ("closure_clone", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextLen { operand } => {
                    ("text_len", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextLenBytes { operand } => {
                    ("text_len_bytes", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextCharAt { operand, index } => (
                    "text_char_at",
                    i64::from(operand.0),
                    i64::from(index.0),
                    0,
                    "-".into(),
                ),
                ExprKind::TextSlice {
                    operand,
                    start,
                    end,
                } => (
                    "text_slice",
                    i64::from(operand.0),
                    i64::from(start.0),
                    i64::from(end.0),
                    "-".into(),
                ),
                ExprKind::TextConcat { lhs, rhs } => (
                    "text_concat",
                    i64::from(lhs.0),
                    i64::from(rhs.0),
                    0,
                    "-".into(),
                ),
                ExprKind::TextClone { operand } => {
                    ("text_clone", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextToOwned { operand } => {
                    ("text_to_owned", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextToBorrowed { operand } => {
                    ("text_to_borrowed", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextDisplay { operand } => {
                    ("text_display", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::TextFromChar { operand } => {
                    ("text_from_char", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::CharToCodepoint { operand } => {
                    ("char_to_cp", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::CharFromCodepoint { operand } => {
                    ("char_from_cp", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::RecordCtor {
                    record,
                    eval_args,
                    bindings,
                } => {
                    let payload = if eval_args.is_empty() {
                        "-".to_string()
                    } else {
                        let ea = eval_args
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",");
                        let bi = bindings
                            .iter()
                            .map(|b| format!("{}:{}", b.field, b.arg))
                            .collect::<Vec<_>>()
                            .join(",");
                        format!("{ea}|{bi}")
                    };
                    (
                        "record_ctor",
                        i64::from(record.0),
                        eval_args.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::FieldGet { base, path } => {
                    let p = path
                        .iter()
                        .map(|f| f.0.to_string())
                        .collect::<Vec<_>>()
                        .join(",");
                    ("field_get", i64::from(base.0), 0, 0, p)
                }
                ExprKind::BorrowView { base } => {
                    ("borrow_view", i64::from(base.0), 0, 0, "-".into())
                }
                ExprKind::BorrowMut { local } => {
                    ("borrow_mut", i64::from(local.0), 0, 0, "-".into())
                }
                ExprKind::RecordClone { record, base } => (
                    "record_clone",
                    i64::from(record.0),
                    i64::from(base.0),
                    0,
                    "-".into(),
                ),
                ExprKind::OwnedClone { operand } => {
                    ("owned_clone", i64::from(operand.0), 0, 0, "-".into())
                }
                ExprKind::Move { inner } => ("move", i64::from(inner.0), 0, 0, "-".into()),
                ExprKind::ListNew { list } => ("list_new", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ArrayNew { array, elems } => {
                    let payload = if elems.is_empty() {
                        "-".to_string()
                    } else {
                        elems
                            .iter()
                            .map(|e| e.0.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    (
                        "array_new",
                        i64::from(array.0),
                        elems.len() as i64,
                        0,
                        payload,
                    )
                }
                ExprKind::ListLen { list } => ("list_len", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListPush { list, value } => (
                    "list_push",
                    i64::from(list.0),
                    i64::from(value.0),
                    0,
                    "-".into(),
                ),
                ExprKind::ListGet { list, index } => (
                    "list_get",
                    i64::from(list.0),
                    i64::from(index.0),
                    0,
                    "-".into(),
                ),
                ExprKind::ListSet { list, index, value } => (
                    "list_set",
                    i64::from(list.0),
                    i64::from(index.0),
                    i64::from(value.0),
                    "-".into(),
                ),
                ExprKind::ListRemove { list, index } => (
                    "list_remove",
                    i64::from(list.0),
                    i64::from(index.0),
                    0,
                    "-".into(),
                ),
                ExprKind::ListInsert { list, index, value } => (
                    "list_insert",
                    i64::from(list.0),
                    i64::from(index.0),
                    i64::from(value.0),
                    "-".into(),
                ),
                ExprKind::ListClear { list } => ("list_clear", i64::from(list.0), 0, 0, "-".into()),
                ExprKind::ListSameRef { lhs, rhs } => (
                    "list_same_ref",
                    i64::from(lhs.0),
                    i64::from(rhs.0),
                    0,
                    "-".into(),
                ),
                ExprKind::VariantCtor {
                    variant,
                    disc,
                    payload,
                } => (
                    "variant_ctor",
                    i64::from(variant.0),
                    i64::from(*disc),
                    payload.map(|e| i64::from(e.0)).unwrap_or(-1),
                    "-".into(),
                ),
                ExprKind::VariantGuardTest { root, disc } => (
                    "variant_guard",
                    i64::from(root.0),
                    i64::from(*disc),
                    0,
                    "-".into(),
                ),
                ExprKind::VariantProject { root, disc } => (
                    "variant_project",
                    i64::from(root.0),
                    i64::from(*disc),
                    0,
                    "-".into(),
                ),
                other => panic!("unsupported ExprKind in {pkg_name}: {other:?}"),
            };
            let _ = writeln!(out, "EXPR\t{eid}\t{etid}\t{op}\t{a1}\t{a2}\t{a3}\t{pay}");
        }
        for (blkid, blk) in body.blocks.iter().enumerate() {
            let _ = writeln!(out, "BLOCK\t{blkid}\t{}", blk.stmts.len());
            for stmt in &blk.stmts {
                match stmt {
                    Stmt::Let { local, value } => {
                        let _ = writeln!(out, "STMT\tlet\t{}\t{}\t0", local.0, value.0);
                    }
                    Stmt::Assign { place, value } => {
                        let _ = writeln!(out, "STMT\tassign\t{}\t{}\t0", place.0, value.0);
                    }
                    Stmt::Eval { value } => {
                        let _ = writeln!(out, "STMT\teval\t{}\t0\t0", value.0);
                    }
                    Stmt::Return { value } => {
                        let _ = writeln!(out, "STMT\treturn\t{}\t0\t0", value.0);
                    }
                    Stmt::If { cond, then, els } => {
                        let e_id = els.map(|b| i64::from(b.0)).unwrap_or(-1);
                        let _ = writeln!(out, "STMT\tif\t{}\t{}\t{e_id}", cond.0, then.0);
                    }
                    Stmt::Loop { id, body, unwind } => {
                        if let Some(u) = unwind {
                            let _ = writeln!(
                                out,
                                "STMT\tloop\t{}\t{}\t0\t{}\t{}",
                                id.0, body.0, u.kind.0, u.message.0
                            );
                        } else {
                            let _ = writeln!(out, "STMT\tloop\t{}\t{}\t0", id.0, body.0);
                        }
                    }
                    Stmt::Break { target } => {
                        let _ = writeln!(out, "STMT\tbreak\t{}\t0\t0", target.0);
                    }
                    Stmt::Continue { target } => {
                        let _ = writeln!(out, "STMT\tcontinue\t{}\t0\t0", target.0);
                    }
                    Stmt::Fail { value } => {
                        let _ = writeln!(out, "STMT\tfail\t{}\t0\t0", value.0);
                    }
                    Stmt::Drop { local } => {
                        let _ = writeln!(out, "STMT\tdrop\t{}\t0\t0", local.0);
                    }
                }
            }
        }
    }

    let _ = writeln!(out, "END\t{}\t{total_types}", kept_defs.len());
    out
}

// ---------------------------------------------------------------------------
// AAC closure helpers (mirrors `tests/aac-syntax/src/lib.rs` & `native.rs`,
// enforcing strict zero handwritten syntax isolation)
// ---------------------------------------------------------------------------

use ace_native::platform_io as platform_wire;
#[path = "../../../tests/aac-syntax/src/platform_signatures.rs"]
mod platform_signatures;
use platform_signatures::platform_signatures_source;

fn schema_nodes(descriptor: &str) -> String {
    let (header, _) = descriptor
        .split_once("\n    enums {")
        .expect("descriptor header");
    let (_, rest) = descriptor
        .split_once("\n    nodes {")
        .expect("descriptor nodes");
    let (nodes, _) = rest
        .split_once("\n    branches {")
        .expect("descriptor branches");
    format!("{header}\n    nodes {{{nodes}\n}}\n")
}

fn hir_schema_source(repo: &Path) -> String {
    let read_schema = |name: &str| -> String {
        let p = repo.join("crates/core/schema").join(name);
        fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
    };
    let entries = [
        ("core_schema", read_schema("core-i32.atom")),
        ("scalar_schema", read_schema("scalar-i32.atom")),
        ("global_schema", read_schema("text-record.atom")),
        ("numeric_schema", schema_nodes(&read_schema("numeric.atom"))),
        (
            "aggregates_schema",
            schema_nodes(&read_schema("aggregates.atom")),
        ),
    ];
    entries
        .into_iter()
        .map(|(name, source)| format!("pub fn {name}() Str {{ return {source:?} }}\n"))
        .collect()
}

fn assemble_aac_closure(repo: &Path) -> (Vec<(String, String)>, BTreeMap<String, String>) {
    let mut files = Vec::new();
    let mut digests = BTreeMap::new();

    for &f in AACE_FRONTEND_FILES {
        let rel = format!("tests/aac-syntax/fixtures/aace-frontend/aac/{f}");
        let src = fs::read_to_string(repo.join(&rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        digests.insert(rel, sha256_hex(src.as_bytes()));
        files.push((f.to_string(), src));
    }
    for &(stem, rel) in AAC_COMPILER_MODULES {
        let src = fs::read_to_string(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        digests.insert(rel.to_string(), sha256_hex(src.as_bytes()));
        files.push((stem.to_string(), src));
    }
    let u64_src = stdlib_u64_parse_source();
    files.push((
        "builtin_source.at".to_string(),
        format!("pub fn u64_parser_source() Str {{ return {u64_src:?} }}\n"),
    ));
    files.push(("platform_data.at".to_string(), platform_signatures_source()));
    files.push(("hir_schema_data.at".to_string(), hir_schema_source(repo)));

    // Strict handwritten syntax isolation check
    for (name, src) in &files {
        assert!(
            !matches!(
                name.as_str(),
                "syntax_program.at"
                    | "syntax_lexer.at"
                    | "syntax_parse.at"
                    | "syntax_grammar_data.at"
                    | "syntax_frontend.at"
            ),
            "forbidden handwritten syntax file in AAC closure: {name}"
        );
        for line in src.lines() {
            let t = line.trim();
            if !t.starts_with("//") {
                assert!(
                    !t.starts_with("use app.syntax_"),
                    "forbidden handwritten syntax import in {name}: {t}"
                );
            }
        }
    }
    (files, digests)
}

fn compile_aac_checked(closure: &[(String, String)]) -> (CheckedModule, String) {
    let (raw_std, needs_in) = assemble_auto_package_stdlib_inputs(closure);
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in raw_std {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let id = id.trim();
                    if !id.is_empty() {
                        out.push(id.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in closure {
        collect(src, &mut queue);
    }
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect(&inp.source, &mut queue);
        }
    }
    let mut inputs: Vec<PackageModuleInput> = by_id
        .into_values()
        .filter(|inp| keep.contains(&inp.id))
        .collect();
    for (mname, source) in closure {
        inputs.push(PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
            id: mname.strip_suffix(".at").unwrap_or(mname).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(IN_CAPABILITY.to_string());
    }
    // AA2R's portable Rust runtime implements the byte-oriented sys facade.
    // Bind the same input modules as the Spark snapshot on every preparation
    // host. The recovered executables target the native Cargo build host.
    let ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Linux);
    let product = compile_package_product_auto_prepared_with_context(
        &inputs,
        "app::main",
        &caps,
        FrontBudget::WORK_OWNED_64MIB,
        Some(&ctx),
        |_| Ok(()),
    )
    .unwrap_or_else(|ds| {
        for d in ds.iter().take(10) {
            eprintln!(
                "AAC_COMPILE_DIAG {} {} {} @{}..{}",
                d.module,
                d.diagnostic.code,
                d.diagnostic.message,
                d.diagnostic.span.start,
                d.diagnostic.span.end
            );
        }
        panic!(
            "compile_package_product_auto(aac) failed ({} diags)",
            ds.len()
        );
    });
    (product.compiled.checked, product.compiled.input_hash)
}

fn compile_sys_checked(files: &[(String, String)], label: &str) -> CheckedModule {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(files, "app::main", &mut ctx)
        .unwrap_or_else(|e| panic!("assemble_stdlib_sys_inputs({label}) failed: {e}"));
    let product = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| {
        for d in ds.iter().take(10) {
            eprintln!(
                "{label}_DIAG {} {} {} @{}..{}",
                d.module,
                d.diagnostic.code,
                d.diagnostic.message,
                d.diagnostic.span.start,
                d.diagnostic.span.end
            );
        }
        panic!(
            "compile_assembled_aggregates_inputs({label}) failed ({} diags)",
            ds.len()
        );
    });
    product.compiled.checked
}

// ---------------------------------------------------------------------------
// Minimal pure-std Checked ABC wire builders for AGE multi-instance & CTE
// (matches `aav/core/abc_decode.at` exact wire spec + FNV-1a 64-bit checksum)
// ---------------------------------------------------------------------------

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn abc_push_str_u16(buf: &mut Vec<u8>, s: &str) {
    let bs = s.as_bytes();
    buf.extend_from_slice(&(bs.len() as u16).to_le_bytes());
    buf.extend_from_slice(bs);
}

fn abc_finish(mut body: Vec<u8>) -> Vec<u8> {
    let csum = fnv1a64(&body);
    body.extend_from_slice(&csum.to_le_bytes());
    body
}

/// Build a checked `AVAB` module with 1 unauthorized import `ext_side_effect`
/// called by `d_main` -> must be rejected by `aav cte-eval` with `STATUS=REJECT`,
/// `CODE=cte.foreign-forbidden`, `EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0`!
fn build_cte_forbidden_import_abc() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"AVAB");
    b.extend_from_slice(&2u16.to_le_bytes()); // ver=2 (Core)
    b.extend_from_slice(&1u16.to_le_bytes()); // prof=1 (Core)
    b.extend_from_slice(&0u16.to_le_bytes()); // flags=0
    b.extend_from_slice(&0u16.to_le_bytes()); // reserved=0
    b.extend_from_slice(&2u32.to_le_bytes()); // n_types: 0=i32, 1=fn()->i32
    b.extend_from_slice(&0u32.to_le_bytes()); // n_consts
    b.extend_from_slice(&1u32.to_le_bytes()); // n_imports
    b.extend_from_slice(&1u32.to_le_bytes()); // n_funcs
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_fn=0
    b.extend_from_slice(&0u16.to_le_bytes()); // n_caps=0
                                              // Types
    b.push(0); // ty_i32
    b.push(2); // ty_fn
    b.extend_from_slice(&0u32.to_le_bytes()); // 0 params
    b.extend_from_slice(&0u32.to_le_bytes()); // ret=i32
                                              // Import 0: ext_side_effect
    abc_push_str_u16(&mut b, "ext_side_effect");
    b.push(0); // effect=Pure
    b.extend_from_slice(&1u32.to_le_bytes()); // sig=1
                                              // Func 0: d_main
    b.extend_from_slice(&1u32.to_le_bytes()); // sig=1
    abc_push_str_u16(&mut b, "d_main");
    b.extend_from_slice(&1u32.to_le_bytes()); // 1 slot
    b.push(1); // SlotKind::Local
    b.extend_from_slice(&0u32.to_le_bytes()); // ty=i32
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_blk=0
    b.extend_from_slice(&1u32.to_le_bytes()); // n_blocks=1
    b.extend_from_slice(&1u32.to_le_bytes()); // n_instrs=1
                                              // OP_CALL (5): callee_kind=1 (Import), callee=0, dst=0, nargs=0
    b.push(5);
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(0);
    // TERM_RETURN (18): slot=0
    b.push(18);
    b.extend_from_slice(&0u32.to_le_bytes());
    abc_finish(b)
}

/// Build a checked `AVAB` AGE multi-instance counter component with:
///   - `d_init()` -> sets global 0 = 0i32, returns 0
///   - `d_bump(delta: i32)` -> global 0 = checked_add(global 0, delta), returns new value
///   - `d_reset()` -> sets global 0 = 0i32, returns 0
/// Verified with 2 isolated instances + valid dispatches + invalid rejections (bad arg, wrong arity,
/// unknown handler, out-of-range instance, i32 overflow atomic rollback).
fn build_age_counter_abc() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"AVAB");
    b.extend_from_slice(&2u16.to_le_bytes()); // ver=2 (Core)
    b.extend_from_slice(&1u16.to_le_bytes()); // prof=1 (Core)
    b.extend_from_slice(&0u16.to_le_bytes()); // flags=0
    b.extend_from_slice(&0u16.to_le_bytes()); // reserved=0
    b.extend_from_slice(&3u32.to_le_bytes()); // n_types: 0=i32, 1=fn()->i32, 2=fn(i32)->i32
    b.extend_from_slice(&1u32.to_le_bytes()); // n_consts: 0=0i32
    b.extend_from_slice(&0u32.to_le_bytes()); // n_imports
    b.extend_from_slice(&3u32.to_le_bytes()); // n_funcs: d_init, d_bump, d_reset
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_fn=0
    b.extend_from_slice(&0u16.to_le_bytes()); // n_caps=0
                                              // Types
    b.push(0); // 0: i32
    b.push(2); // 1: fn()->i32
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(2); // 2: fn(i32)->i32
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // Const 0: i32(0)
    b.push(0);
    b.extend_from_slice(&0i32.to_le_bytes());

    // Func 0: d_init() -> sets global 0 = 0
    b.extend_from_slice(&1u32.to_le_bytes());
    abc_push_str_u16(&mut b, "d_init");
    b.extend_from_slice(&2u32.to_le_bytes()); // slots: 0=zero, 1=dst
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_blk=0
    b.extend_from_slice(&1u32.to_le_bytes()); // n_blocks=1
    b.extend_from_slice(&2u32.to_le_bytes()); // n_instrs=2
                                              // OP_CONST (1): dst=0, const=0
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // OP_GLOBAL_SET (57): dst=1, gid=0, src=0
    b.push(57);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // TERM_RETURN (18): slot=0
    b.push(18);
    b.extend_from_slice(&0u32.to_le_bytes());

    // Func 1: d_bump(delta: i32) -> global[0] = global[0] + delta
    b.extend_from_slice(&2u32.to_le_bytes());
    abc_push_str_u16(&mut b, "d_bump");
    b.extend_from_slice(&4u32.to_le_bytes()); // 0=param delta, 1=cur, 2=sum, 3=set_dst
    b.push(0); // Param
    b.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..3 {
        b.push(1); // Local
        b.extend_from_slice(&0u32.to_le_bytes());
    }
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_blk=0
    b.extend_from_slice(&1u32.to_le_bytes()); // n_blocks=1
    b.extend_from_slice(&3u32.to_le_bytes()); // n_instrs=3
                                              // OP_GLOBAL_GET (56): dst=1, gid=0
    b.push(56);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // OP_BIN (3): subop=1 (AddI32), dst=2, lhs=1, rhs=0
    b.push(3);
    b.push(1);
    b.extend_from_slice(&2u32.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // OP_GLOBAL_SET (57): dst=3, gid=0, src=2
    b.push(57);
    b.extend_from_slice(&3u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&2u32.to_le_bytes());
    // TERM_RETURN (18): slot=2
    b.push(18);
    b.extend_from_slice(&2u32.to_le_bytes());

    // Func 2: d_reset() -> sets global 0 = 0
    b.extend_from_slice(&1u32.to_le_bytes());
    abc_push_str_u16(&mut b, "d_reset");
    b.extend_from_slice(&2u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&2u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(57);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(18);
    b.extend_from_slice(&0u32.to_le_bytes());
    abc_finish(b)
}

/// Build a checked `AVAD` (Closures, ver=5, prof=6) module exercising first-class closure creation
/// + capture + call (`make_adder(30)(12) == 42`).
fn build_closure_abc() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"AVAD");
    b.extend_from_slice(&5u16.to_le_bytes()); // ver=5 (Closures)
    b.extend_from_slice(&6u16.to_le_bytes()); // prof=6 (Closures)
    b.extend_from_slice(&0u16.to_le_bytes()); // flags=0
    b.extend_from_slice(&0u16.to_le_bytes()); // reserved=0
    b.extend_from_slice(&4u32.to_le_bytes()); // types: 0=i32, 1=fn()->i32, 2=fn(i32)->i32, 3=closure(i32)->i32
    b.extend_from_slice(&2u32.to_le_bytes()); // consts: 0=30i32, 1=12i32
    b.extend_from_slice(&0u32.to_le_bytes()); // imports=0
    b.extend_from_slice(&2u32.to_le_bytes()); // funcs: 0=d_main, 1=d_adder
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_fn=0
    b.extend_from_slice(&0u16.to_le_bytes()); // n_caps=0
                                              // HOST section (required for fam_closures)
    b.extend_from_slice(b"HOST");
    b.extend_from_slice(&0u16.to_le_bytes()); // n_hosts=0
                                              // Types
    b.push(0); // 0: i32
    b.push(2); // 1: fn()->i32
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(2); // 2: fn(i32)->i32
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(17); // 3: ty_closure(i32)->i32
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // Consts
    b.push(0);
    b.extend_from_slice(&30i32.to_le_bytes());
    b.push(0);
    b.extend_from_slice(&12i32.to_le_bytes());

    // Func 0: d_main() -> create closure(d_adder, cap=[30]), call closure(12) -> 42
    b.extend_from_slice(&1u32.to_le_bytes());
    abc_push_str_u16(&mut b, "d_main");
    b.extend_from_slice(&4u32.to_le_bytes()); // 0=c30, 1=c12, 2=clos, 3=res
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&3u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_blk=0
    b.extend_from_slice(&1u32.to_le_bytes()); // n_blocks=1
    b.extend_from_slice(&4u32.to_le_bytes()); // n_instrs=4
                                              // OP_CONST 0, 0
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // OP_CONST 1, 1
    b.push(1);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    // OP_CREATE_CLOSURE (50): dst=2, ck=0 (Func), callee=1, ncaps=1, [kind=0(Copy), src=0]
    b.push(50);
    b.extend_from_slice(&2u32.to_le_bytes());
    b.push(0);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.push(1);
    b.push(0);
    b.extend_from_slice(&0u32.to_le_bytes());
    // OP_CALL_CLOSURE (51): dst=3, clos=2, nargs=1, arg0=1
    b.push(51);
    b.extend_from_slice(&3u32.to_le_bytes());
    b.extend_from_slice(&2u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&1u32.to_le_bytes());
    // TERM_RETURN (18): slot=3
    b.push(18);
    b.extend_from_slice(&3u32.to_le_bytes());
    // env decl for func 0: none (0)
    b.push(0);

    // Func 1: d_adder(x: i32) with env [i32] -> env[0] + x
    b.extend_from_slice(&2u32.to_le_bytes());
    abc_push_str_u16(&mut b, "d_adder");
    b.extend_from_slice(&3u32.to_le_bytes()); // 0=param x, 1=cap0, 2=sum
    b.push(0); // Param
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes()); // entry_blk=0
    b.extend_from_slice(&1u32.to_le_bytes()); // n_blocks=1
    b.extend_from_slice(&2u32.to_le_bytes()); // n_instrs=2
                                              // OP_ENV_GET (52): dst=1, field=0u16
    b.push(52);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    // OP_BIN (3): subop=1 (AddI32), dst=2, lhs=1, rhs=0
    b.push(3);
    b.push(1);
    b.extend_from_slice(&2u32.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    // TERM_RETURN (18): slot=2
    b.push(18);
    b.extend_from_slice(&2u32.to_le_bytes());
    // env decl for func 1: Some([i32])
    b.push(1);
    b.push(1);
    b.extend_from_slice(&0u32.to_le_bytes());
    abc_finish(b)
}

// ---------------------------------------------------------------------------
// Directory copy & hashing helpers
// ---------------------------------------------------------------------------

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap_or_else(|e| panic!("mkdir {}: {e}", dst.display()));
    let mut entries: Vec<PathBuf> = fs::read_dir(src)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", src.display()))
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().expect("file name");
        if name == "target" {
            continue;
        }
        let target = dst.join(name);
        if p.is_dir() {
            copy_dir_recursive(&p, &target);
        } else if p.is_file() {
            fs::copy(&p, &target)
                .unwrap_or_else(|e| panic!("copy {} -> {}: {e}", p.display(), target.display()));
        }
    }
}

fn collect_tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(cur)
            .unwrap_or_else(|e| panic!("read_dir {}: {e}", cur.display()))
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for p in entries {
            if p.file_name()
                .is_some_and(|n| n == "target" || n == "Cargo.lock")
            {
                continue;
            }
            if p.is_dir() {
                walk(base, &p, out);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, sha256_hex(&fs::read(&p).expect("read file")));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn parse_emitted_modules(out: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut cur_name: Option<String> = None;
    let mut cur_body = String::new();
    for line in out.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("=== MODULE ") {
            if let Some(name) = rest.strip_suffix(" ===\n") {
                cur_name = Some(name.to_string());
                cur_body.clear();
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("=== END MODULE ") {
            if let Some(name) = rest.strip_suffix(" ===\n") {
                assert_eq!(cur_name.as_deref(), Some(name), "mismatched module end");
                map.insert(cur_name.take().unwrap(), cur_body.clone());
                cur_body.clear();
                continue;
            }
        }
        if cur_name.is_some() {
            cur_body.push_str(line);
        }
    }
    map
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn clean_cargo_path() -> String {
    let out = Command::new("which")
        .arg("cargo")
        .output()
        .expect("locate cargo");
    assert!(out.status.success(), "which cargo failed");
    let cargo_bin = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let bin_dir = cargo_bin.parent().expect("cargo parent dir");
    format!("{}:/usr/bin:/bin", bin_dir.display())
}

fn run_aav_bin(bin: &Path, args: &[String]) -> (i32, String) {
    let out = Command::new(bin)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("spawn {}: {e}", bin.display()));
    let stderr = String::from_utf8_lossy(&out.stderr);
    for key in ["live", "bytes", "invalid", "arena_live", "arena_invalid"] {
        let prefix = format!("MN-COLL {key}=");
        if let Some(val) = stderr.lines().find_map(|l| l.strip_prefix(&prefix)) {
            assert_eq!(
                val.trim(),
                "0",
                "native runtime leak `{key}={val}` in {}: stderr={stderr}",
                bin.display()
            );
        }
    }
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

fn build_native_aac_reference(
    checked: &CheckedModule,
    input_hash: &str,
    native_dir: &Path,
) -> (PathBuf, String) {
    let work = native_dir.join(".aac-ref-src");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).expect("mkdir aac-ref-src");
    let view = SemanticView::from_checked(checked).expect("SemanticView(aac)");
    let program = lower_language_program(&view, "main").expect("lower_language_program(aac)");
    let exec_cfg = canonical_execution_config("debug", 67_108_864, None, false, false);
    let fileset =
        assemble_language_file_set(&view, &program, input_hash, "1505", &exec_cfg, "main");
    for (rel, body) in &fileset.files {
        fs::write(work.join(rel), body).expect("write aac ref file");
    }
    let out_bin = native_dir.join("aac");
    let out = Command::new("rustc")
        .current_dir(&work)
        .args(["--edition", "2021", "main.rs", "-o"])
        .arg(&out_bin)
        .output()
        .expect("spawn rustc for native aac reference");
    assert!(
        out.status.success(),
        "rustc native aac reference failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_dir_all(&work);
    let sha = sha256_hex(&fs::read(&out_bin).expect("read native aac"));
    (out_bin, sha)
}

/// Keep the UI entry out of the default AAV and the four-tool recovery snapshot.
/// This path needs only the local, generated AGE package frontend and AAV sources.
fn prepare_ui_hir(out_dir: &Path, parser_only: bool) {
    let repo = repo_root();
    let mut hashes = BTreeMap::new();
    let mut files = Vec::new();
    let lock_path = "tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json";
    let lock_bytes = fs::read(repo.join(lock_path)).expect("read frontend profile lock");
    let lock: serde_json::Value = serde_json::from_slice(&lock_bytes).expect("parse profile lock");
    let profile = lock["profiles"]
        .as_array()
        .expect("locked profiles")
        .iter()
        .find(|p| p["config"] == "age-package")
        .expect("missing age-package profile");
    assert_eq!(
        profile["grammar_name"],
        "auto-source/age-package+auto-ui-component"
    );
    let locked = profile["files"].as_array().expect("age-package files");
    assert_eq!(locked.len(), AACE_FRONTEND_FILES.len());
    hashes.insert(lock_path.to_string(), sha256_hex(&lock_bytes));

    let mut add = |name: &str, rel: &str, expected: Option<&serde_json::Value>| {
        let src = fs::read_to_string(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let hash = sha256_hex(src.as_bytes());
        if let Some(record) = expected {
            assert_eq!(record["bytes"], src.len(), "wrong size for {rel}");
            assert_eq!(record["sha256"], hash, "wrong digest for {rel}");
        }
        hashes.insert(rel.to_string(), hash);
        files.push((name.to_string(), src));
    };
    if parser_only {
        add("main.at", "aac/driver/ui_frontend_main.at", None);
    } else {
        for &(name, rel) in AAV_SOURCES {
            let source = if name == "main.at" {
                "aav/driver/aav_ui_main.at"
            } else {
                rel
            };
            add(name, source, None);
        }
    }
    add("ui_frontend.at", "aac/source/ui_frontend.at", None);
    for &name in AACE_FRONTEND_FILES {
        let record = locked
            .iter()
            .find(|entry| entry["name"] == name)
            .unwrap_or_else(|| panic!("missing locked age-package file {name}"));
        let rel = format!("tests/aac-syntax/fixtures/aace-frontend/age-package/{name}");
        add(name, &rel, Some(record));
    }
    add("paged.at", "aac/support/paged.at", None);
    add(
        "semantic_frontend.at",
        "tests/aac-syntax/aace_generated_frontend.at",
        None,
    );
    if !parser_only {
        add("ui_eval.at", "aav/host/ui_eval.at", None);
        add("ui_session.at", "aav/host/ui_session.at", None);
    }

    fs::create_dir(out_dir).expect("UI preparation needs a new directory in an existing parent");
    let mut sources = String::new();
    for (name, hash) in hashes {
        writeln!(sources, "{hash}  {name}").unwrap();
    }
    fs::write(out_dir.join("sources.sha256"), sources).expect("write AAV UI input identities");
    // Generated parser modules require the same source profile as the AAC closure.
    let (checked, _) = compile_aac_checked(&files);
    let name = if parser_only {
        "ui_frontend_recovered"
    } else {
        "aav_ui_recovered"
    };
    let hir = serialize_checked_hir_cli(&checked, name);
    let hirs = out_dir.join("hirs");
    fs::create_dir(&hirs).expect("create AAV UI output directory");
    let path = hirs.join(if parser_only {
        "ui-frontend-closure.hir"
    } else {
        "aav-ui-closure.hir"
    });
    fs::write(&path, hir).expect("write AAV UI checked HIR");
    println!("READY_UI_HIR {}", path.display());
}

fn run_prepare(out_dir: PathBuf, hirs_only: bool) {
    let total_t0 = Instant::now();
    let repo = repo_root();
    let ap_dir = auto_parser_auto_dir();

    let native_dir = out_dir.join("native");
    let hirs_dir = out_dir.join("hirs");
    let snapshot_ws = out_dir.join("snapshot-workspace");
    let relocated_ws = out_dir.join("relocated-zero-seed");
    let gen2_dir = out_dir.join("gen2");
    let fixtures_dir = out_dir.join("fixtures");

    if hirs_only {
        fs::create_dir(&out_dir).expect("--hirs-only needs a new directory in an existing parent");
    }
    fs::create_dir_all(&hirs_dir).expect("mkdir hirs");
    fs::create_dir_all(&fixtures_dir).expect("mkdir fixtures");

    // -----------------------------------------------------------------------
    // 1. Collect live source files + SHA-256 digests for all 4 pure Auto closures
    // -----------------------------------------------------------------------
    let mut source_digests: BTreeMap<String, String> = BTreeMap::new();
    let cargo_lock_bytes = fs::read(repo.join("Cargo.lock")).expect("read repo Cargo.lock");
    let repo_cargo_lock_sha = sha256_hex(&cargo_lock_bytes);

    let mut aa2r_files = Vec::new();
    for &(stem, rel) in AA2R_SOURCES {
        let src = fs::read_to_string(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        source_digests.insert(rel.to_string(), sha256_hex(src.as_bytes()));
        aa2r_files.push((stem.to_string(), src));
    }

    let mut aav_files = Vec::new();
    for &(stem, rel) in AAV_SOURCES {
        let src = fs::read_to_string(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        source_digests.insert(rel.to_string(), sha256_hex(src.as_bytes()));
        aav_files.push((stem.to_string(), src));
    }

    let mut ap_files = Vec::new();
    for &f in AUTOPARSER_FILES {
        let p = ap_dir.join(f);
        let src = fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        source_digests.insert(format!("auto-parser-auto/{f}"), sha256_hex(src.as_bytes()));
        ap_files.push((f.to_string(), src));
    }
    ap_files.push(("main.at".to_string(), AUTOPARSER_CLI_MAIN.to_string()));

    let (aac_files, aac_digests) = assemble_aac_closure(&repo);
    for (k, v) in aac_digests {
        source_digests.insert(k, v);
    }

    // -----------------------------------------------------------------------
    // 2. Compile CheckedModules for all 4 closures
    // -----------------------------------------------------------------------
    let t_chk = Instant::now();
    eprintln!("[m7-c2] checking all 4 pure-Auto closures (aa2r, aav, autoparser, aac)...");
    let aa2r_checked = compile_sys_checked(&aa2r_files, "aa2r");
    let aav_checked = compile_sys_checked(&aav_files, "aav");
    let (ap_checked, _ap_hash) = compile_aac_checked(&ap_files);
    let (aac_checked, aac_input_hash) = compile_aac_checked(&aac_files);
    let check_ms = t_chk.elapsed().as_millis();
    eprintln!("[m7-c2] all 4 closures checked in {check_ms}ms");

    // -----------------------------------------------------------------------
    // 3. Serialize all 4 CheckedModules to pure Checked HIR (`aa2r.checked-hir/1`)
    // -----------------------------------------------------------------------
    let t_hir = Instant::now();
    let components: [(&str, &str, &CheckedModule); 4] = [
        ("aa2r_recovered", "aa2r-closure.hir", &aa2r_checked),
        ("aav_recovered", "aav-closure.hir", &aav_checked),
        (
            "autoparser_recovered",
            "autoparser-closure.hir",
            &ap_checked,
        ),
        ("aac_recovered", "aac-closure.hir", &aac_checked),
    ];
    let mut hir_shas: BTreeMap<String, String> = BTreeMap::new();
    let mut hir_sizes: BTreeMap<String, usize> = BTreeMap::new();
    for (pkg, fname, checked) in components {
        let hir_text = serialize_checked_hir_cli(checked, pkg);
        let p = hirs_dir.join(fname);
        fs::write(&p, &hir_text).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
        hir_sizes.insert(pkg.to_string(), hir_text.len());
        hir_shas.insert(pkg.to_string(), sha256_hex(hir_text.as_bytes()));
        eprintln!(
            "[m7-c2] serialized {fname}: {} bytes (sha={})",
            hir_text.len(),
            &hir_shas[pkg][..12]
        );
    }
    let hir_ms = t_hir.elapsed().as_millis();
    if hirs_only {
        // This stage produces inputs only. The recovery receipt belongs to
        // the separate offline build and byte-for-byte replay.
        source_digests.insert("Cargo.lock".into(), repo_cargo_lock_sha);
        source_digests.insert(
            "crates/av/examples/prepare_m7_aa2r_closure_native.rs".into(),
            sha256_hex(include_bytes!("prepare_m7_aa2r_closure_native.rs")),
        );
        // The compiler lowering of platform operations depends on the source
        // catalog, the HOST wire table and the table generator.
        for (name, bytes) in [
            (
                "tests/aac-syntax/src/platform_signatures.rs",
                include_bytes!("../../../tests/aac-syntax/src/platform_signatures.rs").as_slice(),
            ),
            (
                "crates/av-core/src/platform_io.rs",
                include_bytes!("../../av-core/src/platform_io.rs").as_slice(),
            ),
            (
                "crates/core/src/source/platform_io.rs",
                include_bytes!("../../core/src/source/platform_io.rs").as_slice(),
            ),
        ] {
            source_digests.insert(name.into(), sha256_hex(bytes));
        }
        let mut hashes = String::new();
        for (name, hash) in &source_digests {
            writeln!(hashes, "{hash}  {name}").unwrap();
        }
        fs::write(out_dir.join("sources.sha256"), hashes).expect("write source identities");
        for &(name, src, _) in AAC_SAMPLE_CASES {
            fs::write(fixtures_dir.join(format!("{name}.at")), src).unwrap();
        }
        fs::write(
            fixtures_dir.join("semantic_negative.at"),
            AAC_NEGATIVE_SAMPLE,
        )
        .unwrap();
        fs::write(fixtures_dir.join("closure_42.abc"), build_closure_abc()).unwrap();
        fs::write(
            fixtures_dir.join("age_counter.abc"),
            build_age_counter_abc(),
        )
        .unwrap();
        fs::write(
            fixtures_dir.join("cte_forbidden_import.abc"),
            build_cte_forbidden_import_abc(),
        )
        .unwrap();
        println!("READY_CHECKED_HIRS out={} count=4", out_dir.display());
        return;
    }

    // -----------------------------------------------------------------------
    // 4. Build native static ELF64 `aa2r` & `aav` via Direct AC + native `aac` ref
    // -----------------------------------------------------------------------
    let linker = ensure_linux_elf_linker();
    let collections_lib = prepare_collections_lib(&repo);
    fs::create_dir_all(&native_dir).expect("mkdir native");
    let t_nat = Instant::now();
    let native_aa2r = native_dir.join("aa2r");
    {
        let work = native_dir.join(".work-aa2r");
        let _ = fs::remove_dir_all(&work);
        fs::create_dir_all(&work).expect("mkdir .work-aa2r");
        let caps: Vec<String> = AA2R_CAPS.iter().map(|s| (*s).to_string()).collect();
        let built = build_stdlib_ac_linux_for_target(
            TargetDesc::LINUX_AARCH64,
            &aa2r_checked,
            "main",
            &caps,
            &work,
            &native_aa2r,
            &collections_lib,
            0x1505_AA20,
            0x1505,
        );
        let _ = fs::remove_dir_all(&work);
        match built {
            LinuxAcBuildOutcome::Ready { .. } => {}
            other => panic!("Direct AC build of native aa2r failed: {other:?}"),
        }
        #[cfg(unix)]
        {
            let mut perms = fs::metadata(&native_aa2r).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&native_aa2r, perms).unwrap();
        }
    }
    let (native_aa2r_bytes, native_aa2r_sha) = verify_static_elf64_aarch64(&native_aa2r, true);

    let native_aav = native_dir.join("aav");
    {
        let work = native_dir.join(".work-aav");
        let _ = fs::remove_dir_all(&work);
        fs::create_dir_all(&work).expect("mkdir .work-aav");
        let caps: Vec<String> = AAV_CAPS.iter().map(|s| (*s).to_string()).collect();
        let mut trace = DirectAcTrace::default();
        let config = Gen1Config::new("none", "backtracking").expect("valid gen1 config");
        let built = build_stdlib_ac_linux_for_target_configured(
            TargetDesc::LINUX_AARCH64,
            &aav_checked,
            "main",
            &caps,
            &work,
            &native_aav,
            &collections_lib,
            0x1505_AA70,
            0x1505,
            &mut trace,
            &config,
        );
        let _ = fs::remove_dir_all(&work);
        match built {
            LinuxAcBuildOutcome::Ready { .. } => {}
            other => panic!("Direct AC build of native aav failed: {other:?}"),
        }
        #[cfg(unix)]
        {
            let mut perms = fs::metadata(&native_aav).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&native_aav, perms).unwrap();
        }
    }
    let (native_aav_bytes, native_aav_sha) = verify_static_elf64_aarch64(&native_aav, false);

    let (native_aac, native_aac_sha) =
        build_native_aac_reference(&aac_checked, &aac_input_hash, &native_dir);
    let native_ms = t_nat.elapsed().as_millis();
    eprintln!(
        "[m7-c2] native tools ready in {native_ms}ms: aa2r={}B ({}) aav={}B ({}) aac=({})",
        native_aa2r_bytes,
        &native_aa2r_sha[..12],
        native_aav_bytes,
        &native_aav_sha[..12],
        &native_aac_sha[..12]
    );

    // -----------------------------------------------------------------------
    // -----------------------------------------------------------------------
    // 5. Invoke ONLY native static ELF64 `aa2r` to emit all 4 crates into `snapshot-workspace/`
    //    ZERO manual edits to any generated `.rs` file!
    // -----------------------------------------------------------------------
    let t_emit = Instant::now();
    let cache_tag_path = native_dir.join("aa2r.emit-cache.txt");
    let cached_aa2r_sha = fs::read_to_string(&cache_tag_path).unwrap_or_default();
    let can_reuse_all = cached_aa2r_sha.trim() == native_aa2r_sha
        && components.iter().all(|&(pkg, _, _)| {
            let mf = snapshot_ws.join(pkg).join("aa2r.manifest.json");
            fs::read_to_string(&mf)
                .map(|raw| raw.contains(&format!("\"input_sha256\": \"{}\"", hir_shas[pkg])))
                .unwrap_or(false)
        });

    if can_reuse_all {
        eprintln!(
            "[m7-c2] snapshot-workspace/ matches live native aa2r ({}) and all 4 HIR digests; reusing gen1 snapshot",
            &native_aa2r_sha[..12]
        );
    } else {
        let _ = fs::remove_dir_all(&snapshot_ws);
        fs::create_dir_all(&snapshot_ws).expect("mkdir snapshot-workspace");

        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for &(pkg, fname, _) in &components {
                let native_aa2r_ref = &native_aa2r;
                let hir_path = hirs_dir.join(fname);
                let crate_dir = snapshot_ws.join(pkg);
                handles.push(s.spawn(move || {
                    let res = Command::new(native_aa2r_ref)
                        .args(["emit"])
                        .arg(&hir_path)
                        .arg(&crate_dir)
                        .output()
                        .unwrap_or_else(|e| panic!("spawn native aa2r emit {pkg}: {e}"));
                    assert!(
                        res.status.success(),
                        "native aa2r emit {pkg} failed ({}):\nstdout:\n{}\nstderr:\n{}",
                        res.status,
                        String::from_utf8_lossy(&res.stdout),
                        String::from_utf8_lossy(&res.stderr)
                    );
                    let stderr = String::from_utf8_lossy(&res.stderr);
                    if let Some(val) = stderr.lines().find_map(|l| l.strip_prefix("MN-COLL live="))
                    {
                        assert_eq!(
                            val.trim(),
                            "0",
                            "native aa2r leaked memory on {pkg}: {stderr}"
                        );
                    }
                    eprintln!(
                        "[m7-c2] native aa2r emitted {pkg}: {}",
                        String::from_utf8_lossy(&res.stdout).trim()
                    );
                }));
            }
            for h in handles {
                h.join().expect("native aa2r worker panicked");
            }
        });
        fs::write(&cache_tag_path, format!("{native_aa2r_sha}\n")).expect("write emit cache tag");
    }

    // Write clean workspace Cargo.toml (zero external dependencies!)
    let ws_cargo_toml = "\
# Offline Zero-Auto-Seed Recovery Workspace (PLAN-1505 / M7 C2).
# All 4 member crates emitted verbatim by native static ELF64 `aa2r`.
# Zero external dependencies, zero handwritten RACE code, zero manual edits.

[workspace]
resolver = \"2\"
members = [
    \"aa2r_recovered\",
    \"aav_recovered\",
    \"autoparser_recovered\",
    \"aac_recovered\",
]
";
    fs::write(snapshot_ws.join("Cargo.toml"), ws_cargo_toml).expect("write workspace Cargo.toml");

    // Generate deterministic offline Cargo.lock (0 external crates!)
    let clean_path = clean_cargo_path();
    let gen_lock = Command::new("cargo")
        .current_dir(&snapshot_ws)
        .env_clear()
        .env("PATH", &clean_path)
        .env("HOME", env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
        .env(
            "TMPDIR",
            env::var("TMPDIR").unwrap_or_else(|_| "/tmp".into()),
        )
        .env("CARGO_NET_OFFLINE", "true")
        .args(["generate-lockfile", "--offline"])
        .output()
        .expect("spawn cargo generate-lockfile --offline");
    assert!(
        gen_lock.status.success(),
        "cargo generate-lockfile failed:\n{}",
        String::from_utf8_lossy(&gen_lock.stderr)
    );
    let ws_lock = fs::read_to_string(snapshot_ws.join("Cargo.lock")).expect("read ws Cargo.lock");
    assert!(
        !ws_lock.contains("source = "),
        "offline workspace Cargo.lock MUST contain 0 external crate sources!"
    );
    let ws_lock_sha = sha256_hex(ws_lock.as_bytes());
    let emit_ms = t_emit.elapsed().as_millis();

    // -----------------------------------------------------------------------
    // 6. Relocate `snapshot-workspace/` to isolated `relocated-zero-seed/` and
    //    compile with ZERO Auto binaries in PATH and `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`!
    // -----------------------------------------------------------------------
    let t_build = Instant::now();
    let _ = fs::remove_dir_all(&relocated_ws);
    copy_dir_recursive(&snapshot_ws, &relocated_ws);
    eprintln!(
        "[m7-c2] building relocated zero-seed workspace with `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`..."
    );
    let build_out = Command::new("cargo")
        .current_dir(&relocated_ws)
        .env_clear()
        .env("PATH", &clean_path)
        .env("HOME", env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
        .env(
            "TMPDIR",
            env::var("TMPDIR").unwrap_or_else(|_| "/tmp".into()),
        )
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_BUILD_JOBS", "4")
        .env("RUSTC_WRAPPER", "")
        .args(["build", "--offline", "--locked", "--release"])
        .output()
        .expect("spawn zero-seed offline cargo build");
    assert!(
        build_out.status.success(),
        "ZERO-SEED OFFLINE CARGO BUILD FAILED:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build_out.stdout),
        String::from_utf8_lossy(&build_out.stderr)
    );
    let build_ms = t_build.elapsed().as_millis();

    let rec_aa2r = relocated_ws.join("target/release/aa2r_recovered");
    let rec_aav = relocated_ws.join("target/release/aav_recovered");
    let rec_ap = relocated_ws.join("target/release/autoparser_recovered");
    let rec_aac = relocated_ws.join("target/release/aac_recovered");
    for b in [&rec_aa2r, &rec_aav, &rec_ap, &rec_aac] {
        assert!(b.is_file(), "missing recovered binary: {}", b.display());
    }
    let rec_aa2r_sha = sha256_hex(&fs::read(&rec_aa2r).unwrap());
    let rec_aav_sha = sha256_hex(&fs::read(&rec_aav).unwrap());
    let rec_ap_sha = sha256_hex(&fs::read(&rec_ap).unwrap());
    let rec_aac_sha = sha256_hex(&fs::read(&rec_aac).unwrap());
    eprintln!(
        "[m7-c2] zero-seed offline release build succeeded in {build_ms}ms (4/4 binaries ready!)"
    );

    // -----------------------------------------------------------------------
    // 7. 4-Way Recovered Self-Verification using ONLY the 4 recovered binaries
    // -----------------------------------------------------------------------
    let t_ver = Instant::now();

    // 7.1 Verification 1: `autoparser_recovered` reads `grammars/auto-source.at`,
    //     emits 5 frontend modules, and matches locked `tests/aac-syntax/fixtures/aace-frontend/aac/*.at` 5/5 byte-exact!
    let grammar_src = fs::read_to_string(repo.join("grammars/auto-source.at"))
        .expect("read grammars/auto-source.at");
    let ap_req = format!("PROFILE:aac\n---GRAMMAR---\n{grammar_src}");
    let ap_req_path = fixtures_dir.join("aac-profile.req");
    fs::write(&ap_req_path, &ap_req).expect("write aac-profile.req");
    let ap_out_path = fixtures_dir.join("aac-emitted-modules.txt");
    let ap_run = Command::new(&rec_ap)
        .args(["emit"])
        .arg(&ap_req_path)
        .arg(&ap_out_path)
        .output()
        .expect("run autoparser_recovered emit");
    assert!(
        ap_run.status.success(),
        "autoparser_recovered emit failed: {}",
        String::from_utf8_lossy(&ap_run.stderr)
    );
    let ap_emitted_raw = fs::read_to_string(&ap_out_path).expect("read ap emitted");
    let ap_emitted = parse_emitted_modules(&ap_emitted_raw);
    assert_eq!(ap_emitted.len(), 5, "expected 5 emitted frontend modules");
    let mut frontend_5_shas: BTreeMap<String, String> = BTreeMap::new();
    for &mname in AACE_FRONTEND_FILES {
        let got = ap_emitted
            .get(mname)
            .unwrap_or_else(|| panic!("missing emitted module {mname}"));
        let locked_path = repo
            .join("tests/aac-syntax/fixtures/aace-frontend/aac")
            .join(mname);
        let locked = fs::read_to_string(&locked_path).expect("read locked frontend module");
        assert_eq!(
            sha256_hex(got.as_bytes()),
            sha256_hex(locked.as_bytes()),
            "autoparser_recovered output diverged from locked {mname}"
        );
        frontend_5_shas.insert(mname.to_string(), sha256_hex(got.as_bytes()));
    }
    eprintln!("[m7-c2] V-1 autoparser_recovered: 5/5 frontend modules BYTE-EXACT vs locked!");

    // 7.2 Verification 2: `aa2r_recovered` re-transpiles ALL 4 closure HIRs into `gen2/`
    //     and matches gen1 `snapshot-workspace/` 100% file-for-file, byte-for-byte!
    let _ = fs::remove_dir_all(&gen2_dir);
    fs::create_dir_all(&gen2_dir).expect("mkdir gen2");
    let mut per_component_file_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut per_component_manifest_shas: BTreeMap<String, String> = BTreeMap::new();
    let mut all_gen1_hashes: BTreeMap<String, String> = BTreeMap::new();

    for (pkg, fname, _) in components {
        let hir_path = hirs_dir.join(fname);
        let g1_dir = snapshot_ws.join(pkg);
        let g2_dir = gen2_dir.join(pkg);
        let res = Command::new(&rec_aa2r)
            .args(["emit"])
            .arg(&hir_path)
            .arg(&g2_dir)
            .output()
            .unwrap_or_else(|e| panic!("spawn aa2r_recovered emit {pkg}: {e}"));
        assert!(
            res.status.success(),
            "aa2r_recovered emit {pkg} failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&res.stdout),
            String::from_utf8_lossy(&res.stderr)
        );
        let h1 = collect_tree_hashes(&g1_dir);
        let h2 = collect_tree_hashes(&g2_dir);
        assert_eq!(
            h1, h2,
            "GEN1 != GEN2 fixed point mismatch for component {pkg}!"
        );
        per_component_file_counts.insert(pkg.to_string(), h1.len());
        per_component_manifest_shas.insert(
            pkg.to_string(),
            h1.get("aa2r.manifest.json")
                .cloned()
                .expect("aa2r.manifest.json"),
        );
        for (rel, sha) in h1 {
            all_gen1_hashes.insert(format!("{pkg}/{rel}"), sha);
        }
    }
    eprintln!(
        "[m7-c2] V-2 aa2r_recovered: 4/4 closures ({} total files) GEN1 == GEN2 BYTE-EXACT!",
        all_gen1_hashes.len()
    );

    // 7.3 Verification 4 (run before 7.4 so `aac_recovered`'s emitted ABCs also feed `aav_recovered`!):
    //     `aac_recovered` vs `native/aac` on frontend-id + 4 real Auto programs + 1 semantic negative!
    {
        let rec_id_out = fixtures_dir.join("aac-rec-frontend-id.txt");
        let nat_id_out = fixtures_dir.join("aac-nat-frontend-id.txt");
        for (bin, out_p) in [(&rec_aac, &rec_id_out), (&native_aac, &nat_id_out)] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "frontend-id")
                .env("AAC1047_OUTPUT", out_p)
                .output()
                .expect("run aac frontend-id");
            assert!(
                st.status.success(),
                "{} frontend-id failed: {}",
                bin.display(),
                String::from_utf8_lossy(&st.stderr)
            );
        }
        let rec_id = fs::read_to_string(&rec_id_out).unwrap();
        let nat_id = fs::read_to_string(&nat_id_out).unwrap();
        assert_eq!(rec_id, "generated-auto-av\nauto-source/aac\n");
        assert_eq!(rec_id, nat_id, "aac frontend-id parity mismatch");
    }

    let mut compiled_abc_paths: Vec<(String, PathBuf, i32)> = Vec::new();
    for &(name, src, expected_val) in AAC_SAMPLE_CASES {
        let src_path = fixtures_dir.join(format!("{name}.at"));
        fs::write(&src_path, src).expect("write sample .at");

        // HIR parity
        let rec_hir = fixtures_dir.join(format!("{name}.rec.hir.txt"));
        let nat_hir = fixtures_dir.join(format!("{name}.nat.hir.txt"));
        for (bin, out_p) in [(&rec_aac, &rec_hir), (&native_aac, &nat_hir)] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "hir")
                .env("AAC1047_INPUT", &src_path)
                .env("AAC1047_OUTPUT", out_p)
                .output()
                .expect("run aac hir");
            assert!(
                st.status.success(),
                "{} hir {name} failed: {}",
                bin.display(),
                String::from_utf8_lossy(&st.stderr)
            );
        }
        let r_h = fs::read_to_string(&rec_hir).unwrap();
        let n_h = fs::read_to_string(&nat_hir).unwrap();
        assert!(
            r_h.starts_with("hir("),
            "expected valid HIR for {name}, got: {r_h}"
        );
        assert_eq!(r_h, n_h, "aac HIR parity mismatch on {name}");

        // MIR + ABC parity
        let rec_mir = fixtures_dir.join(format!("{name}.rec.mir.txt"));
        let nat_mir = fixtures_dir.join(format!("{name}.nat.mir.txt"));
        let rec_abc = fixtures_dir.join(format!("{name}.rec.abc"));
        let nat_abc = fixtures_dir.join(format!("{name}.nat.abc"));
        for (bin, mir_p, abc_p) in [
            (&rec_aac, &rec_mir, &rec_abc),
            (&native_aac, &nat_mir, &nat_abc),
        ] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "mir")
                .env("AAC1047_INPUT", &src_path)
                .env("AAC1047_OUTPUT", mir_p)
                .env("AAC1055_ABC", abc_p)
                .output()
                .expect("run aac mir");
            assert!(
                st.status.success(),
                "{} mir {name} failed: {}",
                bin.display(),
                String::from_utf8_lossy(&st.stderr)
            );
        }
        assert_eq!(
            fs::read_to_string(&rec_mir).unwrap(),
            fs::read_to_string(&nat_mir).unwrap(),
            "aac MIR report parity mismatch on {name}"
        );
        assert_eq!(
            fs::read(&rec_abc).unwrap(),
            fs::read(&nat_abc).unwrap(),
            "aac emitted ABC bytecode parity mismatch on {name}"
        );
        compiled_abc_paths.push((name.to_string(), rec_abc, expected_val));
    }

    // Semantic refusal negative control parity
    {
        let neg_src = fixtures_dir.join("semantic_negative.at");
        fs::write(&neg_src, AAC_NEGATIVE_SAMPLE).expect("write negative .at");
        let rec_neg = fixtures_dir.join("semantic_negative.rec.txt");
        let nat_neg = fixtures_dir.join("semantic_negative.nat.txt");
        for (bin, out_p) in [(&rec_aac, &rec_neg), (&native_aac, &nat_neg)] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "hir")
                .env("AAC1047_INPUT", &neg_src)
                .env("AAC1047_OUTPUT", out_p)
                .output()
                .expect("run aac semantic negative");
            assert!(st.status.success(), "aac driver negative run failed");
        }
        let r_neg = fs::read_to_string(&rec_neg).unwrap();
        let n_neg = fs::read_to_string(&nat_neg).unwrap();
        assert!(
            r_neg.starts_with("ERROR "),
            "expected ERROR refusal, got: {r_neg}"
        );
        assert_eq!(r_neg, n_neg, "aac semantic refusal parity mismatch");
    }
    eprintln!("[m7-c2] V-4 aac_recovered: frontend-id + 4 HIR/MIR/ABC programs + semantic negative 100% BYTE-EXACT vs native aac!");

    // 7.4 Verification 3: `aav_recovered` vs `native/aav` on:
    //     - all 4 ABCs compiled by `aac_recovered` (`14`, `257`, `43`, `17`)
    //     - closure capture/call ABC (`42`)
    //     - AGE 2-instance checked-event dispatch ABC (with 4 valid + 5 rejected atomic rollback events)
    //     - AAC CTE pure eval (`43`) + `cte.foreign-forbidden` (`EXTERNAL_CALLS=0`)
    for (name, abc_p, expected_val) in &compiled_abc_paths {
        let args = vec![abc_p.to_string_lossy().to_string()];
        let (rc_nat, out_nat) = run_aav_bin(&native_aav, &args);
        let (rc_rec, out_rec) = run_aav_bin(&rec_aav, &args);
        assert_eq!(rc_rec, 0, "aav_recovered failed on {name}: {out_rec}");
        assert_eq!(rc_rec, rc_nat, "aav exit code parity mismatch on {name}");
        assert_eq!(out_rec, out_nat, "aav output parity mismatch on {name}");
        assert!(
            out_rec.contains(&format!("RESULT=i32:{expected_val}\n")),
            "expected RESULT=i32:{expected_val} on {name}, got:\n{out_rec}"
        );
        assert!(out_rec.contains("LIVE_ALLOCS=0\n"));
    }

    // Closure ABC parity
    let closure_abc = fixtures_dir.join("closure_42.abc");
    fs::write(&closure_abc, build_closure_abc()).expect("write closure_42.abc");
    {
        let args = vec![closure_abc.to_string_lossy().to_string()];
        let (rc_nat, out_nat) = run_aav_bin(&native_aav, &args);
        let (rc_rec, out_rec) = run_aav_bin(&rec_aav, &args);
        assert_eq!(rc_rec, 0, "aav_recovered closure failed: {out_rec}");
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains("RESULT=i32:42\n"), "got:\n{out_rec}");
        assert!(out_rec.contains("LIVE_ALLOCS=0\n"));
    }

    // AGE 2-instance checked-event dispatch parity
    let age_abc = fixtures_dir.join("age_counter.abc");
    fs::write(&age_abc, build_age_counter_abc()).expect("write age_counter.abc");
    let age_spec = "init=d_init;cells=0;\
        ev=0:d_bump:10;ev=0:d_bump:5;ev=1:d_bump:7;\
        ev=0:d_bump:not_an_int;\
        ev=0:d_bump:1,2;\
        ev=0:d_nonexistent;\
        ev=5:d_bump:99;\
        ev=0:d_bump:2147483647";
    {
        let args = vec![
            "age-dispatch".to_string(),
            age_abc.to_string_lossy().to_string(),
            "2".to_string(),
            age_spec.to_string(),
        ];
        let (rc_nat, out_nat) = run_aav_bin(&native_aav, &args);
        let (rc_rec, out_rec) = run_aav_bin(&rec_aav, &args);
        assert_eq!(rc_rec, 0, "aav_recovered age-dispatch failed: {out_rec}");
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains("STATUS=OK\n"));
        assert!(out_rec.contains("DISPATCHED=3\n"));
        assert!(out_rec.contains("REJECTED=5\n"));
        assert!(out_rec.contains("INST_0=i32:15\n"));
        assert!(out_rec.contains("INST_1=i32:7\n"));
        assert!(out_rec.contains("LIVE_ALLOCS=0\n"));
    }

    // AAC CTE pure + forbidden-import isolation parity
    let cte_forbid_abc = fixtures_dir.join("cte_forbidden_import.abc");
    fs::write(&cte_forbid_abc, build_cte_forbidden_import_abc())
        .expect("write cte_forbidden_import.abc");
    {
        let pure_abc = &compiled_abc_paths[2].1; // case_43
        let args_ok = vec![
            "cte-eval".to_string(),
            pure_abc.to_string_lossy().to_string(),
            "-".to_string(),
            "strict".to_string(),
        ];
        let (rc_nat, out_nat) = run_aav_bin(&native_aav, &args_ok);
        let (rc_rec, out_rec) = run_aav_bin(&rec_aav, &args_ok);
        assert_eq!(rc_rec, 0);
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains("STATUS=OK\n"));
        assert!(out_rec.contains("RESULT=i32:43\n"));
        assert!(out_rec.contains("EXTERNAL_CALLS=0\n"));

        let args_rej = vec![
            "cte-eval".to_string(),
            cte_forbid_abc.to_string_lossy().to_string(),
            "d_main".to_string(),
            "strict".to_string(),
        ];
        let (rc_nat2, out_nat2) = run_aav_bin(&native_aav, &args_rej);
        let (rc_rec2, out_rec2) = run_aav_bin(&rec_aav, &args_rej);
        assert_eq!(rc_rec2, 3);
        assert_eq!(rc_rec2, rc_nat2);
        assert_eq!(out_rec2, out_nat2);
        assert!(out_rec2.contains("STATUS=REJECT\n"));
        assert!(out_rec2.contains("CODE=cte.foreign-forbidden\n"));
        assert!(out_rec2.contains("EXTERNAL_CALLS=0\n"));
        assert!(out_rec2.contains("LIVE_ALLOCS=0\n"));
    }
    let verify_ms = t_ver.elapsed().as_millis();
    eprintln!("[m7-c2] V-3 aav_recovered: ABC (4 AAC-compiled + closure) + AGE 2-inst + CTE (pure + cte.foreign-forbidden) 100% BYTE-EXACT vs native aav!");

    // -----------------------------------------------------------------------
    // 8. Write deterministic source-bound `aa2r-recovery-snapshot.manifest.json`
    // -----------------------------------------------------------------------
    let mut combined_src_buf = String::new();
    for (k, v) in &source_digests {
        let _ = writeln!(combined_src_buf, "{k}:{v}");
    }
    let _ = writeln!(combined_src_buf, "Cargo.lock:{repo_cargo_lock_sha}");
    let combined_source_sha256 = sha256_hex(combined_src_buf.as_bytes());

    let mut mjson = String::new();
    let _ = writeln!(mjson, "{{");
    let _ = writeln!(mjson, "  \"schema\": \"m7.aa2r-recovery-snapshot/1\",");
    let _ = writeln!(mjson, "  \"state\": \"verified\",");
    let _ = writeln!(mjson, "  \"target\": \"aarch64-unknown-linux-gnu\",");
    let _ = writeln!(mjson, "  \"offline_zero_external_deps\": true,");
    let _ = writeln!(mjson, "  \"zero_manual_rs_edits\": true,");
    let _ = writeln!(mjson, "  \"zero_handwritten_race_in_snapshot\": true,");
    let _ = writeln!(
        mjson,
        "  \"repo_cargo_lock_sha256\": {},",
        json_escape(&repo_cargo_lock_sha)
    );
    let _ = writeln!(
        mjson,
        "  \"snapshot_cargo_lock_sha256\": {},",
        json_escape(&ws_lock_sha)
    );
    let _ = writeln!(
        mjson,
        "  \"combined_source_sha256\": {},",
        json_escape(&combined_source_sha256)
    );
    let _ = writeln!(
        mjson,
        "  \"linker\": {},",
        json_escape(&linker.to_string_lossy())
    );
    let _ = writeln!(mjson, "  \"native\": {{");
    let _ = writeln!(
        mjson,
        "    \"aa2r_sha256\": {},",
        json_escape(&native_aa2r_sha)
    );
    let _ = writeln!(mjson, "    \"aa2r_bytes\": {native_aa2r_bytes},");
    let _ = writeln!(
        mjson,
        "    \"aav_sha256\": {},",
        json_escape(&native_aav_sha)
    );
    let _ = writeln!(mjson, "    \"aav_bytes\": {native_aav_bytes},");
    let _ = writeln!(
        mjson,
        "    \"aac_sha256\": {}",
        json_escape(&native_aac_sha)
    );
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"recovered_binaries\": {{");
    let _ = writeln!(
        mjson,
        "    \"aa2r_recovered\": {},",
        json_escape(&rec_aa2r_sha)
    );
    let _ = writeln!(
        mjson,
        "    \"aav_recovered\": {},",
        json_escape(&rec_aav_sha)
    );
    let _ = writeln!(
        mjson,
        "    \"autoparser_recovered\": {},",
        json_escape(&rec_ap_sha)
    );
    let _ = writeln!(
        mjson,
        "    \"aac_recovered\": {}",
        json_escape(&rec_aac_sha)
    );
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"components\": {{");
    for (idx, (pkg, fname, _)) in components.iter().enumerate() {
        let comma = if idx + 1 < components.len() { "," } else { "" };
        let _ = writeln!(mjson, "    {}: {{", json_escape(pkg));
        let _ = writeln!(mjson, "      \"hir_file\": {},", json_escape(fname));
        let _ = writeln!(mjson, "      \"hir_bytes\": {},", hir_sizes[*pkg]);
        let _ = writeln!(
            mjson,
            "      \"hir_sha256\": {},",
            json_escape(&hir_shas[*pkg])
        );
        let _ = writeln!(
            mjson,
            "      \"emitted_files\": {},",
            per_component_file_counts[*pkg]
        );
        let _ = writeln!(mjson, "      \"gen1_eq_gen2\": true,");
        let _ = writeln!(
            mjson,
            "      \"aa2r_manifest_sha256\": {}",
            json_escape(&per_component_manifest_shas[*pkg])
        );
        let _ = writeln!(mjson, "    }}{comma}");
    }
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"verifications\": {{");
    let _ = writeln!(mjson, "    \"autoparser_5_modules_byte_exact\": true,");
    let _ = writeln!(mjson, "    \"aa2r_4_closures_gen1_eq_gen2\": true,");
    let _ = writeln!(mjson, "    \"aav_abc_age_cte_parity\": true,");
    let _ = writeln!(mjson, "    \"aac_frontend_hir_mir_abc_parity\": true,");
    let _ = writeln!(
        mjson,
        "    \"total_emitted_files\": {}",
        all_gen1_hashes.len()
    );
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"frontend_5_modules_sha256\": {{");
    for (idx, (k, v)) in frontend_5_shas.iter().enumerate() {
        let comma = if idx + 1 < frontend_5_shas.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(mjson, "    {}: {}{comma}", json_escape(k), json_escape(v));
    }
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"timings_ms\": {{");
    let _ = writeln!(mjson, "    \"check_4_closures\": {check_ms},");
    let _ = writeln!(mjson, "    \"build_native_tools\": {native_ms},");
    let _ = writeln!(mjson, "    \"serialize_4_hirs\": {hir_ms},");
    let _ = writeln!(mjson, "    \"emit_4_crates\": {emit_ms},");
    let _ = writeln!(mjson, "    \"zero_seed_offline_build\": {build_ms},");
    let _ = writeln!(mjson, "    \"four_way_self_verify\": {verify_ms},");
    let _ = writeln!(mjson, "    \"total\": {}", total_t0.elapsed().as_millis());
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"emitted_files_sha256\": {{");
    for (idx, (k, v)) in all_gen1_hashes.iter().enumerate() {
        let comma = if idx + 1 < all_gen1_hashes.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(mjson, "    {}: {}{comma}", json_escape(k), json_escape(v));
    }
    let _ = writeln!(mjson, "  }},");
    let _ = writeln!(mjson, "  \"sources_sha256\": {{");
    for (idx, (k, v)) in source_digests.iter().enumerate() {
        let comma = if idx + 1 < source_digests.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(mjson, "    {}: {}{comma}", json_escape(k), json_escape(v));
    }
    let _ = writeln!(mjson, "  }}");
    let _ = writeln!(mjson, "}}");

    bind_elf_auditor(&out_dir);
    let manifest_path = out_dir.join("aa2r-recovery-snapshot.manifest.json");
    fs::write(&manifest_path, &mjson).expect("write aa2r-recovery-snapshot.manifest.json");

    println!(
        "READY_M7_C2 out={} total_emitted_files={} combined_src={} native_aa2r={} rec_aa2r={} rec_aav={} rec_ap={} rec_aac={} total={}ms",
        out_dir.display(),
        all_gen1_hashes.len(),
        &combined_source_sha256[..16],
        &native_aa2r_sha[..16],
        &rec_aa2r_sha[..16],
        &rec_aav_sha[..16],
        &rec_ap_sha[..16],
        &rec_aac_sha[..16],
        total_t0.elapsed().as_millis(),
    );
}

// Pin bytes, never a path to execute from the preparation directory.
// Keep the binding outside the relocatable, zero-seed Rust workspace.
fn bind_elf_auditor(out: &Path) {
    let tool = env::current_exe().expect("locate ELF auditor");
    let checksum = Command::new("sha256sum")
        .stdin(fs::File::open(&tool).expect("open ELF auditor"))
        .output()
        .expect("hash ELF auditor");
    assert!(checksum.status.success(), "ELF auditor hash failed");
    let digest = String::from_utf8(checksum.stdout).expect("UTF-8 SHA256");
    let binding = format!(
        "m7.aa2r-elf-auditor/1\n{}\n{}\n{}\n{}\n{}\n",
        digest
            .split_whitespace()
            .next()
            .expect("ELF auditor SHA256"),
        sha256_hex(include_bytes!("prepare_m7_aa2r_closure_native.rs")),
        sha256_hex(include_bytes!("../../native/src/platform_io_linux.rs")),
        sha256_hex(include_bytes!("../../native/src/mn_target.rs")),
        sha256_hex(include_bytes!("../../../Cargo.lock")),
    );
    fs::write(out.join("aa2r-elf-auditor.txt"), binding).expect("write ELF auditor binding");
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--audit-static-aa2r") {
        assert!(cfg!(target_os = "linux"), "M7 AA2R closure requires Linux");
        assert_eq!(args.len(), 2, "--audit-static-aa2r requires one image");
        let (bytes, sha) = verify_static_elf64_aarch64(Path::new(&args[1]), false);
        println!("m7.aa2r-elf/1 {bytes} {sha}");
        return;
    }
    let hirs_only = args.first().is_some_and(|s| s == "--hirs-only");
    let parser_only = args.first().is_some_and(|s| s == "--ui-frontend-hir");
    let prepare_ui = parser_only || args.first().is_some_and(|s| s == "--aav-ui-hir");
    assert!(
        cfg!(target_os = "linux") || hirs_only || prepare_ui,
        "use --hirs-only OUT_DIR , --aav-ui-hir or --ui-frontend-hir OUT_DIR on this host"
    );
    for (source, compiled) in [
        (
            "crates/av/examples/prepare_m7_aa2r_closure_native.rs",
            include_bytes!("prepare_m7_aa2r_closure_native.rs").as_slice(),
        ),
        (
            "Cargo.lock",
            include_bytes!("../../../Cargo.lock").as_slice(),
        ),
    ] {
        assert!(
            fs::read(repo_root().join(source)).expect("read preparation input") == compiled,
            "stale M7 AA2R preparation input {source}"
        );
    }
    let out_dir = if hirs_only || prepare_ui {
        assert_eq!(args.len(), 2, "usage: {} OUT_DIR", args[0]);
        PathBuf::from(&args[1])
    } else if args.len() >= 2 && args[0] == "--out" {
        PathBuf::from(&args[1])
    } else if let Some(first) = args.first() {
        PathBuf::from(first)
    } else {
        let base =
            env::var("AUTO_PLAN_ARTIFACTS").expect("pass <OUT_DIR> or set AUTO_PLAN_ARTIFACTS");
        PathBuf::from(base).join("m7-c2-closure")
    };
    let handle = std::thread::Builder::new()
        .name("prepare-m7-aa2r-closure".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            if prepare_ui {
                prepare_ui_hir(&out_dir, parser_only);
            } else {
                run_prepare(out_dir, hirs_only);
            }
        })
        .expect("spawn prep thread");
    handle.join().expect("prepare_m7_aa2r_closure panicked");
}
