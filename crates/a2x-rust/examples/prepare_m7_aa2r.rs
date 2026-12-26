//! PLAN-1503 (M7 B4): Build the pure Auto `aa2r/` full Rust transpiler into:
//!   1. `<OUT_DIR>/aa2r` — freestanding Spark Linux ARM64 static ELF64 binary via Direct AC (`ace-native`, zero PT_INTERP / PT_DYNAMIC).
//!   2. `<OUT_DIR>/aa2r-self.hir` — pure Checked HIR serialization of `aa2r/` itself (+ assembled `std.*`).
//!   3. `<OUT_DIR>/self-rust-proj/` — standalone offline Rust project emitted by `aa2r` transpiling ITSELF (zero edits!).
//!   4. `<OUT_DIR>/aa2r-recovered` — native binary compiled offline (`CARGO_NET_OFFLINE=true cargo build --offline --release`) from `self-rust-proj/`.
//!   5. Self-transpilation fixed-point verification: `aa2r-recovered emit aa2r-self.hir` matches `self-rust-proj/` byte-for-byte!
//!
//! Usage:
//!   cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r -- [OUT_DIR]

use ace_core::hir::{
    self, BinOp, BuiltinType, DefKind, ExprKind, LocalRole, ParamMode, PlaceKind, Stmt, TypeKind,
    TypeUse,
};
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_core::verify::CheckedModule;
use ace_native::linux_lang::{build_stdlib_ac_linux_for_target, LinuxAcBuildOutcome};
use ace_native::mn_target::TargetDesc;
use ace_native::platform_io_linux::audit_elf_for_target;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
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

const EXPECTED_VERSION: &str = "aa2r/1 pure-auto-full";

fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .ancestors()
        .nth(2)
        .expect("workspace root two levels above crates/a2x-rust")
        .to_path_buf()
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
    if let Some(p) = env::var_os("ACE_AAC_COLLECTIONS_LIB") {
        let pb = PathBuf::from(p);
        if pb.is_absolute() && pb.is_file() {
            return pb;
        }
    }
    let lib =
        repo.join("target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a");
    if lib.is_file() {
        return lib;
    }
    let status = Command::new("cargo")
        .current_dir(repo)
        .args([
            "build",
            "--offline",
            "--locked",
            "--profile",
            "runtime-dev",
            "--target",
            "aarch64-unknown-linux-gnu",
            "-p",
            "ace-collections-runtime",
        ])
        .status()
        .expect("spawn cargo build ace-collections-runtime");
    assert!(
        status.success(),
        "cargo build ace-collections-runtime failed: {status}"
    );
    assert!(
        lib.is_file(),
        "expected collections runtime archive at {}",
        lib.display()
    );
    lib
}

fn verify_static_elf64_aarch64(elf_bytes: &[u8]) {
    assert!(
        elf_bytes.len() >= 64
            && &elf_bytes[..4] == b"\x7fELF"
            && elf_bytes[4] == 2
            && elf_bytes[5] == 1
            && elf_bytes[18..20] == 183u16.to_le_bytes(),
        "produced binary is not ELF64 little-endian AArch64"
    );
    let entry = audit_elf_for_target(TargetDesc::LINUX_AARCH64, elf_bytes, 4096)
        .unwrap_or_else(|e| panic!("ELF audit failed: {}", e.message()));
    assert!(entry != 0, "expected non-zero ELF64 AArch64 entry point");
}

