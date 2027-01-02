//! PLAN-1585 (A-09): Deterministic sharded AVAD (`.abc`) module/function
//! fragment splitter and linker for the AACE L2 incremental query cache.
//!
//! Zero RACE dependencies — depends solely on `ace_av_core` + `blake3`.
//!
//! Wire conventions:
//! - Each cached module fragment consists of:
//!   - `<frag_key>.abc`: a standard `AVAD` binary verified by `decode_abc`
//!     containing the module's owned `MirFunction`s plus symbolic `MirImport`s
//!     (`"mod::<owner_mod>::<fn_name>"`) or stub functions for external callees.
//!   - `<frag_key>.sym`: UTF-8 lines `<wire_fn_name>\t<owner_mod>\t<fn_name>\t<owned:0|1>`
//!     mapping each function in `<frag_key>.abc` to its logical `(owner_mod, fn_name)`.
//!   - `<frag_key>.meta`: Auto-owned L2 admission metadata (magic `AC1585F1`,
//!     `frag_key`, `mod_fact_key`, `pos_key`, `neg_key`, `caps_axis`, `abc_blake3`,
//!     `sym_blake3`, optional `base_frag_key` for intra-module function patches).
//! - Linking assigns canonical logical symbol names (`m_<sanitized_mod>__<fn>`)
//!   in deterministic `(module_order, local_fn_order)` so unchanged functions
//!   keep stable PLAN-1486 L3 `fn_cache` keys even when sibling modules add/edit
//!   functions.

use ace_av_core::abc::{decode_abc, encode_abc};
use ace_av_core::mir::{
    ArrayTypeRef, CalleeRef, Effect, FnSig, ListTypeRef, MirBlock, MirFunction, MirGlobal,
    MirHostImport, MirImport, MirInstr, MirModule, MirSlot, MirType, OwnerScope, TypeIdx,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// One entry in a `.sym` symbol table file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymEntry {
    pub wire_name: String,
    pub owner_mod: String,
    pub fn_name: String,
    pub owned: bool,
}

/// One module entry in the L2 link manifest emitted by `aac1053-compile.exe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkFragmentSpec {
    pub mod_logical: String,
    pub frag_abc: PathBuf,
    pub frag_sym: PathBuf,
    /// Optional base fragment when this entry is an intra-module function-level
    /// patch (only the `owned == true` functions in `frag_abc` override the
    /// matching functions in `base_abc`; all other functions come from `base_abc`).
    pub base_abc: Option<PathBuf>,
    pub base_sym: Option<PathBuf>,
}

/// Parsed L2 link manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkManifest {
    pub entry_mod: String,
    pub entry_fn: String,
    pub fragments: Vec<LinkFragmentSpec>,
}

/// Summary returned after linking fragments into a standard `AVAD` binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkSummary {
    pub module_count: usize,
    pub function_count: usize,
    pub type_count: usize,
    pub const_count: usize,
    pub abc_bytes: usize,
    pub abc_sha256: String,
}

pub fn blake3_hex(bytes: &[u8]) -> String {
    let raw = auto_host_runtime::aace_cli::blake3_hash_bytes(bytes);
    let mut s = String::with_capacity(64);
    for b in raw {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

pub fn canonical_symbol_name(owner_mod: &str, fn_name: &str) -> String {
    // Compact deterministic 14-hex symbol (`f_<14hex>`, 56 bits) derived solely from
    // logical `(owner_mod, fn_name)`. Keeps PLAN-1486 L3 `fn_cache` keys stable across
    // sibling edits while ensuring large 4,000+ function closures (e.g. 81-module
    // `s-project`) stay well within the 2 MiB `AR01` IPC metadata budget.
    let mut buf = Vec::with_capacity(owner_mod.len() + fn_name.len() + 16);
    buf.extend_from_slice(b"ac1586/sym/v1\0");
    buf.extend_from_slice(owner_mod.as_bytes());
    buf.push(0);
    buf.extend_from_slice(fn_name.as_bytes());
    let digest = auto_host_runtime::aace_cli::blake3_hash_bytes(&buf);
    let mut out = String::with_capacity(16);
    out.push_str("f_");
    for &b in &digest[..7] {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn parse_sym_table(text: &str) -> Result<Vec<SymEntry>, String> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() != 4 {
            return Err(format!(
                "abc_link: malformed .sym line {}: expected 4 tab-separated fields, got {}",
                idx + 1,
                parts.len()
            ));
        }
        let owned = match parts[3] {
            "1" => true,
            "0" => false,
            other => {
                return Err(format!(
                    "abc_link: malformed owned flag `{other}` at .sym line {}",
                    idx + 1
                ));
            }
        };
        out.push(SymEntry {
            wire_name: parts[0].to_string(),
            owner_mod: parts[1].to_string(),
            fn_name: parts[2].to_string(),
            owned,
        });
    }
    Ok(out)
}

pub fn format_sym_table(entries: &[SymEntry]) -> String {
    let mut s = String::new();
    for e in entries {
        s.push_str(&e.wire_name);
        s.push('\t');
        s.push_str(&e.owner_mod);
        s.push('\t');
        s.push_str(&e.fn_name);
        s.push('\t');
        s.push(if e.owned { '1' } else { '0' });
        s.push('\n');
    }
    s
}

pub fn parse_link_manifest(text: &str) -> Result<LinkManifest, String> {
    let mut entry_mod = "app.main".to_string();
    let mut entry_fn = "main".to_string();
    let mut fragments = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        match parts[0] {
            "HEADER" => {
                if parts.get(1).copied() != Some("aace.l2-link/1") {
                    return Err(format!(
                        "abc_link: unsupported manifest header at line {}",
                        idx + 1
                    ));
                }
            }
            "ENTRY" => {
                if parts.len() != 3 {
                    return Err(format!("abc_link: malformed ENTRY at line {}", idx + 1));
                }
                entry_mod = parts[1].to_string();
                entry_fn = parts[2].to_string();
            }
            "FRAG" => {
                if parts.len() != 4 && parts.len() != 6 {
                    return Err(format!(
                        "abc_link: malformed FRAG at line {}: got {} fields",
                        idx + 1,
                        parts.len()
                    ));
                }
                let (base_abc, base_sym) = if parts.len() == 6 && !parts[4].is_empty() {
                    (Some(PathBuf::from(parts[4])), Some(PathBuf::from(parts[5])))
                } else {
                    (None, None)
                };
                fragments.push(LinkFragmentSpec {
                    mod_logical: parts[1].to_string(),
                    frag_abc: PathBuf::from(parts[2]),
                    frag_sym: PathBuf::from(parts[3]),
                    base_abc,
                    base_sym,
                });
            }
            other => {
                return Err(format!(
                    "abc_link: unknown manifest directive `{other}` at line {}",
                    idx + 1
                ));
            }
        }
    }
    if fragments.is_empty() {
        return Err("abc_link: manifest has no FRAG entries".to_string());
    }
    Ok(LinkManifest {
        entry_mod,
        entry_fn,
        fragments,
    })
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create_dir {}: {e}", parent.display()))?;
    }
    let hash_hex = blake3_hex(bytes);
    let tmp = path.with_extension(format!(
        "tmp.{}.{}",
        std::process::id(),
        &hash_hex[..12]
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {} -> {}: {e}", tmp.display(), path.display())
    })
}

