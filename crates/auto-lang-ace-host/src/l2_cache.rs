//! PLAN-1585: AACE L2 Pass 1 A-06 export interface cache (`.if1`) & Pass 2
//! `query.at`-aligned positive/negative dependency & fragment admission engine.
//!
//! Pure AACE host library (zero RACE / `ace-core` / `auto-lang` imports).
//! All framed identities (`identity_hex2`, `frontend_l1_page_key`,
//! `frontend_fact_key`, `pos_read_key`, `neg_read_key`, `reuse_decision`,
//! `frontend_reuse_bound`, `neighbour_decision`, `counter_report`) match
//! `aac/support/digest.at`, `aac/store/frontend_cache.at`, and
//! `aac/driver/query.at` byte-for-byte.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use auto_host_runtime::aace_cli::blake3_hash_bytes;

static ATOMIC_NONCE: AtomicU64 = AtomicU64::new(1);

// ---------------------------------------------------------------------------
// Framed BLAKE3-256 identity & `aac/driver/query.at` exact decision mirror
// ---------------------------------------------------------------------------

pub fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn blake3_hex(data: &[u8]) -> String {
    hex_bytes(&blake3_hash_bytes(data))
}

/// Matches `aac/support/digest.at::identity_hex2` byte-for-byte:
/// `blake3("blake3-1.5" || 0 || family || 0 || u64le(|p0|) || p0 || u64le(|p1|) || p1)`.
pub fn identity_hex2(family: &str, p0: &str, p1: &str) -> String {
    let mut buf = Vec::with_capacity(12 + family.len() + 16 + p0.len() + p1.len());
    buf.extend_from_slice(b"blake3-1.5");
    buf.push(0);
    buf.extend_from_slice(family.as_bytes());
    buf.push(0);
    buf.extend_from_slice(&(p0.len() as u64).to_le_bytes());
    buf.extend_from_slice(p0.as_bytes());
    buf.extend_from_slice(&(p1.len() as u64).to_le_bytes());
    buf.extend_from_slice(p1.as_bytes());
    blake3_hex(&buf)
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Matches `aac/store/frontend_cache.at::frontend_l1_page_key` byte-for-byte.
pub fn frontend_l1_page_key(
    frontend_id: &str,
    profile: &str,
    sys_target: i32,
    meta_mode: i32,
    build_key: &str,
    input_digest: &str,
) -> String {
    if frontend_id.is_empty()
        || profile.is_empty()
        || build_key.is_empty()
        || !is_hex64(input_digest)
    {
        return String::new();
    }
    let env_axis = identity_hex2(
        "ac1584/l1-env/v1",
        frontend_id,
        &format!("{profile}|{sys_target}|{meta_mode}"),
    );
    let in_axis = identity_hex2("ac1584/l1-in/v1", build_key, input_digest);
    identity_hex2("ac1584/l1-parse-page/v1", &env_axis, &in_axis)
}

/// Matches `aac/driver/query.at::fact_key` byte-for-byte.
pub fn fact_key(
    query_kind: &str,
    logical: &str,
    sig_axis: &str,
    body_axis: &str,
    caps: &str,
) -> String {
    let k = identity_hex2(
        "ac1052/query/v1",
        &identity_hex2("ac1052/q-kind/v1", query_kind, logical),
        &identity_hex2("ac1052/axes/v1", sig_axis, body_axis),
    );
    format!("{k}{caps}")
}

/// Matches `aac/driver/query.at::frontend_fact_key` byte-for-byte.
pub fn frontend_fact_key(
    query_kind: &str,
    logical: &str,
    sig_axis: &str,
    body_axis: &str,
    caps: &str,
    frontend_id: &str,
) -> String {
    if query_kind.is_empty()
        || logical.is_empty()
        || sig_axis.is_empty()
        || body_axis.is_empty()
        || caps.is_empty()
        || frontend_id.is_empty()
    {
        return String::new();
    }
    let base = fact_key(query_kind, logical, sig_axis, body_axis, caps);
    identity_hex2("ac1426/query-frontend/v1", &base, frontend_id)
}

/// Matches `aac/driver/query.at::pos_read_key` byte-for-byte.
pub fn pos_read_key(names: &[String], versions: &[String]) -> String {
    let mut acc = String::new();
    for (nm, vs) in names.iter().zip(versions.iter()) {
        acc.push_str(&identity_hex2("ac1052/pos-read/v1", nm, vs));
    }
    identity_hex2("ac1052/pos-set/v1", &acc, "")
}

/// Matches `aac/driver/query.at::neg_read_key` byte-for-byte.
pub fn neg_read_key(domain: &str, name: &str) -> String {
    identity_hex2("ac1052/neg-read/v1", domain, name)
}

/// Matches `aac/driver/query.at::reuse_decision`.
pub fn reuse_decision(
    key_same: i32,
    deps_same: i32,
    negatives_same: i32,
    candidates_same: i32,
) -> i32 {
    if key_same == 0 {
        return 1;
    }
    if deps_same == 0 {
        return 2;
    }
    if negatives_same == 0 {
        return 3;
    }
    if candidates_same == 0 {
        return 4;
    }
    0
}

/// Matches `aac/driver/query.at::frontend_reuse_decision`.
pub fn frontend_reuse_decision(
    key_same: i32,
    deps_same: i32,
    negatives_same: i32,
    candidates_same: i32,
    frontend_same: i32,
    cancelled: i32,
) -> i32 {
    if cancelled != 0 {
        return 6;
    }
    if frontend_same == 0 {
        return 5;
    }
    reuse_decision(key_same, deps_same, negatives_same, candidates_same)
}

/// Matches `aac/driver/query.at::frontend_reuse_bound`.
pub fn frontend_reuse_bound(
    stored_key: &str,
    current_key: &str,
    deps_same: i32,
    negatives_same: i32,
    candidates_same: i32,
    cancelled: i32,
) -> i32 {
    let mut key_same = 0;
    let mut frontend_same = 0;
    if !stored_key.is_empty() && !current_key.is_empty() {
        frontend_same = 1;
        if stored_key == current_key {
            key_same = 1;
        }
    }
    frontend_reuse_decision(
        key_same,
        deps_same,
        negatives_same,
        candidates_same,
        frontend_same,
        cancelled,
    )
}

/// Matches `aac/driver/query.at::neighbour_decision`.
pub fn neighbour_decision(sig_same: i32, body_same: i32, negative_flipped: i32) -> i32 {
    if sig_same == 0 || negative_flipped == 1 {
        return 2;
    }
    if body_same == 0 {
        return 1;
    }
    0
}

/// Matches `aac/driver/query.at::counter_report`.
pub fn counter_report(solver_runs: u64, body_hits: u64, body_misses: u64, rejections: u64) -> String {
    format!("{solver_runs},{body_hits},{body_misses},{rejections}")
}

// ---------------------------------------------------------------------------
// Normalization & stub synthesis (Design 40 A-06)
// ---------------------------------------------------------------------------

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn normalize_code_slice(bytes: &[u8]) -> String {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let n = bytes.len();
    let mut prev_space = true;
    let mut quote: u8 = 0;
    let mut esc = false;
    while i < n {
        let b = bytes[i];
        if quote != 0 {
            out.push(b);
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == quote {
                quote = 0;
            }
            prev_space = false;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            if !prev_space {
                out.push(b' ');
                prev_space = true;
            }
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < n {
                i += 2;
            }
            if !prev_space {
                out.push(b' ');
                prev_space = true;
            }
            continue;
        }
        if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
            if !prev_space {
                out.push(b' ');
                prev_space = true;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = b;
            esc = false;
        }
        out.push(b);
        prev_space = false;
        i += 1;
    }
    while out.last() == Some(&b' ') {
        out.pop();
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn find_matching_rparen(sig: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (i, b) in sig.bytes().enumerate() {
        if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn extract_param_call_args(sig: &str) -> String {
    let Some(lp) = sig.find('(') else {
        return String::new();
    };
    let Some(rp) = find_matching_rparen(sig) else {
        return String::new();
    };
    if rp <= lp + 1 {
        return String::new();
    }
    let inner = sig[lp + 1..rp].trim();
    if inner.is_empty() {
        return String::new();
    }
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut s0 = 0usize;
    let bytes = inner.as_bytes();
    for i in 0..=bytes.len() {
        let cut = if i == bytes.len() {
            true
        } else {
            let c = bytes[i];
            if matches!(c, b'<' | b'(' | b'[') {
                depth += 1;
            } else if matches!(c, b'>' | b')' | b']') {
                depth -= 1;
            }
            c == b',' && depth == 0
        };
        if cut {
            let seg = inner[s0..i].trim();
            let seg = seg.strip_prefix("mut ").unwrap_or(seg).trim_start();
            let end = seg
                .bytes()
                .take_while(|&c| is_ident_byte(c))
                .count();
            if end > 0 {
                out.push(&seg[..end]);
            }
            s0 = i + 1;
        }
    }
    out.join(", ")
}

/// Synthesize a minimal type-valid stub body for any Auto return type.
pub fn l2_stub_body(fn_name: &str, sig: &str) -> String {
    let Some(rp) = find_matching_rparen(sig) else {
        return "{ return 0 }".to_string();
    };
    let ret = sig[rp + 1..].trim();
    match ret {
        "" | "Unit" => "{ }".to_string(),
        "int" | "i32" => "{ return 0 }".to_string(),
        "i64" => "{ return 0i64 }".to_string(),
        "u64" => "{ return 0u64 }".to_string(),
        "u32" | "uint" => "{ return 0u32 }".to_string(),
        "i8" => "{ return 0i8 }".to_string(),
        "u8" | "byte" => "{ return 0u8 }".to_string(),
        "bool" => "{ return false }".to_string(),
        "Str" | "str" => "{ return \"\" }".to_string(),
        "char" => "{ return 'a' }".to_string(),
        "f32" => "{ return 0.0f32 }".to_string(),
        "f64" | "double" | "float" => "{ return 0.0 }".to_string(),
        r if r.starts_with("List<") => format!("{{ return {r}.new() }}"),
        r if r.starts_with('?') => "{ return None }".to_string(),
        _ => format!("{{ return {fn_name}({}) }}", extract_param_call_args(sig)),
    }
}

// ---------------------------------------------------------------------------
// Pass 1: A-06 Export Interface Model, Extractor & `.if1` Persistent Cache
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct UseEntry {
    pub target_mod: String,
    pub exported_sym: String,
    pub local_alias: String,
    pub raw_line: String,
}

#[derive(Debug, Clone)]
pub struct FnEntry {
    pub is_pub: bool,
    pub name: String,
    pub sig_hash: String,
    pub body_hash: String,
    pub body_start: usize,
    pub body_end: usize,
    pub norm_sig: String,
}

fn escape_tsv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape_tsv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct TypeEntry {
    pub is_pub: bool,
    pub name: String,
    pub decl_hash: String,
    pub decl_raw: String,
}

#[derive(Debug, Clone)]
pub struct ModuleIface {
    pub iface_key: String,
    pub src_blake3: String,
    pub mod_logical: String,
    pub sig_axis: String,
    pub type_sig_axis: String,
    pub body_axis: String,
    pub all_names_fp: String,
    pub fn_count: usize,
    pub uses: Vec<UseEntry>,
    pub fns: Vec<FnEntry>,
    pub types: Vec<TypeEntry>,
    pub stub_source: String,
    pub syntax_uncertain: bool,
    pub serialized: String,
}

impl ModuleIface {
    pub fn exported_sig(&self, sym: &str) -> Option<String> {
        for f in &self.fns {
            if f.is_pub && f.name == sym {
                return Some(format!("pub_fn:{}", f.sig_hash));
            }
        }
        for t in &self.types {
            if t.is_pub && t.name == sym {
                return Some(format!("pub_ty:{}", t.decl_hash));
            }
        }
        None
    }
}

fn skip_ws_and_comments(bytes: &[u8], mut i: usize) -> usize {
    let n = bytes.len();
    while i < n {
        if matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        } else if bytes[i] == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < n {
                i += 2;
            }
        } else {
            break;
        }
    }
    i
}

fn read_word(bytes: &[u8], i: usize) -> (&str, usize) {
    let mut j = i;
    while j < bytes.len() && is_ident_byte(bytes[j]) {
        j += 1;
    }
    (std::str::from_utf8(&bytes[i..j]).unwrap_or(""), j)
}

/// Skip balanced `{ ... }` starting at `bytes[open_pos] == b'{'`.
/// Returns `Some(end_exclusive)` or `None` if unbalanced.
fn skip_balanced_braces(bytes: &[u8], open_pos: usize) -> Option<usize> {
    if bytes.get(open_pos) != Some(&b'{') {
        return None;
    }
    let mut i = open_pos + 1;
    let n = bytes.len();
    let mut depth = 1i32;
    let mut quote: u8 = 0;
    let mut esc = false;
    while i < n && depth > 0 {
        let b = bytes[i];
        if quote != 0 {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == quote {
                quote = 0;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < n {
                i += 2;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = b;
            esc = false;
            i += 1;
            continue;
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
        }
        i += 1;
    }
    if depth == 0 {
        Some(i)
    } else {
        None
    }
}

/// Find the `{` opening a function/type body, skipping comments, strings,
/// and balanced `(...)` / `<...>` / `[...]`.
fn find_body_lbrace(bytes: &[u8], mut i: usize) -> Option<usize> {
    let n = bytes.len();
    let mut paren = 0i32;
    let mut quote: u8 = 0;
    let mut esc = false;
    while i < n {
        let b = bytes[i];
        if quote != 0 {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == quote {
                quote = 0;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < n {
                i += 2;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = b;
            esc = false;
            i += 1;
            continue;
        }
        if b == b'(' {
            paren += 1;
        } else if b == b')' {
            paren -= 1;
        } else if b == b'{' && paren <= 0 {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_line_end(bytes: &[u8], mut i: usize) -> usize {
    let n = bytes.len();
    let mut quote: u8 = 0;
    let mut esc = false;
    while i < n {
        let b = bytes[i];
        if quote != 0 {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == quote {
                quote = 0;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = b;
            esc = false;
            i += 1;
            continue;
        }
        if b == b'\n' {
            return i + 1;
        }
        i += 1;
    }
    n
}

fn parse_use_stmt(
    stmt: &str,
    package: &str,
    mod_logical: &str,
    uses: &mut Vec<UseEntry>,
    type_uses: &mut Vec<String>,
) {
    let rest = stmt.trim().strip_prefix("use ").unwrap_or("").trim();
    let rest = rest.split("//").next().unwrap_or("").trim();
    if rest.is_empty() {
        return;
    }
    let default_pkg = mod_logical.split('.').next().unwrap_or(package);

    // Handle `use pkg.mod.{a, b as c}` as well as `use pkg.mod.sym [as alias]`.
    if let (Some(lb), Some(rb)) = (rest.find('{'), rest.find('}')) {
        let prefix = rest[..lb].trim().trim_end_matches('.');
        let pparts: Vec<&str> = prefix.split('.').filter(|s| !s.is_empty()).collect();
        let tmod = if pparts.len() == 2 {
            format!("{}.{}", pparts[0], pparts[1])
        } else if pparts.len() == 1 {
            format!("{default_pkg}.{}", pparts[0])
        } else {
            return;
        };
        for item in rest[lb + 1..rb].split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let (esym, lalias) = if let Some((a, b)) = item.split_once(" as ") {
                (a.trim(), b.trim())
            } else {
                (item, item)
            };
            let raw_line = if lalias != esym {
                format!("use {tmod}.{esym} as {lalias}")
            } else {
                format!("use {tmod}.{esym}")
            };
            if esym.bytes().next().is_some_and(|c| c.is_ascii_uppercase()) {
                type_uses.push(raw_line.clone());
            }
            uses.push(UseEntry {
                target_mod: tmod.clone(),
                exported_sym: esym.to_string(),
                local_alias: lalias.to_string(),
                raw_line,
            });
        }
        return;
    }

    let (path_s, alias_opt) = if let Some((a, b)) = rest.split_once(" as ") {
        (a.trim(), Some(b.trim()))
    } else {
        (rest, None)
    };
    let segs: Vec<&str> = path_s.split('.').filter(|s| !s.is_empty()).collect();
    if segs.len() < 2 || segs.len() > 3 {
        return;
    }
    let (tpkg, mtok, esym) = if segs.len() == 3 {
        (segs[0], segs[1], segs[2])
    } else {
        (default_pkg, segs[0], segs[1])
    };
    let tmod = format!("{tpkg}.{mtok}");
    let lalias = alias_opt.unwrap_or(esym);
    let raw_line = if lalias != esym {
        format!("use {tmod}.{esym} as {lalias}")
    } else {
        format!("use {tmod}.{esym}")
    };
    if esym.bytes().next().is_some_and(|c| c.is_ascii_uppercase()) {
        type_uses.push(raw_line.clone());
    }
    uses.push(UseEntry {
        target_mod: tmod,
        exported_sym: esym.to_string(),
        local_alias: lalias.to_string(),
        raw_line,
    });
}

/// Extract one module's canonical A-06 export interface directly from source bytes.
pub fn extract_module_iface(
    src_bytes: &[u8],
    package: &str,
    mod_logical: &str,
    iface_key: &str,
    src_blake3: &str,
    active_sys_target: &str,
) -> ModuleIface {
    let mut uses = Vec::new();
    let mut type_uses = Vec::new();
    let mut fns = Vec::new();
    let mut types = Vec::new();
    let mut pub_sig_acc = String::new();
    let mut type_sig_acc = String::new();
    let mut body_acc = String::new();
    let mut names_acc = String::new();
    let mut stub_body = String::new();
    let mut syntax_uncertain = false;

    let n = src_bytes.len();
    let mut i = 0usize;
    while i < n {
        i = skip_ws_and_comments(src_bytes, i);
        if i >= n {
            break;
        }
        // Skip top-level attributes like `#[...]` (preserve start for decls)
        let item_start = i;
        while i < n && src_bytes[i] == b'#' && src_bytes.get(i + 1) == Some(&b'[') {
            i += 2;
            let mut d = 1i32;
            while i < n && d > 0 {
                if src_bytes[i] == b'[' {
                    d += 1;
                } else if src_bytes[i] == b']' {
                    d -= 1;
                }
                i += 1;
            }
            i = skip_ws_and_comments(src_bytes, i);
        }
        if i >= n {
            break;
        }
        // Handle `#in sys is current { Linux -> { use ... } Windows -> { ... } }`.
        if src_bytes[i] == b'#' {
            if let Some(lb) = find_body_lbrace(src_bytes, i + 1) {
                if let Some(eb) = skip_balanced_braces(src_bytes, lb) {
                    let mut bi = lb + 1;
                    while bi < eb - 1 {
                        bi = skip_ws_and_comments(src_bytes, bi);
                        if bi >= eb - 1 {
                            break;
                        }
                        let (arm_name, after_arm) = read_word(src_bytes, bi);
                        if arm_name.is_empty() {
                            bi = find_line_end(src_bytes, bi);
                            continue;
                        }
                        if let Some(arm_lb) = find_body_lbrace(src_bytes, after_arm) {
                            if arm_lb < eb {
                                if let Some(arm_eb) = skip_balanced_braces(src_bytes, arm_lb) {
                                    if arm_name == active_sys_target {
                                        let arm_str = String::from_utf8_lossy(
                                            &src_bytes[arm_lb + 1..arm_eb - 1],
                                        );
                                        for ln in arm_str.lines() {
                                            if ln.trim().starts_with("use ") {
                                                parse_use_stmt(
                                                    ln,
                                                    package,
                                                    mod_logical,
                                                    &mut uses,
                                                    &mut type_uses,
                                                );
                                            }
                                        }
                                    }
                                    bi = arm_eb;
                                    continue;
                                }
                            }
                        }
                        bi = find_line_end(src_bytes, bi);
                    }
                    i = eb;
                    continue;
                }
            }
            syntax_uncertain = true;
            i = find_line_end(src_bytes, i);
            continue;
        }
        let (w1, after_w1) = read_word(src_bytes, i);
        if w1.is_empty() {
            // Unexpected top-level punctuation -> advance line and mark uncertain
            syntax_uncertain = true;
            i = find_line_end(src_bytes, i);
            continue;
        }
        let (is_pub, kw, kw_end) = if w1 == "pub" {
            let p2 = skip_ws_and_comments(src_bytes, after_w1);
            let (w2, after_w2) = read_word(src_bytes, p2);
            (true, w2, after_w2)
        } else {
            (false, w1, after_w1)
        };

        if !is_pub && kw == "use" {
            let line_end = find_line_end(src_bytes, i);
            let stmt = String::from_utf8_lossy(&src_bytes[i..line_end]);
            parse_use_stmt(&stmt, package, mod_logical, &mut uses, &mut type_uses);
            i = line_end;
            continue;
        }

        if kw == "fn" {
            let name_pos = skip_ws_and_comments(src_bytes, kw_end);
            let (fn_name, _) = read_word(src_bytes, name_pos);
            if fn_name.is_empty() {
                syntax_uncertain = true;
                i = find_line_end(src_bytes, kw_end);
                continue;
            }
            let Some(bs) = find_body_lbrace(src_bytes, name_pos) else {
                syntax_uncertain = true;
                break;
            };
            let Some(be) = skip_balanced_braces(src_bytes, bs) else {
                syntax_uncertain = true;
                break;
            };
            let vis = if is_pub { "1" } else { "0" };
            let norm_sig = normalize_code_slice(&src_bytes[name_pos..bs]);
            let sig_hash = blake3_hex(format!("fn|{vis}|{norm_sig}").as_bytes());
            let norm_body = normalize_code_slice(&src_bytes[bs..be]);
            let body_hash = blake3_hex(norm_body.as_bytes());
            // Capture fully-qualified cross-module calls (`pkg.mod.sym`, e.g. `std.io.read_line`)
            // inside function bodies so both `pos_read_key` and stub dependency closure are sound.
            {
                let bbytes = norm_body.as_bytes();
                let mut bi = 0usize;
                let mut bq: u8 = 0;
                let mut besc = false;
                while bi < bbytes.len() {
                    let c = bbytes[bi];
                    if bq != 0 {
                        if besc {
                            besc = false;
                        } else if c == b'\\' {
                            besc = true;
                        } else if c == bq {
                            bq = 0;
                        }
                        bi += 1;
                        continue;
                    }
                    if c == b'"' || c == b'\'' {
                        bq = c;
                        besc = false;
                        bi += 1;
                        continue;
                    }
                    if c.is_ascii_alphabetic() || c == b'_' {
                        let (w1, p1) = read_word(bbytes, bi);
                        if (w1 == "std" || w1 == package) && bbytes.get(p1) == Some(&b'.') {
                            let (w2, p2) = read_word(bbytes, p1 + 1);
                            if !w2.is_empty() && bbytes.get(p2) == Some(&b'.') {
                                let (w3, p3) = read_word(bbytes, p2 + 1);
                                if !w3.is_empty() {
                                    let tmod = format!("{w1}.{w2}");
                                    if tmod != mod_logical
                                        && !uses.iter().any(|u| {
                                            u.target_mod == tmod && u.exported_sym == w3
                                        })
                                    {
                                        uses.push(UseEntry {
                                            target_mod: tmod.clone(),
                                            exported_sym: w3.to_string(),
                                            local_alias: w3.to_string(),
                                            raw_line: format!("use {tmod}.{w3}"),
                                        });
                                    }
                                    bi = p3;
                                    continue;
                                }
                            }
                        }
                        bi = p1;
                        continue;
                    }
                    bi += 1;
                }
            }
            names_acc.push_str(&format!("fn:{vis}:{fn_name}\n"));
            body_acc.push_str(&format!("{fn_name}:{sig_hash}={body_hash}\n"));
            if is_pub {
                pub_sig_acc.push_str(&format!("pub_fn:{fn_name}:{sig_hash}\n"));
                stub_body.push_str(&format!(
                    "pub fn {norm_sig} {}\n",
                    l2_stub_body(fn_name, &norm_sig)
                ));
            }
            fns.push(FnEntry {
                is_pub,
                name: fn_name.to_string(),
                sig_hash,
                body_hash,
                body_start: bs,
                body_end: be,
                norm_sig,
            });
            i = be;
            continue;
        }

        if matches!(kw, "type" | "enum" | "spec" | "ext" | "const" | "var" | "let") {
            let name_pos = skip_ws_and_comments(src_bytes, kw_end);
            let (dname, _) = read_word(src_bytes, name_pos);
            let end_pos = if matches!(kw, "type" | "enum" | "spec" | "ext") {
                if let Some(lb) = find_body_lbrace(src_bytes, name_pos) {
                    if let Some(eb) = skip_balanced_braces(src_bytes, lb) {
                        eb
                    } else {
                        syntax_uncertain = true;
                        break;
                    }
                } else {
                    find_line_end(src_bytes, name_pos)
                }
            } else {
                find_line_end(src_bytes, name_pos)
            };
            let vis = if is_pub { "1" } else { "0" };
            let decl_raw = String::from_utf8_lossy(&src_bytes[item_start..end_pos]).into_owned();
            let decl_norm = normalize_code_slice(&src_bytes[item_start..end_pos]);
            let dhash = blake3_hex(format!("decl|{kw}|{vis}|{decl_norm}").as_bytes());
            names_acc.push_str(&format!("ty:{vis}:{dname}\n"));
            type_sig_acc.push_str(&format!("{kw}:{vis}:{dname}:{dhash}\n"));
            if is_pub {
                pub_sig_acc.push_str(&format!("pub_ty:{dname}:{dhash}\n"));
                stub_body.push_str(&format!("{decl_raw}\n"));
            }
            types.push(TypeEntry {
                is_pub,
                name: dname.to_string(),
                decl_hash: dhash,
                decl_raw,
            });
            i = end_pos;
            continue;
        }

        // Other top-level statement (e.g. module script): consume to EOL.
        syntax_uncertain = true;
        i = find_line_end(src_bytes, i);
    }

    let sig_axis = blake3_hex(format!("ac1585/sig-axis/v1|{mod_logical}|{pub_sig_acc}").as_bytes());
    let type_sig_axis =
        blake3_hex(format!("ac1585/type-sig/v1|{mod_logical}|{type_sig_acc}").as_bytes());
    let mut uses_acc = String::new();
    for u in &uses {
        uses_acc.push_str(&format!(
            "{}:{}:{}\n",
            u.target_mod, u.exported_sym, u.local_alias
        ));
    }
    // Bind private & public function signatures/bodies, all module-local
    // type/enum/spec/ext/const/var declarations (`type_sig_axis`), and all
    // `use ... as <alias>` bindings into `body_axis` so no internal edit can
    // produce a stale hit, while `sig_axis` remains strictly exported-only.
    let body_axis = blake3_hex(
        format!("ac1585/body-axis/v2|{mod_logical}|{type_sig_axis}|{uses_acc}|{body_acc}")
            .as_bytes(),
    );
    let all_names_fp =
        blake3_hex(format!("ac1585/names-fp/v1|{mod_logical}|{names_acc}").as_bytes());

    let mut stub_source = String::new();
    for tu in &type_uses {
        stub_source.push_str(tu);
        stub_source.push('\n');
    }
    stub_source.push_str(&stub_body);

    let mut payload = format!(
        "IFACE_KEY {iface_key}\nSRC_BLAKE3 {src_blake3}\nMOD {mod_logical}\nSIG_AXIS {sig_axis}\nTYPE_SIG_AXIS {type_sig_axis}\nBODY_AXIS {body_axis}\nALL_NAMES_FP {all_names_fp}\nFN_COUNT {}\n",
        fns.len()
    );
    for u in &uses {
        payload.push_str(&format!(
            "USE {}\t{}\t{}\t{}\n",
            u.target_mod, u.exported_sym, u.local_alias, u.raw_line
        ));
    }
    for f in &fns {
        let vis = if f.is_pub { 1 } else { 0 };
        payload.push_str(&format!(
            "FN {vis}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            f.name, f.sig_hash, f.body_hash, f.body_start, f.body_end, f.norm_sig
        ));
    }
    for t in &types {
        let vis = if t.is_pub { 1 } else { 0 };
        payload.push_str(&format!(
            "TYPE {vis}\t{}\t{}\t{}\n",
            t.name,
            t.decl_hash,
            escape_tsv_field(&t.decl_raw)
        ));
    }
    payload.push_str("STUB_BEGIN\n");
    payload.push_str(&stub_source);
    payload.push_str("STUB_END\n");
    let chk = blake3_hex(format!("ac1585/if1/v1|{payload}").as_bytes());
    let serialized = format!("AC1585I1\nCHECKSUM {chk}\n{payload}");

    ModuleIface {
        iface_key: iface_key.to_string(),
        src_blake3: src_blake3.to_string(),
        mod_logical: mod_logical.to_string(),
        sig_axis,
        type_sig_axis,
        body_axis,
        all_names_fp,
        fn_count: fns.len(),
        uses,
        fns,
        types,
        stub_source,
        syntax_uncertain,
        serialized,
    }
}

pub fn l2_iface_key(
    fid: &str,
    mod_logical: &str,
    sys_target: i32,
    meta_mode: i32,
    build_key: &str,
    src_blake3: &str,
) -> String {
    frontend_l1_page_key(
        &format!("l2-iface/2|{fid}|{mod_logical}"),
        "aac",
        sys_target,
        meta_mode,
        build_key,
        src_blake3,
    )
}

pub fn l2_iface_path(iface_dir: &Path, iface_key: &str) -> PathBuf {
    iface_dir.join(format!("{iface_key}.if1"))
}

pub fn parse_iface_text(raw: &str) -> Option<ModuleIface> {
    if !raw.starts_with("AC1585I1\nCHECKSUM ") || raw.len() < 90 || &raw[82..83] != "\n" {
        return None;
    }
    let stated_chk = &raw[18..82];
    let payload = &raw[83..];
    if stated_chk != blake3_hex(format!("ac1585/if1/v1|{payload}").as_bytes()) {
        return None;
    }
    let mut iface_key = String::new();
    let mut src_blake3 = String::new();
    let mut mod_logical = String::new();
    let mut sig_axis = String::new();
    let mut type_sig_axis = String::new();
    let mut body_axis = String::new();
    let mut all_names_fp = String::new();
    let mut fn_count = 0usize;
    let mut uses = Vec::new();
    let mut fns = Vec::new();
    let mut types = Vec::new();
    let mut stub_source = String::new();
    let mut in_stub = false;
    for ln in payload.lines() {
        if ln == "STUB_END" {
            break;
        }
        if in_stub {
            stub_source.push_str(ln);
            stub_source.push('\n');
            continue;
        }
        if ln == "STUB_BEGIN" {
            in_stub = true;
            continue;
        }
        if let Some(v) = ln.strip_prefix("IFACE_KEY ") {
            iface_key = v.to_string();
        } else if let Some(v) = ln.strip_prefix("SRC_BLAKE3 ") {
            src_blake3 = v.to_string();
        } else if let Some(v) = ln.strip_prefix("MOD ") {
            mod_logical = v.to_string();
        } else if let Some(v) = ln.strip_prefix("SIG_AXIS ") {
            sig_axis = v.to_string();
        } else if let Some(v) = ln.strip_prefix("TYPE_SIG_AXIS ") {
            type_sig_axis = v.to_string();
        } else if let Some(v) = ln.strip_prefix("BODY_AXIS ") {
            body_axis = v.to_string();
        } else if let Some(v) = ln.strip_prefix("ALL_NAMES_FP ") {
            all_names_fp = v.to_string();
        } else if let Some(v) = ln.strip_prefix("FN_COUNT ") {
            fn_count = v.parse().ok()?;
        } else if let Some(v) = ln.strip_prefix("USE ") {
            let ps: Vec<&str> = v.split('\t').collect();
            if ps.len() >= 4 {
                uses.push(UseEntry {
                    target_mod: ps[0].to_string(),
                    exported_sym: ps[1].to_string(),
                    local_alias: ps[2].to_string(),
                    raw_line: ps[3].to_string(),
                });
            }
        } else if let Some(v) = ln.strip_prefix("FN ") {
            let ps: Vec<&str> = v.split('\t').collect();
            if ps.len() >= 7 {
                fns.push(FnEntry {
                    is_pub: ps[0] == "1",
                    name: ps[1].to_string(),
                    sig_hash: ps[2].to_string(),
                    body_hash: ps[3].to_string(),
                    body_start: ps[4].parse().ok()?,
                    body_end: ps[5].parse().ok()?,
                    norm_sig: ps[6].to_string(),
                });
            }
        } else if let Some(v) = ln.strip_prefix("TYPE ") {
            let ps: Vec<&str> = v.split('\t').collect();
            if ps.len() >= 3 {
                types.push(TypeEntry {
                    is_pub: ps[0] == "1",
                    name: ps[1].to_string(),
                    decl_hash: ps[2].to_string(),
                    decl_raw: ps.get(3).map(|s| unescape_tsv_field(s)).unwrap_or_default(),
                });
            }
        }
    }
    if iface_key.len() != 64 || src_blake3.len() != 64 || sig_axis.len() != 64 {
        return None;
    }
    Some(ModuleIface {
        iface_key,
        src_blake3,
        mod_logical,
        sig_axis,
        type_sig_axis,
        body_axis,
        all_names_fp,
        fn_count,
        uses,
        fns,
        types,
        stub_source,
        syntax_uncertain: false,
        serialized: raw.to_string(),
    })
}

pub enum IfaceLoad {
    Hit(ModuleIface),
    Miss,
    Rejected,
}

/// Fail-closed `.if1` loader. Quarantines (deletes) corrupt/mismatched files.
pub fn l2_iface_load(
    iface_dir: &Path,
    expect_key: &str,
    expect_src_b3: &str,
    expect_mod_logical: &str,
) -> IfaceLoad {
    let path = l2_iface_path(iface_dir, expect_key);
    let Ok(meta) = fs::metadata(&path) else {
        return IfaceLoad::Miss;
    };
    if meta.len() < 120 || meta.len() > 4 * 1024 * 1024 {
        let _ = fs::remove_file(&path);
        return IfaceLoad::Rejected;
    }
    let Ok(raw) = fs::read_to_string(&path) else {
        let _ = fs::remove_file(&path);
        return IfaceLoad::Rejected;
    };
    let Some(parsed) = parse_iface_text(&raw) else {
        let _ = fs::remove_file(&path);
        return IfaceLoad::Rejected;
    };
    if parsed.iface_key != expect_key
        || parsed.src_blake3 != expect_src_b3
        || parsed.mod_logical != expect_mod_logical
    {
        let _ = fs::remove_file(&path);
        return IfaceLoad::Rejected;
    }
    IfaceLoad::Hit(parsed)
}

pub fn atomic_write_bytes(dst: &Path, bytes: &[u8]) -> Result<(), String> {
    let nonce = ATOMIC_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp = dst.with_extension(format!("tmp.{}.{nonce}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {}: {e}", dst.display())
    })
}

pub fn atomic_move_file(src: &Path, dst: &Path) -> Result<(), String> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let bytes = fs::read(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    atomic_write_bytes(dst, &bytes)?;
    let _ = fs::remove_file(src);
    Ok(())
}

pub fn l2_iface_store(iface_dir: &Path, iface: &ModuleIface) -> Result<(), String> {
    if iface.syntax_uncertain {
        return Ok(());
    }
    atomic_write_bytes(
        &l2_iface_path(iface_dir, &iface.iface_key),
        iface.serialized.as_bytes(),
    )
}

// ---------------------------------------------------------------------------
// Pass 2: `query.at` Dependency Keys, Admission, Quarantine & Patch Builder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ModuleQueryKeys {
    pub fact_key: String,
    pub pos_key: String,
    pub neg_key: String,
    pub frag_key: String,
    pub has_missing_import: bool,
}

pub fn l2_compute_module_query_keys(
    mod_idx: usize,
    mod_names: &[String],
    ifaces: &[ModuleIface],
    caps_axis: &str,
    fid: &str,
) -> ModuleQueryKeys {
    let mod_index: HashMap<&str, usize> = mod_names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.as_str(), i))
        .collect();
    let iface = &ifaces[mod_idx];
    let fk = frontend_fact_key(
        "l2-mod-mir",
        &mod_names[mod_idx],
        &iface.sig_axis,
        &iface.body_axis,
        caps_axis,
        fid,
    );
    let mut dep_names = Vec::new();
    let mut dep_sigs = Vec::new();
    let mut neg_acc = String::new();
    let mut has_missing_import = false;

    for u in &iface.uses {
        dep_names.push(format!("{}.{}", u.target_mod, u.exported_sym));
        if let Some(&ti) = mod_index.get(u.target_mod.as_str()) {
            let tif = &ifaces[ti];
            if let Some(esig) = tif.exported_sig(&u.exported_sym) {
                dep_sigs.push(format!("{esig}|{}", tif.type_sig_axis));
            } else {
                has_missing_import = true;
                neg_acc.push_str(&neg_read_key(&u.target_mod, &u.exported_sym));
                neg_acc.push('|');
                dep_sigs.push(format!("MISSING:{}", tif.all_names_fp));
            }
        } else {
            neg_acc.push_str(&neg_read_key(&u.target_mod, &u.exported_sym));
            neg_acc.push('|');
            dep_sigs.push("external".to_string());
        }
    }

    let pk = pos_read_key(&dep_names, &dep_sigs);
    let nk = blake3_hex(format!("ac1585/neg-set/v1|{neg_acc}").as_bytes());
    let deps_pair = identity_hex2("ac1585/deps/v1", &pk, &nk);
    let frk = identity_hex2("ac1585/frag/v1", &fk, &deps_pair);

    ModuleQueryKeys {
        fact_key: fk,
        pos_key: pk,
        neg_key: nk,
        frag_key: frk,
        has_missing_import,
    }
}

pub enum FragAdmit {
    Hit { base_frag_key: Option<String> },
    Miss,
    Rejected,
}

fn field_val<'a>(payload: &'a str, key: &str) -> &'a str {
    for ln in payload.lines() {
        if let Some(v) = ln.strip_prefix(key) {
            return v;
        }
    }
    ""
}

fn file_blake3_hex(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(blake3_hex(&bytes))
}

fn remove3(a: &Path, b: &Path, c: &Path) {
    let _ = fs::remove_file(a);
    let _ = fs::remove_file(b);
    let _ = fs::remove_file(c);
}

/// Fail-closed fragment admission verifying `.meta`, `.abc`, `.sym`, and optional
/// base fragment via BLAKE3-256 + `frontend_reuse_bound`. Quarantines bad files.
pub fn l2_frag_admit(
    frag_dir: &Path,
    keys: &ModuleQueryKeys,
    expect_caps: &str,
) -> FragAdmit {
    let mp = frag_dir.join(format!("{}.meta", keys.frag_key));
    let ap = frag_dir.join(format!("{}.abc", keys.frag_key));
    let sp = frag_dir.join(format!("{}.sym", keys.frag_key));
    let Ok(mmeta) = fs::metadata(&mp) else {
        return FragAdmit::Miss;
    };
    if mmeta.len() < 120 || mmeta.len() > 65536 {
        remove3(&mp, &ap, &sp);
        return FragAdmit::Rejected;
    }
    let Ok(raw) = fs::read_to_string(&mp) else {
        remove3(&mp, &ap, &sp);
        return FragAdmit::Rejected;
    };
    if !raw.starts_with("AC1585F1\nCHECKSUM ") || raw.len() < 90 || &raw[82..83] != "\n" {
        remove3(&mp, &ap, &sp);
        return FragAdmit::Rejected;
    }
    let pay = &raw[83..];
    if &raw[18..82] != blake3_hex(format!("ac1585/f1/v1|{pay}").as_bytes()) {
        remove3(&mp, &ap, &sp);
        return FragAdmit::Rejected;
    }
    let d_ok = i32::from(field_val(pay, "POS_KEY ") == keys.pos_key);
    let n_ok = i32::from(field_val(pay, "NEG_KEY ") == keys.neg_key);
    let c_ok = i32::from(
        field_val(pay, "CAPS ") == expect_caps && field_val(pay, "FRAG_KEY ") == keys.frag_key,
    );
    if frontend_reuse_bound(
        field_val(pay, "FACT_KEY "),
        &keys.fact_key,
        d_ok,
        n_ok,
        c_ok,
        0,
    ) != 0
    {
        remove3(&mp, &ap, &sp);
        return FragAdmit::Rejected;
    }
    if file_blake3_hex(&ap).as_deref() != Some(field_val(pay, "ABC_BLAKE3 "))
        || file_blake3_hex(&sp).as_deref() != Some(field_val(pay, "SYM_BLAKE3 "))
    {
        remove3(&mp, &ap, &sp);
        return FragAdmit::Rejected;
    }
    let bk = field_val(pay, "BASE_FRAG_KEY ");
    if bk.len() == 64 {
        let ba = frag_dir.join(format!("{bk}.abc"));
        let bs = frag_dir.join(format!("{bk}.sym"));
        if file_blake3_hex(&ba).as_deref() != Some(field_val(pay, "BASE_ABC_BLAKE3 "))
            || file_blake3_hex(&bs).as_deref() != Some(field_val(pay, "BASE_SYM_BLAKE3 "))
        {
            remove3(&mp, &ap, &sp);
            return FragAdmit::Rejected;
        }
        return FragAdmit::Hit {
            base_frag_key: Some(bk.to_string()),
        };
    }
    FragAdmit::Hit {
        base_frag_key: None,
    }
}

pub fn sanitize_mod_filename(mod_logical: &str) -> String {
    mod_logical
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn l2_publish_meta_and_last(
    frag_dir: &Path,
    last_dir: &Path,
    mod_logical: &str,
    iface: &ModuleIface,
    keys: &ModuleQueryKeys,
    caps_axis: &str,
    base_frag_key: Option<&str>,
) -> Result<(), String> {
    let ap = frag_dir.join(format!("{}.abc", keys.frag_key));
    let sp = frag_dir.join(format!("{}.sym", keys.frag_key));
    let abc_b3 = file_blake3_hex(&ap).ok_or_else(|| format!("missing {}", ap.display()))?;
    let sym_b3 = file_blake3_hex(&sp).ok_or_else(|| format!("missing {}", sp.display()))?;
    let mut pay = format!(
        "FRAG_KEY {}\nFACT_KEY {}\nPOS_KEY {}\nNEG_KEY {}\nCAPS {}\nABC_BLAKE3 {}\nSYM_BLAKE3 {}\n",
        keys.frag_key, keys.fact_key, keys.pos_key, keys.neg_key, caps_axis, abc_b3, sym_b3
    );
    if let Some(bk) = base_frag_key {
        let ba = frag_dir.join(format!("{bk}.abc"));
        let bs = frag_dir.join(format!("{bk}.sym"));
        let ba_b3 = file_blake3_hex(&ba).ok_or_else(|| format!("missing base {}", ba.display()))?;
        let bs_b3 = file_blake3_hex(&bs).ok_or_else(|| format!("missing base {}", bs.display()))?;
        pay.push_str(&format!(
            "BASE_FRAG_KEY {bk}\nBASE_ABC_BLAKE3 {ba_b3}\nBASE_SYM_BLAKE3 {bs_b3}\n"
        ));
    }
    let chk = blake3_hex(format!("ac1585/f1/v1|{pay}").as_bytes());
    let meta = format!("AC1585F1\nCHECKSUM {chk}\n{pay}");
    atomic_write_bytes(
        &frag_dir.join(format!("{}.meta", keys.frag_key)),
        meta.as_bytes(),
    )?;
    if base_frag_key.is_none() {
        let last = format!(
            "AC1585L1\nFRAG_KEY {}\nIFACE_KEY {}\nSIG_AXIS {}\nPOS_KEY {}\nNEG_KEY {}\nCAPS {}\n",
            keys.frag_key, iface.iface_key, iface.sig_axis, keys.pos_key, keys.neg_key, caps_axis
        );
        atomic_write_bytes(
            &last_dir.join(format!("{}.last", sanitize_mod_filename(mod_logical))),
            last.as_bytes(),
        )?;
    }
    Ok(())
}

pub struct IntraModulePatch {
    pub base_frag_key: String,
    pub dirty_fns: Vec<String>,
    pub patched_source: Vec<u8>,
    pub kept_dep_mods: Vec<String>,
}

fn collect_idents(bytes: &[u8]) -> HashSet<String> {
    let mut set = HashSet::new();
    let mut i = 0usize;
    let n = bytes.len();
    let mut quote: u8 = 0;
    let mut esc = false;
    while i < n {
        let b = bytes[i];
        if quote != 0 {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == quote {
                quote = 0;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            i += 2;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = b;
            esc = false;
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let (w, next) = read_word(bytes, i);
            set.insert(w.to_string());
            i = next;
            continue;
        }
        i += 1;
    }
    set
}

fn default_expr_for_param_type(ty: &str) -> Option<String> {
    let t = ty.trim();
    match t {
        "int" | "i32" => Some("0".to_string()),
        "i64" => Some("0i64".to_string()),
        "u64" => Some("0u64".to_string()),
        "u32" | "uint" => Some("0u32".to_string()),
        "i8" => Some("0i8".to_string()),
        "u8" | "byte" => Some("0u8".to_string()),
        "bool" => Some("false".to_string()),
        "Str" | "str" => Some("\"\"".to_string()),
        "char" => Some("'a'".to_string()),
        "f32" => Some("0.0f32".to_string()),
        "f64" | "double" | "float" => Some("0.0".to_string()),
        r if r.starts_with("List<") => Some(format!("{r}.new()")),
        r if r.starts_with('?') => Some("None".to_string()),
        _ => None,
    }
}

/// Synthesize `__l2_entry.at` for a dirty non-entry module. For platform-calling
/// modules (`std.*` or `sysplat_` callers), `core_hir.at:9102` prunes functions
/// unreachable from `main()`, so we emit dead-branch (`if (false)`) keep-alive
/// calls to every exported `pub fn` (whose parameter types have default values)
/// so zero exported functions are ever pruned.
pub fn build_l2_entry_source(
    mod_logical: &str,
    iface: &ModuleIface,
    raw_src: &[u8],
    only_fns: Option<&[String]>,
) -> String {
    let src_txt = String::from_utf8_lossy(raw_src);
    let is_platform_mod = mod_logical.starts_with("std.")
        || src_txt.contains("sysplat_")
        || src_txt.contains("#in sys");
    if !is_platform_mod {
        return "fn main() int { return 0 }\n".to_string();
    }
    let mut uses_out = String::new();
    let mut body_out = String::new();
    let mut idx = 0usize;
    for f in &iface.fns {
        if !f.is_pub {
            continue;
        }
        if let Some(filter) = only_fns {
            if !filter.iter().any(|n| n == &f.name) {
                continue;
            }
        }
        let Some(lp) = f.norm_sig.find('(') else {
            continue;
        };
        let Some(rp) = find_matching_rparen(&f.norm_sig) else {
            continue;
        };
        let inner = f.norm_sig[lp + 1..rp].trim();
        let mut param_inits = Vec::new();
        let mut call_args = Vec::new();
        let mut ok = true;
        if !inner.is_empty() {
            let mut depth = 0i32;
            let mut s0 = 0usize;
            let bytes = inner.as_bytes();
            for i in 0..=bytes.len() {
                let cut = if i == bytes.len() {
                    true
                } else {
                    let c = bytes[i];
                    if matches!(c, b'<' | b'(' | b'[') {
                        depth += 1;
                    } else if matches!(c, b'>' | b')' | b']') {
                        depth -= 1;
                    }
                    c == b',' && depth == 0
                };
                if cut {
                    let seg = inner[s0..i].trim();
                    let seg = seg.strip_prefix("mut ").unwrap_or(seg).trim();
                    if let Some(sp) = seg.find(char::is_whitespace) {
                        let ty = seg[sp..].trim();
                        if let Some(init) = default_expr_for_param_type(ty) {
                            let vname = format!("_k{idx}_{}", call_args.len());
                            param_inits.push(format!("        var {vname} = {init}\n"));
                            call_args.push(vname);
                        } else {
                            ok = false;
                            break;
                        }
                    } else {
                        ok = false;
                        break;
                    }
                    s0 = i + 1;
                }
            }
        }
        if !ok {
            continue;
        }
        let alias = format!("__ka_{idx}");
        uses_out.push_str(&format!("use {mod_logical}.{} as {alias}\n", f.name));
        for pi in param_inits {
            body_out.push_str(&pi);
        }
        let ret = f.norm_sig[rp + 1..].trim();
        if ret.is_empty() || ret == "Unit" {
            body_out.push_str(&format!("        {alias}({})\n", call_args.join(", ")));
        } else {
            body_out.push_str(&format!(
                "        let _r{idx} = {alias}({})\n",
                call_args.join(", ")
            ));
        }
        idx += 1;
    }
    if idx == 0 {
        return "fn main() int { return 0 }\n".to_string();
    }
    format!("{uses_out}\nfn main() int {{\n    if (false) {{\n{body_out}    }}\n    return 0\n}}\n")
}

/// Attempt to build a function-level intra-module patch (`neighbour_decision == 1`)
/// stubbing unchanged functions in `cur_src` and retaining full bodies ONLY for
/// functions whose `body_hash` changed.
pub fn l2_try_build_intra_module_patch(
    last_dir: &Path,
    iface_dir: &Path,
    frag_dir: &Path,
    mod_logical: &str,
    cur_iface: &ModuleIface,
    cur_src: &[u8],
    keys: &ModuleQueryKeys,
    caps_axis: &str,
) -> Option<IntraModulePatch> {
    if cur_iface.syntax_uncertain || cur_iface.fns.len() < 2 {
        return None;
    }
    let lpath = last_dir.join(format!("{}.last", sanitize_mod_filename(mod_logical)));
    let ltxt = fs::read_to_string(&lpath).ok()?;
    if !ltxt.starts_with("AC1585L1\n") {
        return None;
    }
    let prev_fkey = field_val(&ltxt, "FRAG_KEY ");
    let prev_ikey = field_val(&ltxt, "IFACE_KEY ");
    let sig_same = i32::from(field_val(&ltxt, "SIG_AXIS ") == cur_iface.sig_axis);
    let neg_flip = i32::from(field_val(&ltxt, "NEG_KEY ") != keys.neg_key);
    if neighbour_decision(sig_same, 0, neg_flip) != 1 {
        return None;
    }
    if field_val(&ltxt, "POS_KEY ") != keys.pos_key
        || field_val(&ltxt, "CAPS ") != caps_axis
        || prev_fkey.len() != 64
        || prev_ikey.len() != 64
    {
        return None;
    }
    let bmp = frag_dir.join(format!("{prev_fkey}.meta"));
    let bmtxt = fs::read_to_string(&bmp).ok()?;
    if !field_val(&bmtxt, "BASE_FRAG_KEY ").is_empty() {
        return None;
    }
    if !frag_dir.join(format!("{prev_fkey}.abc")).is_file()
        || !frag_dir.join(format!("{prev_fkey}.sym")).is_file()
    {
        return None;
    }
    let prev_if_raw = fs::read_to_string(l2_iface_path(iface_dir, prev_ikey)).ok()?;
    let prev_iface = parse_iface_text(&prev_if_raw)?;
    if prev_iface.fns.len() != cur_iface.fns.len()
        || prev_iface.type_sig_axis != cur_iface.type_sig_axis
        || prev_iface.uses.len() != cur_iface.uses.len()
        || !prev_iface
            .uses
            .iter()
            .zip(cur_iface.uses.iter())
            .all(|(a, b)| {
                a.target_mod == b.target_mod
                    && a.exported_sym == b.exported_sym
                    && a.local_alias == b.local_alias
            })
    {
        return None;
    }
    let mut dirty_flags = Vec::with_capacity(cur_iface.fns.len());
    let mut dirty_fns = Vec::new();
    for (cf, pf) in cur_iface.fns.iter().zip(prev_iface.fns.iter()) {
        if cf.name != pf.name || cf.sig_hash != pf.sig_hash {
            return None;
        }
        if cf.body_hash != pf.body_hash {
            dirty_flags.push(true);
            dirty_fns.push(cf.name.clone());
        } else {
            dirty_flags.push(false);
        }
    }
    if dirty_fns.is_empty() || dirty_fns.len() >= cur_iface.fns.len() {
        return None;
    }
    // Use identifier-pruned minimal patch (retaining all top-level type/const/var decls
    // and only the `use` imports & sibling fn stubs referenced by the dirty function(s)).
    if !mod_logical.starts_with("std.") {
        let mut used_idents: HashSet<String> = HashSet::new();
        let mut dirty_blocks = Vec::new();
        for (cf, &is_dirty) in cur_iface.fns.iter().zip(dirty_flags.iter()) {
            if is_dirty {
                if cf.body_start > cur_src.len()
                    || cf.body_end > cur_src.len()
                    || cf.body_end <= cf.body_start
                {
                    return None;
                }
                let body_slice = &cur_src[cf.body_start..cf.body_end];
                used_idents.extend(collect_idents(cf.norm_sig.as_bytes()));
                used_idents.extend(collect_idents(body_slice));
                let vis = if cf.is_pub { "pub " } else { "" };
                dirty_blocks.push(format!(
                    "{vis}fn {} {}\n",
                    cf.norm_sig,
                    String::from_utf8_lossy(body_slice)
                ));
            }
        }
        for t in &cur_iface.types {
            if !t.decl_raw.is_empty() {
                used_idents.extend(collect_idents(t.decl_raw.as_bytes()));
            }
        }
        let mut out_txt = String::new();
        let mut kept_dep_mods = Vec::new();
        for u in &cur_iface.uses {
            if used_idents.contains(&u.local_alias)
                || u.exported_sym
                    .bytes()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase())
            {
                out_txt.push_str(&u.raw_line);
                out_txt.push('\n');
                if !kept_dep_mods.contains(&u.target_mod) {
                    kept_dep_mods.push(u.target_mod.clone());
                }
            }
        }
        for t in &cur_iface.types {
            if !t.decl_raw.is_empty() {
                out_txt.push_str(&t.decl_raw);
                out_txt.push('\n');
            }
        }
        for (cf, &is_dirty) in cur_iface.fns.iter().zip(dirty_flags.iter()) {
            if !is_dirty && used_idents.contains(&cf.name) {
                let vis = if cf.is_pub { "pub " } else { "" };
                out_txt.push_str(&format!(
                    "{vis}fn {} {}\n",
                    cf.norm_sig,
                    l2_stub_body(&cf.name, &cf.norm_sig)
                ));
            }
        }
        for db in dirty_blocks {
            out_txt.push_str(&db);
        }
        return Some(IntraModulePatch {
            base_frag_key: prev_fkey.to_string(),
            dirty_fns,
            patched_source: out_txt.into_bytes(),
            kept_dep_mods,
        });
    }
    let mut out = Vec::with_capacity(cur_src.len() / 2);
    let mut pos = 0usize;
    for (cf, &is_dirty) in cur_iface.fns.iter().zip(dirty_flags.iter()) {
        if !is_dirty {
            if cf.body_start < pos || cf.body_end > cur_src.len() || cf.body_end <= cf.body_start {
                return None;
            }
            out.extend_from_slice(&cur_src[pos..cf.body_start]);
            out.extend_from_slice(l2_stub_body(&cf.name, &cf.norm_sig).as_bytes());
            pos = cf.body_end;
        }
    }
    out.extend_from_slice(&cur_src[pos..]);
    let kept_dep_mods: Vec<String> = cur_iface.uses.iter().map(|u| u.target_mod.clone()).collect();
    Some(IntraModulePatch {
        base_frag_key: prev_fkey.to_string(),
        dirty_fns,
        patched_source: out,
        kept_dep_mods,
    })
}

/// Collect direct `USE` dependencies of `start_idx` plus transitive uppercase-type
/// dependencies referenced by stub signatures.
pub fn l2_collect_transitive_deps(
    start_idx: usize,
    mod_names: &[String],
    ifaces: &[ModuleIface],
) -> Vec<usize> {
    let mod_index: HashMap<&str, usize> = mod_names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.as_str(), i))
        .collect();
    let mut deps = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    seen.insert(start_idx);
    let mut q = VecDeque::new();
    q.push_back(start_idx);
    while let Some(cur) = q.pop_front() {
        let direct = cur == start_idx;
        for u in &ifaces[cur].uses {
            let take = direct
                || u.exported_sym
                    .bytes()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase());
            if take {
                if let Some(&mi) = mod_index.get(u.target_mod.as_str()) {
                    if seen.insert(mi) {
                        deps.push(mi);
                        q.push_back(mi);
                    }
                }
            }
        }
    }
    deps
}

pub fn l2_filter_sym(raw_sym: &str, owned_mod: &str, owned_fns: &[String]) -> String {
    let mut out = String::with_capacity(raw_sym.len());
    for ln in raw_sym.lines() {
        let ps: Vec<&str> = ln.split('\t').collect();
        if ps.len() >= 3 {
            let own = if ps[1] == owned_mod
                && (owned_fns.is_empty() || owned_fns.iter().any(|f| f == ps[2]))
            {
                "1"
            } else {
                "0"
            };
            out.push_str(&format!("{}\t{}\t{}\t{own}\n", ps[0], ps[1], ps[2]));
        }
    }
    out
}

pub fn l2_remap_error_module_id(err_line: &str, mini_id: usize, real_id: usize) -> String {
    if mini_id == real_id {
        return err_line.to_string();
    }
    let Some(first) = err_line.lines().next() else {
        return err_line.to_string();
    };
    let ps: Vec<&str> = first.split(' ').collect();
    if ps.len() >= 4 && ps[0] == "ERROR" {
        if let Ok(v) = ps[2].parse::<usize>() {
            if v == mini_id {
                let mut rebuilt = format!("ERROR {} {}", ps[1], real_id);
                for p in &ps[3..] {
                    rebuilt.push(' ');
                    rebuilt.push_str(p);
                }
                rebuilt.push('\n');
                return rebuilt;
            }
        }
    }
    err_line.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_at_decision_and_key_invariants() {
        // Exact `query.at` decision codes
        assert_eq!(reuse_decision(1, 1, 1, 1), 0);
        assert_eq!(reuse_decision(0, 1, 1, 1), 1);
        assert_eq!(reuse_decision(1, 0, 1, 1), 2);
        assert_eq!(reuse_decision(1, 1, 0, 1), 3);
        assert_eq!(reuse_decision(1, 1, 1, 0), 4);
        assert_eq!(neighbour_decision(1, 1, 0), 0);
        assert_eq!(neighbour_decision(1, 0, 0), 1);
        assert_eq!(neighbour_decision(0, 1, 0), 2);
        assert_eq!(neighbour_decision(1, 1, 1), 2);
        assert_eq!(counter_report(1, 4, 1, 0), "1,4,1,0");

        let fe = identity_hex2("ac1426/query-fe/v1", "schema-v6", "roles-v1");
        let k1 = frontend_fact_key("infer-body", "logical-A", "sig-v5", "body-v7", "c", &fe);
        let k2 = frontend_fact_key("infer-body", "logical-A", "sig-v5", "body-v8", "c", &fe);
        assert_eq!(k1.len(), 64);
        assert_ne!(k1, k2);
        assert_eq!(frontend_fact_key("", "a", "s", "b", "c", &fe), "");
        assert_eq!(frontend_reuse_bound(&k1, &k1, 1, 1, 1, 0), 0);
        assert_eq!(frontend_reuse_bound(&k1, &k2, 1, 1, 1, 0), 1);
        assert_eq!(frontend_reuse_bound(&k1, "", 1, 1, 1, 0), 5);
        assert_eq!(frontend_reuse_bound(&k1, &k1, 1, 1, 1, 1), 6);

        // Positive read key moves when callee signature moves
        let p1 = pos_read_key(
            &["logical-B".into(), "logical-C".into()],
            &["sig-v5".into(), "sig-v3".into()],
        );
        let p2 = pos_read_key(
            &["logical-B".into(), "logical-C".into()],
            &["sig-v6".into(), "sig-v3".into()],
        );
        assert_ne!(p1, p2);
    }

    #[test]
    fn a06_sig_axis_stability_and_intra_module_patch() {
        let src_v1 = br#"// header comment
pub fn helper(x int) int {
    return x + 1
}

pub fn answer() int {
    return helper(41)
}
"#;
        let src_v2 = br#"// changed comment
pub fn helper(x int) int {
    return x + 2
}

pub fn answer() int {
    return helper(41)
}
"#;
        let src_sig_changed = br#"pub fn helper(x int, y int) int {
    return x + y
}

pub fn answer() int {
    return helper(41, 1)
}
"#;
        let b1 = blake3_hex(src_v1);
        let b2 = blake3_hex(src_v2);
        let b3 = blake3_hex(src_sig_changed);
        let k1 = l2_iface_key("fe1", "app.b", 1, 0, "bk1", &b1);
        let k2 = l2_iface_key("fe1", "app.b", 1, 0, "bk1", &b2);
        let k3 = l2_iface_key("fe1", "app.b", 1, 0, "bk1", &b3);
        let if1 = extract_module_iface(src_v1, "app", "app.b", &k1, &b1, "Linux");
        let if2 = extract_module_iface(src_v2, "app", "app.b", &k2, &b2, "Linux");
        let if3 = extract_module_iface(src_sig_changed, "app", "app.b", &k3, &b3, "Linux");

        // Body-only + comment edit preserves sig_axis, changes body_axis
        assert_eq!(if1.sig_axis, if2.sig_axis);
        assert_ne!(if1.body_axis, if2.body_axis);
        // Signature edit changes sig_axis
        assert_ne!(if1.sig_axis, if3.sig_axis);
        assert_eq!(if1.fn_count, 2);

        // Roundtrip serialize + tamper quarantine + intra-module patch
        let tmp = std::env::temp_dir().join(format!("l2_cache_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let iface_dir = tmp.join("iface");
        let frag_dir = tmp.join("frag");
        let last_dir = tmp.join("last");
        fs::create_dir_all(&iface_dir).unwrap();
        fs::create_dir_all(&frag_dir).unwrap();
        fs::create_dir_all(&last_dir).unwrap();

        l2_iface_store(&iface_dir, &if1).unwrap();
        assert!(matches!(
            l2_iface_load(&iface_dir, &k1, &b1, "app.b"),
            IfaceLoad::Hit(_)
        ));
        // F-03 regression: distinct modules with identical source get distinct `.if1` keys!
        let k1_other_mod = l2_iface_key("fe1", "app.a", 1, 0, "bk1", &b1);
        assert_ne!(k1, k1_other_mod);

        // Publish fake v1 frag & last, then synthesize intra-module patch for v2
        let qk1 = l2_compute_module_query_keys(0, &["app.b".into()], &[if1.clone()], "caps1", "fe1");
        let qk2 = l2_compute_module_query_keys(0, &["app.b".into()], &[if2.clone()], "caps1", "fe1");
        fs::write(frag_dir.join(format!("{}.abc", qk1.frag_key)), b"ABC1").unwrap();
        fs::write(
            frag_dir.join(format!("{}.sym", qk1.frag_key)),
            b"d1\tapp.b\thelper\t1\n",
        )
        .unwrap();
        l2_publish_meta_and_last(&frag_dir, &last_dir, "app.b", &if1, &qk1, "caps1", None)
            .unwrap();

        let patch = l2_try_build_intra_module_patch(
            &last_dir, &iface_dir, &frag_dir, "app.b", &if2, src_v2, &qk2, "caps1",
        )
        .expect("expected intra-module patch");
        assert_eq!(patch.dirty_fns, vec!["helper".to_string()]);
        let ps = String::from_utf8(patch.patched_source).unwrap();
        assert!(ps.contains("return x + 2"));
        assert!(!ps.contains("pub fn answer()"));

        // Tamper .if1 and verify fail-closed quarantine
        let ip = l2_iface_path(&iface_dir, &k1);
        let mut bad = fs::read_to_string(&ip).unwrap();
        bad.push('X');
        fs::write(&ip, bad).unwrap();
        assert!(matches!(
            l2_iface_load(&iface_dir, &k1, &b1, "app.b"),
            IfaceLoad::Rejected
        ));
        assert!(!ip.exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn review_counterexamples_f01_f02_f03_regression() {
        // CX-A: Private fn return-type change must change body_axis/frag_key while keeping sig_axis
        let s_a1 = b"pub fn compute() int { return helper() }\nfn helper() int { return 42 }\n";
        let s_a2 = b"pub fn compute() int { return helper() }\nfn helper() Str { return 42 }\n";
        let i_a1 = extract_module_iface(s_a1, "app", "app.b", &l2_iface_key("f", "app.b", 1, 0, "b", &blake3_hex(s_a1)), &blake3_hex(s_a1), "Linux");
        let i_a2 = extract_module_iface(s_a2, "app", "app.b", &l2_iface_key("f", "app.b", 1, 0, "b", &blake3_hex(s_a2)), &blake3_hex(s_a2), "Linux");
        assert_eq!(i_a1.sig_axis, i_a2.sig_axis);
        assert_ne!(i_a1.body_axis, i_a2.body_axis);

        // CX-B & CX-F: Private type field change & method body change inside type must change body_axis
        let s_b1 = b"type Box {\n    v int\n    fn get() int { return .v + 42 }\n}\npub fn run() int { return Box(10).get() }\n";
        let s_b2 = b"type Box {\n    v Str\n    fn get() int { return .v + 42 }\n}\npub fn run() int { return Box(10).get() }\n";
        let s_f2 = b"type Box {\n    v int\n    fn get() int { return .v + 43 }\n}\npub fn run() int { return Box(10).get() }\n";
        let i_b1 = extract_module_iface(s_b1, "app", "app.b", &l2_iface_key("f", "app.b", 1, 0, "b", &blake3_hex(s_b1)), &blake3_hex(s_b1), "Linux");
        let i_b2 = extract_module_iface(s_b2, "app", "app.b", &l2_iface_key("f", "app.b", 1, 0, "b", &blake3_hex(s_b2)), &blake3_hex(s_b2), "Linux");
        let i_f2 = extract_module_iface(s_f2, "app", "app.b", &l2_iface_key("f", "app.b", 1, 0, "b", &blake3_hex(s_f2)), &blake3_hex(s_f2), "Linux");
        assert_ne!(i_b1.body_axis, i_b2.body_axis);
        assert_ne!(i_b1.body_axis, i_f2.body_axis);

        // CX-C: `use ... as alias` rename must change body_axis
        let s_c1 = b"use app.b.compute as calc\npub fn run() int { return calc() }\n";
        let s_c2 = b"use app.b.compute as renamed_calc\npub fn run() int { return calc() }\n";
        let i_c1 = extract_module_iface(s_c1, "app", "app.a", &l2_iface_key("f", "app.a", 1, 0, "b", &blake3_hex(s_c1)), &blake3_hex(s_c1), "Linux");
        let i_c2 = extract_module_iface(s_c2, "app", "app.a", &l2_iface_key("f", "app.a", 1, 0, "b", &blake3_hex(s_c2)), &blake3_hex(s_c2), "Linux");
        assert_ne!(i_c1.body_axis, i_c2.body_axis);

        // CX-E4: Multi-line 2-field `type` must preserve newlines through `.if1` serialize/parse!
        let s_e4 = b"type Box {\n    v int\n    w int\n}\npub fn f1() int { return 1 }\npub fn f2() int { return 2 }\n";
        let i_e4 = extract_module_iface(s_e4, "app", "app.b", &l2_iface_key("f", "app.b", 1, 0, "b", &blake3_hex(s_e4)), &blake3_hex(s_e4), "Linux");
        let parsed_e4 = parse_iface_text(&i_e4.serialized).expect("parse multi-line type .if1");
        assert!(parsed_e4.types[0].decl_raw.contains("v int\n    w int"));
    }
}