// ---------------------------------------------------------------------------
// Pure data serializer: CheckedModule -> `aa2r.checked-hir/1` (for self-transpile)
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

    // Compute reachable def closure: include 100% of `app::*` (all 5 aa2r/ modules)
    // plus every transitively referenced `std::*` def and intrinsic, pruning unused stdlib modules.
    let mut reachable_def = vec![false; m.defs.len()];
    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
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
        for body in &m.bodies {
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
    let mut out = String::new();
    out.push_str("AA2R_HIR\t1\n");
    out.push_str("SCHEMA\tauto.hir.checked/1\n");
    out.push_str("STATUS\tchecked\n");
    out.push_str(&format!("PACKAGE\t{pkg_name}\n"));
    out.push_str(&format!("ENTRY\t{entry_def_id}\n"));
    out.push_str("ENTRY_MODE\texit_code\n");

    for (mid, mname) in mod_names.iter().enumerate() {
        out.push_str(&format!("MODULE\t{mid}\t{mname}\n"));
    }

    for (tid, td) in m.types.iter().enumerate() {
        match &td.kind {
            TypeKind::I8 => out.push_str(&format!("TYPE\t{tid}\ti8\n")),
            TypeKind::U8 => out.push_str(&format!("TYPE\t{tid}\tu8\n")),
            TypeKind::I32 => out.push_str(&format!("TYPE\t{tid}\ti32\n")),
            TypeKind::U32 => out.push_str(&format!("TYPE\t{tid}\tu32\n")),
            TypeKind::I64 => out.push_str(&format!("TYPE\t{tid}\ti64\n")),
            TypeKind::U64 => out.push_str(&format!("TYPE\t{tid}\tu64\n")),
            TypeKind::F32 => out.push_str(&format!("TYPE\t{tid}\tf32\n")),
            TypeKind::F64 => out.push_str(&format!("TYPE\t{tid}\tf64\n")),
            TypeKind::Bool => out.push_str(&format!("TYPE\t{tid}\tbool\n")),
            TypeKind::Char => out.push_str(&format!("TYPE\t{tid}\tchar\n")),
            TypeKind::Str => out.push_str(&format!("TYPE\t{tid}\tstr\n")),
            TypeKind::StrOwned => out.push_str(&format!("TYPE\t{tid}\tStr\n")),
            TypeKind::Nil => out.push_str(&format!("TYPE\t{tid}\tnil\n")),
            TypeKind::List { elem } => {
                let etid = resolve_ty(*elem);
                out.push_str(&format!("TYPE\t{tid}\tlist\t{etid}\n"));
            }
            TypeKind::Array { len, elem } => {
                let etid = resolve_ty(*elem);
                out.push_str(&format!("TYPE\t{tid}\tarray\t{len}\t{etid}\n"));
            }
            TypeKind::Record(shape) => {
                let mid = type_mods[tid];
                let rname = &type_clean_names[tid];
                out.push_str(&format!(
                    "TYPE\t{tid}\trecord\t{mid}\t{rname}\t{}\n",
                    shape.fields.len()
                ));
                for (fi, f) in shape.fields.iter().enumerate() {
                    let ftid = resolve_ty(f.ty);
                    out.push_str(&format!("FIELD\t{fi}\t{}\t{ftid}\n", f.name));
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
                out.push_str(&format!(
                    "TYPE\t{tid}\tvariant\t{mid}\t{vname}\t{vkind}\t{}\n",
                    arms.len()
                ));
                for (ai, arm) in arms.iter().enumerate() {
                    let ptid = arm.payload.map(&resolve_ty).map(|x| x as i64).unwrap_or(-1);
                    out.push_str(&format!("ARM\t{ai}\t{}\t{ptid}\n", arm.name));
                }
            }
            TypeKind::Function(sig) => {
                let rtid = resolve_ty(sig.result);
                out.push_str(&format!("TYPE\t{tid}\tfn\t{}\t{rtid}\n", sig.params.len()));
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
                out.push_str(&format!(
                    "TYPE\t{tid}\tclosure\t{}\t{rtid}\t{pcsv}\n",
                    sig.params.len()
                ));
            }
            TypeKind::ExternHandle { name } => {
                out.push_str(&format!("TYPE\t{tid}\textern_handle\t0\t{name}\n"));
            }
            other => panic!("unsupported TypeKind in aa2r self-transpile: {other:?}"),
        }
    }
    for (i, b) in extra_builtins.iter().enumerate() {
        let tid = base_type_count + i;
        out.push_str(&format!("TYPE\t{tid}\t{}\n", builtin_kind_str(*b)));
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
                out.push_str(&format!(
                    "DEF\t{new_did}\tfn\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t{new_bid}\n"
                ));
            }
            DefKind::Intrinsic { .. } => {
                out.push_str(&format!(
                    "DEF\t{new_did}\tintrinsic\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1\n"
                ));
            }
            DefKind::Foreign { .. } => {
                out.push_str(&format!(
                    "DEF\t{new_did}\tforeign\t{mid}\t{dname}\t{fn_tid}\t{ret_tid}\t-1\n"
                ));
            }
        }
    }

    for (new_bid, &old_bid) in kept_bodies.iter().enumerate() {
        let body = &m.bodies[old_bid];
        let new_owner = def_remap[body.owner.0 as usize].expect("body owner reachable");
        out.push_str(&format!(
            "BODY\t{new_bid}\t{new_owner}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            body.entry.0,
            body.locals.len(),
            body.places.len(),
            body.exprs.len(),
            body.blocks.len(),
            body.loops.len(),
        ));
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
            out.push_str(&format!(
                "LOCAL\t{lid}\t{ltid}\t{role}\t{pidx}\t{flags}\t{lname}\n"
            ));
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
            out.push_str(&format!(
                "PLACE\t{pid}\t{}\t{ptid}\t{pmut}\t{path_s}\n",
                pl.local.0
            ));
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
                other => panic!("unsupported ExprKind in aa2r self-transpile: {other:?}"),
            };
            out.push_str(&format!(
                "EXPR\t{eid}\t{etid}\t{op}\t{a1}\t{a2}\t{a3}\t{pay}\n"
            ));
        }
        for (blkid, blk) in body.blocks.iter().enumerate() {
            out.push_str(&format!("BLOCK\t{blkid}\t{}\n", blk.stmts.len()));
            for stmt in &blk.stmts {
                match stmt {
                    Stmt::Let { local, value } => {
                        out.push_str(&format!("STMT\tlet\t{}\t{}\t0\n", local.0, value.0));
                    }
                    Stmt::Assign { place, value } => {
                        out.push_str(&format!("STMT\tassign\t{}\t{}\t0\n", place.0, value.0));
                    }
                    Stmt::Eval { value } => {
                        out.push_str(&format!("STMT\teval\t{}\t0\t0\n", value.0));
                    }
                    Stmt::Return { value } => {
                        out.push_str(&format!("STMT\treturn\t{}\t0\t0\n", value.0));
                    }
                    Stmt::If { cond, then, els } => {
                        let e_id = els.map(|b| i64::from(b.0)).unwrap_or(-1);
                        out.push_str(&format!("STMT\tif\t{}\t{}\t{e_id}\n", cond.0, then.0));
                    }
                    Stmt::Loop { id, body, unwind } => {
                        if let Some(u) = unwind {
                            out.push_str(&format!(
                                "STMT\tloop\t{}\t{}\t0\t{}\t{}\n",
                                id.0, body.0, u.kind.0, u.message.0
                            ));
                        } else {
                            out.push_str(&format!("STMT\tloop\t{}\t{}\t0\n", id.0, body.0));
                        }
                    }
                    Stmt::Break { target } => {
                        out.push_str(&format!("STMT\tbreak\t{}\t0\t0\n", target.0));
                    }
                    Stmt::Continue { target } => {
                        out.push_str(&format!("STMT\tcontinue\t{}\t0\t0\n", target.0));
                    }
                    Stmt::Fail { value } => {
                        out.push_str(&format!("STMT\tfail\t{}\t0\t0\n", value.0));
                    }
                    Stmt::Drop { local } => {
                        out.push_str(&format!("STMT\tdrop\t{}\t0\t0\n", local.0));
                    }
                }
            }
        }
    }

    out.push_str(&format!("END\t{}\t{total_types}\n", kept_defs.len()));
    out
}