/// Remap a single `MirType` tree from `src_types` into `dst` (interning
/// deduplicated types bottom-up, with cyclic-record fixpoint support).
fn remap_type_closure(
    src_types: &[MirType],
    needed_in: &[TypeIdx],
    dst: &mut MirModule,
) -> Result<Vec<TypeIdx>, String> {
    let mut ty_map: Vec<TypeIdx> = vec![u32::MAX; src_types.len()];
    let mut needed: Vec<TypeIdx> = needed_in.to_vec();

    loop {
        let mut progress = false;
        let mut scan = 0usize;
        while scan < needed.len() {
            let t = needed[scan];
            scan += 1;
            if (t as usize) >= src_types.len() {
                return Err(format!("abc_link: out-of-range type index {t}"));
            }
            if ty_map[t as usize] != u32::MAX {
                continue;
            }
            match &src_types[t as usize] {
                ty @ (MirType::Fn(sig) | MirType::Closure(sig)) => {
                    let mut pending = false;
                    for p in sig.params.iter().chain(std::iter::once(&sig.result)) {
                        if ty_map[*p as usize] == u32::MAX {
                            pending = true;
                            if !needed.contains(p) {
                                needed.push(*p);
                            }
                        }
                    }
                    if !pending {
                        let ns = FnSig {
                            params: sig.params.iter().map(|p| ty_map[*p as usize]).collect(),
                            result: ty_map[sig.result as usize],
                        };
                        let idx = dst.intern_type(match ty {
                            MirType::Fn(_) => MirType::Fn(ns),
                            _ => MirType::Closure(ns),
                        });
                        ty_map[t as usize] = idx;
                        progress = true;
                    }
                }
                MirType::Record(r) | MirType::RecordView(r) => {
                    let mut pending = false;
                    for fd in &r.fields {
                        if ty_map[fd.ty as usize] == u32::MAX {
                            pending = true;
                            if !needed.contains(&fd.ty) {
                                needed.push(fd.ty);
                            }
                        }
                    }
                    if !pending {
                        let mut nr = r.clone();
                        for fd in &mut nr.fields {
                            fd.ty = ty_map[fd.ty as usize];
                        }
                        let idx = dst.intern_type(match &src_types[t as usize] {
                            MirType::Record(_) => MirType::Record(nr),
                            _ => MirType::RecordView(nr),
                        });
                        ty_map[t as usize] = idx;
                        progress = true;
                    }
                }
                MirType::Object { elem } => {
                    if ty_map[*elem as usize] == u32::MAX {
                        if !needed.contains(elem) {
                            needed.push(*elem);
                        }
                    } else {
                        ty_map[t as usize] = dst.intern_type(MirType::Object {
                            elem: ty_map[*elem as usize],
                        });
                        progress = true;
                    }
                }
                MirType::List(l) | MirType::Place(l) => {
                    if ty_map[l.elem as usize] == u32::MAX {
                        if !needed.contains(&l.elem) {
                            needed.push(l.elem);
                        }
                    } else {
                        let idx = dst.intern_type(match &src_types[t as usize] {
                            MirType::List(_) => MirType::List(ListTypeRef {
                                elem: ty_map[l.elem as usize],
                            }),
                            _ => MirType::Place(ListTypeRef {
                                elem: ty_map[l.elem as usize],
                            }),
                        });
                        ty_map[t as usize] = idx;
                        progress = true;
                    }
                }
                MirType::Array(a) => {
                    if ty_map[a.elem as usize] == u32::MAX {
                        if !needed.contains(&a.elem) {
                            needed.push(a.elem);
                        }
                    } else {
                        ty_map[t as usize] = dst.intern_type(MirType::Array(ArrayTypeRef {
                            len: a.len,
                            elem: ty_map[a.elem as usize],
                        }));
                        progress = true;
                    }
                }
                MirType::Variant(v) => {
                    let mut pending = false;
                    for arm in &v.arms {
                        if let Some(pt) = arm.payload {
                            if ty_map[pt as usize] == u32::MAX {
                                pending = true;
                                if !needed.contains(&pt) {
                                    needed.push(pt);
                                }
                            }
                        }
                    }
                    if !pending {
                        let mut nv = v.clone();
                        for arm in &mut nv.arms {
                            if let Some(pt) = arm.payload {
                                arm.payload = Some(ty_map[pt as usize]);
                            }
                        }
                        ty_map[t as usize] = dst.intern_type(MirType::Variant(nv));
                        progress = true;
                    }
                }
                other => {
                    ty_map[t as usize] = dst.intern_type(other.clone());
                    progress = true;
                }
            }
        }
        if !progress {
            break;
        }
    }

    // Handle cyclic recursive record closures (Design 69 / PLAN-1190).
    let mut cyclic: Vec<u32> = needed
        .iter()
        .copied()
        .filter(|&t| ty_map[t as usize] == u32::MAX)
        .collect();
    cyclic.sort_unstable();
    cyclic.dedup();
    if !cyclic.is_empty() {
        let mut cursor = 0usize;
        while cursor < cyclic.len() {
            let t = cyclic[cursor];
            cursor += 1;
            let mut push_child = |c: u32| {
                if ty_map[c as usize] == u32::MAX && !cyclic.contains(&c) {
                    cyclic.push(c);
                }
            };
            match &src_types[t as usize] {
                MirType::Fn(s) | MirType::Closure(s) => {
                    for &p in &s.params {
                        push_child(p);
                    }
                    push_child(s.result);
                }
                MirType::Record(r) | MirType::RecordView(r) => {
                    for fd in &r.fields {
                        push_child(fd.ty);
                    }
                }
                MirType::Object { elem } => push_child(*elem),
                MirType::List(l) | MirType::Place(l) => push_child(l.elem),
                MirType::Array(a) => push_child(a.elem),
                MirType::Variant(v) => {
                    for arm in &v.arms {
                        if let Some(pt) = arm.payload {
                            push_child(pt);
                        }
                    }
                }
                _ => {}
            }
        }
        for &t in &cyclic {
            let idx = dst.types.len() as u32;
            dst.types.push(MirType::Unit);
            ty_map[t as usize] = idx;
        }
        for &t in &cyclic {
            let remapped = match &src_types[t as usize] {
                MirType::Fn(s) => MirType::Fn(FnSig {
                    params: s.params.iter().map(|&p| ty_map[p as usize]).collect(),
                    result: ty_map[s.result as usize],
                }),
                MirType::Closure(s) => MirType::Closure(FnSig {
                    params: s.params.iter().map(|&p| ty_map[p as usize]).collect(),
                    result: ty_map[s.result as usize],
                }),
                MirType::Record(r) => {
                    let mut nr = r.clone();
                    for fd in &mut nr.fields {
                        fd.ty = ty_map[fd.ty as usize];
                    }
                    MirType::Record(nr)
                }
                MirType::RecordView(r) => {
                    let mut nr = r.clone();
                    for fd in &mut nr.fields {
                        fd.ty = ty_map[fd.ty as usize];
                    }
                    MirType::RecordView(nr)
                }
                MirType::Object { elem } => MirType::Object {
                    elem: ty_map[*elem as usize],
                },
                MirType::List(l) => MirType::List(ListTypeRef {
                    elem: ty_map[l.elem as usize],
                }),
                MirType::Place(l) => MirType::Place(ListTypeRef {
                    elem: ty_map[l.elem as usize],
                }),
                MirType::Array(a) => MirType::Array(ArrayTypeRef {
                    len: a.len,
                    elem: ty_map[a.elem as usize],
                }),
                MirType::Variant(v) => {
                    let mut nv = v.clone();
                    for arm in &mut nv.arms {
                        if let Some(pt) = arm.payload {
                            arm.payload = Some(ty_map[pt as usize]);
                        }
                    }
                    MirType::Variant(nv)
                }
                other => other.clone(),
            };
            dst.types[ty_map[t as usize] as usize] = remapped;
        }
    }
    if needed.iter().any(|&t| ty_map[t as usize] == u32::MAX) {
        return Err("abc_link: unresolved type closure".to_string());
    }
    Ok(ty_map)
}

fn collect_func_needed_types(m: &MirModule, f: &MirFunction, needed: &mut Vec<TypeIdx>) {
    needed.push(f.sig);
    if let Some(env) = &f.env {
        needed.extend(env.iter().copied());
    }
    for s in &f.slots {
        needed.push(s.ty);
    }
    for b in &f.blocks {
        for instr in &b.instrs {
            match instr {
                MirInstr::Call { callee, .. } | MirInstr::CreateClosure { callee, .. } => {
                    match *callee {
                        CalleeRef::Func(t) => {
                            if let Some(tf) = m.funcs.get(t as usize) {
                                needed.push(tf.sig);
                                if let Some(env) = &tf.env {
                                    needed.extend(env.iter().copied());
                                }
                            }
                        }
                        CalleeRef::Import(ii) => {
                            if let Some(imp) = m.imports.get(ii as usize) {
                                needed.push(imp.sig);
                                if let Some(env) = &imp.env {
                                    needed.extend(env.iter().copied());
                                }
                            }
                        }
                    }
                }
                MirInstr::SchedSpawn { callee, .. } | MirInstr::SchedGo { callee, .. } => {
                    if let Some(tf) = m.funcs.get(*callee as usize) {
                        needed.push(tf.sig);
                    }
                }
                MirInstr::Aggregate { record_ty, .. } => needed.push(*record_ty),
                MirInstr::ListNew { list_ty, .. } => needed.push(*list_ty),
                MirInstr::ArrayNew { array_ty, .. } => needed.push(*array_ty),
                MirInstr::VariantPack { variant_ty, .. } => needed.push(*variant_ty),
                MirInstr::DynIs { ty, .. } | MirInstr::DynTake { ty, .. } => needed.push(*ty),
                MirInstr::ObjectGet { elem, .. } => needed.push(*elem),
                MirInstr::HostCall { host, .. }
                | MirInstr::PlatformCall { host, .. }
                | MirInstr::HttpCall { host, .. } => {
                    if let Some(hi) = m.host_imports.get(*host as usize) {
                        needed.push(hi.sig);
                    }
                }
                _ => {}
            }
        }
    }
}

fn profile_rank(profile: &str) -> u8 {
    match profile {
        "av.closures/1" => 6,
        "av.collections/1" => 4,
        "av.owned/1" => 3,
        "av.data/1" => 2,
        _ => 1,
    }
}

fn intern_host_import(dst: &mut MirModule, hi: MirHostImport) -> u32 {
    if let Some(pos) = dst.host_imports.iter().position(|e| {
        e.category == hi.category
            && e.symbol == hi.symbol
            && e.capability == hi.capability
            && e.sig == hi.sig
    }) {
        return pos as u32;
    }
    let idx = dst.host_imports.len() as u32;
    dst.host_imports.push(hi);
    idx
}

fn intern_global(dst: &mut MirModule, g: MirGlobal) -> u32 {
    if let Some(pos) = dst
        .globals
        .iter()
        .position(|e| e.name == g.name && e.ty == g.ty)
    {
        return pos as u32;
    }
    let idx = dst.globals.len() as u32;
    dst.globals.push(g);
    idx
}