fn collect_tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(cur)
            .expect("read dir")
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

fn main() {
    let started = Instant::now();
    let out_dir = match env::args().nth(1) {
        Some(arg) => PathBuf::from(arg),
        None => {
            let base =
                env::var("AUTO_PLAN_ARTIFACTS").expect("pass <OUT_DIR> or set AUTO_PLAN_ARTIFACTS");
            PathBuf::from(base).join("aa2r-bin")
        }
    };
    fs::create_dir_all(&out_dir).expect("create output directory");

    let linker = ensure_linux_elf_linker();
    let root = repo_root();
    let collections_lib = prepare_collections_lib(&root);

    let mut app_files = Vec::with_capacity(AA2R_SOURCES.len());
    let mut source_hashes = Vec::with_capacity(AA2R_SOURCES.len());
    for &(stem_file, rel_path) in AA2R_SOURCES {
        let abs = root.join(rel_path);
        let src =
            fs::read_to_string(&abs).unwrap_or_else(|e| panic!("read {}: {e}", abs.display()));
        source_hashes.push((rel_path, sha256_hex(src.as_bytes()), src.lines().count()));
        app_files.push((stem_file.to_string(), src));
    }

    let t_asm = Instant::now();
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&app_files, "app::main", &mut ctx)
        .unwrap_or_else(|e| panic!("assemble_stdlib_sys_inputs failed: {e}"));
    let asm_ms = t_asm.elapsed().as_millis();

    let t_chk = Instant::now();
    let product = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| {
        for d in &ds {
            eprintln!(
                "COMPILE_DIAG {} {} {} @{}..{}",
                d.module,
                d.diagnostic.code,
                d.diagnostic.message,
                d.diagnostic.span.start,
                d.diagnostic.span.end
            );
        }
        panic!(
            "compile_assembled_aggregates_inputs failed with {} diagnostics",
            ds.len()
        );
    });
    let chk_ms = t_chk.elapsed().as_millis();

    let workdir = out_dir.join(".work");
    let _ = fs::remove_dir_all(&workdir);
    fs::create_dir_all(&workdir).expect("create link workdir");
    let out_elf = out_dir.join("aa2r");

    let caps: Vec<String> = AA2R_CAPS.iter().map(|s| (*s).to_string()).collect();
    let t_link = Instant::now();
    let built = build_stdlib_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        &product.compiled.checked,
        "main",
        &caps,
        &workdir,
        &out_elf,
        &collections_lib,
        0x1503_AA20,
        0x1503,
    );
    let link_ms = t_link.elapsed().as_millis();
    let _ = fs::remove_dir_all(&workdir);

    match built {
        LinuxAcBuildOutcome::Ready { target, abi, .. } => {
            let elf_bytes = fs::read(&out_elf).expect("read produced aa2r ELF");
            verify_static_elf64_aarch64(&elf_bytes);
            let elf_sha256 = sha256_hex(&elf_bytes);

            let smoke = Command::new(&out_elf)
                .arg("version")
                .output()
                .expect("run aa2r version");
            assert!(
                smoke.status.success(),
                "aa2r version failed: status={} stderr={}",
                smoke.status,
                String::from_utf8_lossy(&smoke.stderr)
            );
            let version_out = String::from_utf8_lossy(&smoke.stdout).trim().to_string();
            assert_eq!(version_out, EXPECTED_VERSION);

            // ---------------------------------------------------------------
            // PLAN-1503 Self-Transpilation Fixed Point:
            //   1. Serialize aa2r's own Checked HIR -> `aa2r-self.hir`
            //   2. Run `aa2r` (native ARM64) emit `aa2r-self.hir` -> `self-rust-proj/`
            //   3. Build `self-rust-proj/` offline (`CARGO_NET_OFFLINE=true cargo build --offline --release`)
            //      with ZERO edits -> `aa2r-recovered`
            //   4. Run `aa2r-recovered emit aa2r-self.hir` -> `self-rust-proj-gen2/`
            //   5. Assert byte-for-byte SHA-256 equality between `self-rust-proj/` and `self-rust-proj-gen2/`!
            // ---------------------------------------------------------------
            let t_self = Instant::now();
            let self_hir = serialize_checked_hir_cli(&product.compiled.checked, "aa2r-self");
            let self_hir_path = out_dir.join("aa2r-self.hir");
            fs::write(&self_hir_path, &self_hir).expect("write aa2r-self.hir");
            let self_hir_sha = sha256_hex(self_hir.as_bytes());

            let self_proj = out_dir.join("self-rust-proj");
            let _ = fs::remove_dir_all(&self_proj);
            let emit_self = Command::new(&out_elf)
                .args(["emit"])
                .arg(&self_hir_path)
                .arg(&self_proj)
                .output()
                .expect("run aa2r-native self-transpile");
            assert!(
                emit_self.status.success(),
                "aa2r-native self-transpile failed ({}):\nstdout:\n{}\nstderr:\n{}",
                emit_self.status,
                String::from_utf8_lossy(&emit_self.stdout),
                String::from_utf8_lossy(&emit_self.stderr)
            );

            let cargo_self = Command::new("cargo")
                .current_dir(&self_proj)
                .env("CARGO_NET_OFFLINE", "true")
                .args(["build", "--offline", "--release"])
                .output()
                .expect("run offline cargo build on self-rust-proj");
            assert!(
                cargo_self.status.success(),
                "offline cargo build of self-transpiled aa2r failed:\nstdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&cargo_self.stdout),
                String::from_utf8_lossy(&cargo_self.stderr)
            );

            let built_recovered = self_proj.join("target/release/aa2r-self");
            let recovered_bin = out_dir.join("aa2r-recovered");
            fs::copy(&built_recovered, &recovered_bin).expect("copy aa2r-recovered binary");
            let recovered_sha = sha256_hex(&fs::read(&recovered_bin).expect("read aa2r-recovered"));

            let rec_ver = Command::new(&recovered_bin)
                .arg("version")
                .output()
                .expect("run aa2r-recovered version");
            assert!(
                rec_ver.status.success(),
                "aa2r-recovered version failed: {}",
                String::from_utf8_lossy(&rec_ver.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&rec_ver.stdout).trim(),
                EXPECTED_VERSION
            );

            let self_proj_gen2 = out_dir.join("self-rust-proj-gen2");
            let _ = fs::remove_dir_all(&self_proj_gen2);
            let emit_gen2 = Command::new(&recovered_bin)
                .args(["emit"])
                .arg(&self_hir_path)
                .arg(&self_proj_gen2)
                .output()
                .expect("run aa2r-recovered self-transpile gen2");
            assert!(
                emit_gen2.status.success(),
                "aa2r-recovered self-transpile gen2 failed:\nstdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&emit_gen2.stdout),
                String::from_utf8_lossy(&emit_gen2.stderr)
            );

            let hashes_gen1 = collect_tree_hashes(&self_proj);
            let hashes_gen2 = collect_tree_hashes(&self_proj_gen2);
            assert_eq!(
                hashes_gen1, hashes_gen2,
                "AA2R self-transpilation fixed point FAILED: gen1 != gen2!"
            );
            let self_manifest_sha = hashes_gen1
                .get("aa2r.manifest.json")
                .cloned()
                .expect("aa2r.manifest.json present");
            let self_ms = t_self.elapsed().as_millis();

            let mut files_json = String::new();
            for (i, (rel, sha, lines)) in source_hashes.iter().enumerate() {
                if i > 0 {
                    files_json.push_str(",\n");
                }
                files_json.push_str(&format!(
                    "    {{\"path\": \"{rel}\", \"lines\": {lines}, \"sha256\": \"{sha}\"}}"
                ));
            }
            let receipt = format!(
                "{{\n  \"schema\": \"m7.aa2r-build/2\",\n  \"target\": \"{target}\",\n  \"abi\": \"{abi}\",\n  \"static_elf64_aarch64\": true,\n  \"pt_interp\": null,\n  \"dt_needed\": [],\n  \"bin_path\": \"{}\",\n  \"bin_bytes\": {},\n  \"bin_sha256\": \"{elf_sha256}\",\n  \"version_probe\": \"{version_out}\",\n  \"recovered_bin_path\": \"{}\",\n  \"recovered_bin_sha256\": \"{recovered_sha}\",\n  \"self_hir_sha256\": \"{self_hir_sha}\",\n  \"self_fixed_point_files\": {},\n  \"self_fixed_point_manifest_sha256\": \"{self_manifest_sha}\",\n  \"linker\": \"{}\",\n  \"collections_lib\": \"{}\",\n  \"timings_ms\": {{\"assemble\": {asm_ms}, \"check\": {chk_ms}, \"lower_emit_link\": {link_ms}, \"self_transpile_and_fixed_point\": {self_ms}, \"total\": {}}},\n  \"sources\": [\n{files_json}\n  ]\n}}\n",
                out_elf.display(),
                elf_bytes.len(),
                recovered_bin.display(),
                hashes_gen1.len(),
                linker.display(),
                collections_lib.display(),
                started.elapsed().as_millis()
            );
            fs::write(out_dir.join("aa2r.build.json"), &receipt).expect("write aa2r.build.json");
            println!(
                "READY aa2r={} bytes={} sha256={} recovered={} fixed_point_files={} manifest_sha256={} asm={}ms check={}ms link={}ms self={}ms total={}ms",
                out_elf.display(),
                elf_bytes.len(),
                &elf_sha256[..16],
                &recovered_sha[..16],
                hashes_gen1.len(),
                &self_manifest_sha[..16],
                asm_ms,
                chk_ms,
                link_ms,
                self_ms,
                started.elapsed().as_millis()
            );
        }
        LinuxAcBuildOutcome::Diagnosed {
            code,
            message,
            source_error,
        } => {
            panic!("Direct AC build diagnosed: code={code} message={message} source_error={source_error:?}");
        }
        LinuxAcBuildOutcome::Error { code, message } => {
            panic!("Direct AC build error: code={code} message={message}");
        }
    }
}