/// Split one verified whole-program `AVAD` `.abc` (plus its `d<row>\t<mod>\t<fn>`
/// symbol map) into per-module standalone relocatable `.abc` fragments and `.sym`
/// files, returning `(mod_logical -> (abc_blake3, sym_blake3, fn_count))`.
pub fn split_abc_by_module(
    abc_bytes: &[u8],
    sym_text: &str,
    module_outputs: &[(String, PathBuf, PathBuf)],
) -> Result<BTreeMap<String, (String, String, usize)>, String> {
    let decoded = decode_abc(abc_bytes).map_err(|e| format!("split decode_abc: {e:?}"))?;
    let m = &decoded.module;

    // Map wire_name (e.g. "d42") -> (owner_mod, fn_name).
    let mut wire_to_logical: HashMap<String, (String, String)> = HashMap::new();
    for line in sym_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() < 3 {
            return Err(format!("split_abc_by_module: malformed sym line `{trimmed}`"));
        }
        wire_to_logical.insert(
            parts[0].to_string(),
            (parts[1].to_string(), parts[2].to_string()),
        );
    }

    // Group function indices by owner_mod.
    let mut by_mod: HashMap<String, Vec<usize>> = HashMap::new();
    for (fi, f) in m.funcs.iter().enumerate() {
        let (owner_mod, _) = wire_to_logical.get(&f.name).ok_or_else(|| {
            format!(
                "split_abc_by_module: function `{}` (idx {fi}) missing from sym map",
                f.name
            )
        })?;
        by_mod.entry(owner_mod.clone()).or_default().push(fi);
    }

    let mut results = BTreeMap::new();
    for (mod_logical, out_abc, out_sym) in module_outputs {
        let owned_indices = by_mod.get(mod_logical).cloned().unwrap_or_default();
        let mut frag = MirModule::new(m.owner.clone());
        frag.profile = m.profile.clone();
        frag.entry_kind = m.entry_kind;
        frag.capabilities = m.capabilities.clone();

        let mut needed: Vec<TypeIdx> = m.globals.iter().map(|g| g.ty).collect();
        for &fi in &owned_indices {
            collect_func_needed_types(m, &m.funcs[fi], &mut needed);
        }
        // Always include I32 & dummy entry sig in case the module has 0 functions.
        let dummy_i32 = frag.intern_type(MirType::I32);
        let ty_map = remap_type_closure(&m.types, &needed, &mut frag)?;
        frag.globals = m
            .globals
            .iter()
            .map(|g| {
                let mut ng = g.clone();
                ng.ty = ty_map[g.ty as usize];
                ng
            })
            .collect();

        // Map original FuncIdx -> local FuncIdx for owned functions in this module.
        let mut orig_to_local_fn: HashMap<u32, u32> = HashMap::new();
        for (local_i, &orig_i) in owned_indices.iter().enumerate() {
            orig_to_local_fn.insert(orig_i as u32, local_i as u32);
        }

        let mut sym_entries: Vec<SymEntry> = Vec::with_capacity(owned_indices.len());
        let mut c_map: HashMap<u32, u32> = HashMap::new();
        let mut host_map: HashMap<u32, u32> = HashMap::new();

        for (local_i, &orig_i) in owned_indices.iter().enumerate() {
            let orig_f = &m.funcs[orig_i];
            let (owner_mod, fn_name) = wire_to_logical.get(&orig_f.name).unwrap();
            let wire_name = format!("f{local_i}");
            let mut blocks: Vec<MirBlock> = orig_f.blocks.clone();
            for b in &mut blocks {
                for instr in &mut b.instrs {
                    match instr {
                        MirInstr::Const { value, .. } => {
                            let nv = *c_map.entry(*value).or_insert_with(|| {
                                frag.intern_const(m.consts[*value as usize].clone())
                            });
                            *value = nv;
                        }
                        MirInstr::Aggregate { record_ty, .. } => {
                            *record_ty = ty_map[*record_ty as usize];
                        }
                        MirInstr::ListNew { list_ty, .. } => {
                            *list_ty = ty_map[*list_ty as usize];
                        }
                        MirInstr::ArrayNew { array_ty, .. } => {
                            *array_ty = ty_map[*array_ty as usize];
                        }
                        MirInstr::VariantPack { variant_ty, .. } => {
                            *variant_ty = ty_map[*variant_ty as usize];
                        }
                        MirInstr::DynIs { ty, .. } | MirInstr::DynTake { ty, .. } => {
                            *ty = ty_map[*ty as usize];
                        }
                        MirInstr::ObjectGet { elem, .. } => {
                            *elem = ty_map[*elem as usize];
                        }
                        MirInstr::Call { callee, .. } | MirInstr::CreateClosure { callee, .. } => {
                            match *callee {
                                CalleeRef::Func(target) => {
                                    if let Some(&loc) = orig_to_local_fn.get(&target) {
                                        *callee = CalleeRef::Func(loc);
                                    } else {
                                        let tdef = &m.funcs[target as usize];
                                        let (t_mod, t_fn) = wire_to_logical
                                            .get(&tdef.name)
                                            .ok_or_else(|| {
                                                format!(
                                                    "split_abc: callee `{}` missing from sym map",
                                                    tdef.name
                                                )
                                            })?;
                                        let sym = format!("mod::{t_mod}::{t_fn}");
                                        let env = tdef.env.as_ref().map(|e| {
                                            e.iter().map(|t| ty_map[*t as usize]).collect()
                                        });
                                        let imp_idx = frag.intern_import(MirImport {
                                            symbol: sym,
                                            effect: Effect::Pure,
                                            sig: ty_map[tdef.sig as usize],
                                            env,
                                        });
                                        *callee = CalleeRef::Import(imp_idx);
                                    }
                                }
                                CalleeRef::Import(ii) => {
                                    let src_imp = &m.imports[ii as usize];
                                    let env = src_imp.env.as_ref().map(|e| {
                                        e.iter().map(|t| ty_map[*t as usize]).collect()
                                    });
                                    let imp_idx = frag.intern_import(MirImport {
                                        symbol: src_imp.symbol.clone(),
                                        effect: src_imp.effect,
                                        sig: ty_map[src_imp.sig as usize],
                                        env,
                                    });
                                    *callee = CalleeRef::Import(imp_idx);
                                }
                            }
                        }
                        MirInstr::SchedSpawn { callee, .. } | MirInstr::SchedGo { callee, .. } => {
                            if let Some(&local_idx) = orig_to_local_fn.get(callee) {
                                *callee = local_idx;
                            } else {
                                return Err(format!(
                                    "split_abc: cross-module SchedSpawn/SchedGo callee idx {} unsupported in fragment `{mod_logical}`",
                                    *callee
                                ));
                            }
                        }
                        MirInstr::HostCall { host, .. }
                        | MirInstr::PlatformCall { host, .. }
                        | MirInstr::HttpCall { host, .. } => {
                            let nh = *host_map.entry(*host).or_insert_with(|| {
                                let mut hi = m.host_imports[*host as usize].clone();
                                hi.sig = ty_map[hi.sig as usize];
                                intern_host_import(&mut frag, hi)
                            });
                            *host = nh;
                        }
                        _ => {}
                    }
                }
            }
            let slots: Vec<MirSlot> = orig_f
                .slots
                .iter()
                .map(|s| MirSlot {
                    ty: ty_map[s.ty as usize],
                    kind: s.kind,
                    name: s.name.clone(),
                })
                .collect();
            let env = orig_f
                .env
                .as_ref()
                .map(|e| e.iter().map(|t| ty_map[*t as usize]).collect());
            frag.funcs.push(MirFunction {
                owner: orig_f.owner.clone(),
                name: wire_name.clone(),
                sig: ty_map[orig_f.sig as usize],
                slots,
                blocks,
                entry: orig_f.entry,
                source_snapshot: orig_f.source_snapshot,
                spans: Vec::new(),
                env,
            });
            sym_entries.push(SymEntry {
                wire_name,
                owner_mod: owner_mod.clone(),
                fn_name: fn_name.clone(),
                owned: true,
            });
        }

        // If a module has 0 functions (e.g. type-only module), emit a single
        // non-owned dummy function so `encode_abc` stays well-formed.
        if frag.funcs.is_empty() {
            let fn_ty = frag.intern_type(MirType::Fn(FnSig {
                params: Vec::new(),
                result: dummy_i32,
            }));
            let c0 = frag.intern_const(ace_av_core::mir::MirConst::I32(0));
            frag.funcs.push(MirFunction {
                owner: m.owner.clone(),
                name: "dummy".to_string(),
                sig: fn_ty,
                slots: vec![MirSlot {
                    ty: dummy_i32,
                    kind: ace_av_core::mir::SlotKind::Temp,
                    name: None,
                }],
                blocks: vec![MirBlock {
                    instrs: vec![MirInstr::Const { dst: 0, value: c0 }],
                    term: ace_av_core::mir::Terminator::Return { value: 0 },
                }],
                entry: 0,
                source_snapshot: 0,
                spans: Vec::new(),
                env: None,
            });
            sym_entries.push(SymEntry {
                wire_name: "dummy".to_string(),
                owner_mod: mod_logical.clone(),
                fn_name: "__empty".to_string(),
                owned: false,
            });
        }
        frag.entry = 0;

        let frag_bytes = encode_abc(&frag)
            .map_err(|e| format!("split encode_abc({mod_logical}): {e:?}"))?
            .to_flat();
        let sym_str = format_sym_table(&sym_entries);
        atomic_write(out_abc, &frag_bytes)?;
        atomic_write(out_sym, sym_str.as_bytes())?;
        results.insert(
            mod_logical.clone(),
            (
                blake3_hex(&frag_bytes),
                blake3_hex(sym_str.as_bytes()),
                owned_indices.len(),
            ),
        );
    }

    Ok(results)
}

/// Loaded source function ready for final global linking.
struct OwnedFnSource {
    src_mod_idx: usize,
    src_func_idx: usize,
    owner_mod: String,
    fn_name: String,
    canonical_name: String,
}

/// Deterministically link all module fragments in `manifest` (applying any
/// intra-module function-level patch overlays) into one standard `AVAD` binary
/// at `out_abc`.
pub fn link_module_fragments(
    manifest: &LinkManifest,
    out_abc: &Path,
) -> Result<LinkSummary, String> {
    // 1. Decode every fragment (and optional base fragment for intra-module patches).
    struct LoadedFrag {
        module: MirModule,
        wire_to_logical: HashMap<String, (String, String, bool)>,
    }

    let mut loaded_sources: Vec<LoadedFrag> = Vec::new();
    let mut owned_fns: Vec<OwnedFnSource> = Vec::new();
    let mut best_profile = "av.core/1".to_string();
    let mut entry_kind = None;
    let mut owner_scope = OwnerScope {
        schema: "aace".to_string(),
        module: "app".to_string(),
    };
    let mut caps_set: BTreeSet<String> = BTreeSet::new();

    for spec in &manifest.fragments {
        let patch_bytes = fs::read(&spec.frag_abc)
            .map_err(|e| format!("read frag {}: {e}", spec.frag_abc.display()))?;
        let patch_sym_text = fs::read_to_string(&spec.frag_sym)
            .map_err(|e| format!("read sym {}: {e}", spec.frag_sym.display()))?;
        let patch_dec = decode_abc(&patch_bytes)
            .map_err(|e| format!("decode frag {}: {e:?}", spec.frag_abc.display()))?;
        let patch_syms = parse_sym_table(&patch_sym_text)?;
        let mut patch_map: HashMap<String, (String, String, bool)> = HashMap::new();
        for se in &patch_syms {
            patch_map.insert(
                se.wire_name.clone(),
                (se.owner_mod.clone(), se.fn_name.clone(), se.owned),
            );
        }

        if profile_rank(&patch_dec.module.profile) > profile_rank(&best_profile) {
            best_profile = patch_dec.module.profile.clone();
        }
        if entry_kind.is_none() && patch_dec.module.entry_kind.is_some() {
            entry_kind = patch_dec.module.entry_kind;
        }
        owner_scope = patch_dec.module.owner.clone();
        for c in &patch_dec.module.capabilities {
            caps_set.insert(c.clone());
        }

        let patch_src_idx = loaded_sources.len();
        let mut patch_owned_by_name: HashMap<(String, String), usize> = HashMap::new();
        for (fi, f) in patch_dec.module.funcs.iter().enumerate() {
            if let Some((om, fnm, true)) = patch_map.get(&f.name) {
                if om == &spec.mod_logical {
                    patch_owned_by_name.insert((om.clone(), fnm.clone()), fi);
                }
            }
        }
        loaded_sources.push(LoadedFrag {
            module: patch_dec.module,
            wire_to_logical: patch_map,
        });

        if let (Some(base_abc_path), Some(base_sym_path)) = (&spec.base_abc, &spec.base_sym) {
            // Intra-module function-level patch overlay: preserve base function order,
            // replacing ONLY the functions marked owned in `patch`.
            let base_bytes = fs::read(base_abc_path)
                .map_err(|e| format!("read base frag {}: {e}", base_abc_path.display()))?;
            let base_sym_text = fs::read_to_string(base_sym_path)
                .map_err(|e| format!("read base sym {}: {e}", base_sym_path.display()))?;
            let base_dec = decode_abc(&base_bytes)
                .map_err(|e| format!("decode base frag {}: {e:?}", base_abc_path.display()))?;
            let base_syms = parse_sym_table(&base_sym_text)?;
            let mut base_map: HashMap<String, (String, String, bool)> = HashMap::new();
            for se in &base_syms {
                base_map.insert(
                    se.wire_name.clone(),
                    (se.owner_mod.clone(), se.fn_name.clone(), se.owned),
                );
            }
            if profile_rank(&base_dec.module.profile) > profile_rank(&best_profile) {
                best_profile = base_dec.module.profile.clone();
            }
            for c in &base_dec.module.capabilities {
                caps_set.insert(c.clone());
            }
            let base_src_idx = loaded_sources.len();
            let base_funcs_len = base_dec.module.funcs.len();
            let mut base_func_names: Vec<String> = Vec::with_capacity(base_funcs_len);
            for f in &base_dec.module.funcs {
                base_func_names.push(f.name.clone());
            }
            loaded_sources.push(LoadedFrag {
                module: base_dec.module,
                wire_to_logical: base_map,
            });

            let mut seen_patched: BTreeSet<(String, String)> = BTreeSet::new();
            for (fi, wname) in base_func_names.iter().enumerate() {
                if let Some((om, fnm, true)) =
                    loaded_sources[base_src_idx].wire_to_logical.get(wname)
                {
                    if om == &spec.mod_logical {
                        let key = (om.clone(), fnm.clone());
                        if let Some(&p_fi) = patch_owned_by_name.get(&key) {
                            seen_patched.insert(key);
                            owned_fns.push(OwnedFnSource {
                                src_mod_idx: patch_src_idx,
                                src_func_idx: p_fi,
                                owner_mod: om.clone(),
                                fn_name: fnm.clone(),
                                canonical_name: canonical_symbol_name(om, fnm),
                            });
                        } else {
                            owned_fns.push(OwnedFnSource {
                                src_mod_idx: base_src_idx,
                                src_func_idx: fi,
                                owner_mod: om.clone(),
                                fn_name: fnm.clone(),
                                canonical_name: canonical_symbol_name(om, fnm),
                            });
                        }
                    }
                }
            }
            // Append any brand-new function added in the patch not in base.
            for (fi, f) in loaded_sources[patch_src_idx].module.funcs.iter().enumerate() {
                if let Some((om, fnm, true)) =
                    loaded_sources[patch_src_idx].wire_to_logical.get(&f.name)
                {
                    if om == &spec.mod_logical && !seen_patched.contains(&(om.clone(), fnm.clone()))
                    {
                        owned_fns.push(OwnedFnSource {
                            src_mod_idx: patch_src_idx,
                            src_func_idx: fi,
                            owner_mod: om.clone(),
                            fn_name: fnm.clone(),
                            canonical_name: canonical_symbol_name(om, fnm),
                        });
                    }
                }
            }
        } else {
            // Whole-module fragment: take every function owned by `spec.mod_logical`.
            for (fi, f) in loaded_sources[patch_src_idx].module.funcs.iter().enumerate() {
                if let Some((om, fnm, true)) =
                    loaded_sources[patch_src_idx].wire_to_logical.get(&f.name)
                {
                    if om == &spec.mod_logical {
                        owned_fns.push(OwnedFnSource {
                            src_mod_idx: patch_src_idx,
                            src_func_idx: fi,
                            owner_mod: om.clone(),
                            fn_name: fnm.clone(),
                            canonical_name: canonical_symbol_name(om, fnm),
                        });
                    }
                }
            }
        }
    }

    // 2. Build global `(owner_mod, fn_name) -> global_func_idx` table.
    let mut global_fn_by_logical: HashMap<(String, String), u32> = HashMap::new();
    for (gi, of) in owned_fns.iter().enumerate() {
        let key = (of.owner_mod.clone(), of.fn_name.clone());
        if global_fn_by_logical.insert(key.clone(), gi as u32).is_some() {
            return Err(format!(
                "abc_link: duplicate function definition `{}::{}`",
                key.0, key.1
            ));
        }
    }

    let raw_entry_idx = *global_fn_by_logical
        .get(&(manifest.entry_mod.clone(), manifest.entry_fn.clone()))
        .ok_or_else(|| {
            format!(
                "abc_link: entry function `{}::{}` not found in linked fragments",
                manifest.entry_mod, manifest.entry_fn
            )
        })?;

    // 2b. Prune unreachable functions from `(entry_mod, entry_fn)` matching
    // `core_hir.at:9102` reachability so dead helpers emitted by standalone
    // per-module compilations (e.g. uncalled `std.*` functions) do not pull in
    // pruned platform stubs. Any reachable unresolved call still fails closed.
    let mut reachable = vec![false; owned_fns.len()];
    let mut queue = std::collections::VecDeque::new();
    reachable[raw_entry_idx as usize] = true;
    queue.push_back(raw_entry_idx as usize);
    while let Some(cur) = queue.pop_front() {
        let of = &owned_fns[cur];
        let src = &loaded_sources[of.src_mod_idx];
        let f = &src.module.funcs[of.src_func_idx];
        for b in &f.blocks {
            for instr in &b.instrs {
                let target_logical: Option<(String, String)> = match instr {
                    MirInstr::Call { callee, .. } | MirInstr::CreateClosure { callee, .. } => {
                        match *callee {
                            CalleeRef::Func(t) => src
                                .module
                                .funcs
                                .get(t as usize)
                                .and_then(|tf| src.wire_to_logical.get(&tf.name))
                                .map(|(om, fnm, _)| (om.clone(), fnm.clone())),
                            CalleeRef::Import(ii) => src
                                .module
                                .imports
                                .get(ii as usize)
                                .and_then(|imp| {
                                    let rest = imp.symbol.strip_prefix("mod::")?;
                                    let (om, fnm) = rest.split_once("::")?;
                                    Some((om.to_string(), fnm.to_string()))
                                }),
                        }
                    }
                    MirInstr::SchedSpawn { callee, .. } | MirInstr::SchedGo { callee, .. } => src
                        .module
                        .funcs
                        .get(*callee as usize)
                        .and_then(|tf| src.wire_to_logical.get(&tf.name))
                        .map(|(om, fnm, _)| (om.clone(), fnm.clone())),
                    _ => None,
                };
                if let Some(tkey) = target_logical {
                    if let Some(&gi) = global_fn_by_logical.get(&tkey) {
                        let idx = gi as usize;
                        if !reachable[idx] {
                            reachable[idx] = true;
                            queue.push_back(idx);
                        }
                    }
                }
            }
        }
    }
    let mut kept_owned_fns = Vec::with_capacity(owned_fns.len());
    for (i, of) in owned_fns.into_iter().enumerate() {
        if reachable[i] {
            kept_owned_fns.push(of);
        }
    }
    let owned_fns = kept_owned_fns;
    let mut global_fn_by_logical: HashMap<(String, String), u32> = HashMap::new();
    for (gi, of) in owned_fns.iter().enumerate() {
        global_fn_by_logical.insert((of.owner_mod.clone(), of.fn_name.clone()), gi as u32);
    }
    let entry_idx = *global_fn_by_logical
        .get(&(manifest.entry_mod.clone(), manifest.entry_fn.clone()))
        .ok_or_else(|| "abc_link: entry lost after reachability pruning".to_string())?;

    // 3. Construct merged `MirModule`.
    let mut merged = MirModule::new(owner_scope);
    merged.profile = best_profile;
    merged.entry_kind = entry_kind;
    merged.capabilities = caps_set.into_iter().collect();
    merged.entry = entry_idx;

    // Pre-compute type remapping per loaded source module so types deduplicate cleanly.
    let mut src_ty_maps: Vec<Vec<TypeIdx>> = Vec::with_capacity(loaded_sources.len());
    let mut src_global_maps: Vec<Vec<u32>> = Vec::with_capacity(loaded_sources.len());
    for src in &loaded_sources {
        let all_t: Vec<TypeIdx> = (0..src.module.types.len() as u32).collect();
        let tmap = remap_type_closure(&src.module.types, &all_t, &mut merged)?;
        let mut gmap = Vec::with_capacity(src.module.globals.len());
        for g in &src.module.globals {
            let mut ng = g.clone();
            ng.ty = tmap[g.ty as usize];
            gmap.push(intern_global(&mut merged, ng));
        }
        src_ty_maps.push(tmap);
        src_global_maps.push(gmap);
    }

    // Helper to resolve a callee inside `src_idx` to a global `CalleeRef`.
    let resolve_callee = |src_idx: usize, callee: CalleeRef| -> Result<CalleeRef, String> {
        let src = &loaded_sources[src_idx];
        match callee {
            CalleeRef::Func(target) => {
                let tf = src.module.funcs.get(target as usize).ok_or_else(|| {
                    format!("abc_link: out-of-range CalleeRef::Func({target})")
                })?;
                let (om, fnm, _) = src.wire_to_logical.get(&tf.name).ok_or_else(|| {
                    format!("abc_link: callee wire name `{}` missing from .sym", tf.name)
                })?;
                let gidx = global_fn_by_logical
                    .get(&(om.clone(), fnm.clone()))
                    .ok_or_else(|| {
                        format!("abc_link: unresolved call target `{om}::{fnm}`")
                    })?;
                Ok(CalleeRef::Func(*gidx))
            }
            CalleeRef::Import(ii) => {
                let imp = src.module.imports.get(ii as usize).ok_or_else(|| {
                    format!("abc_link: out-of-range CalleeRef::Import({ii})")
                })?;
                if let Some(rest) = imp.symbol.strip_prefix("mod::") {
                    if let Some((om, fnm)) = rest.split_once("::") {
                        let gidx = global_fn_by_logical
                            .get(&(om.to_string(), fnm.to_string()))
                            .ok_or_else(|| {
                                format!("abc_link: unresolved symbolic import `{}`", imp.symbol)
                            })?;
                        return Ok(CalleeRef::Func(*gidx));
                    }
                }
                Err(format!(
                    "abc_link: unexpected non-module import `{}` during full link",
                    imp.symbol
                ))
            }
        }
    };

    // 4. Emit every owned function with globally remapped indices.
    for of in &owned_fns {
        let src = &loaded_sources[of.src_mod_idx];
        let tmap = &src_ty_maps[of.src_mod_idx];
        let gmap = &src_global_maps[of.src_mod_idx];
        let orig_f = &src.module.funcs[of.src_func_idx];

        let mut blocks = orig_f.blocks.clone();
        for b in &mut blocks {
            for instr in &mut b.instrs {
                match instr {
                    MirInstr::Const { value, .. } => {
                        let c = src.module.consts[*value as usize].clone();
                        *value = merged.intern_const(c);
                    }
                    MirInstr::Aggregate { record_ty, .. } => {
                        *record_ty = tmap[*record_ty as usize];
                    }
                    MirInstr::ListNew { list_ty, .. } => {
                        *list_ty = tmap[*list_ty as usize];
                    }
                    MirInstr::ArrayNew { array_ty, .. } => {
                        *array_ty = tmap[*array_ty as usize];
                    }
                    MirInstr::VariantPack { variant_ty, .. } => {
                        *variant_ty = tmap[*variant_ty as usize];
                    }
                    MirInstr::DynIs { ty, .. } | MirInstr::DynTake { ty, .. } => {
                        *ty = tmap[*ty as usize];
                    }
                    MirInstr::ObjectGet { elem, .. } => {
                        *elem = tmap[*elem as usize];
                    }
                    MirInstr::Call { callee, .. } | MirInstr::CreateClosure { callee, .. } => {
                        *callee = resolve_callee(of.src_mod_idx, callee.clone())?;
                    }
                    MirInstr::SchedSpawn { callee, .. } | MirInstr::SchedGo { callee, .. } => {
                        if let CalleeRef::Func(gidx) =
                            resolve_callee(of.src_mod_idx, CalleeRef::Func(*callee))?
                        {
                            *callee = gidx;
                        }
                    }
                    MirInstr::HostCall { host, .. }
                    | MirInstr::PlatformCall { host, .. }
                    | MirInstr::HttpCall { host, .. } => {
                        let mut hi = src.module.host_imports[*host as usize].clone();
                        hi.sig = tmap[hi.sig as usize];
                        *host = intern_host_import(&mut merged, hi);
                    }
                    MirInstr::GlobalGet { global, .. }
                    | MirInstr::GlobalTake { global, .. }
                    | MirInstr::GlobalSet { global, .. } => {
                        *global = gmap[*global as usize];
                    }
                    _ => {}
                }
            }
        }
        let slots: Vec<MirSlot> = orig_f
            .slots
            .iter()
            .map(|s| MirSlot {
                ty: tmap[s.ty as usize],
                kind: s.kind,
                name: s.name.clone(),
            })
            .collect();
        let env = orig_f
            .env
            .as_ref()
            .map(|e| e.iter().map(|t| tmap[*t as usize]).collect());
        merged.funcs.push(MirFunction {
            owner: orig_f.owner.clone(),
            name: of.canonical_name.clone(),
            sig: tmap[orig_f.sig as usize],
            slots,
            blocks,
            entry: orig_f.entry,
            source_snapshot: orig_f.source_snapshot,
            spans: Vec::new(),
            env,
        });
    }

    // 5. Encode and self-verify standard AVAD output (decode + MIR/ABC verifier).
    let final_bytes = encode_abc(&merged)
        .map_err(|e| format!("abc_link encode_abc: {e:?}"))?
        .to_flat();
    let mut decoded = decode_abc(&final_bytes)
        .map_err(|e| format!("abc_link post-encode decode_abc: {e:?}"))?;
    let mir_schema = decoded
        .module
        .owner
        .schema
        .replacen("auto.abc.", "auto.mir.", 1);
    let verify_owner = OwnerScope {
        schema: mir_schema,
        module: decoded.module.owner.module.clone(),
    };
    let is_foreign = decoded.module.capabilities.iter().any(|c| c.starts_with("foreign."));
    if is_foreign {
        decoded.module.owner = verify_owner.clone();
        for f in &mut decoded.module.funcs {
            f.owner = verify_owner.clone();
        }
        ace_av_core::verify_mir(&decoded.module)
            .map_err(|e| format!("abc_link post-encode verify_mir: {e:?}"))?;
    } else {
        ace_av_core::verify_abc(decoded, &verify_owner)
            .map_err(|e| format!("abc_link post-encode verify_abc: {e:?}"))?;
    }
    atomic_write(out_abc, &final_bytes)?;

    use sha2::{Digest, Sha256};
    let mut sh = Sha256::new();
    sh.update(&final_bytes);
    let sha_hex: String = sh
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    Ok(LinkSummary {
        module_count: manifest.fragments.len(),
        function_count: merged.funcs.len(),
        type_count: merged.types.len(),
        const_count: merged.consts.len(),
        abc_bytes: final_bytes.len(),
        abc_sha256: sha_hex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_av_core::mir::{BinOp, MirConst, SlotKind, Terminator};

    fn make_two_mod_program(b_const: i32) -> (Vec<u8>, String) {
        let mut m = MirModule::new_data(OwnerScope {
            schema: "aace".into(),
            module: "app".into(),
        });
        let ti32 = m.intern_type(MirType::I32);
        let sig_i32_to_i32 = m.intern_type(MirType::Fn(FnSig {
            params: vec![ti32],
            result: ti32,
        }));
        let sig_main = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti32,
        }));
        let c10 = m.intern_const(MirConst::I32(10));
        let cb = m.intern_const(MirConst::I32(b_const));

        // func 0: app.main::main() -> calls app.b::compute(10)
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "d0".into(),
            sig: sig_main,
            slots: vec![
                MirSlot {
                    ty: ti32,
                    kind: SlotKind::Temp,
                    name: None,
                },
                MirSlot {
                    ty: ti32,
                    kind: SlotKind::Temp,
                    name: None,
                },
            ],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 0, value: c10 },
                    MirInstr::Call {
                        dst: 1,
                        callee: CalleeRef::Func(1),
                        args: vec![0],
                    },
                ],
                term: Terminator::Return { value: 1 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        // func 1: app.b::compute(x) -> x + b_const
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "d1".into(),
            sig: sig_i32_to_i32,
            slots: vec![
                MirSlot {
                    ty: ti32,
                    kind: SlotKind::Param,
                    name: Some("x".into()),
                },
                MirSlot {
                    ty: ti32,
                    kind: SlotKind::Temp,
                    name: None,
                },
                MirSlot {
                    ty: ti32,
                    kind: SlotKind::Temp,
                    name: None,
                },
            ],
            blocks: vec![MirBlock {
                instrs: vec![
                    MirInstr::Const { dst: 1, value: cb },
                    MirInstr::Bin {
                        dst: 2,
                        op: BinOp::AddI32,
                        lhs: 0,
                        rhs: 1,
                    },
                ],
                term: Terminator::Return { value: 2 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        // func 2: app.b::helper_const() -> 7
        let c7 = m.intern_const(MirConst::I32(7));
        m.funcs.push(MirFunction {
            owner: m.owner.clone(),
            name: "d2".into(),
            sig: sig_main,
            slots: vec![MirSlot {
                ty: ti32,
                kind: SlotKind::Temp,
                name: None,
            }],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: c7 }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        m.entry = 0;
        let bytes = encode_abc(&m).unwrap().to_flat();
        let sym = "d0\tapp.main\tmain\t1\nd1\tapp.b\tcompute\t1\nd2\tapp.b\thelper_const\t1\n";
        (bytes, sym.to_string())
    }

    #[test]
    fn split_link_and_intra_module_patch_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let (abc_42, sym_42) = make_two_mod_program(42);
        let (abc_43, sym_43) = make_two_mod_program(43);

        let main_abc = dir.path().join("main.abc");
        let main_sym = dir.path().join("main.sym");
        let b42_abc = dir.path().join("b42.abc");
        let b42_sym = dir.path().join("b42.sym");
        let split_res = split_abc_by_module(
            &abc_42,
            &sym_42,
            &[
                ("app.main".into(), main_abc.clone(), main_sym.clone()),
                ("app.b".into(), b42_abc.clone(), b42_sym.clone()),
            ],
        )
        .unwrap();
        assert_eq!(split_res["app.main"].2, 1);
        assert_eq!(split_res["app.b"].2, 2);

        // Link 42 -> execute on AV -> expect 52
        let out_42 = dir.path().join("linked_42.abc");
        let manifest_42 = LinkManifest {
            entry_mod: "app.main".into(),
            entry_fn: "main".into(),
            fragments: vec![
                LinkFragmentSpec {
                    mod_logical: "app.main".into(),
                    frag_abc: main_abc.clone(),
                    frag_sym: main_sym.clone(),
                    base_abc: None,
                    base_sym: None,
                },
                LinkFragmentSpec {
                    mod_logical: "app.b".into(),
                    frag_abc: b42_abc.clone(),
                    frag_sym: b42_sym.clone(),
                    base_abc: None,
                    base_sym: None,
                },
            ],
        };
        let sum_42 = link_module_fragments(&manifest_42, &out_42).unwrap();
        // `helper_const` is unreachable from `app.main::main` so BFS reachability prunes 3 -> 2.
        assert_eq!(sum_42.function_count, 2);
        let dec_42 = decode_abc(&fs::read(&out_42).unwrap()).unwrap();
        let owner_42 = OwnerScope {
            schema: ace_av_core::contract::MIR_DATA_SCHEMA.into(),
            module: dec_42.module.owner.module.clone(),
        };
        let loaded_42 = ace_av_core::verify_abc(dec_42, &owner_42).unwrap();
        let (out_val, _) = ace_av_core::execute(
            &loaded_42,
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
        );
        assert!(
            matches!(out_val, ace_av_core::ExecOutcome::Success { value: ace_av_core::contract::Value::I32(52), .. }),
            "expected 52, got {out_val:?}"
        );

        // Build a single-function intra-module patch for `app.b::compute` only (42 -> 43)
        let b43_abc = dir.path().join("b43_patch.abc");
        let b43_sym = dir.path().join("b43_patch.sym");
        split_abc_by_module(&abc_43, &sym_43, &[("app.b".into(), b43_abc.clone(), b43_sym.clone())])
            .unwrap();
        // Mark `helper_const` as NOT owned in the patch so it is taken from `b42_abc`!
        let mut patch_syms = parse_sym_table(&fs::read_to_string(&b43_sym).unwrap()).unwrap();
        for se in &mut patch_syms {
            if se.fn_name == "helper_const" {
                se.owned = false;
            }
        }
        fs::write(&b43_sym, format_sym_table(&patch_syms)).unwrap();

        let out_43 = dir.path().join("linked_43.abc");
        let manifest_43 = LinkManifest {
            entry_mod: "app.main".into(),
            entry_fn: "main".into(),
            fragments: vec![
                LinkFragmentSpec {
                    mod_logical: "app.main".into(),
                    frag_abc: main_abc,
                    frag_sym: main_sym,
                    base_abc: None,
                    base_sym: None,
                },
                LinkFragmentSpec {
                    mod_logical: "app.b".into(),
                    frag_abc: b43_abc,
                    frag_sym: b43_sym,
                    base_abc: Some(b42_abc),
                    base_sym: Some(b42_sym),
                },
            ],
        };
        let sum_43 = link_module_fragments(&manifest_43, &out_43).unwrap();
        assert_eq!(sum_43.function_count, 2);
        let dec_43 = decode_abc(&fs::read(&out_43).unwrap()).unwrap();
        let owner_43 = OwnerScope {
            schema: ace_av_core::contract::MIR_DATA_SCHEMA.into(),
            module: dec_43.module.owner.module.clone(),
        };
        let loaded_43 = ace_av_core::verify_abc(dec_43, &owner_43).unwrap();
        let (out_val2, _) = ace_av_core::execute(
            &loaded_43,
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
        );
        assert!(
            matches!(out_val2, ace_av_core::ExecOutcome::Success { value: ace_av_core::contract::Value::I32(53), .. }),
            "expected 53, got {out_val2:?}"
        );
    }
}
